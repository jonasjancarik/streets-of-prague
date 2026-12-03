//! Canonical mature broadleaf wood in the existing Scene. Static rest
//! geometry is an explicit native adaptation; no wind solver, falling or wood
//! destruction is implied. Unsupported Source kinds still hold.
use super::*;
use rapier3d_f64::{
    math::Vector,
    prelude::{Collider, ColliderBuilder, ColliderHandle},
};
use sop_world::models::standing_trees::PreparedTrees;
#[cfg(test)]
mod tests;

pub(super) const CAPACITY: usize = 2;
const VERTICES: usize = 45;
const TRIANGLES: usize = 64;
const SOURCE_RADIUS: f64 = 0.086;
const WOOD_COUNTS: [(usize, usize); 2] = [(840, 1080), (1140, 1456)];
fn wood_shape_bytes(kind: usize) -> usize {
    let (v, t) = WOOD_COUNTS[kind];
    v * 48 + t * 256 + 4096
}
/// A broad crown box includes empty space between branches. This narrow proof
/// uses only the actual shared canonical wood triangles and Source rest fit;
/// it never installs a fake crown or waives a genuine upper-wood intersection.
fn triangle_box(points: [DVec3; 3], body: Bounds) -> Result<bool, Error> {
    if points.iter().any(|p| !p.is_finite())
        || !body.min.is_finite()
        || !body.max.is_finite()
        || !body.min.cmple(body.max).all()
    {
        return Err(Error::Invalid);
    }
    let centre = (body.min + body.max) * 0.5;
    let half = (body.max - body.min) * 0.5;
    let p = points.map(|v| v - centre);
    let edges = [p[1] - p[0], p[2] - p[1], p[0] - p[2]];
    let mut axes = [DVec3::ZERO; 13];
    axes[..3].copy_from_slice(&[DVec3::X, DVec3::Y, DVec3::Z]);
    axes[3] = edges[0].cross(edges[1]);
    for (i, e) in edges.into_iter().enumerate() {
        for (j, a) in [DVec3::X, DVec3::Y, DVec3::Z].into_iter().enumerate() {
            axes[4 + i * 3 + j] = e.cross(a);
        }
    }
    for axis in axes {
        if !axis.is_finite() {
            return Err(Error::Invalid);
        }
        if axis.length_squared() <= f64::MIN_POSITIVE {
            continue;
        }
        let projections = p.map(|p| p.dot(axis));
        let lo = projections.into_iter().fold(f64::INFINITY, f64::min);
        let hi = projections.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let r = half.dot(axis.abs());
        if ![lo, hi, r].into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        let near = 16. * f64::EPSILON * (lo.abs() + hi.abs() + r + 1.);
        if lo > r + near || hi < -r - near {
            return Ok(false);
        }
    }
    Ok(true)
}
fn wood_point(
    v: sop_world::models::standing_trees::Vertex,
    m: &DMat4,
    stem: f64,
    rise: f64,
    outline: &[f32; 8],
) -> DVec3 {
    let fit = |y: f64| 0.2 - (0.2 - y) * rise;
    let p = DVec3::from_array(v.position.map(f64::from));
    let radius = p.x.hypot(p.z);
    let t = (-p.z).atan2(p.x) / (std::f64::consts::PI / 4.);
    let mut shape = 0.;
    for (k, value) in outline.iter().enumerate() {
        let d = t - k as f64 + 4.;
        let w = (1. - (d - (d / 8.).floor() * 8. - 4.).abs()).max(0.);
        shape += f64::from(*value) * w;
    }
    let f = ((radius - 0.15) / 0.35).clamp(0., 1.);
    let wide = 1. + (shape - 1.) * f * f * (3. - 2. * f);
    let y = if v.part[1] >= 0. {
        (-stem - 0.01) * (1. - f64::from(v.part[1])) + fit(-1.3) * f64::from(v.part[1])
    } else if p.y < 0.2 {
        fit(p.y)
    } else {
        p.y
    };
    m.transform_point3(DVec3::new(p.x * wide, y, p.z * wide))
}
#[allow(
    clippy::too_many_arguments,
    reason = "Actual canonical Source part, fit, outline and swept body remain explicit"
)]
fn upper_contact(
    source: &PreparedTrees,
    part: usize,
    matrix: [f32; 16],
    year: f32,
    outline: [f32; 8],
    body: Bounds,
    work: &mut usize,
) -> Result<bool, Error> {
    let m = DMat4::from_cols_array(&matrix.map(f64::from));
    let stem = (f64::from(year) / 4.).floor() / 128.;
    let top = ((stem + 0.52) * 0.17).max(2.2 / m.y_axis.y.max(0.1)) - stem;
    let rise = (0.2 - top) / 1.5;
    if !m.is_finite()
        || !stem.is_finite()
        || !rise.is_finite()
        || outline.iter().any(|v| !v.is_finite())
    {
        return Err(Error::Invalid);
    }
    let part = source.parts().get(part).ok_or(Error::Invalid)?;
    let end = part.first.checked_add(part.count).ok_or(Error::Limit)? as usize;
    for tri in source
        .indices()
        .get(part.first as usize..end)
        .ok_or(Error::Invalid)?
        .as_chunks::<3>()
        .0
    {
        *work += 1;
        if *work > 65536 {
            return Err(Error::Limit);
        }
        let v = tri.map(|i| source.vertices()[i as usize]);
        if !v.iter().all(|v| v.part[0] > 0.5) || !v.iter().any(|v| v.part[1] < 0.) {
            continue;
        }
        *work += 3;
        if *work > 65536 {
            return Err(Error::Limit);
        }
        if triangle_box(v.map(|v| wood_point(v, &m, stem, rise, &outline)), body)? {
            return Ok(true);
        }
    }
    Ok(false)
}
// Same conservative source-trimesh formula as cook.rs, including conversion.
pub(super) const SHAPE_BYTES: usize = 1140 * 48 + 1456 * 256 + 4096;
#[derive(Clone, Copy, Default)]
struct Vertex {
    position: [f64; 3],
    rise: f64,
}
struct Template {
    vertices: [Vertex; VERTICES],
    upper: Bounds,
    junction: u64,
}
impl Template {
    fn prepare(source: &PreparedTrees, part: usize) -> Result<Self, Error> {
        let part = source.parts().get(part).ok_or(Error::Invalid)?;
        let mut out = Self {
            vertices: [Vertex::default(); VERTICES],
            upper: Bounds {
                min: DVec3::splat(f64::INFINITY),
                max: DVec3::splat(f64::NEG_INFINITY),
            },
            junction: 0,
        };
        let (mut vertices, mut triangles) = (0, 0);
        let mut ids = [u32::MAX; VERTICES];
        let end = part.first.checked_add(part.count).ok_or(Error::Limit)? as usize;
        for tri in source
            .indices()
            .get(part.first as usize..end)
            .ok_or(Error::Invalid)?
            .as_chunks::<3>()
            .0
        {
            if !tri.iter().all(|i| {
                source
                    .vertices()
                    .get(*i as usize)
                    .is_some_and(|v| v.part[0] > 0.5 && v.part[1] >= 0.)
            }) {
                continue;
            }
            if triangles == TRIANGLES {
                return Err(Error::ForeignSource);
            }
            for &id in tri {
                if !ids[..vertices].contains(&id) {
                    if vertices == VERTICES {
                        return Err(Error::ForeignSource);
                    }
                    let v = source.vertices()[id as usize];
                    if v.position.iter().any(|v| !v.is_finite())
                        || !(0. ..=1.).contains(&v.part[1])
                        || f64::from(v.position[0]).hypot(f64::from(v.position[2])) > SOURCE_RADIUS
                    {
                        return Err(Error::ForeignSource);
                    }
                    ids[vertices] = id;
                    out.vertices[vertices] = Vertex {
                        position: v.position.map(f64::from),
                        rise: f64::from(v.part[1]),
                    };
                    vertices += 1;
                }
            }
            triangles += 1;
        }
        if vertices != VERTICES || triangles != TRIANGLES {
            return Err(Error::ForeignSource);
        }
        // Only a conservative refusal bound, not extra rigid geometry. Derive
        // it from actual canonical upper wood, not the leafy visual bounds.
        for tri in source.indices()[part.first as usize..end]
            .as_chunks::<3>()
            .0
        {
            let vertices = tri.map(|id| source.vertices()[id as usize]);
            if vertices.iter().all(|v| v.part[0] > 0.5) && vertices.iter().any(|v| v.part[1] < 0.) {
                for (&id, v) in tri.iter().zip(vertices) {
                    if v.part[1] >= 0. {
                        // Mixed junction triangles use the actual grown stem
                        // endpoint, not the crown's fit of its original Y.
                        let at = ids
                            .iter()
                            .position(|&i| i == id)
                            .ok_or(Error::ForeignSource)?;
                        out.junction |= 1 << at;
                    }
                    let p = DVec3::from_array(v.position.map(f64::from));
                    out.upper.min = out.upper.min.min(p);
                    out.upper.max = out.upper.max.max(p);
                }
            }
        }
        if !out.upper.min.is_finite() || !out.upper.max.is_finite() {
            return Err(Error::ForeignSource);
        }
        Ok(out)
    }
    fn upper_bounds(
        &self,
        matrix: [f32; 16],
        year: f32,
        outline: [f32; 8],
    ) -> Result<Bounds, Error> {
        let m = DMat4::from_cols_array(&matrix.map(f64::from));
        // Actual Source compose is XYZ Euler(0,yaw,0), never arbitrary tilt.
        if !m.is_finite()
            || m.y_axis.y <= 0.
            || m.x_axis.y != 0.
            || m.z_axis.y != 0.
            || m.y_axis.x != 0.
            || m.y_axis.z != 0.
            || !year.is_finite()
            || outline.iter().any(|v| !v.is_finite())
        {
            return Err(Error::ForeignSource);
        }
        let stem = (f64::from(year) / 4.).floor() / 128.;
        let top = ((stem + 0.52) * 0.17).max(2.2 / m.y_axis.y.max(0.1)) - stem;
        let scale = (0.2 - top) / 1.5;
        if !scale.is_finite() {
            return Err(Error::Invalid);
        }
        let fit = |y: f64| if y < 0.2 { 0.2 - (0.2 - y) * scale } else { y };
        let wide = outline
            .into_iter()
            .map(|v| f64::from(v).abs())
            .fold(1., f64::max);
        let min = self.upper.min;
        let max = self.upper.max;
        // Source permits a signed lower-crown fit. It is piecewise affine and
        // can reverse below TREE_FROM, so both endpoints AND the breakpoint
        // determine its Y interval. Both branch limits equal .2 because
        // .2-(.2-.2)*finite_scale=.2: Source fitting is continuous there.
        // Keep the same eight transformed corners.
        let ys = [fit(min.y), fit(max.y), fit(0.2_f64.clamp(min.y, max.y))];
        let y_min = ys.into_iter().fold(f64::INFINITY, f64::min);
        let y_max = ys.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let corners = [min.x * wide, max.x * wide].into_iter().flat_map(|x| {
            [y_min, y_max].into_iter().flat_map(move |y| {
                [min.z * wide, max.z * wide]
                    .into_iter()
                    .map(move |z| m.transform_point3(DVec3::new(x, y, z)))
            })
        });
        let mut junction_mask = self.junction;
        let junction = std::iter::from_fn(|| {
            if junction_mask == 0 {
                return None;
            }
            let i = junction_mask.trailing_zeros() as usize;
            junction_mask &= junction_mask - 1;
            let v = self.vertices[i];
            let y = (-stem - 0.01) * (1. - v.rise) + top * v.rise;
            Some(m.transform_point3(DVec3::new(v.position[0], y, v.position[2])))
        });
        Ok(Bounds::points(corners.chain(junction)))
    }
    fn positions(&self, matrix: [f32; 16], year: f32) -> Result<([DVec3; VERTICES], f64), Error> {
        let m = DMat4::from_cols_array(&matrix.map(f64::from));
        if !m.is_finite()
            || m.determinant() <= 0.
            || m.x_axis.w != 0.
            || m.y_axis.w != 0.
            || m.z_axis.w != 0.
            || m.w_axis.w != 1.
            || !year.is_finite()
            || year < 0.
        {
            return Err(Error::Invalid);
        }
        let unit = m.y_axis.truncate().length();
        if unit <= 0. {
            return Err(Error::Invalid);
        }
        let stem = (f64::from(year) / 4.).floor() / 128.;
        // Source streetTree crown_base/fit(-1.3). The canonical lower stem's
        // radius<.15 means Source outline fitting leaves its X/Z unchanged.
        let top = ((stem + 0.52) * 0.17).max(2.2 / unit.max(0.1)) - stem;
        let mut crown = f64::INFINITY;
        let positions = std::array::from_fn(|i| {
            let v = self.vertices[i];
            let y = (-stem - 0.01) * (1. - v.rise) + top * v.rise;
            let p = m.transform_point3(DVec3::new(v.position[0], y, v.position[2]));
            if v.rise == 1. {
                crown = crown.min(p.y);
            }
            p
        });
        if positions.iter().any(|p| !p.is_finite()) || !crown.is_finite() {
            return Err(Error::Invalid);
        }
        Ok((positions, crown))
    }
    fn cook(
        &self,
        source: &PreparedTrees,
        c: &Candidate,
        outline: [f32; 8],
    ) -> Result<Collider, Error> {
        // Validate the same actual source fit before the cold-only allocation.
        self.positions(c.matrix, c.year)?;
        let m = DMat4::from_cols_array(&c.matrix.map(f64::from));
        let stem = (f64::from(c.year) / 4.).floor() / 128.;
        let top = ((stem + 0.52) * 0.17).max(2.2 / m.y_axis.y.max(0.1)) - stem;
        let rise = (0.2 - top) / 1.5;
        // Keep the BVH near its genuine root; map coordinates are not rounded
        // through a render mesh and no reference height is subtracted again.
        let pivot = DVec3::new(f64::from(c.matrix[12]), 0., f64::from(c.matrix[14]));
        let mut vertices = Vec::new();
        vertices
            .try_reserve_exact(WOOD_COUNTS[c.kind].0)
            .map_err(|_| Error::Limit)?;
        let mut triangles = Vec::new();
        triangles
            .try_reserve_exact(WOOD_COUNTS[c.kind].1)
            .map_err(|_| Error::Limit)?;
        // A temporary source-index map belongs to the conservative converted
        // shape credit. No expanded tree geometry is retained in owner records.
        let mut ids = Vec::new();
        ids.try_reserve_exact(source.vertices().len())
            .map_err(|_| Error::Limit)?;
        ids.resize(source.vertices().len(), u32::MAX);
        let part = &source.parts()[c.kind + 4];
        for tri in source.indices()[part.first as usize..(part.first + part.count) as usize]
            .as_chunks::<3>()
            .0
        {
            if !tri
                .iter()
                .all(|&i| source.vertices()[i as usize].part[0] > 0.5)
            {
                continue;
            }
            if triangles.len() == WOOD_COUNTS[c.kind].1 {
                return Err(Error::ForeignSource);
            }
            let mut out = [0; 3];
            for (k, &id) in tri.iter().enumerate() {
                let at = &mut ids[id as usize];
                if *at == u32::MAX {
                    if vertices.len() == WOOD_COUNTS[c.kind].0 {
                        return Err(Error::ForeignSource);
                    }
                    let p = wood_point(source.vertices()[id as usize], &m, stem, rise, &outline)
                        - pivot;
                    if !p.is_finite() {
                        return Err(Error::Invalid);
                    }
                    *at = vertices.len() as u32;
                    vertices.push(Vector::from_array(p.to_array()));
                }
                out[k] = *at;
            }
            triangles.push(out);
        }
        if (vertices.len(), triangles.len()) != WOOD_COUNTS[c.kind] {
            return Err(Error::ForeignSource);
        }
        Ok(ColliderBuilder::trimesh(vertices, triangles)
            .map_err(|_| Error::Invalid)?
            .translation(Vector::from_array(pivot.to_array()))
            .friction(0.7)
            .restitution(0.)
            .build())
    }
}
#[derive(Clone, Copy)]
struct Bounds {
    min: DVec3,
    max: DVec3,
}
impl Bounds {
    fn points(points: impl IntoIterator<Item = DVec3>) -> Self {
        let mut out = Self {
            min: DVec3::splat(f64::INFINITY),
            max: DVec3::splat(f64::NEG_INFINITY),
        };
        for p in points {
            out.min = out.min.min(p);
            out.max = out.max.max(p);
        }
        out
    }
    fn expand(self, r: f64) -> Self {
        Self {
            min: self.min - DVec3::splat(r),
            max: self.max + DVec3::splat(r),
        }
    }
    fn overlaps(self, b: Self) -> bool {
        self.min.cmple(b.max).all() && b.min.cmple(self.max).all()
    }
    fn horizontal(self, x: f64, z: f64, r: f64) -> bool {
        x + r >= self.min.x && x - r <= self.max.x && z + r >= self.min.z && z - r <= self.max.z
    }
}
#[derive(Clone, Copy)]
struct Candidate {
    chunk: usize,
    ticket: Ticket,
    ordinal: usize,
    matrix: [f32; 16],
    year: f32,
    kind: usize,
}
struct Installed {
    ticket: Ticket,
    world: Arc<World>,
    ordinal: usize,
    matrix: [f32; 16],
    year: f32,
    digest: [u8; 32],
    kind: usize,
    collider: ColliderHandle,
}
impl Installed {
    fn matches(&self, c: &Candidate, chunks: &[Chunk]) -> bool {
        self.ticket == c.ticket
            && self.ordinal == c.ordinal
            && Arc::ptr_eq(&self.world, &chunks[c.chunk].world)
    }
    fn check(&self, world: &World) -> bool {
        world.standing.as_ref().is_some_and(|s| {
            let t = &s.instances;
            let broadleaf = t.count().saturating_sub(t.big + t.shrubs + t.conifers);
            let crown = DVec3::new(
                f64::from(self.matrix[0]),
                f64::from(self.matrix[1]),
                f64::from(self.matrix[2]),
            )
            .length();
            let same_kind = if self.kind == 0 {
                self.ordinal < broadleaf && crown > 3.2
            } else {
                self.ordinal >= broadleaf && self.ordinal < broadleaf + t.big
            };
            same_kind
                && s.instances.matrices.get(self.ordinal) == Some(&self.matrix)
                && self.world.standing.as_ref().is_some_and(|old| {
                    old.instances.outlines.get(self.ordinal)
                        == s.instances.outlines.get(self.ordinal)
                })
                && s.instances
                    .yearly
                    .get(self.ordinal)
                    .is_some_and(|y| y.to_bits() == self.year.to_bits())
        })
    }
}
#[derive(Clone, Copy, serde::Serialize)]
pub(super) struct Contact {
    epoch: u64,
    ticket: Ticket,
    ordinal: usize,
    sequence: u64,
    point: [f64; 3],
    normal: [f64; 3],
    impulse: [f64; 3],
    closing_speed: f64,
    source_digest: [u8; 32],
    damage: f64,
}
pub(super) struct Trunks {
    source: Arc<PreparedTrees>,
    templates: [Template; 2],
    slots: [Option<Installed>; CAPACITY],
    contacts: [Option<Contact>; CAPACITY],
    last_wall: Option<Contact>,
    pub(super) wait: Option<&'static str>,
    installed: u64,
    retired: u64,
    solved: u64,
}
impl Trunks {
    fn prepare(source: &Arc<PreparedTrees>) -> Result<Box<Self>, Error> {
        Ok(Box::new(Self {
            source: source.clone(),
            templates: [Template::prepare(source, 4)?, Template::prepare(source, 5)?],
            slots: std::array::from_fn(|_| None),
            contacts: [None; CAPACITY],
            last_wall: None,
            wait: None,
            installed: 0,
            retired: 0,
            solved: 0,
        }))
    }
    pub(super) fn records_bytes() -> usize {
        std::mem::size_of::<Self>()
    }
    pub(super) fn count(&self) -> usize {
        self.slots.iter().flatten().count()
    }
    pub(super) fn bytes(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .map(|s| wood_shape_bytes(s.kind))
            .sum()
    }
    pub(super) fn handles(&self) -> [Option<ColliderHandle>; CAPACITY] {
        std::array::from_fn(|i| self.slots[i].as_ref().map(|s| s.collider))
    }
    pub(super) fn begin(&mut self) {
        self.contacts = [None; CAPACITY];
    }
    pub(super) fn finish(
        &mut self,
        wall: Option<sop_core::driving::motion::Impact>,
        driven: bool,
        damage: f64,
    ) {
        // Exactly the candidate returned through existing CoreImpacts, retained
        // for inspection across renderer-only captures. Audio cooldown/output
        // remains the genuine Main audio consumer, not this receipt.
        if driven
            && let Some(wall) = wall
            && let Some(contact) = self.contacts.iter().flatten().find(|c| {
                c.closing_speed == wall.speed && c.point[0] == wall.x && -c.point[2] == wall.y
            })
        {
            let mut contact = *contact;
            contact.damage = damage;
            if self
                .last_wall
                .is_none_or(|old| contact.closing_speed > old.closing_speed)
            {
                self.last_wall = Some(contact);
            }
        }
    }
    pub(super) fn contact(
        &mut self,
        stamp: (u64, u64),
        handle: ColliderHandle,
        point: [f64; 3],
        normal: [f64; 3],
        impulse: [f64; 3],
        speed: f64,
    ) {
        if let Some(i) = self
            .slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.collider == handle))
        {
            let s = self.slots[i].as_ref().unwrap();
            if self.contacts[i].is_none_or(|c| speed > c.closing_speed) {
                self.solved += u64::from(self.contacts[i].is_none());
                self.contacts[i] = Some(Contact {
                    epoch: stamp.0,
                    ticket: s.ticket,
                    ordinal: s.ordinal,
                    sequence: stamp.1,
                    point,
                    normal,
                    impulse,
                    closing_speed: speed,
                    source_digest: s.digest,
                    damage: 0.,
                });
            }
        }
    }
    pub(super) fn check_replace(&self, ticket: Ticket, world: &World) -> Result<(), Error> {
        if self
            .slots
            .iter()
            .flatten()
            .any(|s| s.ticket == ticket && !s.check(world))
        {
            return Err(Error::ForeignSource);
        }
        Ok(())
    }
    pub(super) fn replace(&mut self, old: Ticket, new: Ticket, world: &Arc<World>) {
        for s in self.slots.iter_mut().flatten().filter(|s| s.ticket == old) {
            s.ticket = new;
            s.world = world.clone();
        }
        self.contacts = [None; CAPACITY];
        self.last_wall = None;
    }
    pub(super) fn pins(&self, map: &MapIndex) -> impl Iterator<Item = pins::Footprint> + '_ {
        let tile = map.tile;
        let origin = map.origin;
        let size = map.size;
        self.slots.iter().flatten().map(move |s| {
            let i = f64::from(s.ticket.tile.0) * tile;
            let j = f64::from(s.ticket.tile.1) * tile;
            let x = (i + (size[0] - i).min(tile) / 2.) - origin[0];
            let y = (j + (size[1] - j).min(tile) / 2.) - origin[1];
            pins::Footprint {
                bounds: [x, y, x, y],
            }
        })
    }
    pub(super) fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"canonical_mature_broadleaf_wood","capacity":CAPACITY,"shape_bytes":self.bytes(),"shape_bytes_per_tree_max":SHAPE_BYTES,"records_bytes":Self::records_bytes(),
            "shared_model_bytes":self.source.retained_bytes(),"shared_model_counted_by":"App.standing_source","wait":self.wait,
            "installed":self.installed,"retired":self.retired,"solved":self.solved,"contacts":self.contacts,"last_wall":self.last_wall,
            "receipt":"selected_solver_point_normal_impulse; existing max Wall notification",
            "active":self.slots.iter().flatten().map(|s|serde_json::json!({"ticket":s.ticket,"ordinal":s.ordinal,"root":[s.matrix[12],s.matrix[13],-s.matrix[14]],"yearly":s.year,"shape_bytes":wood_shape_bytes(s.kind)})).collect::<Vec<_>>(),
            "wind_deformation":false,"upper_wood":true,"falling":false,"destruction":false})
    }
}
impl Scene {
    pub fn r2_trunks_active(&self) -> bool {
        self.trunks.as_ref().is_some_and(|t| t.count() > 0)
    }
    pub fn r2_trunk_status(&self) -> serde_json::Value {
        self.trunks
            .as_ref()
            .map_or(serde_json::Value::Null, |t| t.status())
    }
    /// Cold actual-model admission before the one Game/Scene tick. Nothing here
    /// steps, ages, creates actors, moves source instances or changes the grid.
    pub fn prepare_r2_trunks(
        &mut self,
        epoch: u64,
        source: Option<&Arc<PreparedTrees>>,
        car: &sop_core::driving::Car,
        matrix: [[f64; 4]; 4],
        input: &actors::Inputs,
    ) -> Result<Option<(TileId, usize)>, Error> {
        self.prepare_r2_trunks_pair(epoch, source, car, matrix, input, None)
    }
    pub fn prepare_r2_trunks_pair(&mut self,epoch:u64,source:Option<&Arc<PreparedTrees>>,
        car:&sop_core::driving::Car,matrix:[[f64;4];4],input:&actors::Inputs,
        owned:Option<(&sop_core::driving::Car,[[f64;4];4])>,
    )->Result<Option<(TileId,usize)>,Error>{
        self.prepare_r2_trunks_ridden(epoch,source,car,matrix,input,owned,&std::array::from_fn(|_|None))
    }
    #[allow(clippy::too_many_arguments,reason="Explicit same-Scene source owners, immutable preflight and borrowed full-ID roster")]
    pub fn prepare_r2_trunks_ridden(&mut self,epoch:u64,source:Option<&Arc<PreparedTrees>>,
        car:&sop_core::driving::Car,matrix:[[f64;4];4],input:&actors::Inputs,
        owned:Option<(&sop_core::driving::Car,[[f64;4];4])>,ridden:&super::ridden::PreparedInputs<'_>,
    )->Result<Option<(TileId,usize)>,Error>{
        self.prepare_r2_trunks_original(epoch,source,Some((car,matrix)),input,owned,ridden)
    }
    pub fn prepare_r2_trunks_original(&mut self,epoch:u64,source:Option<&Arc<PreparedTrees>>,original:Option<(&sop_core::driving::Car,[[f64;4];4])>,input:&actors::Inputs,owned:Option<(&sop_core::driving::Car,[[f64;4];4])>,ridden:&super::ridden::PreparedInputs<'_>)->Result<Option<(TileId,usize)>,Error>{
        self.check_epoch(epoch)?;
        if let Some((_,matrix))=original{RigidPose::from_matrix(matrix)?;}
        if self.r2.as_ref().is_some_and(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        let Some(source) = source else {
            if let Some((car,matrix))=original&&let Some(hit)=self.r2_standing_contact(car,matrix,input)?{return Ok(Some(hit));}
            if let Some((c,m))=owned&&let Some(hit)=self.r2_standing_contact(c,m,input)?{return Ok(Some(hit));}
            for p in ridden.iter().flatten(){if let Some(hit)=self.r2_standing_contact(&p.vehicle.car,p.matrix,input)?{return Ok(Some(hit));}}
            return Ok(None);
        };
        if self
            .trunks
            .as_ref()
            .is_some_and(|t| !Arc::ptr_eq(&t.source, source))
        {
            return Err(Error::ForeignSource);
        }
        if self
            .status()
            .owned_bytes
            .checked_add(if self.trunks.is_none() {
                Trunks::records_bytes()
            } else {
                0
            })
            .is_none_or(|n| n > super::OWNER_RECORD_BYTES)
        {
            return Err(Error::Limit);
        }
        let mut cold = if self.trunks.is_none() {
            Some(Trunks::prepare(source)?)
        } else {
            None
        };
        let bank = self.trunks.as_ref().or(cold.as_ref()).unwrap();
        let peer=input.iter().map(|p|DVec3::from_array(p.velocity).length()).fold(0.,f64::max);
        let primary_speed=original.map_or_else(||owned.map_or(0.,|(c,_)|c.speed()).max(ridden.iter().flatten().map(|p|p.vehicle.car.speed()).fold(0.,f64::max)),|(c,_)|c.speed());
        let mut bodies=[None;34+super::ridden::CAPACITY];
        if let Some((car,matrix))=original{
            let d=car.dimensions();let m=DMat4::from_cols_array_2d(&matrix);
            let spin=car.external_motion.map_or(car.w.abs(),|v|DVec3::from_array(v.angular_velocity).length());
            let accel=car.four_wheel().ok_or(Error::Invalid)?.physical_spec.accel.abs();
            let margin=(car.speed()+2.5*peer+spin*d.length)*DT+2.*accel*DT*DT+0.05;
            if !margin.is_finite()||margin>5.{return Err(Error::Limit);}
            bodies[0]=Some(Bounds::points([-d.length/2.,d.length/2.].into_iter().flat_map(|x|[0.,d.height].into_iter().flat_map(move|y|[-d.width/2.,d.width/2.].into_iter().map(move|z|m.transform_point3(DVec3::new(x,y,z)))))).expand(margin));
        }
        if let Some((c,matrix))=owned{
            let d=c.dimensions();let m=DMat4::from_cols_array_2d(&matrix);
            let spin=c.external_motion.map_or(c.w.abs(),|v|DVec3::from_array(v.angular_velocity).length());
            let accel=match c.kind(){sop_core::driving::VehicleKind::FourWheel(_)=>c.four_wheel().ok_or(Error::Invalid)?.physical_spec.accel,sop_core::driving::VehicleKind::TwoWheel(k)=>sop_core::two_wheel::profile(k).spec().accel}.abs();
            let extra=(c.speed()+2.5*peer+spin*d.length)*DT+2.*accel*DT*DT+0.05;
            if !extra.is_finite()||extra>5.{return Err(Error::Limit);}
            bodies[1]=Some(Bounds::points([-d.length/2.,d.length/2.].into_iter().flat_map(|x|{
                [0.,d.height].into_iter().flat_map(move|y|[-d.width/2.,d.width/2.].into_iter().map(move|z|m.transform_point3(DVec3::new(x,y,z))))
            })).expand(extra));
        }
        let mut next=if owned.is_some(){2}else{1};
        for p in ridden.iter().flatten(){
            let c=&p.vehicle.car;let d=c.dimensions();let m=DMat4::from_cols_array_2d(&p.matrix);
            RigidPose::from_matrix(p.matrix)?;
            let spin=c.external_motion.map_or(c.w.abs(),|v|DVec3::from_array(v.angular_velocity).length());
            if !super::ridden::admitted(c){return Err(Error::ForeignSource);}
            let accel=match c.kind(){sop_core::driving::VehicleKind::FourWheel(_)=>c.four_wheel().ok_or(Error::Invalid)?.physical_spec.accel,sop_core::driving::VehicleKind::TwoWheel(k)=>sop_core::two_wheel::profile(k).spec().accel}.abs();
            let extra=(c.speed()+2.5*peer+spin*d.length)*DT+2.*accel*DT*DT+0.05;
            if !extra.is_finite()||extra>5.{return Err(Error::Limit);}
            bodies[next]=Some(Bounds::points([-d.length/2.,d.length/2.].into_iter().flat_map(|x|{
                [0.,d.height].into_iter().flat_map(move|y|[-d.width/2.,d.width/2.].into_iter().map(move|z|m.transform_point3(DVec3::new(x,y,z))))
            })).expand(extra));next+=1;
        }
        for (n, p) in (next..).zip(self.props.iter().filter(|p| p.detached)) {
            if n == bodies.len() {
                return Err(Error::Limit);
            }
            let c = &self.backend.world.colliders[p.body.collider];
            let at = *self.backend.world.bodies[p.body.body].position()
                * *c.position_wrt_parent().ok_or(Error::Backend)?;
            let aabb = c.shape().compute_aabb(&at);
            let velocity = DVec3::from_array(self.backend.velocity(p.body)).length();
            let omega = DVec3::from_array(self.backend.angular_velocity(p.body)).length();
            let extra = (velocity + omega * 2. + primary_speed * 2.5) * DT + 0.25;
            if !extra.is_finite() || extra > 5. {
                return Err(Error::Limit);
            }
            bodies[n] = Some(
                Bounds {
                    min: DVec3::from_array(aabb.mins.to_array()),
                    max: DVec3::from_array(aabb.maxs.to_array()),
                }
                .expand(extra),
            );
        }
        let mut selected: [Option<Candidate>; CAPACITY] = [None; CAPACITY];
        let (mut count, mut work) = (0, 0);
        let mut hold = None;
        'chunks: for (ci, chunk) in self.chunks.iter().enumerate() {
            if chunk.world.standing_request == sop_world::standing_trees::Request::Unrequested {
                continue;
            }
            let standing = chunk
                .world
                .standing
                .as_ref()
                .ok_or(Error::Support(chunk.ticket.tile))?;
            let trees = &standing.instances;
            let broadleaf = trees
                .count()
                .checked_sub(trees.big + trees.shrubs + trees.conifers)
                .ok_or(Error::Invalid)?;
            for (i, &matrix) in trees.matrices.iter().enumerate() {
                work += 1;
                if work > 65536 {
                    return Err(Error::Limit);
                }
                let x = f64::from(matrix[12]);
                let z = f64::from(matrix[14]);
                let crown = DVec3::new(
                    f64::from(matrix[0]),
                    f64::from(matrix[1]),
                    f64::from(matrix[2]),
                )
                .length();
                let other = DVec3::new(
                    f64::from(matrix[8]),
                    f64::from(matrix[9]),
                    f64::from(matrix[10]),
                )
                .length();
                let radius = (0.35 + 0.06 * crown).max(SOURCE_RADIUS * (crown + other));
                let kind = usize::from(i >= broadleaf);
                let mature = i < broadleaf + trees.big && (i >= broadleaf || crown > 3.2);
                let mut needed = false;
                if mature {
                    work += 8 + bank.templates[kind].junction.count_ones() as usize;
                    if work > 65536 {
                        return Err(Error::Limit);
                    }
                    let upper = bank.templates[kind].upper_bounds(
                        matrix,
                        *trees.yearly.get(i).ok_or(Error::Invalid)?,
                        *trees.outlines.get(i).ok_or(Error::Invalid)?,
                    )?;
                    for body in bodies.iter().flatten() {
                        work += 1;
                        if work > 65536 {
                            return Err(Error::Limit);
                        }
                        if body.overlaps(upper.expand(0.05))
                            && upper_contact(
                                source,
                                kind + 4,
                                matrix,
                                *trees.yearly.get(i).ok_or(Error::Invalid)?,
                                *trees.outlines.get(i).ok_or(Error::Invalid)?,
                                body.expand(0.05),
                                &mut work,
                            )?
                        {
                            needed = true;
                            break;
                        }
                    }
                }
                let mut near = false;
                for body in bodies.iter().flatten() {
                    work += 1;
                    if work > 65536 {
                        return Err(Error::Limit);
                    }
                    if body.horizontal(x, z, radius) {
                        near = true;
                        break;
                    }
                }
                if !near && !needed {
                    continue;
                }
                if i >= broadleaf + trees.big || i < broadleaf && crown <= 3.2 {
                    hold = Some(((chunk.ticket.tile, i), "unsupported_source_kind_or_falling"));
                    break 'chunks;
                }
                let year = *trees.yearly.get(i).ok_or(Error::Invalid)?;
                work += VERTICES;
                if work > 65536 {
                    return Err(Error::Limit);
                }
                let (points, _) = bank.templates[kind].positions(matrix, year)?;
                let bounds = Bounds::points(points);
                let relevant = bodies
                    .iter()
                    .flatten()
                    .filter(|b| b.horizontal(x, z, radius) && b.max.y >= bounds.min.y);
                for body in relevant {
                    work += 1;
                    if work > 65536 {
                        return Err(Error::Limit);
                    }
                    // Actual upper wood joins this SAME full-wood collider;
                    // height alone cannot make empty crown space solid.
                    needed |= body.overlaps(bounds.expand(0.05));
                }
                if !needed {
                    continue;
                }
                if count == CAPACITY {
                    hold = Some(((chunk.ticket.tile, i), "required_trunk_capacity"));
                    break 'chunks;
                }
                selected[count] = Some(Candidate {
                    chunk: ci,
                    ticket: chunk.ticket,
                    ordinal: i,
                    matrix,
                    year,
                    kind,
                });
                count += 1;
            }
        }
        if let Some((key, why)) = hold {
            if self.trunks.is_none() {
                self.trunks = cold.take();
            }
            self.trunks.as_mut().unwrap().wait = Some(why);
            return Ok(Some(key));
        }
        let needed = selected.iter().flatten().count();
        let primitive = if self.r2.is_some() {
            0
        } else {
            r2::SHAPE_CAPACITY_BYTES
        };
        let current = self.status().shape_reservation_bytes;
        let old_bytes = self.trunks.as_ref().map_or(0, |t| t.bytes());
        let candidate_bytes = selected
            .iter()
            .flatten()
            .map(|c| wood_shape_bytes(c.kind))
            .sum::<usize>();
        let new_bytes = selected
            .iter()
            .flatten()
            .filter(|c| {
                !bank
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.matches(c, &self.chunks))
            })
            .map(|c| wood_shape_bytes(c.kind))
            .sum::<usize>();
        let cold_work = selected
            .iter()
            .flatten()
            .filter(|c| {
                !bank
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.matches(c, &self.chunks))
            })
            .map(|c| {
                source.vertices().len()
                    + VERTICES
                    + source.parts()[c.kind + 4].count as usize / 3
                    + WOOD_COUNTS[c.kind].0
            })
            .sum::<usize>();
        let shape = current
            .checked_sub(old_bytes)
            .and_then(|b| b.checked_add(primitive))
            .and_then(|b| b.checked_add(candidate_bytes))
            .ok_or(Error::Limit)?;
        let colliders = self.chunks.iter().map(|c| c.colliders.len()).sum::<usize>() + needed + self.doorsteps.as_ref().map_or(0,|s|s.count())+self.benches.as_ref().map_or(0,|b|b.count());
        let peak = current
            .checked_add(primitive)
            .and_then(|b| b.checked_add(new_bytes))
            .ok_or(Error::Limit)?;
        let work_hold = work.checked_add(cold_work).is_none_or(|n| n > 65536);
        if work_hold
            || shape > self.limits.shape_bytes
            || peak > self.limits.shape_bytes
            || colliders > self.limits.colliders
        {
            if self.trunks.is_none() {
                self.trunks = cold.take();
            }
            self.trunks.as_mut().unwrap().wait = Some(if work_hold {
                "canonical_wood_cook_work_capacity"
            } else {
                "scene_trunk_shape_capacity"
            });
            return Ok(selected
                .iter()
                .flatten()
                .next()
                .map(|c| (c.ticket.tile, c.ordinal)));
        }
        if self.trunks.is_none() {
            self.trunks = cold.take();
        }
        let bank = self.trunks.as_mut().unwrap();
        bank.wait = None;
        let mut cooked: [Option<(Candidate, Collider)>; CAPACITY] = [None, None];
        // Cook the COMPLETE replacement before mutating any installed body.
        // No callback/tick can interleave with this bounded cold transaction.
        for (c, output) in selected
            .iter()
            .flatten()
            .filter(|c| {
                !bank
                    .slots
                    .iter()
                    .flatten()
                    .any(|s| s.matches(c, &self.chunks))
            })
            .zip(&mut cooked)
        {
            let standing = self.chunks[c.chunk]
                .world
                .standing
                .as_ref()
                .ok_or(Error::Invalid)?;
            *output = Some((
                *c,
                bank.templates[c.kind].cook(
                    source,
                    c,
                    *standing
                        .instances
                        .outlines
                        .get(c.ordinal)
                        .ok_or(Error::Invalid)?,
                )?,
            ));
        }
        // Independent cold retirement only for shapes proven clear of every
        // current/swept Hatch and detached/sleeping prop above. Their old source
        // pins remain charged until the normal pin transaction below.
        for slot in &mut bank.slots {
            if slot.as_ref().is_some_and(|s| {
                !selected
                    .iter()
                    .flatten()
                    .any(|c| s.matches(c, &self.chunks))
            }) {
                self.backend.remove_static(slot.take().unwrap().collider);
                bank.retired += 1;
            }
        }
        for (c, collider) in cooked.into_iter().flatten() {
            let handle = self.backend.insert_static(collider);
            let aabb = self.backend.world.colliders[handle].compute_aabb();
            self.backend.world.broad_phase.set_aabb(
                &self.backend.world.integration_parameters,
                handle,
                aabb,
            );
            let slot = bank
                .slots
                .iter_mut()
                .find(|s| s.is_none())
                .ok_or(Error::Backend)?;
            *slot = Some(Installed {
                ticket: c.ticket,
                world: self.chunks[c.chunk].world.clone(),
                ordinal: c.ordinal,
                matrix: c.matrix,
                year: c.year,
                digest: self.chunks[c.chunk].digest,
                kind: c.kind,
                collider: handle,
            });
            bank.installed += 1;
        }
        Ok(None)
    }
}
