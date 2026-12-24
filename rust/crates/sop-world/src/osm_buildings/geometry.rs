//! Source map/buildings.ts primary wall/roof soup. Both physical f64 source
//! faces and the original Float32 presentation conversion come from this emitter.
use super::{Work, rules, skeleton};
use crate::{Vertex, bounded::Polygon};
use anyhow::{Context, Result, ensure};
use std::{mem::size_of, ops::Range};
type Rgb = [f64; 3];
pub(super) struct Spec<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub name: Option<&'a str>,
    pub h: f64,
    pub minh: f64,
    pub church: bool,
    pub roof: Option<&'a str>,
    pub cover: Option<&'a str>,
    pub rings: &'a Polygon,
    pub base: f64,
    pub street: Option<&'a str>,
}
pub(super) struct Site<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub rings: &'a Polygon,
    pub z: f64,
    pub height: f64,
    pub area: f64,
    pub bounds: [f64; 4],
    pub axis: f64,
}
pub(super) struct Output {
    pub vertices: Vec<Vertex>,
    pub physical: Vec<[[f64; 3]; 3]>,
    pub attrs: Vec<[f32; 4]>,
    pub flat: Vec<(Range<usize>, f64)>,
    pub modeled: Vec<Range<usize>>,
    pub skeleton: usize,
    pub gabled: usize,
    pub failed: usize,
    pub flat_count: usize,
}
impl Output {
    pub fn new(buildings: usize, work: &mut Work<'_>) -> Result<Self> {
        let bytes = buildings * (size_of::<(Range<usize>, f64)>() + size_of::<Range<usize>>())
            + size_of::<Self>();
        work.phase(bytes)?;
        let mut out = Self {
            vertices: Vec::new(),
            physical: Vec::new(),
            attrs: Vec::new(),
            flat: Vec::new(),
            modeled: Vec::new(),
            skeleton: 0,
            gabled: 0,
            failed: 0,
            flat_count: 0,
        };
        out.flat.try_reserve_exact(buildings)?;
        out.modeled.try_reserve_exact(buildings)?;
        work.held = bytes;
        Ok(out)
    }
    pub(super) fn reserve(&mut self, work: &mut Work<'_>) -> Result<()> {
        let needed = self.vertices.len() + 3;
        if needed <= self.vertices.capacity() {
            return Ok(());
        }
        let next = needed.max(self.vertices.capacity().max(48) * 2);
        ensure!(
            next <= crate::MAX_ASSET_BYTES / size_of::<Vertex>(),
            "OSM actual primary output bound"
        );
        let old = self.vertices.capacity() * size_of::<Vertex>()
            + self.physical.capacity() * 72
            + self.attrs.capacity() * 16;
        let new = next * (size_of::<Vertex>() + 16) + (next / 3) * 72;
        work.phase(new + 4096)?;
        self.vertices
            .try_reserve_exact(next - self.vertices.len())?;
        self.attrs.try_reserve_exact(next - self.attrs.len())?;
        self.physical
            .try_reserve_exact(next / 3 - self.physical.len())?;
        work.held = work.held - old
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.physical.capacity() * 72
            + self.attrs.capacity() * 16;
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source primitive, ground lift and same paid output context"
    )]
    pub(super) fn tri(
        &mut self,
        p: [f64; 3],
        q: [f64; 3],
        r: [f64; 3],
        col: [Rgb; 3],
        want: [f64; 3],
        base: f64,
        size: [f64; 2],
        origin: [f64; 2],
        work: &mut Work<'_>,
    ) -> Result<()> {
        self.raw_tri(p, q, r, col, want, base, size, origin, work)?;
        self.cut_last(work)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source primitive, ground lift and same paid output context"
    )]
    pub(super) fn raw_tri(
        &mut self,
        p: [f64; 3],
        mut q: [f64; 3],
        mut r: [f64; 3],
        col: [Rgb; 3],
        want: [f64; 3],
        base: f64,
        size: [f64; 2],
        origin: [f64; 2],
        work: &mut Work<'_>,
    ) -> Result<()> {
        work.take(1)?;
        self.reserve(work)?;
        let u = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let v = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
        let mut normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = crate::source_math::hypot3(normal);
        let len = if len == 0. { 1. } else { len };
        normal = normal.map(|v| v / len);
        if normal.iter().zip(want).map(|(a, b)| a * b).sum::<f64>() < 0. {
            std::mem::swap(&mut q, &mut r);
            normal = normal.map(|v| -v);
        }
        ensure!(
            [p, q, r]
                .into_iter()
                .flatten()
                .chain(normal)
                .chain(col.into_iter().flatten())
                .chain([base])
                .all(f64::is_finite),
            "OSM actual finite Source triangle"
        );
        self.physical
            .push([p, q, r].map(|p| [p[0], p[1], p[2] + base]));
        for (i, p) in [p, q, r].into_iter().enumerate() {
            self.attrs.push([0.; 4]);
            self.vertices.push(Vertex {
                position: [
                    p[0] as f32,
                    (f64::from(p[2] as f32) + base) as f32,
                    (-p[1]) as f32,
                ],
                normal: [normal[0] as f32, normal[2] as f32, (-normal[1]) as f32],
                color: col[i].map(|v| v as f32),
                uv: [
                    ((p[0] + origin[0]) / size[0]) as f32,
                    ((p[1] + origin[1]) / size[1]) as f32,
                ],
            });
        }
        Ok(())
    }
}
fn normalize(rings: &Polygon) -> Polygon {
    rings
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut p = r.clone();
            if (rules::area(&p) > 0.) != (i == 0) {
                p.reverse();
            }
            p
        })
        .collect()
}
pub(super) fn dominant(rings: &[Vec<[f64; 2]>]) -> f64 {
    let mut sx = 0.;
    let mut sy = 0.;
    for ring in rings {
        for (i, p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let len = (q[0] - p[0]).hypot(q[1] - p[1]);
            let a = 4. * (q[1] - p[1]).atan2(q[0] - p[0]);
            sx += len * a.cos();
            sy += len * a.sin();
        }
    }
    if sx != 0. || sy != 0. {
        sy.atan2(sx) / 4.
    } else {
        0.
    }
}
fn triangulate(rings: &Polygon, work: &mut Work<'_>) -> Result<(Vec<[f64; 2]>, Vec<usize>)> {
    let n = rings.iter().map(Vec::len).sum::<usize>();
    work.phase(n * 1024 + 65536)?;
    let mut all = Vec::new();
    all.try_reserve_exact(n)?;
    let mut holes = Vec::new();
    holes.try_reserve_exact(rings.len())?;
    for (i, ring) in rings.iter().enumerate() {
        if i > 0 {
            holes.push(all.len());
        }
        all.extend_from_slice(ring);
        if all.last() == ring.first() {
            all.pop();
        }
    }
    // Existing Earcut accounts its real allocation/work. Inputs and returned
    // indices stay live under this same worker; no parallel credit is created.
    work.take(0)?;
    let mut budget=crate::ground_subdivision::Budget{cancel:None,limits:crate::ground_subdivision::Limits{bytes:work.available,work:(work.work+8_000_000).min(crate::facade_route::MAX_WORK as u64),..Default::default()},bytes:work.held+all.capacity()*16+holes.capacity()*8,peak:work.peak,work:work.work};
    let tris=crate::terrain_cut::earcut::triangulate_in(&all,&holes,&mut budget).map_err(|e|anyhow::anyhow!("OSM actual Earcut: {e:?}"))?;
    work.work=budget.work;work.peak=work.peak.max(budget.peak);work.take(0)?;
    Ok((all, tris))
}
fn afloat(ring: &[[f64; 2]], water: &[Polygon]) -> bool {
    let wet = |x, y| water.iter().any(|p| crate::bounded::in_polygon(p, x, y));
    if water.is_empty() {
        return false;
    }
    let n = ring.len() as f64;
    let x = ring.iter().map(|p| p[0]).sum::<f64>() / n;
    let y = ring.iter().map(|p| p[1]).sum::<f64>() / n;
    wet(x, y) && ring.iter().filter(|p| wet(p[0], p[1])).count() as f64 >= n * 0.6
}
#[allow(clippy::too_many_arguments)]
fn flat(
    out: &mut Output,
    b: &Spec<'_>,
    rings: &Polygon,
    inner: Option<&Polygon>,
    rim: f64,
    eaves: f64,
    wall: Rgb,
    roof: Rgb,
    is_wall: bool,
    boat: bool,
    hv: f64,
    size: [f64; 2],
    origin: [f64; 2],
    work: &mut Work<'_>,
) -> Result<()> {
    let (points, tris) = triangulate(rings, work)?;
    let (finish, col) = rules::flat(b.id, hv);
    let colour = if is_wall {
        wall
    } else if boat || b.cover == Some("slate") {
        roof
    } else {
        rules::offset(rules::rgb(col), (rules::hash(b.id) - 0.5) * 0.04)
    };
    let start = out.vertices.len();
    for t in tris.as_chunks::<3>().0 {
        let p = t.map(|i| [points[i][0], points[i][1], eaves]);
        out.tri(
            p[0],
            p[1],
            p[2],
            [colour; 3],
            [0., 0., 1.],
            b.base,
            size,
            origin,
            work,
        )?;
    }
    let end = out.vertices.len();
    if !is_wall && !boat && b.cover != Some("slate") && start < end {
        let q = std::f64::consts::FRAC_PI_2;
        let axis = dominant(&[rings[0].clone()]);
        let angle = (axis % q + q) % q;
        out.flat.push((start..end, finish + 0.45 * angle / q));
    }
    if let Some(inner) = inner {
        let mut lean = Vec::new();
        lean.try_reserve_exact(inner.len())?;
        for (i, r) in inner.iter().enumerate() {
            lean.push(
                rules::inset(&vec![r.clone()], rim * 0.2)
                    .and_then(|mut p| p.pop())
                    .unwrap_or_else(|| rings[i].clone()),
            );
        }
        let cap = wall.map(|c| c * 0.95);
        let face = wall.map(|c| c * 0.88);
        for (ri, ring) in rings.iter().enumerate() {
            for (i, o1) in ring.iter().enumerate() {
                let i2 = (i + 1) % ring.len();
                let o2 = ring[i2];
                let t1 = inner[ri][i];
                let t2 = inner[ri][i2];
                let l1 = lean[ri][i];
                let l2 = lean[ri][i2];
                let z = eaves + rim;
                let p = |v: [f64; 2], z| [v[0], v[1], z];
                out.tri(
                    p(*o1, z),
                    p(o2, z),
                    p(t2, z),
                    [cap; 3],
                    [0., 0., 1.],
                    b.base,
                    size,
                    origin,
                    work,
                )?;
                out.tri(
                    p(*o1, z),
                    p(t2, z),
                    p(t1, z),
                    [cap; 3],
                    [0., 0., 1.],
                    b.base,
                    size,
                    origin,
                    work,
                )?;
                let want = [-(t2[1] - t1[1]), t2[0] - t1[0], 1.];
                out.tri(
                    p(t1, z),
                    p(t2, z),
                    p(l2, eaves),
                    [face; 3],
                    want,
                    b.base,
                    size,
                    origin,
                    work,
                )?;
                out.tri(
                    p(t1, z),
                    p(l2, eaves),
                    p(l1, eaves),
                    [face; 3],
                    want,
                    b.base,
                    size,
                    origin,
                    work,
                )?;
            }
        }
    }
    out.flat_count += 1;
    Ok(())
}
/// Builds one actual owned source building; caller retains site borrows only
/// through the same complete roof-detail phase, never into published World.
fn build_body<'a>(
    out: &mut Output,
    b: &Spec<'a>,
    size: [f64; 2],
    origin: [f64; 2],
    water: &[Polygon],
    work: &mut Work<'_>,
) -> Result<Option<Site<'a>>> {
    let ring = b
        .rings
        .first()
        .context("OSM Source building outer ring absent")?;
    ensure!(
        ring.len() >= 3
            && b.rings.iter().all(|r| r.len() >= 3)
            && b.rings
                .iter()
                .flatten()
                .flatten()
                .all(|p| p.is_finite() && p.abs() < 1e9)
            && [b.h, b.minh, b.base].into_iter().all(f64::is_finite),
        "OSM Source complete building geometry"
    );
    let corners = b.rings.iter().map(Vec::len).sum::<usize>();
    work.phase(corners * 2048 + 65536)?;
    let hv = rules::hash(&format!("{}{}", b.id, ring.len()));
    let cell = rules::neighborhood(origin, ring, b.street);
    work.take((water.iter().flatten().map(Vec::len).sum::<usize>() as u64).checked_mul(ring.len() as u64+1).context("OSM water-query work")?)?;
    let boat = afloat(ring, water);
    let canopy = crate::fuel_canopies::opened(b.id);
    let is_wall = b.name.is_some_and(|s| s.to_lowercase().contains("zeď"));
    let small = ["kiosk", "roof"].contains(&b.kind)
        || ["garage", "shed", "service"].contains(&b.kind)
            && rules::hash(&format!("{}roof", b.id)) < 0.5;
    let eaves = if is_wall {
        5.
    } else if boat {
        b.minh + 4.2f64.min(2.4f64.max(b.h - b.minh))
    } else if canopy {
        b.h
    } else {
        b.h.max(b.minh + 3.)
    };
    let base = if is_wall { 0. } else { b.minh };
    let mut wall = rules::rgb(rules::PLASTER[(hv * rules::PLASTER.len() as f64).floor() as usize]);
    let cover = b.cover.unwrap_or(if b.church {
        if matches!(b.roof, Some("onion" | "dome")) {
            "copper"
        } else {
            "slate"
        }
    } else {
        "tiles"
    });
    let roof = if cover == "copper" {
        0x6f9483
    } else if cover == "slate" {
        [0x6c6d70, 0x5e6064, 0x77746f][(hv * 10.).floor() as usize % 3]
    } else if b.cover == Some("tiles") || boat || is_wall {
        rules::ROOF_TILES[(hv * 997.).floor() as usize % rules::ROOF_TILES.len()]
    } else {
        rules::pitched(b.id, b.kind, &cell, hv)
    };
    let mut roof = rules::offset(rules::rgb(roof), (rules::hash(b.id) - 0.5) * 0.06);
    if boat {
        wall = rules::rgb(0xecebe5);
        roof = rules::rgb([0x8f9aa0, 0xa7a59c, 0x7d8a94][(hv * 31.).floor() as usize % 3]);
    }
    let rings = normalize(b.rings);
    let shape = if boat {
        rules::Shape::Flat
    } else if let Some(roof) = b.roof.filter(|s| !s.is_empty()) {
        match roof {
            "flat" => rules::Shape::Flat,
            "gabled" => rules::Shape::Gabled,
            _ => rules::Shape::Hipped,
        }
    } else if small || is_wall {
        rules::Shape::Flat
    } else {
        rules::shape(b.id, b.kind, b.h, b.minh, b.church, &rings, &cell)
    };
    let parapet = if shape == rules::Shape::Flat && !is_wall && !boat {
        rules::parapet(b.id, b.kind, &rings)
    } else {
        None
    };
    let rim = parapet.as_ref().map_or(0., |p| p.1);
    let dark = if boat {
        rules::rgb(0x22344a)
    } else {
        wall.map(|c| c * 0.82)
    };
    for ring in &rings {
        for (i, p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let want = [q[1] - p[1], -(q[0] - p[0]), 0.];
            if let Some(entrance) = match b.id {
                "ruian/146965833-8" => Some(8),
                "ruian/146965833-10" => Some(10),
                _ => None,
            } && want[0] > 2.
                && want[1] > 2.
            {
                Front {
                    out,
                    b,
                    work,
                    size,
                    origin,
                    a: *p,
                    q,
                    base,
                    top: eaves + rim,
                    want,
                    entrance,
                }
                .draw()?;
                continue;
            }
            let a = [p[0], p[1], base];
            let a1 = [p[0], p[1], eaves + rim];
            let c = [q[0], q[1], base];
            let c1 = [q[0], q[1], eaves + rim];
            out.tri(
                a,
                c,
                c1,
                [dark, dark, wall],
                want,
                b.base,
                size,
                origin,
                work,
            )?;
            out.tri(
                a,
                c1,
                a1,
                [dark, wall, wall],
                want,
                b.base,
                size,
                origin,
                work,
            )?;
        }
    }
    if canopy {
        let (points, tris) = triangulate(&rings, work)?;
        for t in tris.as_chunks::<3>().0 {
            let [p, q, r] = t.map(|i| [points[i][0], points[i][1], base]);
            out.tri(p, q, r, [wall; 3], [0., 0., -1.], b.base, size, origin, work)?;
        }
    }
    if shape == rules::Shape::Flat {
        flat(
            out,
            b,
            &rings,
            parapet.as_ref().map(|p| &p.0),
            rim,
            eaves,
            wall,
            roof,
            is_wall,
            boat,
            hv,
            size,
            origin,
            work,
        )?;
        if parapet.is_some() && rules::footprint(&rings) >= 60. {
            let mut bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for p in rings.iter().flatten() {
                bounds[0] = bounds[0].min(p[0]);
                bounds[1] = bounds[1].min(p[1]);
                bounds[2] = bounds[2].max(p[0]);
                bounds[3] = bounds[3].max(p[1]);
            }
            return Ok(Some(Site {
                id: b.id,
                kind: b.kind,
                rings: b.rings,
                z: eaves + b.base,
                height: eaves,
                area: rules::footprint(&rings),
                bounds,
                axis: dominant(&rings),
            }));
        }
        return Ok(None);
    }
    let Some(sk) = skeleton::build(&rings, work)? else {
        out.failed += 1;
        flat(
            out,
            b,
            &rings,
            parapet.as_ref().map(|p| &p.0),
            rim,
            eaves,
            wall,
            roof,
            is_wall,
            boat,
            hv,
            size,
            origin,
            work,
        )?;
        return Ok(None);
    };
    let sk_bytes=sk.vertices.capacity()*48+sk.polygons.capacity()*24+sk.polygons.iter().map(|p|p.capacity()*8).sum::<usize>()+sk.polygons.len()+sk.polygons.iter().map(Vec::len).max().unwrap_or(0)*32+512;
    work.phase(sk_bytes)?;work.held+=sk_bytes;
    let result=(|| {
    let max_t = sk
        .vertices
        .iter()
        .map(|p| p[2])
        .fold(f64::NEG_INFINITY, f64::max);
    let max_t = if max_t == 0. { 1. } else { max_t };
    let k = 0.8f64.min(7.5 / max_t);
    let mut vertices = sk
        .vertices
        .iter()
        .map(|p| [p[0], p[1], eaves + p[2] * k])
        .collect::<Vec<_>>();
    let mut gables = vec![false; sk.polygons.len()];
    if shape == rules::Shape::Gabled && rings.len() == 1 && rings[0].len() == 4 {
        for (fi, face) in sk.polygons.iter().enumerate() {
            if face.len() != 3 {
                continue;
            }
            let apex = face.iter().copied().find(|i| sk.vertices[*i][2] > 1e-6);
            let base_ids = face
                .iter()
                .copied()
                .filter(|i| Some(*i) != apex)
                .collect::<Vec<_>>();
            if let Some(apex) = apex
                && base_ids.len() == 2
            {
                let p = sk.vertices[base_ids[0]];
                let q = sk.vertices[base_ids[1]];
                vertices[apex][0] = (p[0] + q[0]) / 2.;
                vertices[apex][1] = (p[1] + q[1]) / 2.;
                gables[fi] = true;
            }
        }
        if gables.iter().any(|v| *v) {
            out.gabled += 1;
        }
    }
    out.skeleton += 1;
    for (fi, face) in sk.polygons.iter().enumerate() {
        if gables[fi] {
            let low = face
                .iter()
                .copied()
                .filter(|i| sk.vertices[*i][2] <= 1e-6)
                .collect::<Vec<_>>();
            let apex = face
                .iter()
                .map(|i| vertices[*i])
                .find(|p| p[2] > eaves + 1e-6);
            if let Some(apex) = apex
                && low.len() >= 2
            {
                let p = vertices[low[0]];
                let q = vertices[low[1]];
                let cx = rings[0].iter().map(|p| p[0]).sum::<f64>() / 4.;
                let cy = rings[0].iter().map(|p| p[1]).sum::<f64>() / 4.;
                let mut want = [q[1] - p[1], -(q[0] - p[0]), 0.];
                if want[0] * ((p[0] + q[0]) / 2. - cx) + want[1] * ((p[1] + q[1]) / 2. - cy) < 0. {
                    want = want.map(|v| -v);
                }
                out.tri(p, q, apex, [wall; 3], want, b.base, size, origin, work)?;
            }
            continue;
        }
        let polygon = vec![
            face.iter()
                .map(|i| [sk.vertices[*i][0], sk.vertices[*i][1]])
                .collect::<Vec<_>>(),
        ];
        let (_, tris) = triangulate(&polygon, work)?;
        let col = rules::offset(roof, (rules::hash(&format!("{}{fi}", b.id)) - 0.5) * 0.04);
        for ids in tris.as_chunks::<3>().0 {
            let p = ids.map(|i| vertices[face[i]]);
            out.tri(
                p[0],
                p[1],
                p[2],
                [col; 3],
                [0., 0., 1.],
                b.base,
                size,
                origin,
                work,
            )?;
        }
    }
    Ok(None)
    })();
    drop(sk);work.held-=sk_bytes;result
}

pub(super) fn build<'a>(
    out: &mut Output,
    b: &Spec<'a>,
    size: [f64; 2],
    origin: [f64; 2],
    water: &[Polygon],
    work: &mut Work<'_>,
) -> Result<Option<Site<'a>>> {
    let start = out.vertices.len();
    // Normalized rings, inset rings and one face's staging remain live while
    // Output grows; reserve that overlap until the body operation returns.
    let scratch=b.rings.iter().map(Vec::len).sum::<usize>().checked_mul(2048).and_then(|n|n.checked_add(65536)).context("OSM body scratch")?;
    work.phase(scratch)?;work.held+=scratch;
    let result=build_body(out,b,size,origin,water,work);
    work.held-=scratch;
    let site=result?;
    if matches!(b.id, "ruian/146965833-8" | "ruian/146965833-10") {
        out.modeled.push(start..out.vertices.len());
    }
    Ok(site)
}
struct Front<'a, 'b, 'c> {
    out: &'a mut Output,
    b: &'a Spec<'b>,
    work: &'a mut Work<'c>,
    size: [f64; 2],
    origin: [f64; 2],
    a: [f64; 2],
    q: [f64; 2],
    base: f64,
    top: f64,
    want: [f64; 3],
    entrance: u8,
}
impl Front<'_, '_, '_> {
    fn mirrored(&self, l: f64, r: f64) -> (f64, f64) {
        if self.entrance == 8 {
            (l, r)
        } else {
            (1. - r, 1. - l)
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn panel(
        &mut self,
        left: f64,
        right: f64,
        bottom: f64,
        high: f64,
        colour: Rgb,
        offset: f64,
    ) -> Result<()> {
        let length = self.want[0].hypot(self.want[1]);
        let at = |u, z| {
            [
                self.a[0] + (self.q[0] - self.a[0]) * u + offset * self.want[0] / length,
                self.a[1] + (self.q[1] - self.a[1]) * u + offset * self.want[1] / length,
                self.base + z,
            ]
        };
        let a = at(left, bottom);
        let b = at(right, bottom);
        let c = at(right, high);
        let d = at(left, high);
        self.out.tri(
            a,
            b,
            c,
            [colour; 3],
            self.want,
            self.b.base,
            self.size,
            self.origin,
            self.work,
        )?;
        self.out.tri(
            a,
            c,
            d,
            [colour; 3],
            self.want,
            self.b.base,
            self.size,
            self.origin,
            self.work,
        )
    }
    fn opening(&mut self, left: f64, right: f64, bottom: f64, high: f64, split: u8) -> Result<()> {
        let (l, r) = self.mirrored(left, right);
        let trim = 0.065 / self.want[0].hypot(self.want[1]);
        let white = rules::rgb(0xe0dcd5);
        let glass = rules::rgb(0x37383a);
        self.panel(l, r, bottom, high, white, 0.025)?;
        self.panel(
            l + trim,
            r - trim,
            bottom + 0.065,
            high - 0.065,
            glass,
            0.035,
        )?;
        if split == 1 {
            let mid = (l + r) / 2.;
            self.panel(mid - trim / 2., mid + trim / 2., bottom, high, white, 0.045)?;
        } else if split == 2 {
            self.panel(l, r, bottom + 0.85, bottom + 0.92, white, 0.045)?;
        }
        if bottom > 0.2 {
            self.panel(
                l - trim / 2.,
                r + trim / 2.,
                bottom - 0.055,
                bottom,
                rules::rgb(0xb2ada5),
                0.065,
            )?;
        }
        Ok(())
    }
    fn draw(&mut self) -> Result<()> {
        let white = rules::rgb(0xe0dcd5);
        let plaster = rules::rgb(if self.entrance == 8 {
            0x5b505c
        } else {
            0x8a6b5c
        });
        let storey = (self.top - self.base) * 0.48;
        self.panel(0., 1., 0., storey, white, 0.)?;
        self.panel(0., 1., storey, self.top - self.base, plaster, 0.)?;
        let (l, r) = self.mirrored(0.38, 0.76);
        self.panel(l, r, 0., 2.05, plaster, 0.01)?;
        self.opening(
            0.56,
            0.83,
            self.top - self.base - 1.20,
            self.top - self.base - 0.48,
            1,
        )?;
        self.opening(0.10, 0.38, 1.34, 2.05, 1)?;
        self.opening(0.56, 0.63, 1.34, 2.05, 0)?;
        self.opening(0.70, 0.83, 0.08, 2.05, 2)
    }
}
