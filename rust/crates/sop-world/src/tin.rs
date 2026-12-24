//! Existing TIN1 payloads and reference-order constrained triangulation.
//! Preserve the source's tie/edge order; side propagation makes it observable.
use crate::{MAX_ASSET_BYTES, Mesh};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
mod capture;
mod cells;
mod constrain;
mod source_sampler;
/// Same existing cold TIN phase, shared by caller prepayment and count proof.
pub(crate) const CAPTURE_TRANSIENT_BYTES:usize=32*1024*1024;
pub use source_sampler::{QueryError, SourceLimits, SourceSampler};
#[doc(hidden)]
pub mod delaunay;

#[derive(Debug, Deserialize, Serialize)]
pub struct File {
    pub r#box: [f64; 4],
    pub xy: Vec<[f64; 2]>,
    pub h: Vec<Vec<(u8, f64)>>,
    pub segs: Vec<[u32; 4]>,
}
pub struct Tin {
    pub(crate) fit:Option<Box<crate::terrain_fit::Fit>>,
    pub file: File,
    pub triangles: Vec<[u32; 3]>,
    pub labels: Vec<u8>,
    pub kept: usize,
    pub lost: usize,
    cells: cells::Cells,
    step_cells: BTreeMap<(i32, i32), Vec<usize>>,
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Reader<'_> {
    fn u8(&mut self) -> u8 {
        let v = self.bytes[self.at];
        self.at += 1;
        v
    }
    fn u16(&mut self) -> u16 {
        let v = u16::from_le_bytes(self.bytes[self.at..self.at + 2].try_into().unwrap());
        self.at += 2;
        v
    }
    fn u32(&mut self) -> u32 {
        let v = u32::from_le_bytes(self.bytes[self.at..self.at + 4].try_into().unwrap());
        self.at += 4;
        v
    }
}
impl File {
    pub fn decode(bytes: &[u8], r#box: [f64; 4]) -> Result<Self> {
        ensure!(
            bytes.len() >= 44 && bytes.len() <= MAX_ASSET_BYTES && &bytes[..4] == b"TIN1",
            "invalid TIN header/length"
        );
        let word = |o| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
        let count = |o| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
        let float = |o| f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as f64;
        ensure!(
            word(4) == 1 && word(6) <= 1,
            "unsupported TIN version/flags"
        );
        ensure!(
            r#box.iter().all(|v| v.is_finite()) && r#box[2] > r#box[0] && r#box[3] > r#box[1],
            "invalid TIN tile bounds"
        );
        for (i, b) in r#box.iter().enumerate() {
            ensure!(
                (float(8 + 4 * i) - b).abs() < 0.05,
                "TIN bounds disagree with requested tile"
            );
        }
        let base = float(24);
        ensure!(base.is_finite(), "nonfinite TIN height base");
        let (n, m, r, nid) = (count(28), count(32), count(36), count(40));
        let wide = word(6) == 1;
        let expected = 44u64
            + 8 * n as u64
            + 3 * m as u64
            + 4 * r as u64
            + if wide { 4 } else { 2 } * nid as u64;
        ensure!(
            expected == bytes.len() as u64 && (3..=2_000_000).contains(&n),
            "invalid TIN array lengths"
        );
        let mut reader = Reader { bytes, at: 44 };
        let qx: Vec<_> = (0..n).map(|_| reader.u16()).collect();
        let qy: Vec<_> = (0..n).map(|_| reader.u16()).collect();
        let h0: Vec<_> = (0..n).map(|_| reader.u16()).collect();
        let s0: Vec<_> = (0..n).map(|_| reader.u8()).collect();
        let more: Vec<_> = (0..n).map(|_| reader.u8()).collect();
        ensure!(
            more.iter().map(|&n| n as u64).sum::<u64>() == m as u64,
            "TIN extra height count mismatch"
        );
        let hx: Vec<_> = (0..m).map(|_| reader.u16()).collect();
        let sx: Vec<_> = (0..m).map(|_| reader.u8()).collect();
        let lengths: Vec<_> = (0..r).map(|_| reader.u16()).collect();
        let lr: Vec<_> = (0..r * 2).map(|_| reader.u8()).collect();
        ensure!(
            lengths.iter().map(|&n| n as u64).sum::<u64>() == nid as u64,
            "TIN line index count mismatch"
        );
        let ids: Vec<_> = (0..nid)
            .map(|_| {
                if wide {
                    reader.u32()
                } else {
                    reader.u16() as u32
                }
            })
            .collect();
        ensure!(
            ids.iter().all(|&id| (id as usize) < n),
            "TIN line references missing vertex"
        );
        let mut xy = Vec::with_capacity(n);
        let mut h = Vec::with_capacity(n);
        let (mut y, mut extra) = (0u32, 0usize);
        for i in 0..n {
            y = y
                .checked_add(qy[i] as u32)
                .context("TIN y delta overflow")?;
            ensure!(y <= 65535, "TIN y coordinate outside tile");
            xy.push([
                qx[i] as f64 / 65535. * (r#box[2] - r#box[0]),
                y as f64 / 65535. * (r#box[3] - r#box[1]),
            ]);
            let mut own = vec![(s0[i], base + h0[i] as f64 / 100.)];
            for _ in 0..more[i] {
                own.push((sx[extra], base + hx[extra] as f64 / 100.));
                extra += 1;
            }
            h.push(own);
        }
        let mut segs = Vec::new();
        let mut at = 0;
        for (q, &len) in lengths.iter().enumerate() {
            for k in at..(at + len as usize).saturating_sub(1) {
                segs.push([ids[k], ids[k + 1], lr[2 * q] as u32, lr[2 * q + 1] as u32]);
            }
            at += len as usize;
        }
        Ok(Self { r#box, xy, h, segs })
    }
    pub fn build(self) -> Result<Tin> {
        self.build_inner(None)
    }
    fn build_inner(mut self, mut budget: Option<&mut capture::Budget<'_>>) -> Result<Tin> {
        let mut heights = self.h.iter().map(Vec::len).sum::<usize>();
        ensure!(
            self.xy.len() == self.h.len() && self.xy.len() >= 3,
            "invalid TIN point arrays"
        );
        ensure!(
            self.xy.iter().flatten().all(|x| x.is_finite())
                && self
                    .h
                    .iter()
                    .all(|h| !h.is_empty() && h.iter().all(|(_, h)| h.is_finite())),
            "invalid TIN vertex data"
        );
        ensure!(
            self.segs.iter().all(|s| (s[0] as usize) < self.xy.len()
                && (s[1] as usize) < self.xy.len()
                && s[2] <= 255
                && s[3] <= 255),
            "invalid TIN segment"
        );
        // Source Delaunator chooses which duplicate point owns the triangles.
        // Keep those IDs and the source failure semantics for dropped endpoints;
        // merging their constraints can change a wall's side by several metres.
        let points = self
            .xy
            .iter()
            .map(|p| delaunay::Point { x: p[0], y: p[1] })
            .collect::<Vec<_>>();
        let initial = if budget.is_some() {
            // Count the actual seed/sort/hull/flip work in the SAME algorithm.
            // A dense genuine tile must not spend an artificial n² allowance
            // before a single triangulation operation has run.
            delaunay::triangulate_cancellable(&points, &mut || capture::take(&mut budget, 1))?
        } else {
            delaunay::triangulate(&points)
        };
        drop(points);
        let mut cdt = constrain::Constraints::new(initial, self.xy.clone())?;
        let mut bins = BTreeMap::<(i32, i32), Vec<usize>>::new();
        for (i, p) in self.xy.iter().enumerate() {
            capture::take(&mut budget, 1)?;
            bins.entry(((p[0] / 2.).floor() as i32, (p[1] / 2.).floor() as i32))
                .or_default()
                .push(i);
        }
        let mut sides = BTreeMap::<(u32, u32), (u8, u8)>::new();
        let mut segs = Vec::new();
        let (mut kept, mut lost) = (0, 0);
        for [a0, b0, l, r] in &self.segs {
            capture::take(&mut budget, 1)?;
            let (a0, b0, l, r) = (*a0, *b0, *l as u8, *r as u8);
            let a = self.xy[a0 as usize];
            let b = self.xy[b0 as usize];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len2 = dx * dx + dy * dy;
            let mut on = Vec::new();
            if len2 > 0. {
                for j in (a[1].min(b[1]) / 2.).floor() as i32..=(a[1].max(b[1]) / 2.).floor() as i32
                {
                    for i in
                        (a[0].min(b[0]) / 2.).floor() as i32..=(a[0].max(b[0]) / 2.).floor() as i32
                    {
                        capture::take(&mut budget, 1)?;
                        if let Some(ids) = bins.get(&(i, j)) {
                            for &v in ids {
                                capture::take(&mut budget, 1)?;
                                if v == a0 as usize || v == b0 as usize {
                                    continue;
                                }
                                let p = self.xy[v];
                                let u = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2;
                                let off =
                                    ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / len2.sqrt();
                                if u > 0. && u < 1. && off < 0.002 {
                                    on.push((u, v as u32));
                                }
                            }
                        }
                    }
                }
            }
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut chain = vec![a0];
            chain.extend(on.into_iter().map(|(_, v)| v));
            chain.push(b0);
            for pair in chain.windows(2) {
                capture::take(&mut budget, 1)?;
                let (a, b) = (pair[0], pair[1]);
                ensure!(
                    budget.is_none() || segs.len() < 32768,
                    "R1 TIN split segment limit"
                );
                segs.push([a, b, l as u32, r as u32]);
                for v in [a, b] {
                    if v == a0 || v == b0 {
                        continue;
                    }
                    for side in [l, r] {
                        if self.h[v as usize].iter().any(|&(s, _)| s == side) {
                            continue;
                        }
                        let ha = self.h[a0 as usize]
                            .iter()
                            .find(|&&(s, _)| s == side)
                            .map(|&(_, h)| h);
                        let hb = self.h[b0 as usize]
                            .iter()
                            .find(|&&(s, _)| s == side)
                            .map(|&(_, h)| h);
                        if let (Some(ha), Some(hb)) = (ha, hb) {
                            ensure!(
                                budget.is_none() || heights < 65536,
                                "R1 TIN side-height growth limit"
                            );
                            heights += 1;
                            let p = self.xy[v as usize];
                            let u = ((p[0] - self.xy[a0 as usize][0]) * dx
                                + (p[1] - self.xy[a0 as usize][1]) * dy)
                                / if len2 == 0. { 1. } else { len2 };
                            self.h[v as usize].push((side, ha + (hb - ha) * u));
                        }
                    }
                }
                if let Some(b) = budget.as_ref() {
                    cdt.limit_work(b.remaining());
                }
                let before = cdt.work();
                let result = cdt.constrain(a as usize, b as usize);
                capture::take(&mut budget, (cdt.work() - before) as usize)?;
                ensure!(!cdt.exhausted(), "R1 TIN constraint work limit");
                if result.is_ok() {
                    kept += 1;
                } else {
                    lost += 1;
                }
                sides.insert((a, b), (l, r));
                sides.insert((b, a), (r, l));
            }
        }
        let triangles: Vec<[u32; 3]> = cdt
            .mesh
            .triangles
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| i as u32))
            .collect();
        let mut labels = vec![None; triangles.len()];
        let mut queue = VecDeque::new();
        let has = |v: u32, s: u8| self.h[v as usize].iter().any(|&(label, _)| label == s);
        for (t, tri) in triangles.iter().enumerate() {
            capture::take(&mut budget, 3)?;
            let mut label = None;
            for k in 0..3 {
                let (a, b, c) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
                if let Some(&(l, r)) = sides.get(&(a, b)) {
                    let (a, b, c) = (
                        self.xy[a as usize],
                        self.xy[b as usize],
                        self.xy[c as usize],
                    );
                    let cross = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                    let side = if cross > 0. { l } else { r };
                    if label.is_none() {
                        label = Some(side);
                    }
                    if tri.iter().all(|&v| has(v, side)) {
                        label = Some(side);
                        break;
                    }
                }
            }
            if label.is_none() {
                label = tri.iter().find_map(|&v| {
                    (self.h[v as usize].len() == 1).then_some(self.h[v as usize][0].0)
                });
            }
            labels[t] = label;
            if label.is_some() {
                queue.push_back(t);
            }
        }
        // Constraining the triangulation maintains opposite half-edges.
        // Reuse them directly instead of building another directed-edge tree.
        // Keep the existing work charges, cancellation points and FIFO ties.
        for _ in &triangles {
            capture::take(&mut budget, 3)?;
        }
        let all_seeded = queue.len() == triangles.len();
        while let Some(t) = queue.pop_front() {
            capture::take(&mut budget, 3)?;
            if all_seeded {
                continue;
            }
            let tri = triangles[t];
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                if sides.contains_key(&(a, b)) {
                    continue;
                }
                let opposite = cdt.mesh.halfedges[3 * t + k];
                if opposite == delaunay::EMPTY {
                    continue;
                }
                let other = opposite / 3;
                debug_assert_eq!(triangles[other][opposite % 3], b);
                debug_assert_eq!(triangles[other][(opposite + 1) % 3], a);
                if labels[other].is_none() {
                    labels[other] = labels[t];
                    queue.push_back(other);
                }
            }
        }
        for (t, tri) in triangles.iter().enumerate() {
            capture::take(&mut budget, 1)?;
            if labels[t].is_none() {
                labels[t] = Some(
                    self.h[tri[0] as usize]
                        .iter()
                        .find_map(|&(s, _)| (has(tri[1], s) && has(tri[2], s)).then_some(s))
                        .unwrap_or(0),
                );
            }
        }
        self.segs = segs;
        // TinMesh uses Float32 per-side heights after any interpolated boundary splits.
        for h in &mut self.h {
            for (_, h) in h {
                capture::take(&mut budget, 1)?;
                *h = *h as f32 as f64;
            }
        }
        if budget.as_ref().is_some_and(|b|b.staged){
            // No lookup owner exists yet. Finish labels first, then release the
            // completed constraint scratch before allocating either lookup.
            let released=cdt.completed_point_scratch_bytes();
            drop(cdt);drop(bins);drop(sides);drop(queue);
            capture::lookup_after_release(self.xy.len(),released)?;
        }
        let (cells, mut refs) = cells::Cells::build(&self.xy, &triangles, &mut budget)?;
        let mut step_cells = BTreeMap::<_, Vec<_>>::new();
        for (s, &[a, b, l, r]) in self.segs.iter().enumerate() {
            if l == r {
                continue;
            }
            let a = self.xy[a as usize];
            let b = self.xy[b as usize];
            let lo = [
                ((a[0].min(b[0]) - 0.3) / 4.).floor() as i32,
                ((a[1].min(b[1]) - 0.3) / 4.).floor() as i32,
            ];
            let hi = [
                ((a[0].max(b[0]) + 0.3) / 4.).floor() as i32,
                ((a[1].max(b[1]) + 0.3) / 4.).floor() as i32,
            ];
            let count = (hi[0] as i64 - lo[0] as i64 + 1) * (hi[1] as i64 - lo[1] as i64 + 1);
            ensure!(
                count <= 1_000_000
                    && refs.saturating_add(count as usize)
                        <= if budget.is_some() {
                            capture::CAPTURE_REFERENCES
                        } else {
                            8_000_000
                        },
                "TIN step lookup exceeds cell budget"
            );
            capture::take(&mut budget, count as usize)?;
            refs += count as usize;
            for y in lo[1].max(0)..=hi[1] {
                for x in lo[0].max(0)..=hi[0] {
                    step_cells.entry((x, y)).or_default().push(s);
                }
            }
        }
        Ok(Tin {
            fit:None,
            file: self,
            triangles,
            labels: labels.into_iter().map(Option::unwrap).collect(),
            kept,
            lost,
            cells,
            step_cells,
        })
    }
}
// A long clipped edge can still span a shoulder. Share the decision
// across both incident faces using only the two endpoints and the profile
// on that side. The tolerance is 2 cm at the midpoint. Stop below
// 75 cm or after four passes even at a discontinuity on the shoulder.
fn drape_profile(
    face: [[f64; 3]; 3], passes: u8,
    at: &dyn Fn([f64; 2]) -> [f64; 3],
    emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
) -> Result<()> {
    if passes == 0 { return emit(face); }
    let mids = std::array::from_fn(|i| {
        let a = face[i];
        let b = face[(i + 1) % 3];
        if (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) < 0.75 * 0.75 {
            return None;
        }
        let m = at([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]);
        ((m[2] - (a[2] + b[2]) * 0.5).abs() > 0.02).then_some(m)
    });
    if mids.iter().all(Option::is_none) { return emit(face); }
    crate::drape::split_triangle(face, mids, |part| drape_profile(part, passes - 1, at, emit))
}

impl Tin {
    // A bare-earth ridge at a road/bridge join can pierce the slab and
    // catch a bumper. Require a rise at the actual shared node, a sound
    // approach, and ground dropping under the span. Correct just the first
    // half metre of unlabelled interior points before any surface is built.
    pub(crate) fn trim_bridge_crests(&mut self, tile: &crate::TileMetadata,
        levels: &[crate::levels::Level], reference: f64) {
        if self.fit.is_none() || levels.is_empty() || !tile.magistrala.is_empty() { return; }
        let [x0, y0, x1, y1] = self.file.r#box;
        // Banked slip roads need their own crossfall at the tie-in.
        for road in tile.drive.iter().filter(|r| r.bridge && !r.hw.ends_with("_link")
            && r.pts.len() >= 2 && r.levels.is_none()) {
            let (Some(level), Some(width)) = (road.level, road.width) else { continue };
            let Some((_, deck)) = tile.structures.iter().zip(levels)
                .find(|(s, _)| level > 0 && s.level == level && s.ramps.is_empty()) else { continue };
            let end = road.pts.len() - 1;
            for (node, i, j) in [(&road.u, 0, 1), (&road.v, end, end - 1)] {
                let [x, y] = road.pts[i];
                let margin = (x-x0).min(y-y0).min(x1-x).min(y1-y);
                if width <= 0. || margin < width * 0.5 + 1. || node.is_none() { continue; }
                let [a, b] = road.pts[j];
                let length = (a-x).hypot(b-y);
                if length < 1.25 { continue; }
                let (u, v) = ((a-x) / length, (b-y) / length);
                let at = |s| self.raw_sample(x+u*s, y+v*s, None, reference).unwrap_or(f64::NAN);
                let (back, lip, below) = (at(-0.25), at(0.25), at(1.25));
                let z = deck.grid.sample(x+u*0.25, y+v*0.25);
                if !(lip > back + 0.12 && lip > z && (back-z).abs() < 0.15 && below < z - 0.4)
                    || !tile.drive.iter().any(|r| !r.bridge && !r.tunnel && r.level.unwrap_or(0) == 0
                        && (&r.u == node || &r.v == node)) { continue; }
                for (&[a, b], h) in self.file.xy.iter().zip(&mut self.file.h) {
                    let [(0, height)] = h.as_mut_slice() else { continue };
                    let (dx, dy) = (a + x0 - x, b + y0 - y);
                    if !(0.0..=0.5).contains(&(u*dx + v*dy))
                        || (u*dy - v*dx).abs() > 0.4*width || !deck.mask.at(a+x0,b+y0) { continue; }
                    let top = deck.grid.sample(a+x0,b+y0) + reference;
                    if *height > top && *height - top < 0.5 { *height = top; }
                }
            }
        }
    }
    pub fn retained_bytes(&self) -> usize {
        self.fit.as_ref().map_or(0,|f|f.retained_bytes()) + self.file.xy.capacity() * 16
            + self.file.h.capacity() * std::mem::size_of::<Vec<(u8, f64)>>()
            + self
                .file
                .h
                .iter()
                .map(|h| h.capacity() * std::mem::size_of::<(u8, f64)>())
                .sum::<usize>()
            + self.file.segs.capacity() * 16
            + self.triangles.capacity() * 12
            + self.labels.capacity()
            + self.cells.bytes()
            + self.step_cells.values()
                .map(|v| v.capacity() * std::mem::size_of::<usize>() + 64)
                .sum::<usize>()
    }
    /// Intersect road/pavement triangles with the displayed TIN, so the overlay
    /// uses its actual planes instead of cutting back through a lattice ramp.
    pub fn surface_triangle(
        &self,
        mesh: &mut Mesh,
        subject: [[f64; 2]; 3],
        color: [f32; 3],
        lift: f64,
        reference: f64,
    ) -> Result<()> {
        self.surface_source(subject, lift, reference, false, |_, _, h| h, &mut |triangle| {
            ensure!(
                mesh.vertices.len() + 3
                    <= MAX_ASSET_BYTES * 4 / std::mem::size_of::<crate::Vertex>(),
                "TIN surface geometry exceeds byte budget"
            );
            mesh.triangle(
                triangle.map(|p| sop_core::render_position(p[0], p[1], p[2])),
                color,
            );
            Ok(())
        })
    }
    /// Same plane intersection and source order before any Float32 projection.
    pub(crate) fn surface_source(
        &self,
        subject: [[f64; 2]; 3],
        lift: f64,
        reference: f64,
        curved: bool,
        grade: impl Fn([f64; 2], u8, f64) -> f64,
        emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        use crate::bounded::{clip, cross};
        ensure!(
            subject.iter().flatten().all(|p| p.is_finite()),
            "invalid TIN surface polygon"
        );
        let origin = [self.file.r#box[0], self.file.r#box[1]];
        let lo = [
            subject
                .iter()
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min)
                .max(origin[0]),
            subject
                .iter()
                .map(|p| p[1])
                .fold(f64::INFINITY, f64::min)
                .max(origin[1]),
        ];
        let hi = [
            subject
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max)
                .min(self.file.r#box[2]),
            subject
                .iter()
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max)
                .min(self.file.r#box[3]),
        ];
        if lo[0] > hi[0] || lo[1] > hi[1] {
            return Ok(());
        }
        let lo = [
            ((lo[0] - origin[0]) / 4.).floor() as i32,
            ((lo[1] - origin[1]) / 4.).floor() as i32,
        ];
        let hi = [
            ((hi[0] - origin[0]) / 4.).floor() as i32,
            ((hi[1] - origin[1]) / 4.).floor() as i32,
        ];
        ensure!(
            (hi[0] as i64 - lo[0] as i64 + 1) * (hi[1] as i64 - lo[1] as i64 + 1) <= 1_000_000,
            "TIN surface window exceeds cell budget"
        );
        let mut candidates = BTreeSet::new();
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                candidates.extend(self.cells.get((x, y)).iter().map(|&t| t as usize));
            }
        }
        for t in candidates {
            let mut tri = self.triangles[t];
            tri.swap(1, 2);
            let p = tri.map(|v| {
                let p = self.file.xy[v as usize];
                [p[0] + origin[0], p[1] + origin[1]]
            });
            let area = cross(p[0], p[1], p[2]);
            if area <= 1e-12 {
                continue;
            }
            let mut polygon = subject.to_vec();
            for e in 0..3 {
                polygon = clip(&polygon, p[e], p[(e + 1) % 3]);
                if polygon.len() < 3 {
                    break;
                }
            }
            if polygon.len() < 3 {
                continue;
            }
            let label = self.labels[t];
            // An ungraded tile retains its original planes, including
            // any bridge walk correction at the original wall vertices.
            let hs = tri.map(|v| {
                let [x, y, h] = self.ground_vertex(v, label, reference);
                if curved { h } else { grade([x, y], label, h) }
            });
            let at = |q: [f64; 2]| {
                let h = (cross(q, p[1], p[2]) * hs[0]
                    + cross(p[0], q, p[2]) * hs[1]
                    + cross(p[0], p[1], q) * hs[2])
                    / area;
                // The raw triangle can extend beyond the road shoulder.
                // Apply the profile at the new road corner, otherwise the
                // low ground outside the grade tilts the entire carriageway.
                let h = if curved { grade(q, label, h) } else { h };
                [q[0], q[1], h + lift]
            };
            if (1..polygon.len() - 1)
                .map(|n| cross(polygon[0], polygon[n], polygon[n + 1]))
                .sum::<f64>()
                < 0.
            {
                polygon.reverse();
            }
            for n in 1..polygon.len() - 1 {
                if cross(polygon[0], polygon[n], polygon[n + 1]) > 1e-9 {
                    let face = [at(polygon[0]), at(polygon[n]), at(polygon[n + 1])];
                    if curved {
                        drape_profile(face, 4, &at, emit)?;
                    } else {
                        emit(face)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn find(&self, x: f64, y: f64, want: Option<u8>) -> Option<(usize, [f64; 3])> {
        self.lookup::<true>(x, y, want)
    }
    fn lookup<const EXACT_FIRST: bool>(&self, x: f64, y: f64, want: Option<u8>) -> Option<(usize, [f64; 3])> {
        let cell = ((x / 4.).floor() as i32, (y / 4.).floor() as i32);
        let mut best = None;
        let mut best_d = 0.5;
        let mut visit = |cell, project: bool| -> Option<(usize, [f64; 3])> {
            for &t in self.cells.get(cell) {
                let t = t as usize;
                if want.is_some_and(|w| w != self.labels[t]) {
                    continue;
                }
                let tri = self.triangles[t];
                let [a, b, c] = tri.map(|v| self.file.xy[v as usize]);
                let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
                if det.abs() < 1e-12 {
                    continue;
                }
                let l1 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
                let l2 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
                let l = [l1, l2, 1. - l1 - l2];
                if l.iter().all(|&l| l >= -1e-7) {
                    return Some((t, l));
                }
                if !project {
                    continue;
                }
                let k = l.map(|l| l.max(0.));
                let total = k.iter().sum::<f64>();
                let k = k.map(|k| k / total);
                let px = k[0] * a[0] + k[1] * b[0] + k[2] * c[0];
                let py = k[0] * a[1] + k[1] * b[1] + k[2] * c[1];
                let d = (px - x).hypot(py - y);
                if d < best_d {
                    best_d = d;
                    best = Some((t, k));
                }
            }
            None
        };
        // An exact hit always supersedes *all* earlier projections. Defer
        // clamping and hypot until a labelled query misses its own cell.
        // On a miss replay that cell before neighbours for the same strict
        // nearest tie, including points just outside a surveyed step.
        if EXACT_FIRST && want.is_some() && let Some(found) = visit(cell, false) {
            return Some(found);
        }
        if let Some(found) = visit(cell, want.is_some()) {
            return Some(found);
        }
        if want.is_some() {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if (dx != 0 || dy != 0)
                        && cell.0 + dx >= 0
                        && cell.1 + dy >= 0
                        && let Some(found) = visit((cell.0 + dx, cell.1 + dy), true)
                    {
                        return Some(found);
                    }
                }
            }
        }
        best.or_else(|| {
            if want.is_some() {
                self.find(x, y, None)
            } else {
                None
            }
        })
    }
    pub fn label_at(&self, x: f64, y: f64) -> Option<u8> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        self.find(x - self.file.r#box[0], y - self.file.r#box[1], None)
            .map(|(t, _)| match (&self.fit,self.labels[t]){(Some(f),0)=>f.label(x,y),(_,label)=>label})
    }
    pub fn sample(&self, x: f64, y: f64, side: Option<u8>, reference: f64) -> Option<f64> {
        self.sample_surface::<false>(x, y, side, reference)
    }
    pub(crate) fn sample_surface<const UPPER: bool>(&self, x: f64, y: f64, side: Option<u8>, reference: f64) -> Option<f64> {
        let h=self.raw_sample(x,y,side,reference)?;
        Some(self.fit.as_ref().map_or(h,|f|f.surface_at::<UPPER>(self,x,y,side,reference,h)))
    }
    pub(crate) fn raw_sample(&self,x:f64,y:f64,side:Option<u8>,reference:f64)->Option<f64>{
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let lx = x - self.file.r#box[0];
        let ly = y - self.file.r#box[1];
        if lx < 0. || ly < 0. || x > self.file.r#box[2] || y > self.file.r#box[3] {
            return None;
        }
        if let Some(want) = side {
            let mut best = None;
            let mut distance = 0.3;
            for &s in self
                .step_cells
                .get(&((lx / 4.).floor() as i32, (ly / 4.).floor() as i32))
                .into_iter()
                .flatten()
            {
                let [a, b, l, r] = self.file.segs[s];
                if want as u32 != l && want as u32 != r {
                    continue;
                }
                let p = self.file.xy[a as usize];
                let q = self.file.xy[b as usize];
                let dx = q[0] - p[0];
                let dy = q[1] - p[1];
                let len2 = dx * dx + dy * dy;
                let u = (((lx - p[0]) * dx + (ly - p[1]) * dy)
                    / if len2 == 0. { 1. } else { len2 })
                .clamp(0., 1.);
                let d = (p[0] + dx * u - lx).hypot(p[1] + dy * u - ly);
                if d < distance {
                    distance = d;
                    best = Some(
                        self.height(a, want, want) * (1. - u) + self.height(b, want, want) * u
                            - reference,
                    );
                }
            }
            if best.is_some_and(f64::is_finite) {
                return best;
            }
        }
        self.find(lx, ly, side).map(|(t, l)| {
            let own = self.labels[t];
            let want = side.unwrap_or(own);
            let tri = self.triangles[t];
            (0..3)
                .map(|i| l[i] * self.height(tri[i], want, own))
                .sum::<f64>()
                - reference
        })
    }
    fn height(&self, v: u32, want: u8, own: u8) -> f64 {
        let h = &self.file.h[v as usize];
        h.iter()
            .find(|&&(s, _)| s == want)
            .or_else(|| h.iter().find(|&&(s, _)| s == own))
            .unwrap_or(&h[0])
            .1
    }
    pub fn mesh(&self, reference: f64) -> Mesh {
        let mut mesh = Mesh::default();
        self.terrain_source(reference, &|_, _, h| h, &mut |points| {
            mesh.triangle(
                points.map(|p| sop_core::render_position(p[0], p[1], p[2])),
                [crate::linear(145), crate::linear(158), crate::linear(122)],
            );
            Ok(())
        })
        .expect("TIN mesh requires a finite source reference");
        mesh
    }
    pub fn constraint_edges(&self) -> BTreeSet<(u32, u32)> {
        self.file
            .segs
            .iter()
            .map(|s| (s[0].min(s[1]), s[0].max(s[1])))
            .collect()
    }
}

#[test]
fn shared_road_edge_matches_across_opposite_faces_and_keeps_wall_sides() -> Result<()> {
    let edge = |points: [[f64; 2]; 3], offset: f64| -> Result<Vec<[f64; 3]>> {
        let at = |[x, y]: [f64; 2]| [x, y, offset + (1. - (x - 4.).abs() * 0.5).max(0.)];
        let mut seam = Vec::new();
        let mut area = 0.;
        drape_profile(points.map(at), 4, &at, &mut |face| {
            let [a, b, c] = face.map(|[x, y, _]| [x, y]);
            let twice = crate::bounded::cross(a, b, c);
            assert!(twice > 0.);
            area += twice;
            seam.extend(face.into_iter().filter(|p| p[1] == 0.));
            Ok(())
        })?;
        assert_eq!(area, 32.);
        seam.sort_by(|a, b| a[0].total_cmp(&b[0]));
        seam.dedup();
        Ok(seam)
    };
    let top = [[0., 0.], [8., 0.], [1., 4.]];
    let bottom = [[8., 0.], [0., 0.], [6., -4.]];
    let row = edge(top, 0.)?;
    assert_eq!(row, edge(bottom, 0.)?);
    assert_eq!(row.iter().map(|p| p[2]).collect::<Vec<_>>(), [0., 0., 1., 0., 0.]);
    let other = edge(bottom, -3.)?;
    assert_eq!(row.len(), other.len());
    for (p, q) in row.iter().zip(other) {
        assert_eq!(p[..2], q[..2]);
        assert_eq!(p[2] - q[2], 3.);
    }
    Ok(())
}
