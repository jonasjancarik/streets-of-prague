//! Native/MVP body contacts and loose ownership. This consumes the current real
//! Ground provider, not a fabricated source LiveMotionWorld registry.
use sop_core::{
    city_identity::CityActorId,
    driving::{
        body_contact::{self, Contact, Role},
        native_coast,
    },
    play::{Game, Ground, native_car},
    presentation::{self, Transform},
    traffic::CityVehicle,
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
#[path = "native_motion_reservations.rs"]
#[allow(
    dead_code,
    reason = "Player mounting host waits for movement, render and save integration"
)]
mod reservations;
#[allow(
    unused_imports,
    reason = "Shared handoff types also serve path-imported legacy harnesses"
)]
pub use reservations::{ControlTransfer, RejectedTransfer, RejectedVehicle, ReturnReservation};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Key {
    Foreground,
    City(CityActorId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Unready,
    Limit,
    Provider,
    Sequence,
    MissingBody,
    MissingCycleEffects,
    Contact(body_contact::Error),
    Motion(native_car::Error),
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub loose: usize,
    pub slots: usize,
    pub candidates: usize,
    pub pairs: usize,
    pub events: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            loose: 1024,
            slots: 1024,
            candidates: 1025,
            pairs: 16384,
            events: 4096,
        }
    }
}
/// Bounded retained query result. Source pre-traffic circle membership and
/// insertion order are frozen; candidate Car fields are looked up live below.
pub struct Candidates {
    values: Vec<Key>,
    cap: usize,
}
impl Candidates {
    pub fn push(&mut self, key: Key) -> Result<(), Error> {
        if self.values.len() == self.cap {
            return Err(Error::Limit);
        }
        self.values.push(key);
        Ok(())
    }
}
/// Real source rider side effects, owned outside the car controller. Admission
/// must reserve the required person/visual/bag resources before the same shunt.
pub trait CycleEffects {
    fn preflight(&mut self, key: Key, car: &sop_core::driving::Car) -> Result<(), Error>;
    fn throw_rider(
        &mut self,
        key: Key,
        car: &mut sop_core::driving::Car,
        velocity: [f64; 2],
        hurt: u8,
    ) -> Result<(), Error>;
}
struct NoCycleEffects;
impl CycleEffects for NoCycleEffects {
    fn preflight(&mut self, _: Key, car: &sop_core::driving::Car) -> Result<(), Error> {
        if car.two_wheel().is_some() && car.rider.is_some() {
            Err(Error::MissingCycleEffects)
        } else {
            Ok(())
        }
    }
    fn throw_rider(
        &mut self,
        key: Key,
        car: &mut sop_core::driving::Car,
        velocity: [f64; 2],
        _: u8,
    ) -> Result<(), Error> {
        self.preflight(key, car)?;
        car.tip_cycle(velocity[0], velocity[1])
            .map(|_| ())
            .map_err(Error::Contact)
    }
}
pub trait TrafficAccess {
    fn candidates(&self, center: [f64; 2], radius: f64, out: &mut Candidates) -> Result<(), Error>;
    fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle>;
    fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle>;
    /// Move the existing non-Clone CityVehicle/lease out of Traffic::detach.
    /// Must not allocate, replace its body/model, consume RNG, or retire its ID.
    fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle>;
}
#[derive(Clone, Copy, Debug)]
pub struct StandingCircle {
    pub body: Key,
    pub point: [f64; 2],
    pub radius: f64,
}
pub struct StandingCircles {
    values: Vec<StandingCircle>,
    cap: usize,
}
impl StandingCircles {
    pub fn push(&mut self, circle: StandingCircle) -> Result<(), Error> {
        if self.values.len() == self.cap {
            return Err(Error::Limit);
        }
        self.values.push(circle);
        Ok(())
    }
}
/// Actual remaining source agent order and raw frozen resting circles. Kept
/// separate so legacy active-only providers cannot masquerade as ready input.
pub trait StandingTrafficAccess: TrafficAccess {
    fn traffic_actors(&self, out: &mut Candidates) -> Result<(), Error>;
    fn resting_circles(
        &self,
        center: [f64; 2],
        radius: f64,
        out: &mut StandingCircles,
    ) -> Result<(), Error>;
}
#[derive(Clone, Copy)]
struct StandingHit {
    actor: CityActorId,
    body: Key,
    pen: f64,
    closing: f64,
}
#[derive(Debug)]
pub struct LooseVehicle {
    vehicle: CityVehicle,
    settled: bool,
    held: bool,
    transform: Option<Transform>,
    active: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldReason {
    MotionFootprintUnavailable,
}
impl LooseVehicle {
    pub fn vehicle(&self) -> &CityVehicle {
        &self.vehicle
    }
    pub fn settled(&self) -> bool {
        self.settled
    }
    pub fn held(&self) -> bool {
        self.held
    }
    pub fn hold_reason(&self) -> Option<HoldReason> {
        self.held.then_some(HoldReason::MotionFootprintUnavailable)
    }
    /// Last genuine source plain-car/solver transform. A held actor must use
    /// this value without querying its unavailable ground or creating Physics.
    pub fn retained_transform(&self) -> Option<Transform> {
        self.transform
    }
    pub fn active_this_step(&self) -> bool {
        self.active
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ContactEvent {
    pub a: Key,
    pub b: Key,
    pub contact: Contact,
    /// Present only after the actual same-lease transfer, before resolution.
    pub detached: Option<CityActorId>,
    /// Source crash() notification occurs before both owned dent mutations.
    pub crash: bool,
    /// Source crash mass is the heavier actual body, not a generic car default.
    pub mass: f64,
    pub kinematic_a: bool,
    pub kinematic_b: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Counters {
    pub queries: usize,
    pub candidates: usize,
    pub pairs: usize,
    pub moved: usize,
    pub held: usize,
    pub resumed: usize,
    pub standing_queries: usize,
    pub standing_circles: usize,
    pub standing_hits: usize,
    pub standing_resolved: usize,
    pub standing_work: usize,
}
pub struct NativeMotion {
    loose: Vec<LooseVehicle>,
    indices: Vec<Option<usize>>,
    done: Vec<Option<CityActorId>>,
    seen: Vec<Option<CityActorId>>,
    active: Vec<CityActorId>,
    candidates: Candidates,
    events: Vec<ContactEvent>,
    limits: Limits,
    fatal: Option<Error>,
    advanced: bool,
    guarded: bool,
    counters: Counters,
    standing: StandingCircles,
    standing_hits: Vec<StandingHit>,
    standing_pending: bool,
    return_slot: Arc<AtomicU64>,
}
impl NativeMotion {
    pub fn new(limits: Limits) -> Result<Self, Error> {
        if limits.loose > 4096
            || limits.slots > 1_048_576
            || limits.loose > limits.slots
            || limits.candidates > 16384
            || limits.events > 65536
            || limits.pairs > 1_048_576
        {
            return Err(Error::Limit);
        }
        fn reserve<T>(n: usize) -> Result<Vec<T>, Error> {
            let mut v = Vec::new();
            v.try_reserve_exact(n).map_err(|_| Error::Limit)?;
            Ok(v)
        }
        let loose = reserve(limits.loose)?;
        let mut indices = reserve(limits.slots)?;
        indices.resize(limits.slots, None);
        let mut done = reserve(limits.slots)?;
        done.resize(limits.slots, None);
        let mut seen = reserve(limits.slots)?;
        seen.resize(limits.slots, None);
        Ok(Self {
            loose,
            indices,
            done,
            seen,
            active: reserve(limits.loose)?,
            candidates: Candidates {
                values: reserve(limits.candidates)?,
                cap: limits.candidates,
            },
            events: reserve(limits.events)?,
            limits,
            fatal: None,
            advanced: false,
            guarded: false,
            counters: Default::default(),
            standing: StandingCircles {
                values: reserve(8192)?,
                cap: 8192,
            },
            standing_hits: reserve(limits.pairs.min(16384))?,
            standing_pending: false,
            return_slot: Arc::new(AtomicU64::new(0)),
        })
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn visit_cycle_cars_mut(
        &mut self,
        visit: &mut impl FnMut(
            CityActorId,
            &mut sop_core::driving::Car,
        ) -> Result<(), sop_core::network::NetworkError>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        let result = self
            .loose
            .iter_mut()
            .filter(|v| v.vehicle.car.two_wheel().is_some())
            .try_for_each(|v| {
                visit(v.vehicle.id(), &mut v.vehicle.car).map_err(|_| Error::Provider)
            });
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn mounted_riders(&self) -> usize {
        self.loose
            .iter()
            .filter(|v| v.vehicle.car.two_wheel().is_some() && v.vehicle.car.rider.is_some())
            .count()
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        let i = self.index(id)?;
        Some(&mut self.loose[i].vehicle)
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; standalone four-wheel harness remains compatible"
    )]
    pub fn advance_cycle_presentation(&mut self, dt: f64) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if !dt.is_finite() || dt < 0. {
            return Err(Error::Invalid);
        }
        let result = (|| {
            for v in &mut self.loose {
                if v.vehicle.car.two_wheel().is_some() {
                    v.vehicle
                        .car
                        .advance_cycle_lean(dt)
                        .and_then(|_| v.vehicle.car.advance_cycle_rider(dt, false))
                        .map_err(Error::Contact)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    pub fn loose(&self) -> &[LooseVehicle] {
        &self.loose
    }
    pub fn events(&self) -> &[ContactEvent] {
        &self.events
    }
    pub fn fatal(&self) -> Option<Error> {
        self.fatal
    }
    pub fn frame_pending(&self) -> bool {
        self.advanced
    }
    pub fn counters(&self) -> Counters {
        self.counters
    }
    pub fn scratch_bytes(&self) -> usize {
        64 + self.loose.capacity() * std::mem::size_of::<LooseVehicle>()
            + self.indices.capacity() * std::mem::size_of::<Option<usize>>()
            + (self.done.capacity() + self.seen.capacity())
                * std::mem::size_of::<Option<CityActorId>>()
            + self.active.capacity() * std::mem::size_of::<CityActorId>()
            + self.candidates.values.capacity() * std::mem::size_of::<Key>()
            + self.events.capacity() * std::mem::size_of::<ContactEvent>()
            + self.standing.values.capacity() * std::mem::size_of::<StandingCircle>()
            + self.standing_hits.capacity() * std::mem::size_of::<StandingHit>()
    }
    fn index(&self, id: CityActorId) -> Option<usize> {
        self.indices
            .get(id.slot() as usize)
            .copied()
            .flatten()
            .filter(|&i| self.loose[i].vehicle.id() == id)
    }
    /// Host calls before advancing Game/Clock/Traffic, so a streaming hold cannot
    /// leave half of the shared actor frame advanced. Stationary settled loose
    /// cars do not require world queries, exactly like the source mover list.
    pub fn ready(&self, ground: &impl Ground, dt: f64) -> bool {
        self.fatal.is_none()
            && dt.is_finite()
            && dt > 0.
            && dt <= 0.05
            && self.loose.iter().all(|v| {
                v.settled && !native_coast::moving(&v.vehicle.car)
                    || native_car::ready(&v.vehicle.car, ground, dt)
            })
    }
    /// Source loose mover phase, after the player and before frozen obstacle
    /// snapshot/Traffic.update. Newly shunted cars join the NEXT mover list.
    #[allow(
        dead_code,
        reason = "All-ready reference API; the bounded-map host uses individual guarded holds"
    )]
    pub fn advance_loose(
        &mut self,
        ground: &impl Ground,
        dt: f64,
        paused: bool,
    ) -> Result<bool, Error> {
        self.advance(ground, dt, paused, false)
    }
    /// NativeKnownActors map-edge policy: one missing loose footprint holds
    /// only that actor. The foreground must gate on its own Game footprint,
    /// never on the strict all-loose ready() above.
    pub fn advance_loose_guarded(
        &mut self,
        ground: &impl Ground,
        dt: f64,
        paused: bool,
    ) -> Result<bool, Error> {
        self.advance(ground, dt, paused, true)
    }
    fn advance(
        &mut self,
        ground: &impl Ground,
        dt: f64,
        paused: bool,
        guarded: bool,
    ) -> Result<bool, Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if paused || dt == 0. {
            return Ok(false);
        }
        if self.advanced {
            return Err(Error::Sequence);
        }
        if !dt.is_finite() || dt < 0. || dt > 0.05 {
            return Err(Error::Invalid);
        }
        if !guarded && !self.ready(ground, dt) {
            return Err(Error::Unready);
        }
        self.active.clear();
        self.standing_pending = false;
        self.events.clear();
        self.counters = Default::default();
        self.guarded = guarded;
        for v in &mut self.loose {
            v.active = false;
            // Invalid stored body state is an error, not a streaming hold.
            if let Err(e) = body_contact::validate(&v.vehicle.car) {
                let e = Error::Contact(e);
                self.fatal = Some(e);
                return Err(e);
            }
            if guarded && !native_car::ready(&v.vehicle.car, ground, dt) {
                v.held = true;
                v.vehicle.car.vx = 0.;
                v.vehicle.car.vy = 0.;
                v.vehicle.car.w = 0.;
                v.vehicle.car.braking = true;
                self.counters.held += 1;
                continue;
            }
            let resumed = v.held;
            v.held = false;
            self.counters.resumed += usize::from(resumed);
            let moving = native_coast::moving(&v.vehicle.car);
            if moving || !v.settled || resumed {
                v.settled = !moving;
                self.active.push(v.vehicle.id());
                v.active = true;
                if let Err(e) = native_car::advance(
                    &mut v.vehicle.car,
                    &mut v.vehicle.support,
                    ground,
                    None,
                    dt,
                ) {
                    let e = Error::Motion(e);
                    self.fatal = Some(e);
                    return Err(e);
                }
                self.counters.moved += 1;
                match presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground) {
                    Ok(pose) => v.transform = Some(pose),
                    Err(_) => {
                        self.fatal = Some(Error::MissingBody);
                        return Err(Error::MissingBody);
                    }
                }
            }
        }
        self.advanced = true;
        Ok(true)
    }
    /// Close an already advanced loose phase when its matching controller call
    /// reports Held. No stale frozen hash, movement, clock or impulse is replayed.
    pub fn finish_frame_without_contacts(&mut self) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if !self.advanced {
            return Err(Error::Sequence);
        }
        self.advanced = false;
        self.standing_pending = false;
        self.events.clear();
        Ok(())
    }
    /// Source active pair pass for the admitted player + owned loose bodies.
    /// No trams/crowd/responders/static props are invented by this profile.
    pub fn collide(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_with_cycles(game, traffic, ground, &mut NoCycleEffects)
    }
    pub fn collide_with_cycles(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if game.paused {
            return Ok(());
        }
        if !self.advanced {
            return Err(Error::Sequence);
        }
        self.advanced = false;
        self.done.fill(None);
        let result = self.collide_inner(game, traffic, ground, effects);
        self.standing_pending = result.is_ok();
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    /// Source second body pass. All capsule hits are collected before any
    /// standing resolution; one detached agent cannot resolve later queued hits.
    pub fn collide_standing(
        &mut self,
        game: &mut Game,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_standing_with_cycles(game, traffic, ground, &mut NoCycleEffects)
    }
    pub fn collide_standing_with_cycles(
        &mut self,
        game: &mut Game,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if game.paused {
            return Ok(());
        }
        if !self.standing_pending {
            return Err(Error::Sequence);
        }
        self.standing_pending = false;
        let result = self.standing_inner(game, traffic, ground, effects);
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    fn standing_work(&mut self) -> Result<(), Error> {
        let cap = self.limits.pairs.saturating_mul(64).min(1_000_000);
        if self.counters.standing_work == cap {
            return Err(Error::Limit);
        }
        self.counters.standing_work += 1;
        Ok(())
    }
    fn standing_inner(
        &mut self,
        game: &mut Game,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        self.candidates.values.clear();
        self.standing_hits.clear();
        traffic.traffic_actors(&mut self.candidates)?;
        for ai in 0..self.candidates.values.len() {
            let Key::City(actor) = self.candidates.values[ai] else {
                return Err(Error::Provider);
            };
            let a = traffic.vehicle(actor).ok_or(Error::Provider)?;
            if sop_core::interaction::distance(a.car.vx, a.car.vy) < 0.3 {
                continue;
            }
            let capsule = body_contact::StandingCapsule::new(&a.car).map_err(Error::Contact)?;
            let center = [a.car.x, a.car.y];
            let height = a.support.height;
            self.standing.values.clear();
            traffic.resting_circles(center, 8., &mut self.standing)?;
            self.counters.standing_queries += 1;
            for oi in 0..self.standing.values.len() {
                self.standing_work()?;
                self.counters.standing_circles += 1;
                let circle = self.standing.values[oi];
                if circle.body == Key::City(actor) {
                    continue;
                }
                let bheight = match circle.body {
                    Key::Foreground => game.car_support.height,
                    Key::City(id) => {
                        if let Some(i) = self.index(id) {
                            self.loose[i].vehicle.support.height
                        } else if traffic.vehicle(id).is_some() {
                            continue;
                        } else {
                            return Err(Error::Provider);
                        }
                    }
                };
                if body_contact::apart(height, bheight) {
                    continue;
                }
                let Some(hit) = capsule
                    .sample(circle.point, circle.radius)
                    .map_err(Error::Contact)?
                else {
                    continue;
                };
                let mut existing = None;
                for hi in 0..self.standing_hits.len() {
                    self.standing_work()?;
                    let h = self.standing_hits[hi];
                    if h.actor == actor && h.body == circle.body {
                        existing = Some(hi);
                        break;
                    }
                }
                if let Some(i) = existing {
                    if hit.penetration > self.standing_hits[i].pen {
                        self.standing_hits[i].pen = hit.penetration;
                        self.standing_hits[i].closing = hit.closing;
                    }
                } else {
                    if self.standing_hits.len() == self.limits.pairs.min(16384) {
                        return Err(Error::Limit);
                    }
                    self.standing_hits.push(StandingHit {
                        actor,
                        body: circle.body,
                        pen: hit.penetration,
                        closing: hit.closing,
                    });
                    self.counters.standing_hits += 1;
                }
            }
        }
        for i in 0..self.standing_hits.len() {
            self.standing_work()?;
            let hit = self.standing_hits[i];
            if traffic.vehicle(hit.actor).is_none() || (hit.closing <= 3.5 && hit.pen < 0.25) {
                continue;
            }
            self.resolve_standing(game, traffic, ground, hit, effects)?;
        }
        Ok(())
    }
    fn resolve_standing(
        &mut self,
        game: &mut Game,
        traffic: &mut impl StandingTrafficAccess,
        ground: &impl Ground,
        hit: StandingHit,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        let a = traffic.vehicle(hit.actor).ok_or(Error::Provider)?;
        let bi = match hit.body {
            Key::Foreground => None,
            Key::City(id) => Some(self.index(id).ok_or(Error::Provider)?),
        };
        let (b, bsupport) = if let Some(i) = bi {
            (&self.loose[i].vehicle.car, &self.loose[i].vehicle.support)
        } else {
            (&game.car, &game.car_support)
        };
        let kinematic_b = bi.is_some_and(|i| self.loose[i].held);
        if !native_car::ready(&a.car, ground, 0.05) {
            return Err(Error::Unready);
        }
        if kinematic_b {
            if bsupport.height.is_none_or(|z| !z.is_finite())
                || bi.is_some_and(|i| self.loose[i].transform.is_none())
            {
                return Err(Error::MissingBody);
            }
        } else {
            if !native_car::ready(b, ground, 0.05) {
                return Err(Error::Unready);
            }
            presentation::car_transform(b, bsupport, ground).map_err(|_| Error::MissingBody)?;
        }
        presentation::car_transform(&a.car, &a.support, ground).map_err(|_| Error::MissingBody)?;
        let ca = a.car.collision_circles().map_err(Error::Contact)?;
        let cb = b.collision_circles().map_err(Error::Contact)?;
        let shunt = hit.closing > 3.5;
        if self.events.len() == self.limits.events {
            return Err(Error::Limit);
        }
        if shunt && self.loose.len() + self.reserved_returns() >= self.limits.loose {
            return Err(Error::Limit);
        }
        if shunt {
            effects.preflight(Key::City(hit.actor), &a.car)?;
        }
        let ai = if shunt {
            if hit.actor.slot() as usize >= self.indices.len() {
                return Err(Error::Provider);
            }
            let v = traffic.take_for_shunt(hit.actor).ok_or(Error::Provider)?;
            let actual = v.id();
            let i = self.loose.len();
            self.loose.push(LooseVehicle {
                vehicle: v,
                settled: false,
                held: false,
                transform: None,
                active: false,
            });
            if actual != hit.actor {
                return Err(Error::Provider);
            }
            self.indices[hit.actor.slot() as usize] = Some(i);
            Some(i)
        } else {
            None
        };
        let b_role = if hit.body == Key::Foreground && game.driving {
            Role::Player
        } else {
            Role::Loose
        };
        let (a, b) = if let Some(ai) = ai {
            if let Some(bi) = bi {
                let (left, right) = self.loose.split_at_mut(ai);
                (&mut right[0].vehicle.car, &mut left[bi].vehicle.car)
            } else {
                (&mut self.loose[ai].vehicle.car, &mut game.car)
            }
        } else if let Some(bi) = bi {
            (
                &mut traffic.vehicle_mut(hit.actor).ok_or(Error::Provider)?.car,
                &mut self.loose[bi].vehicle.car,
            )
        } else {
            (
                &mut traffic.vehicle_mut(hit.actor).ok_or(Error::Provider)?.car,
                &mut game.car,
            )
        };
        if shunt {
            effects.throw_rider(
                Key::City(hit.actor),
                a,
                [a.vx, a.vy],
                u8::from(hit.closing > 9.),
            )?;
        }
        let ia = if shunt { 1. / a.mass() } else { 0. };
        let ib = if kinematic_b { 0. } else { 1. / b.mass() };
        let contact = body_contact::resolve(
            a,
            if shunt { Role::Loose } else { Role::Traffic },
            &ca,
            ia,
            b,
            b_role,
            &cb,
            ib,
        )
        .map_err(Error::Contact)?;
        self.events.push(ContactEvent {
            a: Key::City(hit.actor),
            b: hit.body,
            contact,
            detached: shunt.then_some(hit.actor),
            crash: contact.impulse && contact.hit >= 1.2,
            mass: a.mass().max(b.mass()),
            kinematic_a: !shunt,
            kinematic_b,
        });
        if shunt {
            body_contact::smash_for_roles(a, Role::Loose, b, b_role, contact, true, false)
                .map_err(Error::Contact)?;
        }
        if let Some(i) = bi {
            self.loose[i].settled = false;
        }
        for i in [ai, bi].into_iter().flatten() {
            if !self.loose[i].held {
                let v = &mut self.loose[i];
                v.transform = Some(
                    presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground)
                        .map_err(|_| Error::MissingBody)?,
                );
            }
        }
        self.counters.standing_resolved += 1;
        Ok(())
    }
    fn collide_inner(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        let mut foreground_done = false;
        let count = self.active.len() + usize::from(game.driving);
        for index in 0..count {
            let a = if game.driving && index == 0 {
                foreground_done = true;
                Key::Foreground
            } else {
                let id = self.active[index - usize::from(game.driving)];
                self.done[id.slot() as usize] = Some(id);
                Key::City(id)
            };
            let (ca, center) = match a {
                Key::Foreground => (
                    game.car.collision_circles().map_err(Error::Contact)?,
                    [game.car.x, game.car.y],
                ),
                Key::City(id) => {
                    let c = &self.loose[self.index(id).ok_or(Error::Provider)?]
                        .vehicle
                        .car;
                    (c.collision_circles().map_err(Error::Contact)?, [c.x, c.y])
                }
            };
            self.candidates.values.clear();
            traffic.candidates(center, 8., &mut self.candidates)?;
            self.counters.queries += 1;
            self.seen.fill(None);
            let mut saw_foreground = false;
            for ci in 0..self.candidates.values.len() {
                self.counters.candidates += 1;
                let b = self.candidates.values[ci];
                if a == b {
                    continue;
                }
                match b {
                    Key::Foreground => {
                        if foreground_done || saw_foreground {
                            continue;
                        }
                        saw_foreground = true;
                    }
                    Key::City(id) => {
                        let slot = id.slot() as usize;
                        if slot >= self.seen.len() {
                            return Err(Error::Provider);
                        }
                        if self.done[slot] == Some(id) || self.seen[slot] == Some(id) {
                            continue;
                        }
                        self.seen[slot] = Some(id);
                    }
                }
                if self.counters.pairs == self.limits.pairs {
                    return Err(Error::Limit);
                }
                self.counters.pairs += 1;
                self.pair(game, traffic, ground, a, b, &ca, effects)?;
            }
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)] // Actual source bodies, frozen circles and effects remain separate owners.
    fn pair(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
        a: Key,
        b: Key,
        ca: &body_contact::Circles,
        effects: &mut impl CycleEffects,
    ) -> Result<(), Error> {
        let ai = match a {
            Key::Foreground => None,
            Key::City(id) => Some(self.index(id).ok_or(Error::Provider)?),
        };
        let bi = match b {
            Key::Foreground => None,
            Key::City(id) => self.index(id),
        };
        let (ac, asupport) = if let Some(i) = ai {
            (&self.loose[i].vehicle.car, &self.loose[i].vehicle.support)
        } else {
            (&game.car, &game.car_support)
        };
        let (bc, bsupport, is_traffic) = match b {
            Key::Foreground => (&game.car, &game.car_support, false),
            Key::City(id) => {
                if let Some(i) = bi {
                    (
                        &self.loose[i].vehicle.car,
                        &self.loose[i].vehicle.support,
                        false,
                    )
                } else {
                    let v = traffic.vehicle(id).ok_or(Error::Provider)?;
                    (&v.car, &v.support, true)
                }
            }
        };
        // Source main's near is an axis-aligned strict box, not a circle.
        let dx = ac.x - bc.x;
        let dy = ac.y - bc.y;
        let (az, bz) = (asupport.height, bsupport.height);
        if dx.abs() >= 7. || dy.abs() >= 7. || body_contact::apart(az, bz) {
            return Ok(());
        }
        let cb = bc.collision_circles().map_err(Error::Contact)?;
        if !body_contact::touching(ca, &cb) {
            return Ok(());
        }
        let ar_ready = native_car::ready(ac, ground, 0.05);
        let br_ready = native_car::ready(bc, ground, 0.05);
        let kinematic_a = ai.is_some_and(|i| self.loose[i].held);
        // An already-held Traffic actor remains in Traffic until its real
        // footprint is available; it cannot be detached into unready coast.
        let kinematic_b =
            bi.is_some_and(|i| self.loose[i].held) || (self.guarded && is_traffic && !br_ready);
        if !self.guarded && (!ar_ready || !br_ready) {
            return Ok(());
        }
        if self.guarded {
            if (!ar_ready && !kinematic_a) || (!br_ready && !kinematic_b) {
                return Err(Error::Unready);
            }
            for (i, z, kinematic) in [(ai, az, kinematic_a), (bi, bz, kinematic_b)] {
                if kinematic
                    && (z.is_none_or(|z| !z.is_finite())
                        || i.is_some_and(|i| self.loose[i].transform.is_none()))
                {
                    return Err(Error::MissingBody);
                }
            }
            if kinematic_a && kinematic_b {
                return Ok(());
            }
        }
        // Missing actual body placement is refused before detach, separation,
        // impulses or dents. Unexpected later provider changes remain fatal.
        if !kinematic_a {
            presentation::car_transform(ac, asupport, ground).map_err(|_| Error::MissingBody)?;
        }
        if !kinematic_b {
            presentation::car_transform(bc, bsupport, ground).map_err(|_| Error::MissingBody)?;
        }
        let closing = body_contact::center_closing(ac, bc);
        let shunt = is_traffic && !kinematic_b && closing > 3.5;
        if shunt {
            effects.preflight(b, bc)?;
        }
        if self.events.len() == self.limits.events {
            return Err(Error::Limit);
        }
        if shunt && self.loose.len() + self.reserved_returns() >= self.limits.loose {
            return Err(Error::Limit);
        }
        let mut bi = bi;
        let detached = if shunt {
            let Key::City(id) = b else {
                return Err(Error::Provider);
            };
            if id.slot() as usize >= self.indices.len() {
                return Err(Error::Provider);
            }
            let vehicle = traffic.take_for_shunt(id).ok_or(Error::Provider)?;
            let actual = vehicle.id();
            let i = self.loose.len();
            // Own the lease BEFORE any subsequent failure or body mutation.
            self.loose.push(LooseVehicle {
                vehicle,
                settled: false,
                held: false,
                transform: None,
                active: false,
            });
            if actual != id {
                return Err(Error::Provider);
            }
            self.indices[id.slot() as usize] = Some(i);
            bi = Some(i);
            Some(id)
        } else {
            None
        };
        let ar = if a == Key::Foreground && game.driving {
            Role::Player
        } else {
            Role::Loose
        };
        let br = if is_traffic && !shunt {
            Role::Traffic
        } else if b == Key::Foreground && game.driving {
            Role::Player
        } else {
            Role::Loose
        };
        let (ac, bc) = match (a, b, ai, bi) {
            (Key::Foreground, _, _, Some(bi)) => (&mut game.car, &mut self.loose[bi].vehicle.car),
            (Key::City(_), Key::Foreground, Some(ai), _) => {
                (&mut self.loose[ai].vehicle.car, &mut game.car)
            }
            (_, Key::City(id), Some(ai), None) => (
                &mut self.loose[ai].vehicle.car,
                &mut traffic.vehicle_mut(id).ok_or(Error::Provider)?.car,
            ),
            (_, _, Some(ai), Some(bi)) => {
                if ai < bi {
                    let (l, r) = self.loose.split_at_mut(bi);
                    (&mut l[ai].vehicle.car, &mut r[0].vehicle.car)
                } else {
                    let (l, r) = self.loose.split_at_mut(ai);
                    (&mut r[0].vehicle.car, &mut l[bi].vehicle.car)
                }
            }
            (Key::Foreground, Key::City(id), _, None) => (
                &mut game.car,
                &mut traffic.vehicle_mut(id).ok_or(Error::Provider)?.car,
            ),
            _ => return Err(Error::Provider),
        };
        if shunt {
            effects.throw_rider(b, bc, [ac.vx, ac.vy], u8::from(closing > 9.))?;
        }
        let ia = if kinematic_a { 0. } else { 1. / ac.mass() };
        let ib = if br == Role::Traffic || kinematic_b {
            0.
        } else {
            1. / bc.mass()
        };
        let c = body_contact::resolve(ac, ar, ca, ia, bc, br, &cb, ib).map_err(Error::Contact)?;
        if c.hit > 0. {
            self.events.push(ContactEvent {
                a,
                b,
                contact: c,
                detached,
                crash: c.impulse && c.hit >= 1.2,
                mass: ac.mass().max(bc.mass()),
                kinematic_a,
                kinematic_b,
            });
            body_contact::smash_for_roles(ac, ar, bc, br, c, br != Role::Traffic, false)
                .map_err(Error::Contact)?;
            if let Some(i) = ai {
                self.loose[i].settled = false;
            }
            if let Some(i) = bi {
                self.loose[i].settled = false;
            }
            if a == Key::Foreground || b == Key::Foreground {
                game.last_impact = game.last_impact.max(c.hit);
                game.collisions = game.collisions.saturating_add(1);
            }
            // Publish only actual ready poses after correction. Held bodies
            // retain the prior genuine transform and are never floor-sampled.
            for i in [ai, bi].into_iter().flatten() {
                if !self.loose[i].held {
                    let v = &mut self.loose[i];
                    v.transform = Some(
                        presentation::car_transform(&v.vehicle.car, &v.vehicle.support, ground)
                            .map_err(|_| Error::MissingBody)?,
                    );
                }
            }
        }
        Ok(())
    }
}
