//! Source traction posts and their SAME32-prop rigid handoff. No legacy mover.
use super::*;
use rapier3d_f64::{
    math::{Pose as RigidTransform, Rotation, Vector},
    prelude::*,
};
use sop_world::native_wire_poles::{LiveSource, Pole};
use std::{mem::size_of, sync::Weak};
/// (detached, actual rigid delta, sleeping).
pub type PoleState = (bool, [[f64; 4]; 4], bool);
pub const CAPACITY: usize = sop_world::native_wire_poles::ACTORS;
pub const MASS: f64 = sop_world::native_wire_poles::MASS;
pub const TOUGH: f64 = sop_world::native_wire_poles::TOUGH;
pub const GIVE: f64 = sop_world::native_wire_poles::GIVE;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Detachment,
    Contact,
    Landing,
}
pub struct Knock {
    source: Weak<Pole>,
    pub kind: Kind,
    pub speed: f64,
    pub mass: f64,
    pub point: [f64; 3],
    pub by: Option<sop_core::city_identity::CityActorId>,
}
impl Knock {
    pub fn source(&self) -> Option<Arc<Pole>> {
        self.source.upgrade()
    }
}
pub struct Batch {
    sequence: Option<u64>,
    records: [Option<Knock>; CAPACITY],
}
impl Default for Batch {
    fn default() -> Self {
        Self {
            sequence: None,
            records: std::array::from_fn(|_| None),
        }
    }
}
impl Batch {
    pub(super) fn take_landing(&mut self, prop: &Prop) -> Option<Knock> {
        let PropSource::Pole(source, _) = &prop.source else { return None };
        self.records.iter_mut().find(|r| r.as_ref().is_some_and(|k|
            k.kind == Kind::Landing && k.source.ptr_eq(source)
        ))?.take()
    }
    pub fn sequence(&self) -> Option<u64> {
        self.sequence
    }
    pub fn records(&self) -> impl Iterator<Item = &Knock> {
        self.records.iter().flatten()
    }
    fn emit(
        &mut self,
        prop: &Prop,
        kind: Kind,
        speed: f64,
        mass: f64,
        point: [f64; 3],
        by: Option<sop_core::city_identity::CityActorId>,
    ) -> Result<(), Error> {
        let PropSource::Pole(source, _) = &prop.source else {
            return Err(Error::ForeignSource);
        };
        if source.strong_count() == 0
            || !speed.is_finite()
            || speed < 0.
            || !mass.is_finite()
            || mass <= 0.
            || !point.into_iter().all(f64::is_finite)
        {
            return Err(Error::Invalid);
        }
        if let Some(old) = self
            .records
            .iter_mut()
            .flatten()
            .find(|r| r.source.ptr_eq(source))
        {
            if speed > old.speed {
                old.kind = kind;
                old.speed = speed;
                old.mass = mass;
                old.point = point;
                old.by = by;
            }
            return Ok(());
        }
        *self
            .records
            .iter_mut()
            .find(|r| r.is_none())
            .ok_or(Error::Limit)? = Some(Knock {
            source: source.clone(),
            kind,
            speed,
            mass,
            point,
            by,
        });
        Ok(())
    }
}
pub(super) fn of(prop: &Prop) -> Option<Arc<Pole>> {
    match &prop.source {
        PropSource::Pole(w, _) => w.upgrade(),
        _ => None,
    }
}
pub struct Work<'a> {
    cache: &'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
    _scope: &'a sop_world::streaming::TemporaryCpu,
    scratch: &'a sop_world::streaming::TemporaryCpu,
}
impl<'a> Work<'a> {
    pub fn prepare(
        cache: &'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
        scope: &'a sop_world::streaming::TemporaryCpu,
        scratch: &'a sop_world::streaming::TemporaryCpu,
    ) -> Result<Self, Error> {
        if !cache.owns_temporary_cpu(scope)
            || !cache.owns_temporary_cpu(scratch)
            || std::ptr::eq(scope, scratch)
        {
            return Err(Error::ForeignSource);
        }
        Ok(Self {
            cache,
            _scope: scope,
            scratch,
        })
    }
}
struct New {
    source: Arc<Pole>,
    collider: Collider,
    fallen: SharedShape,
}
pub struct Prepared<'a> {
    scene: &'a mut Scene,
    wanted: &'a [Arc<Pole>],
    retire: [bool; NATIVE_R2_PROP_CAPACITY],
    new: Vec<New>,
    shape_credit:Option<sop_world::streaming::TemporaryCpu>,
}
impl Prepared<'_> {
    /// GPU/static Source readiness is checked before this infallible publication.
    /// No await, render frame or fixed step separates this and the native kept bank.
    pub fn publish(mut self) {
        self.scene.retain_shape_credit(self.shape_credit.take());
        for i in (0..self.scene.props.len()).rev() {
            if self.retire[i] {
                let p = self.scene.props.remove(i);
                self.scene.backend.remove(p.body);
            }
        }
        for pole in self.wanted {
            if let Some(prop) = self
                .scene
                .props
                .iter_mut()
                .find(|p| of(p).is_some_and(|old| old.same_source(pole)))
                && let PropSource::Pole(source, _) = &mut prop.source
            {
                *source = Arc::downgrade(pole);
            }
        }
        for new in self.new.drain(..) {
            let (body, collider) = self.scene.backend.world.insert(
                RigidBodyBuilder::fixed()
                    .translation(Vector::from_array(new.source.ground_origin())),
                new.collider,
            );
            self.scene.props.push(Prop {
                row: None,
                home: new.source.key().ticket.tile,
                digest: new.source.key().source_digest,
                body: Body { body, collider },
                detached: false,
                heard_step: None,
                spills: 0, spill_level: None,
                pending_fixing: None,
                pending_fixing_by: None,
                source: PropSource::Pole(Arc::downgrade(&new.source), Some(new.fallen)),
            });
        }
        self.scene.trim_shape_credit();
    }
}
/// Broad-phase rectangle, support height and a point check on the
/// actual moving body. The last argument lives only for this visit.
pub type LampVisitor<'a> = dyn FnMut([f64; 4], f64, &dyn Fn([f64; 2]) -> bool) + 'a;

// A long vehicle at an angle leaves large empty corners in its
// axis-aligned rectangle. Project its whole local box onto two
// horizontal axes, including pitch/roll, travel and the same turning
// and readiness margins. Either separating axis proves a lamp is out
// of reach. A positive result is still only a potential contact.
fn reaches_lamp(
    point: [f64; 2], collider: &Collider, pose: RigidTransform, step: Vector, pad: f64,
) -> bool {
    let a = collider.shape().compute_local_aabb();
    let centre = pose.transform_point(a.center()) + step;
    let relative = Vector::new(point[0] - centre.x, 0., -point[1] - centre.z);
    let forward = pose.rotation * Vector::X;
    let axis = Vector::new(forward.x, 0., forward.z);
    if axis.length_squared() < 1e-10 { return true; }
    let x = axis.normalize();
    [x, Vector::new(-x.z, 0., x.x)].into_iter().all(|n| {
        let local = pose.rotation.inverse() * n;
        let support = a.half_extents().dot(local.abs());
        relative.dot(n).abs() <= support + step.dot(n).abs() + pad + 1e-8
    })
}

impl Scene {
    pub fn wire_pole_record_capacity_bytes() -> usize {
        // Live and escaping drain tables, prepared vector and weak descriptor
        // inline tombstones. Detailed draw arrays are boxed/cache charged.
        2 * size_of::<Batch>()
            + size_of::<Prepared<'static>>()
            + CAPACITY * (size_of::<New>() + size_of::<Pole>() + 2 * size_of::<usize>())
    }
    pub fn wire_pole_construction_bytes() -> usize {
        Self::wire_pole_record_capacity_bytes() + CAPACITY * 256
    }
    pub(super) fn wire_pole_future_shape_bytes(&self) -> usize {
        self.props
            .iter()
            .filter(|p| matches!(p.source, PropSource::Pole(_, Some(_))|PropSource::Lamp(_,Some(_))))
            .count()
            * 128 + self.props.iter().filter(|p|matches!(p.source,PropSource::Sign(..))).count()*2048
    }
    pub fn wire_pole_plan_current(&self, wanted: &[Arc<Pole>]) -> bool {
        let count = self
            .props
            .iter()
            .filter(|p| matches!(p.source, PropSource::Pole(..)))
            .count();
        count == wanted.len()
            && wanted.iter().all(|w| {
                self.props
                    .iter()
                    .any(|p| of(p).is_some_and(|s| Arc::ptr_eq(&s, w)))
            })
    }
    /// Keep the common world and sign query on the broad phase.
    pub fn visit_post_bounds(&self, visit: &mut dyn FnMut([f64; 4], f64)) {
        self.any_post_sweep(None, |bounds, h, _| {
            visit(bounds, h);
            false
        });
    }

    pub fn visit_lamp_post_bounds(&self, visit: &mut LampVisitor<'_>) {
        self.any_post_sweep(None, |bounds, h, reaches| {
            visit(bounds, h, reaches);
            false
        });
    }

    /// Keep two fixed steps of linear and angular sweep and the 2 m
    /// preparation margin for all users of the standing post bank.
    fn any_post_sweep(
        &self, level: Option<f64>,
        mut hit: impl FnMut([f64; 4], f64, &dyn Fn([f64; 2]) -> bool) -> bool,
    ) -> bool {
        for (h, b) in self.backend.world.bodies.iter() {
            if !b.is_enabled() || !b.is_dynamic() || self.props.iter().any(|p| p.body.body == h) {
                continue;
            }
            let height = b.translation().y;
            if level.is_some_and(|g| (height - g).abs() > 2.5) { continue; }
            for handle in b.colliders() {
                let c = &self.backend.world.colliders[*handle];
                if !c.is_enabled() || c.is_sensor() { continue; }
                let Some(local) = c.position_wrt_parent() else { continue };
                let pose = *b.position() * *local;
                let a = c.shape().compute_aabb(&pose);
                let step = b.linvel() * DT;
                let pad = 2. + b.angvel().length() * (a.maxs - a.mins).length() * DT;
                let bounds = [
                    a.mins.x.min(a.mins.x + 2. * step.x) - pad,
                    (-a.maxs.z).min(-a.maxs.z - 2. * step.z) - pad,
                    a.maxs.x.max(a.maxs.x + 2. * step.x) + pad,
                    (-a.mins.z).max(-a.mins.z - 2. * step.z) + pad,
                ];
                if hit(bounds, height, &|point| reaches_lamp(point, c, pose, step, pad)) {
                    return true;
                }
            }
        }
        false
    }
    /// One immutable Scene view per source traversal. Never retain a query
    /// across publication or a solve. Larger scenes use the original scan.
    pub fn post_queries(&self) -> impl Fn([f64; 3]) -> bool + Copy + '_ {
        let query = self.sign_queries();
        move |point| query(point, true)
    }
    /// StopSign.stand supplies no level filter. Use the same pre-solve sweep
    /// for transit signs and ordinary posts without rebuilding it per sign.
    pub fn sign_queries(&self) -> impl Fn([f64; 3],bool) -> bool + Copy + '_ {
        type Bounds = [([f64; 4], f64); 256];
        // Non-overlapping with driver selection. Include construction copies.
        type Sweep = super::furniture_sweep::Sweep<4>;
        const _: () = assert!(3 * (size_of::<Bounds>() + size_of::<Sweep>()) <= super::driver::CONTACT_MEMBERSHIP_SCRATCH_BYTES);
        let mut sweep = Sweep::new();
        let mut rows: Bounds = [([0.; 4], 0.); 256];
        let mut count = 0;
        self.visit_post_bounds(&mut |bounds, h| {
            if let Some(row) = rows.get_mut(count) {
                *row = (bounds, h);
                sweep.add(count, bounds);
            }
            count += 1;
        });
        move |[x,y,z]:[f64;3],check_level:bool| {
            let Some(rows) = rows.get(..count) else {
                return self.post_body_interest([x,-z,x,-z],check_level.then_some(y));
            };
            sweep.any(x, -z, rows, |&([x0, y0, x1, y1], h)| {
                if check_level && (h - y).abs() > 2.5 { return false; }
                x >= x0 && x <= x1 && -z >= y0 && -z <= y1
            })
        }
    }

    fn post_body_interest(&self, bounds: [f64; 4], ground: Option<f64>) -> bool {
        self.any_post_sweep(ground, |swept, _, _| {
            swept[2] >= bounds[0] && swept[0] <= bounds[2]
                && swept[3] >= bounds[1] && swept[1] <= bounds[3]
        })
    }

    pub fn lamp_post_interested(&self, [x, y, z]: [f64; 3]) -> bool {
        self.any_post_sweep(Some(y), |[x0, y0, x1, y1], _, reaches| {
            x >= x0 && x <= x1 && -z >= y0 && -z <= y1 && reaches([x, -z])
        })
    }
    pub fn wire_pole_source_interest(&self, bounds: [f64; 4]) -> bool {
        self.post_body_interest(bounds, None)
    }
    pub fn wire_pole_capacity(&self) -> usize {
        CAPACITY.min(self.limits.props
            - self
                .props
                .iter()
                .filter(|p| !matches!(p.source, PropSource::Pole(..)))
                .count())
    }
    pub fn retains_wire_pole(&self, pole: &Pole) -> bool {
        self.props
            .iter()
            .filter_map(of)
            .any(|p| p.same_source(pole))
    }
    pub fn wire_pole_interested(&self, point: [f64; 3]) -> bool {
        self.post_body_interest([point[0], -point[2], point[0], -point[2]], Some(point[1]))
    }
    pub fn wire_pole_state(&self, epoch: u64, pole: &Pole) -> Result<Option<PoleState>, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .props
            .iter()
            .find(|p| of(p).is_some_and(|v| v.same_source(pole)))
        else {
            return Ok(None);
        };
        let (c, q) = self.backend.pose(p.body);
        let delta = if p.detached {
            pole.pose(c, q).map_err(|_| Error::Invalid)?
        } else {
            DMat4::IDENTITY.to_cols_array_2d()
        };
        Ok(Some((p.detached, delta, self.backend.sleeping(p.body))))
    }
    /// Standing Source props are temporary anchored query proxies. They cannot
    /// support each other's retirement leases merely because their padded AABBs
    /// overlap. Unknown fixed bodies, detached props and every mobile/sleeping
    /// actor retain the existing conservative supporter test.
    pub(super) fn post_support_body(&self,handle:RigidBodyHandle,body:&RigidBody)->bool{
        body.is_enabled()&&!(body.is_fixed()&&self.props.iter().any(|p|p.body.body==handle&&!p.detached))
    }
    pub fn can_retire_wire_pole(
        &self,
        epoch: u64,
        pole: &Pole,
        walker: Option<[f64; 2]>,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .props
            .iter()
            .find(|p| of(p).is_some_and(|v| v.same_source(pole)))
        else {
            return Ok(true);
        };
        let body = &self.backend.world.bodies[p.body.body];
        let collider = &self.backend.world.colliders[p.body.collider];
        let a = collider.shape().compute_aabb(
            &(*body.position() * *collider.position_wrt_parent().ok_or(Error::Backend)?),
        );
        if let Some(w) = walker {
            if !w.into_iter().all(f64::is_finite) {
                return Err(Error::Invalid);
            }
            if w[0] >= a.mins.x - 0.5
                && w[0] <= a.maxs.x + 0.5
                && -w[1] >= a.mins.z - 0.5
                && -w[1] <= a.maxs.z + 0.5
            {
                return Ok(false);
            }
        }
        for (h, b) in self
            .backend
            .world
            .bodies
            .iter()
            .filter(|(handle, body)| self.post_support_body(*handle,body))
        {
            if h == p.body.body {
                continue;
            }
            for h in b.colliders() {
                let c = &self.backend.world.colliders[*h];
                let bounds = c.shape().compute_aabb(
                    &(*b.position() * *c.position_wrt_parent().ok_or(Error::Backend)?),
                );
                let v = b.linvel();
                let turn = b.angvel().length() * (bounds.maxs - bounds.mins).length() * 0.5 * DT;
                if !(0..3).any(|i| {
                    bounds.maxs[i].max(bounds.maxs[i] + v[i] * DT) + turn < a.mins[i] - 0.15
                        || bounds.mins[i].min(bounds.mins[i] + v[i] * DT) - turn > a.maxs[i] + 0.15
                }) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    pub fn prepare_wire_poles<'a>(
        &'a mut self,
        epoch: u64,
        sources: &[LiveSource<'_>],
        wanted: &'a [Arc<Pole>],
        walker: Option<[f64; 2]>,
        work: Work<'_>,
    ) -> Result<Prepared<'a>, Error> {
        self.check_epoch(epoch)?;
        self.validate_step_sources()?;
        self.check_shape_scope(work.cache,work._scope)?;
        if !self.r2_budget
            || !self.actor_bank_ready()
            || wanted.len() > self.wire_pole_capacity()
            || wanted.len() > CAPACITY
            || work.scratch.bytes() < Self::wire_pole_construction_bytes()

        {
            return Err(Error::Limit);
        }
        let mut retire = [false; NATIVE_R2_PROP_CAPACITY];
        for (i, p) in self.props.iter().enumerate() {
            if let Some(old) = of(p)
                && !wanted.iter().any(|w| old.same_source(w))
            {
                if !self.can_retire_wire_pole(epoch, &old, walker)? {
                    return Err(Error::Pinned(p.home));
                }
                retire[i] = true;
            }
        }
        let additions = wanted.iter().filter(|p| !self.retains_wire_pole(p)).count();
        let target=self.status().shape_reservation_bytes.checked_add(additions*256).ok_or(Error::Limit)?;
        let shape_credit=self.pending_shape_credit(work.cache,work._scope,target)?;
        let mut new = Vec::with_capacity(wanted.len());
        for (i, pole) in wanted.iter().enumerate() {
            if !pole.owns_map(&self.map) || wanted[..i].iter().any(|old| old.same_source(pole)) {
                return Err(Error::ForeignSource);
            }
            let retained = self
                .props
                .iter()
                .find(|p| of(p).is_some_and(|old| old.same_source(pole)));
            if retained
                .is_some_and(|p| p.detached && of(p).is_some_and(|old| Arc::ptr_eq(&old, pole)))
            {
                // An unchanged detached authority may outlive its birth tile.
                // A new descriptor/ticket still authenticates below.
                continue;
            }
            let source = sources
                .iter()
                .find(|s| {
                    s.ticket == pole.key().ticket
                        && pole.owns_world(s.world)
                        && pole.owns_receipt(s.receipt)
                })
                .ok_or(Error::ForeignSource)?;
            let current = work
                .cache
                .resident(source.ticket.tile)
                .filter(|r| r.ticket == source.ticket)
                .and_then(|r| r.payload.as_ref())
                .ok_or(Error::Support(source.ticket.tile))?;
            if !Arc::ptr_eq(&current.world, source.world)
                || current.source_digest != pole.key().source_digest
                || !self.chunks.iter().any(|c| {
                    c.ticket == source.ticket
                        && c.digest == pole.key().source_digest
                        && Arc::ptr_eq(&c.world, source.world)
                        && self.expected.contains(&c.ticket)
                })
            {
                return Err(Error::Support(source.ticket.tile));
            }
            if retained.is_some() {
                continue;
            }
            let origin = pole.ground_origin();
            let min = self
                .pins
                .at([origin[0] - 1., -origin[2] - 1.])
                .ok_or(Error::Outside([origin[0], -origin[2]]))?;
            let max = self
                .pins
                .at([origin[0] + 1., -origin[2] + 1.])
                .ok_or(Error::Outside([origin[0], -origin[2]]))?;
            for y in min.1..=max.1 {
                for x in min.0..=max.0 {
                    let tile = TileId(x, y);
                    if !self
                        .chunks
                        .iter()
                        .any(|c| c.ticket.tile == tile && self.expected.contains(&c.ticket))
                    {
                        return Err(Error::Support(tile));
                    }
                }
            }
            let collider = ColliderBuilder::cylinder(2.5, sop_world::tram_wires::POLE_R)
                .mass(MASS)
                .user_data(super::trunks::root_proxy::tag(origin[1]))
                .active_hooks(
                    ActiveHooks::FILTER_CONTACT_PAIRS | ActiveHooks::MODIFY_SOLVER_CONTACTS,
                )
                .active_collision_types(
                    ActiveCollisionTypes::default() | ActiveCollisionTypes::KINEMATIC_FIXED,
                )
                .friction(0.)
                .friction_combine_rule(CoefficientCombineRule::Min)
                .restitution(0.)
                .build();
            new.push(New {
                source: pole.clone(),
                collider,
                fallen: SharedShape::cuboid(pole.half()[0], pole.half()[1], pole.half()[2]),
            });
        }
        Ok(Prepared {
            scene: self,
            wanted,
            retire,
            new,
            shape_credit,
        })
    }
    pub fn take_wire_pole_knocks(&mut self, epoch: u64) -> Result<Batch, Error> {
        self.check_epoch(epoch)?;
        let mut b = std::mem::take(&mut self.pole_events);
        b.sequence = Some(self.steps);
        Ok(b)
    }
    pub fn wire_pole_status(&self) -> serde_json::Value {
        serde_json::json!({"same_prop_pool":CAPACITY,"mass":MASS,"tough":TOUGH,"give":GIVE,"records":Self::wire_pole_record_capacity_bytes(),"pending_events":self.pole_events.records().map(|r|serde_json::json!({"kind":r.kind,"mass":r.mass,"by":r.by,"speed":r.speed,"point":r.point})).collect::<Vec<_>>(),"active":self.props.iter().filter_map(|p|{let s=of(p)?;let(c,q)=self.backend.pose(p.body);Some(serde_json::json!({"source":s.key(),"centre":c,"rotation":q,"detached":p.detached,"sleeping":self.backend.sleeping(p.body),"body_handle":p.body.body.into_raw_parts()}))}).collect::<Vec<_>>()})
    }
}

/// Direct Parry witness uses the same Source vertical reference/side policy as
/// the real solver hook. A cap cannot detach a pole or become a floor.
pub(super) fn standing_contact(
    backend: &Backend,
    car: Body,
    prop: &Prop,
) -> Result<Option<backend::Contact>, Error> {
    let pole = of(prop).ok_or(Error::ForeignSource)?;
    let root = backend.world.bodies[car.body].translation();
    if (root.y - pole.point()[2]).abs() > 2.5 {
        return Ok(None);
    }
    let Some(mut contact) = backend
        .post_contact(car, prop.body)
        .map_err(|_| Error::BackendAt("traction post standing witness"))?
    else {
        return Ok(None);
    };
    if contact.normal[1].abs() > 0.5 {
        return Ok(None);
    }
    let n = Vector::new(contact.normal[0], 0., contact.normal[2]);
    if n.length_squared() <= 1e-20 {
        return Ok(None);
    }
    contact.normal = n.normalize().to_array();
    Ok(Some(contact))
}

/// Source post fixings and launch affect only the actual two bodies, once and
/// before their sole world solve. No legacy Car pose/velocity is written.
pub(super) fn detach(
    backend: &mut Backend,
    prop: &mut Prop,
    car: Body,
    speed: f64,
    normal: [f64; 3],
) -> Result<(), Error> {
    let pole = of(prop).ok_or(Error::ForeignSource)?;
    if prop.detached || !speed.is_finite() || speed <= TOUGH {
        return Err(Error::Invalid);
    }
    let n = Vector::from_array(normal);
    let velocity = backend.world.bodies[car.body].linvel();
    let slowed = velocity - n * (speed * GIVE);
    let horizontal = Vector::new(slowed.x, 0., slowed.z);
    if !horizontal.is_finite() || horizontal.length_squared() <= 1e-20 {
        return Err(Error::Invalid);
    }
    let direction = horizontal.normalize();
    let half = pole.half();
    let centre = pole.centre();
    let shape = match &mut prop.source {
        PropSource::Pole(_, shape) => shape.take().ok_or(Error::ForeignSource)?,
        _ => return Err(Error::ForeignSource),
    };
    {
        let collider = &mut backend.world.colliders[prop.body.collider];
        collider.set_shape(shape);
        collider.user_data = 0;
        collider.set_active_hooks(ActiveHooks::empty());
        collider.set_friction(0.7);
        collider.set_friction_combine_rule(CoefficientCombineRule::Average);
        collider.set_restitution(0.25);
        collider.set_mass(MASS);
    }
    {
        let body = &mut backend.world.bodies[prop.body.body];
        body.set_position(
            RigidTransform::from_parts(Vector::from_array(centre), Rotation::IDENTITY),
            true,
        );
    }
    backend.detach_reshaped_post(prop.body);
    backend.world.bodies[car.body].set_linvel(slowed, true);
    let impulse = 1.15 * (speed * 0.5) / (1. / 1300. + 1. / MASS);
    let at = Vector::new(
        centre[0] - direction.x * half[0] * 0.5,
        pole.point()[2] + 0.5,
        centre[2] - direction.z * half[2] * 0.5,
    );
    backend.world.bodies[prop.body.body].apply_impulse_at_point(
        Vector::new(direction.x * impulse, impulse * 0.04, direction.z * impulse),
        at,
        true,
    );
    prop.detached = true;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn contact(
    backend: &mut Backend,
    events: &mut Batch,
    prop: &mut Prop,
    by: Option<sop_core::city_identity::CityActorId>,
    car: &mut sop_core::driving::Car,
    chassis: Body,
    a: super::prop_impacts::Motion,
    b: super::prop_impacts::Motion,
    sequence: u64,
) -> Result<Option<sop_core::driving::motion::Impact>, Error> {
    let pole = of(prop).ok_or(Error::ForeignSource)?;
    let scale = super::r2::impact_scale(car);
    if let Some((speed, _)) = prop.pending_fixing.filter(|_| prop.pending_fixing_by == by) {
        let point = pole.ground_origin();
        prop.pending_fixing = None;
        prop.heard_step = Some(sequence);
        car.damage += GIVE * 2. * scale;
        car.knock_dent(point[0], -point[2], speed * GIVE, None)
            .map_err(|_| Error::Invalid)?;
        events.emit(prop, Kind::Detachment, speed * GIVE, car.mass(), point, by)?;
        return Ok(Some(sop_core::driving::motion::Impact {
            speed: speed * GIVE,
            kind: sop_core::driving::motion::ImpactKind::Post,
            x: point[0],
            y: -point[2],
            mass: car.mass(),
        }));
    }
    if prop.detached { return Ok(None); }
    let Some(hit) = super::prop_impacts::solved(backend, chassis, prop.body, a, b)? else {
        return Ok(None);
    };
    if !prop.detached {
        let tough = match car.kind() {
            sop_core::driving::VehicleKind::FourWheel(_) => {
                car.four_wheel().ok_or(Error::Invalid)?.toughness
            }
            sop_core::driving::VehicleKind::TwoWheel(k) => {
                sop_core::two_wheel::profile(k).spec().toughness
            }
        };
        car.damage += (hit.closing - tough).max(0.) * scale;
        car.knock_dent(hit.point.x, -hit.point.z, hit.closing, None)
            .map_err(|_| Error::Invalid)?;
    }
    if hit.closing > 1.5
        && prop
            .heard_step
            .is_none_or(|s| (sequence - s) as f64 * DT > 0.25)
    {
        prop.heard_step = Some(sequence);
        events.emit(
            prop,
            Kind::Contact,
            hit.closing,
            car.mass(),
            hit.point.to_array(),
            by,
        )?;
        return Ok(Some(sop_core::driving::motion::Impact {
            speed: hit.closing,
            kind: sop_core::driving::motion::ImpactKind::Post,
            x: hit.point.x,
            y: -hit.point.z,
            mass: car.mass(),
        }));
    }
    Ok(None)
}
pub(super) fn landing(
    backend: &Backend,
    events: &mut Batch,
    prop: &mut Prop,
    motion: super::prop_impacts::Motion,
    sequence: u64,
) -> Result<(), Error> {
    if !matches!(prop.source, PropSource::Pole(..)) || !prop.detached {
        return Ok(());
    }
    let Some(hit) = super::benches::prop_landing(backend, prop, motion)? else {
        return Ok(());
    };
    if hit.closing > 2.5
        && prop
            .heard_step
            .is_none_or(|s| (sequence - s) as f64 * DT > 0.25)
    {
        prop.heard_step = Some(sequence);
        events.emit(
            prop,
            Kind::Landing,
            super::loose_effects::heard(hit.closing,MASS),
            MASS,
            backend.world.bodies[prop.body.body].translation().to_array(),
            None,
        )?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "wire_poles_tests.rs"]
mod tests;
