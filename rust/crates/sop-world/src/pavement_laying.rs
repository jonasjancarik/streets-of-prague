//! Source layingAngles on an existing complete after-cut pavement layer.
//! Temporary topology only; UV.x is published after every fallible step succeeds.
use crate::{MaterialFamily, Mesh};
use std::{collections::HashMap, mem::size_of};
pub const SCRATCH_BYTES: usize = 32 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Error {
    Unbudgeted,
    Limit,
    Invalid,
    Cancelled,
    Allocation,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub corners: usize,
    pub points: usize,
    pub edges: usize,
    pub components: usize,
    pub scratch_peak: usize,
    pub work: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub corners: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            // As many as the ground kernel can put out for one layer. Mala Strana's
            // pavement alone has 450,000; the bytes below still bound the scratch.
            corners: 786_432,
            bytes: SCRATCH_BYTES,
            work: 10_000_000,
        }
    }
}
struct Meter<'a> {
    limits: Limits,
    live: usize,
    peak: usize,
    work: u64,
    cancel: &'a dyn Fn() -> bool,
}
impl Meter<'_> {
    fn tick(&mut self, n: u64) -> Result<(), Error> {
        if (self.cancel)() {
            return Err(Error::Cancelled);
        }
        self.work = self.work.checked_add(n).ok_or(Error::Limit)?;
        if self.work > self.limits.work {
            return Err(Error::Limit);
        }
        Ok(())
    }
    fn preflight(&mut self, n: usize) -> Result<(), Error> {
        self.tick(1)?;
        let peak = self.live.checked_add(n).ok_or(Error::Limit)?;
        if peak > self.limits.bytes {
            return Err(Error::Limit);
        }
        self.peak = self.peak.max(peak);
        Ok(())
    }
    fn vec<T>(&mut self, v: &mut Vec<T>, total: usize) -> Result<(), Error> {
        if total <= v.capacity() {
            return Ok(());
        }
        let old = v.capacity() * size_of::<T>();
        self.preflight(total.checked_mul(size_of::<T>()).ok_or(Error::Limit)?)?;
        v.try_reserve_exact(total - v.len())
            .map_err(|_| Error::Allocation)?;
        self.live = self.live - old + v.capacity() * size_of::<T>();
        if self.live > self.limits.bytes {
            return Err(Error::Limit);
        }
        self.peak = self.peak.max(self.live);
        Ok(())
    }
    fn map(&mut self, m: &mut HashMap<u64, u32>) -> Result<(), Error> {
        if m.len() < m.capacity() {
            return Ok(());
        }
        let old = map_bytes(m.capacity());
        let wanted = (m.len() + 1)
            .checked_next_power_of_two()
            .ok_or(Error::Limit)?
            .max(4);
        self.preflight(wanted.checked_mul(64).ok_or(Error::Limit)? + 256)?;
        m.try_reserve(wanted - m.len())
            .map_err(|_| Error::Allocation)?;
        self.live = self.live - old + map_bytes(m.capacity());
        if self.live > self.limits.bytes {
            return Err(Error::Limit);
        }
        self.peak = self.peak.max(self.live);
        Ok(())
    }
}
// Conservative logical HashMap payload/control allowance, checked against actual
// requested allocations for the pinned real-layer fixture. Not allocator/RSS.
fn map_bytes(cap: usize) -> usize {
    if cap == 0 { 0 } else { cap * 32 + 256 }
}
fn round(x: f64) -> f64 {
    let r = (x + 0.5).floor();
    if r == 0. && x.is_sign_negative() {
        -0.
    } else {
        r
    }
}
fn key(p: [f32; 3]) -> Result<u64, Error> {
    if !p.into_iter().all(f32::is_finite) {
        return Err(Error::Invalid);
    }
    let x = round(f64::from(p[0]) * 100.);
    let z = round(f64::from(p[2]) * 100.);
    let k = (x + 33554432.) * 67108864. + z + 33554432.;
    if !k.is_finite() || !(0. ..9007199254740992.).contains(&k) || k.fract() != 0. {
        return Err(Error::Invalid);
    }
    Ok(k as u64)
}
fn root(parent: &mut [u32], mut i: u32, m: &mut Meter<'_>) -> Result<u32, Error> {
    while parent[i as usize] != i {
        m.tick(1)?;
        let p = parent[i as usize] as usize;
        parent[i as usize] = parent[p];
        i = parent[i as usize];
    }
    Ok(i)
}
#[derive(Clone, Copy)]
struct Edge {
    a: u32,
    b: u32,
    count: u32,
}
/// Source boxes are actual map east/north, vertices are existing render east/up/-north.
pub fn apply(
    mesh: &mut Mesh,
    box_: [f64; 4],
    limits: Limits,
    cancel: &dyn Fn() -> bool,
) -> Result<Stats, Error> {
    apply_family(mesh, box_, limits, cancel, MaterialFamily::Pavement)
}
pub(crate) fn apply_family(
    mesh: &mut Mesh,
    box_: [f64; 4],
    limits: Limits,
    cancel: &dyn Fn() -> bool,
    family: MaterialFamily,
) -> Result<Stats, Error> {
    let max = Limits::default();
    if limits.corners > max.corners || limits.bytes > max.bytes || limits.work > max.work {
        return Err(Error::Limit);
    }
    if !box_.into_iter().all(f64::is_finite) || box_[0] >= box_[2] || box_[1] >= box_[3] {
        return Err(Error::Invalid);
    }
    mesh.validate_materials().map_err(|_| Error::Invalid)?;
    let n = mesh
        .materials
        .iter()
        .filter(|r| r.family == family)
        .try_fold(0usize, |n, r| {
            n.checked_add(r.vertices.len()).ok_or(Error::Limit)
        })?;
    if n > limits.corners || mesh.vertices.len() > u32::MAX as usize {
        return Err(Error::Limit);
    }
    let mut meter = Meter {
        limits,
        live: 0,
        peak: 0,
        work: 0,
        cancel,
    };
    meter.tick(1)?;
    let mut at = Vec::<u32>::new();
    meter.vec(&mut at, n)?;
    let mut points = HashMap::<u64, u32>::new();
    for r in mesh.materials.iter().filter(|r| r.family == family) {
        for v in &mesh.vertices[r.vertices.clone()] {
            meter.tick(1)?;
            let k = key(v.position)?;
            let id = if let Some(&id) = points.get(&k) {
                id
            } else {
                meter.map(&mut points)?;
                let id = points.len() as u32;
                points.insert(k, id);
                id
            };
            at.push(id);
        }
    }
    let mut parent = Vec::new();
    meter.vec(&mut parent, points.len())?;
    parent.extend(0..points.len() as u32);
    let mut lookup = HashMap::<u64, u32>::new();
    let mut edges = Vec::<Edge>::new();
    let mut local = 0;
    for r in mesh.materials.iter().filter(|r| r.family == family) {
        for first in (r.vertices.start..r.vertices.end).step_by(3) {
            for e in 0..3 {
                meter.tick(1)?;
                let a = at[local + e];
                let b = at[local + (e + 1) % 3];
                if a == b {
                    continue;
                }
                let ra = root(&mut parent, a, &mut meter)?;
                let rb = root(&mut parent, b, &mut meter)?;
                if ra != rb {
                    parent[ra as usize] = rb;
                }
                let k = u64::from(a.min(b)) * 67108864 + u64::from(a.max(b));
                if let Some(&i) = lookup.get(&k) {
                    edges[i as usize].count =
                        edges[i as usize].count.checked_add(1).ok_or(Error::Limit)?;
                } else {
                    meter.map(&mut lookup)?;
                    if edges.len() == edges.capacity() {
                        let next = (edges.len() + 1)
                            .checked_next_power_of_two()
                            .ok_or(Error::Limit)?;
                        meter.vec(&mut edges, next)?;
                    }
                    lookup.insert(k, edges.len() as u32);
                    edges.push(Edge {
                        a: (first + e) as u32,
                        b: (first + (e + 1) % 3) as u32,
                        count: 1,
                    });
                }
            }
            local += 3;
        }
    }
    let mut sums = Vec::<[f64; 4]>::new();
    meter.vec(&mut sums, points.len())?;
    sums.resize(points.len(), [0.; 4]);
    for e in &edges {
        meter.tick(1)?;
        if e.count != 1 {
            continue;
        }
        let a = mesh.vertices[e.a as usize].position;
        let b = mesh.vertices[e.b as usize].position;
        let [ax, ay, bx, by] = [
            f64::from(a[0]),
            -f64::from(a[2]),
            f64::from(b[0]),
            -f64::from(b[2]),
        ];
        if ((ax - box_[0]).abs() < 0.05 && (bx - box_[0]).abs() < 0.05)
            || ((ax - box_[2]).abs() < 0.05 && (bx - box_[2]).abs() < 0.05)
            || ((ay - box_[1]).abs() < 0.05 && (by - box_[1]).abs() < 0.05)
            || ((ay - box_[3]).abs() < 0.05 && (by - box_[3]).abs() < 0.05)
        {
            continue;
        }
        let dx = bx - ax;
        let dy = by - ay;
        let len = dx.hypot(dy);
        if len < 1e-4 {
            continue;
        }
        let u = dx / len;
        let v = dy / len;
        let c2 = u * u - v * v;
        let s2 = 2. * u * v;
        let id = *points.get(&key(a)?).ok_or(Error::Invalid)?;
        let r = root(&mut parent, id, &mut meter)? as usize;
        let s = &mut sums[r];
        s[0] += len * (c2 * c2 - s2 * s2);
        s[1] += len * 2. * c2 * s2;
        s[2] += len * c2;
        s[3] += len * s2;
    }
    let mut components = 0;
    for i in 0..parent.len() {
        meter.tick(1)?;
        if parent[i] != i as u32 {
            continue;
        }
        components += 1;
        let [c4, s4, c2, s2] = sums[i];
        let mut phi = s4.atan2(c4) / 4.;
        if c2 * (2. * phi).cos() + s2 * (2. * phi).sin() < 0. {
            phi += std::f64::consts::FRAC_PI_2;
        }
        let step = std::f64::consts::PI / 180.;
        sums[i][0] = round(phi / step) * step;
    }
    for id in &mut at {
        let r = root(&mut parent, *id, &mut meter)? as usize;
        let angle = sums[r][0] as f32;
        if !angle.is_finite() {
            return Err(Error::Invalid);
        }
        *id = angle.to_bits();
    }
    meter.tick(n as u64)?;
    let stats = Stats {
        corners: n,
        points: points.len(),
        edges: edges.len(),
        components,
        scratch_peak: meter.peak,
        work: meter.work,
    };
    // Infallible publication after complete preparation. No partial UV on refusal.
    let mut values = at.into_iter();
    for r in mesh.materials.iter().filter(|r| r.family == family) {
        for v in &mut mesh.vertices[r.vertices.clone()] {
            v.uv[0] = f32::from_bits(values.next().expect("validated complete pavement layer"));
        }
    }
    Ok(stats)
}
/// Existing worker/capture reservations supplied by the actual TileJob owner.
#[derive(Clone, Copy, Debug)]
pub struct PreparationBudget {
    pub(crate) actual_phases:bool,
    pub(crate) ground_work:crate::ground_work::Profile,
    pub(crate) phase_limit: usize,
    pub(crate) external_bytes: usize,
    pub(crate) phase_base: usize,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Receipt {
    pub error: Option<Error>,
    pub stats: Option<Stats>,
    pub phase_base: usize,
    pub live_before: Option<usize>,
    pub scratch_cap: usize,
    pub planned_peak: usize,
    pub observed_peak: Option<usize>,
}
pub fn prepare_optional(
    mesh: &mut Mesh,
    box_: [f64; 4],
    budget: Option<Result<PreparationBudget, Error>>,
    live: Result<usize, Error>,
    cancel: &dyn Fn() -> bool,
) -> Receipt {
    prepare_optional_family(mesh, box_, budget, live, cancel, MaterialFamily::Pavement)
}
pub(crate) fn prepare_optional_family(
    mesh: &mut Mesh,
    box_: [f64; 4],
    budget: Option<Result<PreparationBudget, Error>>,
    live: Result<usize, Error>,
    cancel: &dyn Fn() -> bool,
    family: MaterialFamily,
) -> Receipt {
    let mut receipt = Receipt {
        error: Some(Error::Unbudgeted),
        stats: None,
        phase_base: 0,
        live_before: None,
        scratch_cap: 0,
        planned_peak: 0,
        observed_peak: None,
    };
    let result = (|| -> Result<Stats, Error> {
        let b = budget.ok_or(Error::Unbudgeted)??;
        let cap=b.phase_limit;
        if cap>384*1024*1024 {return Err(Error::Limit);}
        let live = live?;
        receipt.phase_base = b.phase_base;
        receipt.live_before = Some(live.checked_add(b.external_bytes).ok_or(Error::Limit)?);
        let available = cap.checked_sub(b.phase_base).ok_or(Error::Limit)?.min(
            cap.checked_sub(receipt.live_before.ok_or(Error::Invalid)?)
                .ok_or(Error::Limit)?,
        );
        let limits = Limits {
            bytes: Limits::default().bytes.min(available),
            ..Limits::default()
        };
        receipt.scratch_cap = limits.bytes;
        receipt.planned_peak = b
            .phase_base
            .max(receipt.live_before.ok_or(Error::Invalid)?)
            .checked_add(limits.bytes)
            .ok_or(Error::Limit)?;
        let stats = apply_family(mesh, box_, limits, cancel, family)?;
        receipt.observed_peak =
            Some(receipt.live_before.ok_or(Error::Invalid)? + stats.scratch_peak);
        Ok(stats)
    })();
    match result {
        Ok(stats) => {
            receipt.error = None;
            receipt.stats = Some(stats)
        }
        Err(e) => {
            receipt.error = Some(e);
            for r in &mut mesh.materials {
                if r.family == family {
                    r.family = if family == MaterialFamily::AreaSetts {
                        MaterialFamily::AreaFlatLit
                    } else {
                        MaterialFamily::FlatLit
                    };
                }
            }
        }
    }
    receipt
}
pub(crate) fn mesh_bytes(mesh: &Mesh) -> usize {
    size_of::<Mesh>()
        + mesh.vertices.capacity() * size_of::<crate::Vertex>()
        + mesh.materials.capacity() * size_of::<crate::MaterialRange>()
        + mesh.double_sided.capacity() * size_of::<std::ops::Range<usize>>()
        + mesh.visibility.capacity() * size_of::<crate::VisibilityRange>()
        + mesh.render_roles.capacity() * size_of::<crate::render_roles::Range>()
}

pub fn sum_bytes(parts: impl IntoIterator<Item = usize>) -> Result<usize, Error> {
    parts
        .into_iter()
        .try_fold(0usize, |sum, n| sum.checked_add(n).ok_or(Error::Limit))
}

// Setts carry the direction of their unbroken joints, in 0..PI. A half turn more, which
// lays every stone the same way, says that they lie in arcs and not in straight courses
// (`setts_surface` in native_setts.wgsl). A paved piece has one bond, told by its own
// laying angle, however often the street under it bends.
fn bond(piece:f32, joints:f32)->f32 {
    use std::f32::consts::PI;
    // `road_hash` of native_asphalt.wgsl.
    let [x,y]=[(piece*40.).round_ties_even(),7.].map(|v:f32|{let v=v*0.1031;v-v.floor()});
    let d=x*(y+33.33)+y*(x+33.33)+x*(x+33.33);
    let hash=(x+d+y+d)*(x+d);
    let joints=joints.rem_euclid(PI);
    let joints=if joints>3.14 {0.} else {joints};
    if hash-hash.floor()>0.45 {joints+PI} else {joints}
}
// Squares and islands have no street to lie across: their courses run across the piece.
pub(crate) fn across_pieces(mesh:&mut Mesh) {
    for range in &mesh.materials {
        if range.family!=MaterialFamily::AreaSetts {continue;}
        for v in &mut mesh.vertices[range.vertices.clone()] {
            v.uv[0]=bond(v.uv[0],v.uv[0]+std::f32::consts::FRAC_PI_2);
        }
    }
}

// The road draper can subdivide a polygon many times. Carry the original
// laying frame on all its children in the spare coordinate while apply_family
// computes a fallback for older maps, tram beds and unlabelled islands.
pub(crate) fn stamp(vertices: &mut [crate::Vertex], lay: Option<i16>) {
    if let Some(angle) = lay {
        for v in vertices {
            v.uv[1] = -1. - f32::from(angle);
        }
    }
}

struct Contact {
    start: [f64; 2],
    axis: [f64; 2],
    length: f64,
    bounds: [f64; 4],
}

impl Contact {
    fn new([x, y, a, b]: [f64; 4]) -> Self {
        let length = (a - x).hypot(b - y);
        Self {
            start: [x, y],
            axis: [(a - x) / length, (b - y) / length],
            length,
            bounds: [x.min(a) - 0.25, y.min(b) - 0.25, x.max(a) + 0.25, y.max(b) + 0.25],
        }
    }

    fn distance(&self, [x, y]: [f64; 2]) -> (f64, f64) {
        let x = x - self.start[0];
        let y = y - self.start[1];
        let [u, v] = self.axis;
        let along = x * u + y * v;
        let side = y * u - x * v;
        let end = along - along.clamp(0., self.length);
        (side * side + end * end, side)
    }
}

// One heading per face, interpolated distance to the finite joint. Choosing the
// two closest corners favours an edge over a lone vertex at the next turn.
// The high part is an integer degree + 1 (zero means no edging); in the low
// part, 32 metres leaves sub-millimetre precision even at 359 degrees.
fn edging(tri: &[crate::Vertex; 3], contacts: &[Contact]) -> [f32; 3] {
    if contacts.is_empty() {
        return [0.; 3];
    }
    let pts = tri.each_ref().map(|v| [f64::from(v.position[0]), -f64::from(v.position[2])]);
    let mut best = f64::INFINITY;
    let mut packed = [0.; 3];
    for contact in contacts {
        let [w, s, e, n] = contact.bounds;
        if !pts.iter().any(|&[x, y]| x >= w && x <= e && y >= s && y <= n) {
            continue;
        }
        let d = pts.map(|p| contact.distance(p));
        let [a, b, c] = d.map(|p| p.0);
        if a.min(b).min(c) > 0.25 * 0.25 {
            continue;
        }
        let score = a + b + c - a.max(b).max(c);
        if score < best {
            best = score;
            let [u, v] = contact.axis;
            let side = if d.iter().map(|p| p.1).sum::<f64>() < 0. { 180. } else { 0. };
            let degrees = (v.atan2(u).to_degrees().round() + side).rem_euclid(360.);
            packed = d.map(|p| ((degrees + 1.) * 32. + p.0.sqrt().min(31.99)) as f32);
        }
    }
    packed
}

pub(crate) fn across_streets(mesh: &mut Mesh, tile: &crate::TileMetadata, cancel: &dyn Fn() -> bool) -> anyhow::Result<()> {
    let joints = tile.paving_joints();
    let mut contacts = Vec::new();
    let corners: usize = mesh.materials.iter().filter(|r| r.family == MaterialFamily::Setts)
        .map(|r| r.vertices.len()).sum();
    // Bound optional contact work as a whole; never stop partway down a seam.
    if joints.len() <= 512 && (corners / 3).saturating_mul(joints.len()) <= 10_000_000 {
        contacts.try_reserve_exact(joints.len())?;
        contacts.extend(joints.iter().copied().map(Contact::new));
    }
    for range in &mesh.materials {
        if range.family != MaterialFamily::Setts {
            continue;
        }
        for tri in mesh.vertices[range.vertices.clone()].as_chunks_mut::<3>().0 {
            if cancel() {
                anyhow::bail!("street laying cancelled");
            }
            let [fallback, stamp] = tri[0].uv;
            let angle = if stamp < 0. {
                (-stamp - 1.).to_radians()
            } else {
                bond(fallback, fallback + std::f32::consts::FRAC_PI_2)
            };
            let edge = edging(tri, &contacts);
            for (p, value) in tri.iter_mut().zip(edge) {
                p.uv = [angle, value];
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn street_paving_frame_survives_triangle_cuts_and_edging_stops_at_the_end() {
    let tile: crate::TileMetadata = serde_json::from_value(serde_json::json!({
        "i": 0, "j": 0, "box": [0,0,20,20],
        "streetPaving":{"lay":[202],"joints":[[0,0,3,0]]},
        "roads":{"sett":[[[[0,0],[0,9],[9,9],[9,0]]]]}
    })).unwrap();
    let mut mesh = Mesh::default();
    for tri in [
        [[0.,0.,0.], [3.,0.,0.], [0.,0.,-1.]],
        [[0.,0.,-1.], [3.,0.,0.], [3.,0.,-1.]],
        [[7.,0.,0.], [8.,0.,0.], [8.,0.,-1.]],
    ] {
        mesh.triangle(tri,[1.;3]);
    }
    mesh.materials.push(crate::MaterialRange { vertices: 0..9, family: MaterialFamily::Setts });
    stamp(&mut mesh.vertices, tile.sett_lay(0));
    apply_family(&mut mesh, tile.r#box, Limits::default(), &||false, MaterialFamily::Setts).unwrap();
    across_streets(&mut mesh, &tile, &||false).unwrap();
    assert!(mesh.vertices.iter().all(|v| v.uv[0] == 202f32.to_radians()));
    assert_eq!(mesh.vertices[0].uv[1], 32.);
    assert_eq!(mesh.vertices[2].uv[1], 33.);
    assert_eq!(mesh.vertices[2].uv, mesh.vertices[3].uv);
    assert!(mesh.vertices[6..].iter().all(|v| v.uv[1] == 0.));
    assert!(across_streets(&mut mesh,&tile,&||true).is_err());
}

#[cfg(test)]
#[test]
fn a_paved_piece_keeps_one_bond_whichever_way_its_street_bends() {
    use std::f32::consts::PI;
    let mut arcs = 0;
    for degree in 0..180 {
        let piece = (degree as f32).to_radians();
        let bowed = bond(piece, 0.) >= PI;
        arcs += usize::from(bowed);
        for turn in [0f32, 1., 44., 90., 135., 179., 200., 269.] {
            let lay = bond(piece, turn.to_radians());
            // native_setts.wgsl tells the bond by this limit.
            assert_eq!(lay > 3.141, bowed);
            let off = (lay - turn.to_radians()).rem_euclid(PI);
            assert!(off.min(PI - off) < 1e-3, "{piece} {turn} {lay}");
        }
    }
    assert!((60..140).contains(&arcs), "{arcs}");
}
