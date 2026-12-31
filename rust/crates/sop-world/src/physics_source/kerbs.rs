//! Cold ground.ts kerbs()/kerbStones inputs and f64 faces. Actual groups and
//! height-provider readiness are caller-owned; this never reads World.mesh.
use crate::{TileMetadata, bounded::Polygon, kerb_height::Raster, kerb_raster};
use std::{mem::size_of, sync::Arc};
const MAX_LINES: usize = 16384;
const MAX_POINTS: usize = 262144;
const MAX_FACES: usize = 1_048_576;
#[derive(Debug)]
pub enum Error {
    Raster(kerb_raster::Error),
    Limit,
    Invalid,
    Height,
    Cancelled,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "kerb producer {self:?}")
    }
}
impl std::error::Error for Error {}
/// An edge with the street on one side only.
struct Edge {
    a: [f64; 2],
    b: [f64; 2],
    /// Away from the street, one metre long.
    out: [f64; 2],
    ring: u32,
    parking: bool,
}
/// The map draws a road and the parking beside it as two shapes, and their edges along the
/// pavement often run a few centimetres apart. They share one kerb.
struct Edges {
    all: Vec<Edge>,
    cells: Vec<Vec<u32>>,
    corner: [f64; 2],
}
impl Edges {
    const CELL: f64 = 10.;
    const SIDE: usize = 28;
    /// How far (m) apart two such edges are at most: `carriage` looks this far to each side.
    const APART: f64 = 0.6;
    fn cell(&self, p: [f64; 2]) -> [usize; 2] {
        [0, 1].map(|k| ((p[k] - self.corner[k]) / Self::CELL + 1.).clamp(0., Self::SIDE as f64 - 1.) as usize)
    }
    fn new(all: Vec<Edge>, corner: [f64; 2]) -> Result<Self, Error> {
        let mut out = Self { all, cells: Vec::new(), corner };
        out.cells.resize_with(Self::SIDE * Self::SIDE, Vec::new);
        for i in 0..out.all.len() {
            let (a, b) = (out.all[i].a, out.all[i].b);
            let from = out.cell([a[0].min(b[0]) - Self::APART, a[1].min(b[1]) - Self::APART]);
            let to = out.cell([a[0].max(b[0]) + Self::APART, a[1].max(b[1]) + Self::APART]);
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let cell = &mut out.cells[y * Self::SIDE + x];
                    cell.try_reserve(1).map_err(|_| Error::Limit)?;
                    cell.push(i as u32);
                }
            }
        }
        Ok(out)
    }
    /// Whether another shape's edge already carries the kerb here.
    fn doubled(&self, i: usize, p: [f64; 2]) -> bool {
        let own = &self.all[i];
        let [x, y] = self.cell(p);
        self.cells[y * Self::SIDE + x].iter().any(|&j| {
            let e = &self.all[j as usize];
            if e.ring == own.ring || e.out[0] * own.out[0] + e.out[1] * own.out[1] < 0.97 {
                return false;
            }
            let past = (e.a[0] - p[0]) * e.out[0] + (e.a[1] - p[1]) * e.out[1];
            let (dx, dy) = (e.b[0] - e.a[0], e.b[1] - e.a[1]);
            let along = ((p[0] - e.a[0]) * dx + (p[1] - e.a[1]) * dy) / (dx * dx + dy * dy);
            if !(0. ..=1.).contains(&along) || past.abs() >= Self::APART {
                return false;
            }
            // Parking is cut away by both road and pavement in the ground pass.
            // Following its survey line instead can strand mosaic in front of
            // the kerb (15 cm on Bořivojova). Keep the actual road boundary.
            if own.parking != e.parking {
                return own.parking;
            }
            past > 0.02 || past.abs() <= 0.02 && (j as usize) < i
        })
    }
}
pub struct Line {
    pub points: Vec<[f64; 2]>,
    pub right: bool,
}
// A path or island may interrupt a tram bed in the pavement survey.
// The rails still cross it at street height. Fill just their swept strip
// in the drop raster and reserve it when splitting kerb stones. These
// strips are never drawn as extra roads or used to generate new kerbs.
fn tram_crossings(tile: &TileMetadata, street: &kerb_raster::EdgeMask) -> Result<Vec<Polygon>, Error> {
    let mut tracks = Vec::new();
    let decks = tile.deck_rails.iter().flatten();
    let per_pair = 1 + decks.clone().map(|r| r.pts.len()).sum::<usize>();
    let mut remaining = 64_000_000usize;
    for line in tile.rails.iter().flatten().filter(|r| r.kind == "tram") {
        for pair in line.pts.windows(2) {
            remaining = remaining.checked_sub(per_pair).ok_or(Error::Limit)?;
            let (a, b) = (pair[0], pair[1]);
            let (x, y) = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5);
            if decks.clone().any(|r| crate::tram_parts::aligned(a, b, x, y, &r.pts)) {
                continue;
            }
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            if len < 0.01 { continue; }
            let (u, v) = (dx / len, dy / len);
            let at = |d: f64, s: f64| {
                [a[0] + d * u - s * v, a[1] + d * v + s * u]
            };
            // A platform lip can run just 1.25 m from the centreline.
            // If both heads and the space between them already lie on
            // the carriageway, leave the original kerbs and gutter alone.
            // Sample at half the mask pixel pitch to catch diagonal cuts.
            let n = (len * 4.).ceil() as usize;
            remaining = remaining.checked_sub(n.saturating_mul(3)).ok_or(Error::Limit)?;
            let step = len / n as f64;
            let mut start = None;
            for i in 0..=n {
                let gap = i < n && [-0.85, 0., 0.85].into_iter().any(|side| {
                    let [x, y] = at((i as f64 + 0.5) * step, side);
                    !street.contains(tile.r#box, x, y)
                });
                if gap {
                    start.get_or_insert(i);
                } else if let Some(first) = start.take() {
                    if tracks.len() == MAX_LINES { return Err(Error::Limit); }
                    let from = first as f64 * step - 0.5;
                    let to = i as f64 * step + 0.5;
                    tracks.push(vec![vec![
                        at(from, -1.55), at(from, 1.55), at(to, 1.55), at(to, -1.55),
                    ]]);
                }
            }
        }
    }
    Ok(tracks)
}
pub struct Prepared {
    pub raster: Option<Arc<Raster>>,
    // Kept through both drapes only. On a crossing there may be bare
    // ground or paving between the lower road polygons. It must meet
    // the same rail height even where there is no road to render.
    crossings: Option<kerb_raster::EdgeMask>,
    pub lines: Vec<Line>,
    pub mask_work: u64,
    pub raster_work: u64,
    /// Metres of edges between street and pavement, those beside another edge included.
    #[cfg(test)]
    outlined: f64,
}
impl Prepared {
    pub(crate) fn has_crossings(&self) -> bool {
        self.crossings.is_some()
    }

    // A long ground edge can bridge the lowered strip with both ends
    // on high ground. Refine just the edges that enter or leave it.
    pub(crate) fn crosses_track_edge(&self, a: [f64; 2], b: [f64; 2]) -> bool {
        let (Some(c), Some(r)) = (&self.crossings, &self.raster) else { return false; };
        let bounds = r.source().box_;
        let start = c.contains(bounds, a[0], a[1]);
        [1., 0.5, 0.25, 0.75].into_iter().any(|t| {
            let [x, y] = [0, 1].map(|i| a[i] + t * (b[i] - a[i]));
            c.contains(bounds, x, y) != start
        })
    }

    pub(crate) fn crossing_drop(&self, x: f64, y: f64) -> Result<f64, Error> {
        let Some(r) = self.raster.as_ref() else { return Ok(0.); };
        if self.crossings.as_ref().is_some_and(|c| c.contains(r.source().box_, x, y)) {
            return r.drop_at(x, y).map_err(|_| Error::Invalid);
        }
        r.lower_at(x, y).map_err(|_| Error::Invalid)
    }

    /// Source tiles.ts recipe. Required roads/areas presence and effective data
    /// selection must be checked before passing this actual decoded tile.
    pub fn prepare(tile: &TileMetadata, cancelled: impl Fn() -> bool) -> Result<Self, Error> {
        Self::with_gutter(tile,&[],cancelled,None)
    }
    pub(crate) fn with_gutter(tile:&TileMetadata,rail:&[crate::bounded::Polygon],cancelled:impl Fn()->bool,mut gutter:Option<&mut Vec<u8>>)->Result<Self,Error>{
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let r = |name: &str| tile.roads.get(name).map_or(&[][..], Vec::as_slice);
        let a = |name: &str| tile.areas.get(name).map_or(&[][..], Vec::as_slice);
        if tile.structures.len() > 4096 {
            return Err(Error::Limit);
        }
        let structures = std::iter::once(rail).filter(|p|!p.is_empty()).chain(tile.structures.iter().map(|s|s.polys.as_slice()))
            .collect::<Vec<_>>();
        let union = r("road")
            .iter()
            .chain(r("sett"))
            .chain(a("parking"))
            .chain(r("trambed"))
            .chain(r("bridge"))
            .chain(a("bridge"));
        let mask =
            kerb_raster::edge_mask(tile.r#box, union, Default::default()).map_err(Error::Raster)?;
        let tracks = tram_crossings(tile, &mask)?;
        let raster = kerb_raster::with_tracks(
            kerb_raster::Recipe {
                box_: tile.r#box,
                road: r("road"),
                sett: r("sett"),
                areas_parking: a("parking"),
                trambed: r("trambed"),
                structures: &structures,
                road_bridge: r("bridge"),
                area_bridge: a("bridge"),
            },
            &tracks,
            Default::default(),
        )
        .map_err(Error::Raster)?;
        let raster_work = raster.as_ref().map_or(0, |p| p.work);
        let raster = raster.map(|mut p| {
            if let Some(paint) = &tile.native_paint {
                p.raster.lowered.try_reserve_exact(paint.lowered.len()).map_err(|_|Error::Limit)?;
                p.raster.lowered.extend_from_slice(&paint.lowered);
            }
            Ok::<_, Error>(Arc::new(p.raster))
        }).transpose()?;
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let crossings = if tracks.is_empty() {
            None
        } else {
            Some(kerb_raster::edge_mask(tile.r#box, tracks.iter(), Default::default()).map_err(Error::Raster)?)
        };
        drop(tracks);
        let [x0, y0, x1, y1] = tile.r#box;
        let on_track = |[x, y]: [f64; 2]| crossings.as_ref().is_some_and(|c| c.contains(tile.r#box, x, y));
        let carriage = |x: f64, y: f64| {
            let i = ((x - x0) * 2. + 1.).floor();
            let j = ((y - y0) * 2. + 1.).floor();
            i < 1.
                || j < 1.
                || i >= mask.width as f64 - 1.
                || j >= mask.height as f64 - 1.
                || mask.cells[j as usize * mask.width + i as usize] > 127
        };
        let cut = |a: [f64; 2], b: [f64; 2]| {
            [(0, x0), (0, x1), (1, y0), (1, y1)]
                .into_iter()
                .any(|(axis, v)| (a[axis] - v).abs() < 0.05 && (b[axis] - v).abs() < 0.05)
        };
        let plain = |a: [f64; 2], b: [f64; 2]| {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len = dx.hypot(dy);
            if len == 0. || cut(a, b) {
                return true;
            }
            let mx = (a[0] + b[0]) / 2.;
            let my = (a[1] + b[1]) / 2.;
            let nx = -dy / len * 0.6;
            let ny = dx / len * 0.6;
            carriage(mx + nx, my + ny) == carriage(mx - nx, my - ny)
        };
        // Keep only the already classified edge bits for ground.ts skirtParts.
        // Do not run a second carriageway rasterization in the land worker.
        if let Some(bits)=gutter.as_deref_mut(){
            let n=r("road").iter().chain(r("sett")).chain(a("parking")).chain(r("trambed")).flatten().map(Vec::len).sum::<usize>();
            if n>MAX_POINTS{return Err(Error::Limit)}
            bits.try_reserve_exact(n.div_ceil(8)).map_err(|_|Error::Limit)?;
            bits.resize(n.div_ceil(8),0);
        }
        let mut edges = Vec::new();
        let mut rings = 0u32;
        let groups = [(r("road"), false), (r("sett"), false), (a("parking"), true), (r("trambed"), false)];
        for (ring, parking) in groups.into_iter().flat_map(|(polys, parking)| {
            polys.iter().flatten().map(move |ring| (ring, parking))
        }) {
            if cancelled() {
                return Err(Error::Cancelled);
            }
            rings += 1;
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                if plain(a, b) {
                    continue;
                }
                if edges.len() == MAX_POINTS {
                    return Err(Error::Limit);
                }
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = dx.hypot(dy);
                let left = carriage((a[0] + b[0]) / 2. - dy / len * 0.6, (a[1] + b[1]) / 2. + dx / len * 0.6);
                edges.try_reserve(1).map_err(|_| Error::Limit)?;
                edges.push(Edge { a, b, out: if left { [dy / len, -dx / len] } else { [-dy / len, dx / len] }, ring: rings, parking });
            }
        }
        let edges = Edges::new(edges, [x0, y0])?;
        let mut edge = 0usize;
        let mut ordinal=0usize;
        let mut lines = Vec::new();
        let mut points = 0usize;
        let mut keep = |cur: &mut Vec<[f64; 2]>| -> Result<(), Error> {
            if cur.len() > 1 {
                if lines.len() == MAX_LINES {
                    return Err(Error::Limit);
                }
                let [a, b] = [cur[0], cur[1]];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let len = dx.hypot(dy);
                let len = if len == 0. { 1. } else { len };
                let right = carriage(
                    (a[0] + b[0]) / 2. - dy / len * 0.6,
                    (a[1] + b[1]) / 2. + dx / len * 0.6,
                );
                lines.try_reserve(1).map_err(|_| Error::Limit)?;
                lines.push(Line {
                    points: std::mem::take(cur),
                    right,
                });
            } else {
                cur.clear();
            }
            Ok(())
        };
        for polygon in r("road")
            .iter()
            .chain(r("sett"))
            .chain(a("parking"))
            .chain(r("trambed"))
        {
            for ring in polygon {
                let mut cur = Vec::new();
                for i in 0..ring.len() {
                    if cancelled() {
                        return Err(Error::Cancelled);
                    }
                    let a = ring[i];
                    let b = ring[(i + 1) % ring.len()];
                    let skip=plain(a,b);
                    // In pieces of up to two metres, as two edges may cross.
                    let pieces = if skip { 0 } else { ((b[0] - a[0]).hypot(b[1] - a[1]) / 2.).ceil().max(1.) as usize };
                    let at = |k: usize| {
                        if k == pieces { b } else { [0, 1].map(|c| a[c] + (b[c] - a[c]) * k as f64 / pieces as f64) }
                    };
                    let shown = |k: usize| {
                        let (p, q) = (at(k), at(k + 1));
                        let mid = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
                        !on_track(mid) && !on_track(p) && !on_track(q) && !edges.doubled(edge, mid)
                    };
                    let any = (0..pieces).any(shown);
                    if let Some(bits)=gutter.as_deref_mut(){
                        bits[ordinal/8]|=u8::from(any)<<(ordinal%8);
                        ordinal+=1;
                    }
                    if skip {
                        keep(&mut cur)?;
                        continue;
                    }
                    let mut k = 0;
                    while k < pieces {
                        if !shown(k) {
                            keep(&mut cur)?;
                            k += 1;
                            continue;
                        }
                        let from = k;
                        while k < pieces && shown(k) {
                            k += 1;
                        }
                        let added = if cur.is_empty() { 2 } else { 1 };
                        points = points.checked_add(added).ok_or(Error::Limit)?;
                        if points > MAX_POINTS {
                            return Err(Error::Limit);
                        }
                        cur.try_reserve_exact(added).map_err(|_| Error::Limit)?;
                        if cur.is_empty() {
                            cur.push(at(from));
                        }
                        cur.push(at(k));
                    }
                    edge += 1;
                }
                keep(&mut cur)?;
            }
        }
        Ok(Self {
            raster,
            lines,
            mask_work: mask.work + crossings.as_ref().map_or(0, |c| c.work),
            crossings,
            raster_work,
            #[cfg(test)]
            outlined: edges.all.iter().map(|e| (e.b[0] - e.a[0]).hypot(e.b[1] - e.a[1])).sum(),
        })
    }
    pub fn owned_bytes(&self) -> usize {
        size_of::<Self>()
            + self.crossings.as_ref().map_or(0, |c| c.cells.capacity())
            + self.lines.capacity() * size_of::<Line>()
            + self
                .lines
                .iter()
                .map(|l| l.points.capacity() * 16)
                .sum::<usize>()
    }
    pub fn shared_raster_bytes(&self) -> usize {
        self.raster.as_ref().map_or(0, |r| r.retained_bytes())
    }
    /// Actual kerbStones vertical faces, before Source Float32Array conversion.
    /// Top ribbons go through the SAME terrain/step draper as other source bands.
    pub fn faces(
        &self,
        height: impl FnMut(f64, f64) -> Result<f64, Error>,
        mut emit: impl FnMut([[f64; 3]; 3]) -> Result<(), Error>,
    ) -> Result<usize, Error> {
        self.faces_with_normal(height, |t, _| emit(t))
    }
    pub fn faces_with_normal(
        &self,
        height: impl FnMut(f64, f64) -> Result<f64, Error>,
        mut emit: impl FnMut([[f64; 3]; 3], [f64; 3]) -> Result<(), Error>,
    ) -> Result<usize, Error> { self.faces_with_coordinates(height,|t,n,_|emit(t,n)) }
    /// Source kerbStones' same authored faces, normals and seeded along metres.
    /// Compatibility consumers discard only the render attribute, never faces.
    pub(crate) fn faces_with_coordinates(
        &self,
        height: impl FnMut(f64, f64) -> Result<f64, Error>,
        mut emit: impl FnMut([[f64; 3]; 3], [f64; 3], [f64;3]) -> Result<(), Error>,
    ) -> Result<usize, Error> {
        self.faces_with_feature(false,height, |t,n,uv,_|emit(t,n,uv))
    }
    /// The nonzero identity is the original prepared line segment, not a rounded face
    /// or geometric proximity. Top and wall callbacks share this namespace.
    pub(crate) fn faces_with_feature(
        &self,
        features:bool,
        mut height: impl FnMut(f64, f64) -> Result<f64, Error>,
        mut emit: impl FnMut([[f64; 3]; 3], [f64; 3], [f64;3], u32) -> Result<(), Error>,
    ) -> Result<usize, Error> {
        let Some(raster) = &self.raster else {
            return Ok(0);
        };
        let mut faces = 0usize;
        let mut feature=0u32;
        for line in &self.lines {
            let Some(first)=line.points.windows(2).next()else{continue;};
            let dx=first[1][0]-first[0][0];let dy=first[1][1]-first[0][1];
            let mut along=(first[0][0]*dx+first[0][1]*dy)/{let len=dx.hypot(dy);if len==0.{1.}else{len}};
            for pair in line.points.windows(2) {
                if features{feature=feature.checked_add(1).ok_or(Error::Limit)?;}
                let [a, b] = [pair[0], pair[1]];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let len = dx.hypot(dy);
                if len < 1e-6 {
                    continue;
                }
                let n = (len / 4.).ceil().max(1.) as usize;
                if n > MAX_FACES / 4 {
                    return Err(Error::Limit);
                }
                for i in 0..n {
                    let p = [
                        a[0] + dx * (i as f64 / n as f64),
                        a[1] + dy * (i as f64 / n as f64),
                    ];
                    let q = [
                        a[0] + dx * ((i + 1) as f64 / n as f64),
                        a[1] + dy * ((i + 1) as f64 / n as f64),
                    ];
                    let dp = raster
                        .street_depth(p[0], p[1])
                        .map_err(|_| Error::Invalid)?
                        * crate::kerb_height::KERB_HEIGHT;
                    let dq = raster
                        .street_depth(q[0], q[1])
                        .map_err(|_| Error::Invalid)?
                        * crate::kerb_height::KERB_HEIGHT;
                    let lp = raster.lower_at(p[0],p[1]).map_err(|_|Error::Invalid)?;
                    let lq = raster.lower_at(q[0],q[1]).map_err(|_|Error::Invalid)?;
                    let (dp,dq) = ((dp-lp).max(0.),(dq-lq).max(0.));
                    if dp < 0.005 && dq < 0.005 {
                        continue;
                    }
                    let hp = height(p[0], p[1])? - lp;
                    let hq = height(q[0], q[1])? - lq;
                    if !hp.is_finite() || !hq.is_finite() {
                        return Err(Error::Height);
                    }
                    let vertices = [
                        [p[0], p[1], hp - dp],
                        [q[0], q[1], hq - dq],
                        [q[0], q[1], hq],
                        [p[0], p[1], hp],
                    ];
                    let sp=along+len*i as f64/n as f64;let sq=along+len*(i+1) as f64/n as f64;
                    let coordinates=[sp,sq,sq,sp];
                    for front in [true, false] {
                        for indices in if front != line.right {
                            [[0, 1, 2], [0, 2, 3]]
                        } else {
                            [[0, 2, 1], [0, 3, 2]]
                        } {
                            if faces == MAX_FACES {
                                return Err(Error::Limit);
                            }
                            let out = if line.right { -1. } else { 1. };
                            let normal = if front {
                                [dy / len * out, -dx / len * out, 0.]
                            } else {
                                [0., 0., 1.]
                            };
                            emit(indices.map(|i| vertices[i]), normal,indices.map(|i|coordinates[i]),feature)?;
                            faces += 1;
                        }
                    }
                }
                along+=len;
            }
        }
        Ok(faces)
    }
    /// Source surfaceRibbon's two offset polylines, with original point order.
    /// The caller performs the actual ground subdivision/height/priority clip.
    pub fn top(
        &self,
        mut emit: impl FnMut([[f64; 2]; 3]) -> Result<(), Error>,
    ) -> Result<usize, Error> { self.top_with_coordinates(|t,_|emit(t)) }
    pub(crate) fn top_with_coordinates(
        &self,
        mut emit:impl FnMut([[f64;2];3],[f64;3])->Result<(),Error>,
    )->Result<usize,Error>{
        self.top_with_feature(false,|t,uv,_|emit(t,uv))
    }
    pub(crate) fn top_with_feature(
        &self,
        features:bool,
        mut emit:impl FnMut([[f64;2];3],[f64;3],u32)->Result<(),Error>,
    )->Result<usize,Error>{
        let mut faces = 0;
        let lines=||self.lines.iter().scan(0usize,|base,line|{let old=*base;if features{*base+=line.points.len().saturating_sub(1);}Some((old,line))});
        for (base,line) in lines().filter(|(_,l)|l.right).chain(lines().filter(|(_,l)|!l.right))
        {
            let (from, to) = if line.right { (0., 0.3) } else { (-0.3, 0.) };
            let inside = sop_core::network::offset_line(&line.points, from);
            let outside = sop_core::network::offset_line(&line.points, to);
            let Some(first)=line.points.windows(2).next()else{continue;};
            let dx=first[1][0]-first[0][0];let dy=first[1][1]-first[0][1];let len=dx.hypot(dy);
            let mut along=(first[0][0]*dx+first[0][1]*dy)/if len==0.{1.}else{len};
            for i in 1..line.points.len() {
                let next=along+(line.points[i][0]-line.points[i-1][0]).hypot(line.points[i][1]-line.points[i-1][1]);
                if faces + 2 > MAX_FACES {
                    return Err(Error::Limit);
                }
                let feature=if features{u32::try_from(base+i).map_err(|_|Error::Limit)?}else{0};
                emit([inside[i - 1], outside[i - 1], inside[i]],[along,along,next],feature)?;
                emit([outside[i - 1], outside[i], inside[i]],[along,next,next],feature)?;
                faces += 2;along=next;
            }
        }
        Ok(faces)
    }
}
/// Original input polygons in Source union order, for the terrain-priority cut.
pub fn low(tile: &TileMetadata) -> impl Iterator<Item = &Polygon> {
    let r = |name: &str| tile.roads.get(name).map_or(&[][..], Vec::as_slice);
    let a = tile.areas.get("parking").map_or(&[][..], Vec::as_slice);
    r("road")
        .iter()
        .chain(r("sett"))
        .chain(a)
        .chain(r("trambed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retain_the_parallel_platform_kerb_on_either_side_of_a_crossing() {
        let tile: TileMetadata = serde_json::from_value(serde_json::json!({
            "i": 0, "j": 0, "box": [0,0,40,20],
            "roads": {"road": [
                [[[0,6],[19,6],[19,11.3],[0,11.3]]],
                [[[21,6],[40,6],[40,11.3],[21,11.3]]]
            ]},
            "rails": [{"kind": "tram", "pts": [[0,10],[40,10]]}],
        })).unwrap();
        let k = Prepared::prepare(&tile, || false).unwrap();
        let stone = |x, y| k.lines.iter().any(|line| line.points.windows(2).any(|p| {
            sop_core::network::seg_dist(x, y, p[0], p[1]) < 0.1
        }));
        assert!(stone(8., 11.3) && stone(32., 11.3));
        assert!(!stone(19., 10.) && !stone(21., 10.));
        assert_eq!(k.crossing_drop(8., 11.4).unwrap(), 0.);
        assert_eq!(k.crossing_drop(20., 10.).unwrap(), crate::kerb_height::KERB_HEIGHT);
    }

    #[test]
    fn a_track_crosses_a_paved_path_at_road_height_unless_on_a_deck() {
        let mut tile: TileMetadata = serde_json::from_value(serde_json::json!({
            "i": 0, "j": 0, "box": [0,0,20,20],
            "roads": {"road": [[[[2,2],[9,2],[9,18],[2,18]]],[[[11,2],[18,2],[18,18],[11,18]]]]},
            "rails": [{"kind": "tram", "pts": [[1,10],[19,10]]}],
            "deckRails": [],
        })).unwrap();
        let across = |k: &Prepared| k.lines.iter().any(|l| l.points.windows(2).any(|p| {
            sop_core::network::seg_dist(9., 10., p[0], p[1]) < 0.9
        }));
        let k = Prepared::prepare(&tile, || false).unwrap();
        assert!(!across(&k));
        assert!(k.crosses_track_edge([10., 5.], [10., 15.]));
        // Only the interruption needs extra drape vertices. An edge
        // through it must split even with both ends on the road.
        assert!(k.crosses_track_edge([6., 10.], [14., 10.]));
        assert!(!k.crosses_track_edge([3., 10.], [7., 10.]));
        assert!(!k.crosses_track_edge([9., 10.], [11., 10.]));
        assert!(!k.lines.is_empty());
        assert!((k.crossing_drop(10.,10.).unwrap() - crate::kerb_height::KERB_HEIGHT).abs() < 1e-6);
        assert_eq!(k.crossing_drop(10.,15.).unwrap(), 0.);
        tile.deck_rails = Some(vec![crate::static_tram::DeckRail {
            level: 1, pts: vec![[1.,10.],[19.,10.]],
        }]);
        let k = Prepared::prepare(&tile, || false).unwrap();
        assert!(across(&k));
        assert!(!k.has_crossings());
        assert_eq!(k.crossing_drop(10.,10.).unwrap(), 0.);
    }

    #[test]
    fn actual_2_1_kerb_inputs_and_missing_height_are_explicit() {
        let root = std::env::var_os("SOP_ACTUAL_UJEZD").map(std::path::PathBuf::from).unwrap_or_else(||
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let index =
            crate::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        let tile = TileMetadata::decode(
            &std::fs::read(root.join("tiles/2_1.json")).unwrap(),
            &index,
            2,
            1,
        )
        .unwrap();
        let prepared = Prepared::prepare(&tile, || false).unwrap();
        assert!(prepared.raster.is_some() && !prepared.lines.is_empty());
        assert!(prepared.lines.iter().all(|l| l.points.len() > 1));
        assert!(matches!(
            prepared.faces(|_, _| Err(Error::Height), |_| Ok(())),
            Err(Error::Height)
        ));
        assert!(matches!(
            Prepared::prepare(&tile, || true),
            Err(Error::Cancelled)
        ));
        let mut tops = 0;
        let count = prepared
            .top(|p| {
                assert!(p.iter().flatten().all(|v| v.is_finite()));
                tops += 1;
                Ok(())
            })
            .unwrap();
        assert_eq!(count, tops);
        assert!(count > 0);
        let mut original=Vec::new();prepared.top(|t|{original.push(t);Ok(())}).unwrap();let mut attributed=Vec::new();
        prepared.top_with_coordinates(|t,uv|{assert!(uv.iter().all(|u|u.is_finite()));attributed.push(t);Ok(())}).unwrap();assert_eq!(original,attributed);
        let mut original=Vec::new();prepared.faces_with_normal(|_,_|Ok(1.),|t,n|{original.push((t,n));Ok(())}).unwrap();let mut attributed=Vec::new();
        prepared.faces_with_coordinates(|_,_|Ok(1.),|t,n,uv|{assert!(uv.iter().all(|u|u.is_finite()));attributed.push((t,n));Ok(())}).unwrap();assert_eq!(original,attributed);
        let segments=prepared.lines.iter().map(|l|l.points.len()-1).sum::<usize>();
        let mut featured=Vec::new();let mut top_features=std::collections::BTreeSet::new();
        prepared.top_with_feature(true,|t,_,feature|{assert!(feature>0&&feature as usize<=segments);top_features.insert(feature);featured.push(t);Ok(())}).unwrap();
        let mut plain=Vec::new();prepared.top(|t|{plain.push(t);Ok(())}).unwrap();assert_eq!(featured,plain);
        let mut featured=Vec::new();
        prepared.faces_with_feature(true,|_,_|Ok(1.),|t,n,_,feature|{assert!(top_features.contains(&feature));featured.push((t,n));Ok(())}).unwrap();assert_eq!(featured,original);
        prepared.top_with_feature(false,|_,_,feature|{assert_eq!(feature,0);Ok(())}).unwrap();
        prepared.faces_with_feature(false,|_,_|Ok(1.),|_,_,_,feature|{assert_eq!(feature,0);Ok(())}).unwrap();
        // The actual first top triangle uses Source's seeded cumulative distance.
        let line=prepared.lines.iter().find(|l|l.right).or_else(||prepared.lines.first()).unwrap();let a=line.points[0];let b=line.points[1];let d=[b[0]-a[0],b[1]-a[1]];let length=d[0].hypot(d[1]);let start=(a[0]*d[0]+a[1]*d[1])/if length==0.{1.}else{length};
        let mut first=None;prepared.top_with_coordinates(|_,uv|{if first.is_none(){first=Some(uv);}Ok(())}).unwrap();assert_eq!(first.unwrap().map(f64::to_bits),[start,start,start+length].map(f64::to_bits));
    }
    #[test]
    fn a_parking_survey_cannot_move_the_kerb_onto_the_pavement() {
        let edge = |y, parking| Edge {
            a: [0., y], b: [20., y], out: [0., 1.], ring: 1 + u32::from(parking), parking,
        };
        for offset in [-0.15, 0., 0.15, 0.7] {
            let edges = Edges::new(vec![edge(0., false), edge(offset, true)], [0., 0.]).unwrap();
            assert!(!edges.doubled(0, [10., 0.]));
            assert_eq!(edges.doubled(1, [10., offset]), offset.abs() < Edges::APART);
        }
    }
    #[test]
    fn of_two_edges_of_the_same_kind_only_the_outer_has_a_kerb() {
        let edge = |a: [f64; 2], b: [f64; 2], side: [f64; 2], ring| {
            let l = (b[0] - a[0]).hypot(b[1] - a[1]) * side[1];
            Edge { a, b, out: [(a[1] - b[1]) / l, (b[0] - a[0]) / l], ring, parking: false }
        };
        let n = [0., 1.];
        // A road, a second road 0.1 m past it at one end and short of it at the other, another
        // edge right on the road's, and the far side of a narrow island.
        let edges = Edges::new(vec![
            edge([0., 0.], [40., 0.], n, 1),
            edge([0., 0.1], [40., -0.1], n, 2),
            edge([60., 0.], [90., 0.], n, 3),
            edge([60., 0.01], [90., 0.01], n, 4),
            edge([60., 0.3], [90., 0.3], [0., -1.], 5),
        ], [-20., -20.]).unwrap();
        let at = |x: f64| [edges.doubled(0, [x, 0.]), edges.doubled(1, [x, 0.1 - x / 200.])];
        assert_eq!([at(5.), at(35.)], [[true, false], [false, true]]);
        assert!((0..40).all(|x| { let [a, b] = at(f64::from(x) + 0.5); a != b }));
        assert_eq!([(2, 0.), (3, 0.01), (4, 0.3)].map(|(i, y)| edges.doubled(i, [75., y])), [false, true, false]);
    }
    /// SOP_TILES="43_67 …": how many metres of kerb run along another.
    #[test]
    #[ignore = "reads the played map"]
    fn doubled_kerbs() {
        let data = std::path::PathBuf::from(std::env::var("SOP_ACTUAL_PRAHA").unwrap());
        let (mut all, mut twice) = (0., 0.);
        for name in std::env::var("SOP_TILES").unwrap().split_whitespace() {
            let raw = std::fs::read(data.join(format!("tiles/{name}.json.gz"))).or_else(|_| std::fs::read(data.join(format!("tiles/{name}.json"))));
            let Ok(raw) = raw else { continue };
            let raw = crate::unpack(&raw).unwrap();
            let tile: TileMetadata = serde_json::from_slice(&raw).unwrap();
            let ran = std::time::Instant::now();
            let done = Prepared::prepare(&tile, || false).unwrap();
            let ran = ran.elapsed();
            let kept: f64 = done.lines.iter().flat_map(|l| l.points.windows(2)).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum();
            let before = done.outlined;
            eprintln!("{name}: {before:.0} m, {:.0} m twice, {ran:.0?}", before - kept);
            all += before;
            twice += before - kept;
        }
        eprintln!("all {all:.0} m, twice {twice:.0} m");
    }
}
