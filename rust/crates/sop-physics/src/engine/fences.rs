//! Source fences.ts on the sole Rapier chassis. An isolated face range
//! owns each standing section. A break replaces only that group's contribution.
use super::{Body, Cooked, Error, Scene, TileId};
use rapier3d_f64::{
    math::Vector,
    parry::{query::contact, shape::TriMesh},
    prelude::{Collider, SharedShape},
};
use sop_core::{
    driving::Car,
    driving::motion::{Impact, ImpactKind},
};
use sop_world::mapped_fences::{Fall, Kind, MAX_SECTIONS, Section, Standing};

#[cfg(test)]
#[path = "fence_tests.rs"]
mod tests;

pub(super) const TAG: u128 = 0x46454e43455f5331_0000000000000000;
const LIMIT: usize = 16384;
type Key = (TileId, u16);
pub(super) const HISTORY_BYTES: usize = LIMIT * size_of::<Key>();
#[derive(Default)]
pub(super) struct History(Vec<Key>);

type Mask = [u64; MAX_SECTIONS / 64];
// The cooked BVH numbers faces after prior removals. Each bit covers one
// group of four triangles in that compacted order, never a Source ordinal.
const MAX_GROUPS: usize = MAX_SECTIONS * (sop_world::mapped_fences::HEDGE_FACES / 4);
type Candidates = [u64; MAX_GROUPS / 64];
fn marked(bits: &[u64], i: usize) -> bool {
    bits[i / 64] & (1 << (i % 64)) != 0
}
fn mark(bits: &mut [u64], i: usize) {
    bits[i / 64] |= 1 << (i % 64);
}

// A fresh cook still contains every face even when the presentation page
// has already replayed the falls. Live meshes omit previously broken spans.
fn remaining(
    mesh: &TriMesh,
    state: &Standing,
    skip: &Mask,
    fresh: bool,
) -> Result<Option<SharedShape>, Error> {
    let n = mesh.indices().len();
    let mut total = 0;
    let mut kept = 0;
    for (i, s) in state.sections().iter().enumerate() {
        if !fresh && state.fall(i).is_some() {
            continue;
        }
        total += s.collision_faces();
        if !marked(skip, i) {
            kept += s.collision_faces();
        }
    }
    if total != n || n > MAX_GROUPS * 4 {
        return Err(Error::ForeignSource);
    }
    if kept == 0 {
        return Ok(None);
    }
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    vertices
        .try_reserve_exact(mesh.vertices().len())
        .map_err(|_| Error::Limit)?;
    indices.try_reserve_exact(kept).map_err(|_| Error::Limit)?;
    vertices.extend_from_slice(mesh.vertices());
    let mut at = 0;
    for (i, s) in state.sections().iter().enumerate() {
        if !fresh && state.fall(i).is_some() {
            continue;
        }
        let end = at + s.collision_faces();
        if !marked(skip, i) {
            indices.extend_from_slice(&mesh.indices()[at..end]);
        }
        at = end;
    }
    let next = SharedShape::trimesh(vertices, indices).map_err(|_| Error::Backend)?;
    let bytes = |m| super::cook::retained_mesh_bytes(m).map_err(|_| Error::Limit);
    if bytes(next.as_trimesh().ok_or(Error::Backend)?)? > bytes(mesh)? {
        return Err(Error::Limit);
    }
    Ok(Some(next))
}
impl History {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn changed(&self, id: TileId) -> bool {
        self.0.binary_search_by_key(&id, |k| k.0).is_ok()
    }
    pub(super) fn restore(&self, mut cooked: Cooked) -> Result<Cooked, Error> {
        let id = cooked.tile;
        let begin = self.0.partition_point(|k| k.0 < id);
        let end = self.0.partition_point(|k| k.0 <= id);
        if begin == end {
            return Ok(cooked);
        }
        let state = cooked
            .world
            .fence_sections
            .get()
            .ok_or(Error::ForeignSource)?;
        let panel = cooked
            .colliders
            .iter_mut()
            .find(|c| c.user_data == TAG)
            .ok_or(Error::ForeignSource)?;
        let mesh = panel.shape().as_trimesh().ok_or(Error::ForeignSource)?;
        if mesh.indices().len()
            != state
                .sections()
                .iter()
                .map(Section::collision_faces)
                .sum::<usize>()
        {
            return Err(Error::ForeignSource);
        }
        let mut skip = [0; MAX_SECTIONS / 64];
        for &(_, i) in &self.0[begin..end] {
            if i as usize >= state.sections().len() {
                return Err(Error::ForeignSource);
            }
            mark(&mut skip, i as usize);
        }
        match remaining(mesh, state, &skip, true)? {
            Some(next) => panel.set_shape(next),
            None => panel.set_enabled(false),
        }
        for &(_, i) in &self.0[begin..end] {
            state
                .publish(i as usize, Fall::Positive)
                .map_err(|_| Error::ForeignSource)?;
        }
        Ok(cooked)
    }
    fn reserve(&mut self, n: usize) -> Result<(), Error> {
        if self.0.len() + n > LIMIT {
            return Err(Error::Limit);
        }
        if self.0.capacity() < self.0.len() + n {
            self.0
                .try_reserve_exact(LIMIT - self.0.len())
                .map_err(|_| Error::Limit)?;
            if self.0.capacity() > LIMIT {
                return Err(Error::Limit);
            }
        }
        Ok(())
    }
}

struct Touch {
    normal: Vector,
    point: Vector,
    speed: f64,
    kind: Kind,
}
impl Touch {
    fn new(
        s: &Section,
        point: Vector,
        normal: Vector,
        centre: Vector,
        v: Vector,
    ) -> Result<Option<Self>, Error> {
        let kind = s.source_kind().map_err(|_| Error::ForeignSource)?;
        let n = if kind == Kind::GuardRail {
            // A glancing scrape must not inherit a longitudinal end-cap normal.
            let [a, b, c, d] = s.endpoints.map(f64::from);
            let across = Vector::new(d - b, 0., c - a);
            if (centre - Vector::new(a, 0., -b)).dot(across) > 0. {
                -across
            } else {
                across
            }
        } else {
            Vector::new(normal.x, 0., normal.z)
        };
        let length = n.length();
        if length < 1e-8 {
            return Ok(None);
        }
        let normal = n / length;
        let speed = v.dot(normal);
        Ok((speed > 0.).then_some(Self {
            normal,
            point,
            speed,
            kind,
        }))
    }
    fn give(&self, through: &mut bool) -> Option<f64> {
        if self.kind == Kind::GuardRail && *through {
            return Some(0.);
        }
        let material = self.kind.material();
        if self.speed <= material.tough {
            return None;
        }
        *through |= self.kind == Kind::GuardRail;
        Some(material.give)
    }
}

fn impact_kind(kind: Kind) -> ImpactKind {
    match kind {
        Kind::GuardRail => ImpactKind::Rail,
        Kind::Hedge => ImpactKind::Hedge,
        Kind::Fence | Kind::Railing | Kind::Chain => ImpactKind::Fence,
    }
}

// Parry numbers the surviving triangles of the current mesh. Both restore()
// and break_fences() preserve section order, including the wider hedge spans.
// Resolve only a winning horizontal solver contact, without a second query.
pub(super) fn standing_material(state: &Standing, mut face: usize) -> Result<ImpactKind, Error> {
    for (ordinal, section) in state.sections().iter().enumerate() {
        if state.fall(ordinal).is_some() {
            continue;
        }
        let count = section.collision_faces();
        if face < count {
            return section
                .source_kind()
                .map(impact_kind)
                .map_err(|_| Error::ForeignSource);
        }
        face -= count;
    }
    Err(Error::ForeignSource)
}

// Mass belongs to the actual recipient.
#[derive(Copy, Clone)]
struct Blow {
    kind: ImpactKind,
    speed: f64,
    x: f64,
    y: f64,
}
#[derive(Default, Copy, Clone)]
pub(super) struct Blows {
    hit: Option<Blow>,
    damage: f64,
}
impl Blows {
    pub fn apply(self, car: &mut Car, other: Option<Impact>) -> Option<Impact> {
        car.damage += self.damage;
        self.hit
            .filter(|h| other.is_none_or(|o| h.speed > o.speed))
            .map(|h| Impact {
                speed: h.speed,
                x: h.x,
                y: h.y,
                kind: h.kind,
                mass: car.mass(),
            })
            .or(other)
    }
}

fn witness(
    c: &Collider,
    mesh: &TriMesh,
    j: usize,
    s: &Section,
    body: &Collider,
    centre: Vector,
    v: Vector,
) -> Result<Option<Touch>, Error> {
    let kind = s.source_kind().map_err(|_| Error::ForeignSource)?;
    // The hedge already includes the material radius. Applying it again
    // would break an intact hedge before the chassis reaches its leaves.
    let (reach, faces) = if kind == Kind::Hedge {
        (0., s.collision_faces())
    } else {
        (kind.material().radius, 2)
    };
    let mut closest = None;
    let mut dist = reach;
    // The two reverse faces of a flat panel are redundant for Parry.
    for index in j..j + faces {
        if let Some(hit) = contact(
            body.position(),
            body.shape(),
            c.position(),
            &mesh.triangle(index as u32),
            reach,
        )
        .map_err(|_| Error::BackendAt("fence contact"))?
            && hit.dist < dist
        {
            dist = hit.dist;
            closest = Touch::new(s, hit.point2, hit.normal1, centre, v)?;
        }
    }
    Ok(closest)
}

fn candidates(
    c: &Collider,
    mut area: rapier3d_f64::parry::bounding_volume::Aabb,
) -> Result<Option<Candidates>, Error> {
    let mesh = c.shape().as_trimesh().ok_or(Error::ForeignSource)?;
    if mesh.indices().len() > MAX_GROUPS * 4 || !mesh.indices().len().is_multiple_of(4) {
        return Err(Error::ForeignSource);
    }
    area.mins -= c.translation() + Vector::splat(0.4);
    area.maxs -= c.translation() - Vector::splat(0.4);
    let mut faces = mesh.bvh().intersect_aabb(&area);
    let Some(first) = faces.next() else {
        return Ok(None);
    };
    let mut bits = [0; MAX_GROUPS / 64];
    mark(&mut bits, first as usize / 4);
    for face in faces {
        mark(&mut bits, face as usize / 4);
    }
    Ok(Some(bits))
}

impl Scene {
    pub fn fallen_sections(&self) -> usize {
        self.fence_history.0.len()
    }

    /// Refresh a private placement copy before querying it. This never
    /// installs a collider or grants a render ticket. The caller still owns
    /// the cache generation check and must refresh again after a solve.
    pub fn refresh_placement_fences(
        &self,
        epoch: u64,
        tile: TileId,
        support: &sop_world::tile_job::SupportWorld,
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        let world = &support.world;
        let [home] = world.tiles.as_slice() else {
            return Err(Error::ForeignSource);
        };
        if !std::sync::Arc::ptr_eq(&self.map, &world.index)
            || TileId(home.metadata.i, home.metadata.j) != tile
        {
            return Err(Error::ForeignSource);
        }
        let state = world.fence_sections.get().ok_or(Error::ForeignSource)?;
        if let Some(chunk) = self.chunks.iter().find(|c| c.ticket.tile == tile) {
            let live = chunk
                .world
                .fence_sections
                .get()
                .ok_or(Error::ForeignSource)?;
            if chunk.digest != support.source_digest
                || std::sync::Arc::ptr_eq(live, state)
                || live.sections().len() != state.sections().len()
                || live.sections().iter().zip(state.sections()).any(|(a, b)| {
                    a.endpoints.map(f32::to_bits) != b.endpoints.map(f32::to_bits)
                        || a.ground.to_bits() != b.ground.to_bits()
                        || a.height.to_bits() != b.height.to_bits()
                        || a.kind != b.kind
                        || a.first != b.first
                })
            {
                return Err(Error::ForeignSource);
            }
        }
        let rows = &self.fence_history.0;
        let start = rows.partition_point(|k| k.0 < tile);
        let end = rows.partition_point(|k| k.0 <= tile);
        // Check the whole subset first. Equal counts can describe different
        // falls after a scene change. A foreign copy must stay untouched.
        let mut matched = 0;
        for &(_, ordinal) in &rows[start..end] {
            let i = usize::from(ordinal);
            if i >= state.sections().len() {
                return Err(Error::ForeignSource);
            }
            matched += usize::from(state.fall(i).is_some());
        }
        if matched != state.count() {
            return Err(Error::ForeignSource);
        }
        for &(_, ordinal) in &rows[start..end] {
            state
                .publish(usize::from(ordinal), Fall::Positive)
                .map_err(|_| Error::ForeignSource)?;
        }
        Ok(())
    }

    /// Non-physical resident pages can be streamed back before the next R1
    /// upgrade. Match the Source reload direction without touching a live shape.
    pub fn refresh_fence_page(
        &self,
        epoch: u64,
        bank: &sop_world::mapped_fences::Prepared,
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        let rows = &self.fence_history.0;
        if rows.is_empty() {
            return Ok(());
        }
        let start = rows.partition_point(|k| k.0 < bank.tile);
        let end = rows.partition_point(|k| k.0 <= bank.tile);
        if bank.standing.count() == end - start {
            return Ok(());
        }
        if !bank.is_live() || bank.standing.count() > end - start {
            return Err(Error::ForeignSource);
        }
        if self.chunks.iter().any(|c| {
            c.world
                .fence_sections
                .get()
                .is_some_and(|s| std::sync::Arc::ptr_eq(s, &bank.standing))
        }) {
            return Err(Error::ForeignSource);
        }
        for &(_, i) in &rows[start..end] {
            bank.standing
                .publish(i as usize, Fall::Positive)
                .map_err(|_| Error::ForeignSource)?;
        }
        Ok(())
    }

    pub(super) fn break_fences(&mut self, car: &mut Car, body: Body) -> Result<Blows, Error> {
        let mut blows = Blows::default();
        let world = &mut self.backend.world;
        let rb = world
            .bodies
            .get_mut(body.body)
            .ok_or(Error::ForeignSource)?;
        if !rb.is_dynamic() {
            return Err(Error::ForeignSource);
        }
        if rb.is_sleeping() || rb.linvel().length_squared() <= 1.5 * 1.5 {
            return Ok(blows);
        }
        let chassis = &world.colliders[body.collider];
        let area = chassis.compute_aabb();
        let mut changed = false;
        let mut through = false;
        for chunk in &self.chunks {
            let Some(state) = chunk.world.fence_sections.get() else {
                continue;
            };
            if state.count() == state.sections().len() {
                continue;
            }
            let handle = chunk.fence_handle.ok_or(Error::ForeignSource)?;
            let panel = &world.colliders[handle];
            let chassis = &world.colliders[body.collider];
            let Some(bits) = candidates(panel, area)? else {
                continue;
            };
            let mesh = panel.shape().as_trimesh().ok_or(Error::ForeignSource)?;
            let mut skip = [0; MAX_SECTIONS / 64];
            let mut negative = [0; MAX_SECTIONS / 64];
            let mut j = 0;
            let mut broken = 0;
            for (i, s) in state.sections().iter().enumerate() {
                if state.fall(i).is_some() {
                    continue;
                }
                let at = j;
                j += s.collision_faces();
                if j > mesh.indices().len() {
                    return Err(Error::ForeignSource);
                }
                if !(at / 4..j / 4).any(|group| marked(&bits, group)) {
                    continue;
                }
                let Some(t) = witness(panel, mesh, at, s, chassis, rb.translation(), rb.linvel())?
                else {
                    continue;
                };
                let Some(give) = t.give(&mut through) else {
                    continue;
                };
                if give > 0. {
                    let speed = t.speed * give;
                    let kind = impact_kind(t.kind);
                    let hit = Blow {
                        speed,
                        kind,
                        x: t.point.x,
                        y: -t.point.z,
                    };
                    blows.damage += give
                        * if kind == ImpactKind::Rail { 4. } else { 2. }
                        * super::r2::impact_scale(car);
                    car.knock_dent(hit.x, hit.y, hit.speed, None)
                        .map_err(|_| Error::Invalid)?;
                    if blows.hit.is_none_or(|old| old.speed < speed) {
                        blows.hit = Some(hit);
                    }
                    rb.apply_impulse(-t.normal * (speed * rb.mass()), true);
                }
                let v = rb.linvel();
                if s.fall([v.x, -v.z]) == Fall::Negative {
                    mark(&mut negative, i);
                }
                mark(&mut skip, i);
                broken += 1;
            }
            if j != mesh.indices().len() {
                return Err(Error::ForeignSource);
            }
            if broken == 0 {
                continue;
            }
            self.fence_history.reserve(broken)?;
            let next = remaining(mesh, state, &skip, false)?;
            let panel = &mut world.colliders[handle];
            match next {
                Some(next) => panel.set_shape(next),
                None => panel.set_enabled(false),
            }
            for i in 0..state.sections().len() {
                if state.fall(i).is_some() {
                    continue;
                }
                if marked(&skip, i) {
                    let key = (chunk.ticket.tile, i as u16);
                    let pos = self
                        .fence_history
                        .0
                        .binary_search(&key)
                        .err()
                        .ok_or(Error::ForeignSource)?;
                    self.fence_history.0.insert(pos, key);
                    if !state
                        .publish(
                            i,
                            if marked(&negative, i) {
                                Fall::Negative
                            } else {
                                Fall::Positive
                            },
                        )
                        .map_err(|_| Error::ForeignSource)?
                    {
                        return Err(Error::ForeignSource);
                    }
                }
            }
            changed = true;
        }
        if changed {
            self.backend.source_changed();
        }
        Ok(blows)
    }
}
