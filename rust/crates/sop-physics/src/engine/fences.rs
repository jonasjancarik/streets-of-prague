//! Source fences.ts on the sole Rapier chassis. An isolated four-face group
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
fn marked(bits: &Mask, i: usize) -> bool {
    bits[i / 64] & (1 << (i % 64)) != 0
}
fn mark(bits: &mut Mask, i: usize) {
    bits[i / 64] |= 1 << (i % 64);
}

/// Triangle indices remain in authenticated section order. Never weld or
/// recompute the vertices, even at a rolled or sloped end of a new opening.
fn remaining(mesh: &TriMesh, skip: &Mask) -> Result<Option<SharedShape>, Error> {
    let n = mesh.indices().len();
    if n > MAX_SECTIONS * 4 || !n.is_multiple_of(4) {
        return Err(Error::ForeignSource);
    }
    let kept = (0..n / 4).filter(|&j| !marked(skip, j)).count();
    if kept == 0 {
        return Ok(None);
    }
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    vertices
        .try_reserve_exact(mesh.vertices().len())
        .map_err(|_| Error::Limit)?;
    indices
        .try_reserve_exact(kept * 4)
        .map_err(|_| Error::Limit)?;
    vertices.extend_from_slice(mesh.vertices());
    for (j, panel) in mesh.indices().as_chunks::<4>().0.iter().enumerate() {
        if !marked(skip, j) {
            indices.extend_from_slice(panel);
        }
    }
    let next = SharedShape::trimesh(vertices, indices).map_err(|_| Error::Backend)?;
    let bytes = |m| super::cook::retained_mesh_bytes(m).map_err(|_| Error::Limit);
    if bytes(next.as_trimesh().ok_or(Error::Backend)?)? > bytes(mesh)? {
        return Err(Error::Limit);
    }
    Ok(Some(next))
}
impl History {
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
        if mesh.indices().len() != 4 * state.sections().len() {
            return Err(Error::ForeignSource);
        }
        let mut skip = [0; MAX_SECTIONS / 64];
        for &(_, i) in &self.0[begin..end] {
            if i as usize >= state.sections().len() {
                return Err(Error::ForeignSource);
            }
            mark(&mut skip, i as usize);
        }
        match remaining(mesh, &skip)? {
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
    let reach = s
        .source_kind()
        .map_err(|_| Error::ForeignSource)?
        .material()
        .radius;
    let mut closest = None;
    let mut dist = reach;
    // Both sides are present in the authenticated mesh. Parry's triangle
    // distance is two-sided, so only query the two distinct triangles.
    for index in j * 4..j * 4 + 2 {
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
    state: &Standing,
) -> Result<Option<Mask>, Error> {
    let mesh = c.shape().as_trimesh().ok_or(Error::ForeignSource)?;
    if mesh.indices().len() / 4 + state.count() != state.sections().len() {
        return Err(Error::ForeignSource);
    }
    area.mins -= c.translation() + Vector::splat(0.4);
    area.maxs -= c.translation() - Vector::splat(0.4);
    let mut bits = None;
    for face in mesh.bvh().intersect_aabb(&area) {
        mark(
            bits.get_or_insert([0; MAX_SECTIONS / 64]),
            face as usize / 4,
        );
    }
    Ok(bits)
}

impl Scene {
    pub fn fallen_sections(&self) -> usize {
        self.fence_history.0.len()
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
            let Some(bits) = candidates(panel, area, state)? else {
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
                j += 1;
                if !marked(&bits, at) {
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
                    let kind = match t.kind {
                        Kind::GuardRail => ImpactKind::Rail,
                        Kind::Hedge => ImpactKind::Hedge,
                        _ => ImpactKind::Fence,
                    };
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
                    mark(&mut negative, at);
                }
                mark(&mut skip, at);
                broken += 1;
            }
            if broken == 0 {
                continue;
            }
            self.fence_history.reserve(broken)?;
            let next = remaining(mesh, &skip)?;
            let panel = &mut world.colliders[handle];
            match next {
                Some(next) => panel.set_shape(next),
                None => panel.set_enabled(false),
            }
            let mut j = 0;
            for i in 0..state.sections().len() {
                if state.fall(i).is_some() {
                    continue;
                }
                if marked(&skip, j) {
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
                            if marked(&negative, j) {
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
                j += 1;
            }
            changed = true;
        }
        if changed {
            self.backend.source_changed();
        }
        Ok(blows)
    }
}
