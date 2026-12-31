//! Source traffic sign posts and their same-body rigid handoff. No legacy mover.
use super::*;
use rapier3d_f64::{
    math::{Pose as RigidTransform, Rotation, Vector},
    prelude::*,
};
use sop_world::traffic_signs::post::Post as Lamp;
pub struct LiveSource<'a> {
    pub ticket: Ticket,
    pub world: &'a Arc<World>,
    pub descriptor: &'a Arc<Lamp>,
}
use std::{mem::size_of, sync::Weak};
/// (detached, actual rigid delta, sleeping).
pub type PostState = (bool, [[f32; 4]; 4], bool);
/// The native arena prepays this many slots as part of its 160 shared props.
/// Keep a wider identity bank for detached signs along long city runs. Each
/// extra post still needs a free slot in that exact same physical arena.
pub const NATIVE_SLOTS: usize = 64;
pub const CAPACITY: usize = 2 * NATIVE_SLOTS;
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Detachment,
    Contact,
    Landing,
}
pub struct Knock {
    source: Weak<Lamp>,
    pub kind: Kind,
    pub speed: f64,
    pub mass: f64,
    pub point: [f64; 3],
    pub by: Option<sop_core::city_identity::CityActorId>,
}
impl Knock {
    pub fn source(&self) -> Option<Arc<Lamp>> {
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
        let PropSource::Sign(source, _) = &prop.source else { return None };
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
        if of(prop).is_some_and(|p| p.fixed()) {
            return Err(Error::Invalid);
        }
        let PropSource::Sign(source, _) = &prop.source else {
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
pub(super) fn of(prop: &Prop) -> Option<Arc<Lamp>> {
    match &prop.source {
        PropSource::Sign(w, _) => w.upgrade(),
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
    source: Arc<Lamp>,
    collider: Collider,
    fallen: SharedShape,
}
pub struct Prepared<'a> {
    scene: &'a mut Scene,
    wanted: &'a [Arc<Lamp>],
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
        for lamp in self.wanted {
            if let Some(prop) = self
                .scene
                .props
                .iter_mut()
                .find(|p| of(p).is_some_and(|old| old.same_actor(lamp)))
                && let PropSource::Sign(source, _) = &mut prop.source
            {
                *source = Arc::downgrade(lamp);
                prop.home = lamp.key().ticket.tile;
                prop.digest = lamp.world_digest();
                if prop.detached {
                    lamp.mark_detached().expect("validated actual Source group");
                }
            }
        }
        for new in self.new.drain(..) {
            let (body, collider) = self.scene.backend.world.insert(
                RigidBodyBuilder::fixed().translation(Vector::from_array(if new.source.signal_id().is_some(){new.source.centre()}else{new.source.root()})),
                new.collider,
            );
            self.scene.props.push(Prop {
                row: None,
                home: new.source.key().ticket.tile,
                digest: new.source.world_digest(),
                body: Body { body, collider },
                detached: false,
                heard_step: None,
                spills: 0, spill_level: None,
                pending_fixing: None,
                pending_fixing_by: None,
                source: PropSource::Sign(Arc::downgrade(&new.source), Some(new.fallen)),
            });
        }
        self.scene.trim_shape_credit();
    }
}
impl Scene {
    pub const fn sign_post_record_capacity_bytes() -> usize {
        // Live and escaping drain tables, prepared vector and weak descriptor
        // inline tombstones. Detailed draw arrays are boxed/cache charged.
        2 * size_of::<Batch>()
            + size_of::<Prepared<'static>>()
            + CAPACITY * (size_of::<New>() + size_of::<Lamp>() + 2 * size_of::<usize>())
    }
    pub const fn sign_post_construction_bytes() -> usize {
        Self::sign_post_record_capacity_bytes() + CAPACITY * 2048
    }
    pub fn sign_post_plan_current(&self, wanted: &[Arc<Lamp>]) -> bool {
        let count = self
            .props
            .iter()
            .filter(|p| matches!(p.source, PropSource::Sign(..)))
            .count();
        count == wanted.len()
            && wanted.iter().all(|w| {
                self.props
                    .iter()
                    .any(|p| of(p).is_some_and(|s| Arc::ptr_eq(&s, w)))
            })
    }
    pub fn sign_post_capacity(&self) -> usize {
        CAPACITY.min(self.limits.props
            - self
                .props
                .iter()
                .filter(|p| !matches!(p.source, PropSource::Sign(..)))
                .count())
    }
    pub fn retains_sign_post(&self, lamp: &Lamp) -> bool {
        self.props.iter().filter_map(of).any(|p| p.same_actor(lamp))
    }
    /// Keep the absolute pivot in f64 until the head has been moved and
    /// made camera-relative, including on the far side of the map.
    pub fn signal_delta(&self, epoch:u64, lamp:&Lamp) -> Result<Option<[[f64;4];4]>,Error> {
        self.check_epoch(epoch)?;
        let p = self.props.iter().find(|p|of(p).is_some_and(|s|s.same_actor(lamp)))
            .ok_or(Error::ForeignSource)?;
        if !p.detached { return Ok(None); }
        let (c,q) = self.backend.pose(p.body);
        lamp.pose(c,q).map(Some).map_err(|_|Error::Invalid)
    }
    pub fn sign_post_state(&self, epoch: u64, lamp: &Lamp) -> Result<Option<PostState>, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .props
            .iter()
            .find(|p| of(p).is_some_and(|v| v.same_actor(lamp)))
        else {
            return Ok(None);
        };
        let (c, q) = self.backend.pose(p.body);
        let delta = if p.detached {
            lamp.matrix(c, q).map_err(|_| Error::Invalid)?
        } else {
            lamp.rest()
        };
        Ok(Some((p.detached, delta, self.backend.sleeping(p.body))))
    }
    pub fn can_retire_sign_post(
        &self,
        epoch: u64,
        lamp: &Lamp,
        walker: Option<[f64; 2]>,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .props
            .iter()
            .find(|p| of(p).is_some_and(|v| v.same_actor(lamp)))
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
    // Same two-tick approach margin as the host's sign_queries, without
    // building a second sweep index during a post transaction.
    fn approaching_sign_post(&self, lamp: &Lamp) -> bool {
        if lamp.is_stop() || lamp.signal_id().is_some() {
            let [x, _, z] = lamp.root();
            self.wire_pole_source_interest([x, -z, x, -z])
        } else {
            lamp.legs().iter().any(|&leg| self.wire_pole_interested(leg))
        }
    }

    pub fn prepare_sign_posts<'a>(
        &'a mut self,
        epoch: u64,
        sources: &[LiveSource<'_>],
        wanted: &'a [Arc<Lamp>],
        walker: Option<[f64; 2]>,
        work: Work<'_>,
    ) -> Result<Prepared<'a>, Error> {
        self.check_epoch(epoch)?;
        self.validate_step_sources()?;
        if self.r2_pending_contacts() {
            return Err(Error::ForeignSource);
        }
        self.check_shape_scope(work.cache,work._scope)?;
        if !self.r2_budget
            || !self.actor_bank_ready()
            || wanted.len() > self.sign_post_capacity()
            || wanted.len() > CAPACITY
            || work.scratch.bytes() < Self::sign_post_construction_bytes()

        {
            return Err(Error::Limit);
        }
        let mut retire = [false; NATIVE_R2_PROP_CAPACITY];
        for (i, p) in self.props.iter().enumerate() {
            if let Some(old) = of(p)
                && !wanted.iter().any(|w| old.same_actor(w))
            {
                if !self.can_retire_sign_post(epoch, &old, walker)? {
                    return Err(Error::Pinned(p.home));
                }
                retire[i] = true;
            }
        }
        let additions = wanted.iter().filter(|p| !self.retains_sign_post(p)).count();
        let target=self.status().shape_reservation_bytes.checked_add(additions*2048).ok_or(Error::Limit)?;
        let shape_credit=self.pending_shape_credit(work.cache,work._scope,target)?;
        let mut new = Vec::with_capacity(wanted.len());
        for (i, lamp) in wanted.iter().enumerate() {
            if !lamp.owns_map(&self.map) || wanted[..i].iter().any(|old| old.same_actor(lamp)) {
                return Err(Error::ForeignSource);
            }
            let retained = self
                .props
                .iter()
                .find(|p| of(p).is_some_and(|old| old.same_actor(lamp)));
            // The swept retirement check can pin a standing post after
            // its birth tile has left the physics window. Keep that exact
            // already validated body across unrelated additions, just as
            // for a detached post. Never admit or rebind from a stale row.
            if let Some(p) = retained
                && of(p).is_some_and(|old| Arc::ptr_eq(&old, lamp))
                && (p.detached || (!sources.iter().any(|s| Arc::ptr_eq(s.descriptor, lamp))
                    && (!self.can_retire_sign_post(epoch, lamp, walker)?
                        || (work.cache.resident(lamp.key().ticket.tile)
                            .is_none_or(|r| r.ticket != lamp.key().ticket)
                            && self.approaching_sign_post(lamp)))))
            {
                continue;
            }
            let source = sources
                .iter()
                .find(|s| {
                    s.ticket == lamp.key().ticket
                        && lamp.owns_world(s.world)
                        && Arc::ptr_eq(lamp, s.descriptor)
                })
                .ok_or(Error::ForeignSource)?;
            let current = work
                .cache
                .resident(source.ticket.tile)
                .filter(|r| r.ticket == source.ticket)
                .and_then(|r| r.payload.as_ref())
                .ok_or(Error::Support(source.ticket.tile))?;
            if !Arc::ptr_eq(&current.world, source.world)
                || current.source_digest != lamp.world_digest()
                || !self.chunks.iter().any(|c| {
                    c.ticket == source.ticket
                        && c.digest == lamp.world_digest()
                        && Arc::ptr_eq(&c.world, source.world)
                        && self.expected.contains(&c.ticket)
                })
            {
                return Err(Error::Support(source.ticket.tile));
            }
            if let Some(old) = retained {
                let old = of(old).ok_or(Error::ForeignSource)?;
                if !old.same_body(lamp) {
                    return Err(Error::ForeignSource);
                }
                continue;
            }
            let origin = if lamp.signal_id().is_some(){lamp.centre()}else{lamp.root()};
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
            let mut pieces = Vec::new();
            pieces
                .try_reserve_exact(lamp.legs().len())
                .map_err(|_| Error::Limit)?;
            for leg in lamp.legs() {
                let height = (lamp.bounds()[1][1] - leg[1]).max(0.1);
                if !height.is_finite() || height > 20. {
                    return Err(Error::Invalid);
                }
                pieces.push((
                    RigidTransform::from_translation(Vector::new(
                        leg[0] - origin[0],
                        leg[1] - origin[1] + height / 2.,
                        leg[2] - origin[2],
                    )),
                    SharedShape::cylinder(height / 2., lamp.radius()),
                ));
            }
            let collider = ColliderBuilder::new(SharedShape::compound(pieces))
                .mass(lamp.mass())
                .user_data(if lamp.is_stop() || lamp.signal_id().is_some() {super::trunks::root_proxy::STOP} else {super::trunks::root_proxy::tag(origin[1])})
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
                source: lamp.clone(),
                collider,
                fallen: SharedShape::cuboid(lamp.half()[0], lamp.half()[1], lamp.half()[2]),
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
    pub fn take_sign_post_knocks(&mut self, epoch: u64) -> Result<Batch, Error> {
        self.check_epoch(epoch)?;
        let mut b = std::mem::take(&mut self.sign_events);
        for hit in b.records() {
            if hit.kind == Kind::Detachment {
                hit.source()
                    .ok_or(Error::ForeignSource)?
                    .mark_detached()
                    .map_err(|_| Error::ForeignSource)?;
            }
        }
        b.sequence = Some(self.steps);
        Ok(b)
    }
    pub fn sign_post_status(&self) -> serde_json::Value {
        serde_json::json!({"same_prop_pool":CAPACITY.min(self.limits.props),"records":Self::sign_post_record_capacity_bytes(),"pending_events":self.sign_events.records().map(|r|serde_json::json!({"kind":r.kind,"mass":r.mass,"by":r.by,"speed":r.speed,"point":r.point})).collect::<Vec<_>>(),"active":self.props.iter().filter_map(|p|{let s=of(p)?;let(c,q)=self.backend.pose(p.body);Some(serde_json::json!({"source":s.key(),"centre":c,"rotation":q,"detached":p.detached,"sleeping":self.backend.sleeping(p.body),"body_handle":p.body.body.into_raw_parts()}))}).collect::<Vec<_>>()})
    }
}

/// Direct Parry witness uses the same Source vertical reference/side policy as
/// the real solver hook. A cap cannot detach a lamp or become a floor.
pub(super) fn standing_contact(
    backend: &Backend,
    car: Body,
    prop: &Prop,
) -> Result<Option<backend::Contact>, Error> {
    let lamp = of(prop).ok_or(Error::ForeignSource)?;
    let root = backend.world.bodies[car.body].translation();
    if !lamp.is_stop() && lamp.signal_id().is_none() && (root.y - lamp.ground()).abs() > 2.5 {
        return Ok(None);
    }
    let Some(mut contact) = backend
        .post_contact(car, prop.body)
        .map_err(|_| Error::BackendAt("traffic sign post standing witness"))?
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

/// Source traffic sign post fixings and launch affect only the actual two bodies, once and
/// before their sole world solve. No legacy Car pose/velocity is written.
pub(super) fn detach(
    backend: &mut Backend,
    prop: &mut Prop,
    car: Body,
    speed: f64,
    normal: [f64; 3],
) -> Result<(), Error> {
    let lamp = of(prop).ok_or(Error::ForeignSource)?;
    if lamp.fixed() || prop.detached || !speed.is_finite() || speed <= lamp.tough() {
        return Err(Error::Invalid);
    }
    let n = Vector::from_array(normal);
    let car_mass = backend.world.bodies[car.body].mass();
    if !car_mass.is_finite() || car_mass <= 0. {
        return Err(Error::Invalid);
    }
    let velocity = backend.world.bodies[car.body].linvel();
    let slowed = velocity - n * (speed * lamp.give());
    let horizontal = Vector::new(slowed.x, 0., slowed.z);
    if !horizontal.is_finite() || horizontal.length_squared() <= 1e-20 {
        return Err(Error::Invalid);
    }
    let direction = horizontal.normalize();
    let half = lamp.half();
    let centre = lamp.centre();
    let shape = match &mut prop.source {
        PropSource::Sign(_, shape) => shape.take().ok_or(Error::ForeignSource)?,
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
        collider.set_mass(lamp.mass());
    }
    if lamp.signal_id().is_none() {
        let body = &mut backend.world.bodies[prop.body.body];
        body.set_position(
            RigidTransform::from_parts(Vector::from_array(centre), Rotation::IDENTITY),
            true,
        );
    }
    backend.detach_reshaped_post(prop.body);
    // A flat sign can be thicker than a tram's underfloor clearance.
    // Resolve both contacts together before a passing section can push
    // the sign through the one-sided road mesh at low vertical speed.
    backend.world.bodies[prop.body.body].set_additional_solver_iterations(2);
    backend.world.bodies[car.body].set_linvel(slowed, true);
    // signFalls.start supplies neither keep nor by. looseFurniture.launch
    // uses its own defaults here. Lamp and wire posts explicitly set keep.
    let impulse = sign_impulse(speed, lamp.mass(), lamp.signal_id().is_some());
    let at = Vector::new(
        centre[0] - direction.x * half[0] * 0.5,
        lamp.ground() + 0.5,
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

fn sign_impulse(speed: f64, mass: f64, signal: bool) -> f64 {
    // signals.ts bends the pole before it comes free.
    let keep = if signal { 0.5 } else { 0.7 };
    1.15 * (speed * keep) / (1. / 1300. + 1. / mass)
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
    let lamp = of(prop).ok_or(Error::ForeignSource)?;
    let scale = super::r2::impact_scale(car);
    if let Some((speed, _)) = prop.pending_fixing.filter(|_| prop.pending_fixing_by == by) {
        let point = lamp.root();
        prop.pending_fixing = None;
        prop.heard_step = Some(sequence);
        car.damage += lamp.give() * 2. * scale;
        car.knock_dent(point[0], -point[2], speed * lamp.give(), None)
            .map_err(|_| Error::Invalid)?;
        events.emit(prop, Kind::Detachment, speed, if lamp.signal_id().is_some() {lamp.mass()} else if lamp.is_stop() {40.} else {30.}, point, by)?;
        return Ok(Some(sop_core::driving::motion::Impact {
            speed: speed * lamp.give(),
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
    if car.two_wheel().is_some() {
        tracing::debug!(target: "sop_physics::cycle_contact",
            step=sequence, ?by, key=?lamp.key(), root=?lamp.root(), detached=prop.detached,
            fixed=lamp.fixed(), closing=hit.closing, point=?hit.point, normal=?hit.normal,
            "cycle sign contact");
    }
    // A fixed gantry competes for the one wall impact in the R2 owner.
    // Only that winner applies wall damage and the dent, for player and NPC.
    if lamp.fixed() {
        return Ok(Some(sop_core::driving::motion::Impact {
            speed: hit.closing,
            kind: sop_core::driving::motion::ImpactKind::Wall,
            x: hit.point.x,
            y: -hit.point.z,
            mass: car.mass(),
        }));
    }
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
    if !matches!(prop.source, PropSource::Sign(..)) || !prop.detached {
        return Ok(());
    }
    let Some(hit) = super::benches::prop_landing(backend, prop, motion)? else {
        return Ok(());
    };
    let post=of(prop).ok_or(Error::ForeignSource)?;
    if hit.closing > 2.5
        && prop.heard_step.is_none_or(|s| (sequence - s) as f64 * DT > 0.25)
    {
        prop.heard_step = Some(sequence);
        let speed=super::loose_effects::heard(hit.closing,post.mass());
        events.emit(
            prop,
            Kind::Landing,
            speed,
            post.mass(),
            backend.world.bodies[prop.body.body].translation().to_array(),
            None,
        )?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "sign_posts_tests.rs"]
mod tests;
