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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
pub trait TrafficAccess {
    fn candidates(&self, center: [f64; 2], radius: f64, out: &mut Candidates) -> Result<(), Error>;
    fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle>;
    fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle>;
    /// Move the existing non-Clone CityVehicle/lease out of Traffic::detach.
    /// Must not allocate, replace its body/model, consume RNG, or retire its ID.
    fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle>;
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
        })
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
        self.loose.capacity() * std::mem::size_of::<LooseVehicle>()
            + self.indices.capacity() * std::mem::size_of::<Option<usize>>()
            + (self.done.capacity() + self.seen.capacity())
                * std::mem::size_of::<Option<CityActorId>>()
            + self.active.capacity() * std::mem::size_of::<CityActorId>()
            + self.candidates.values.capacity() * std::mem::size_of::<Key>()
            + self.events.capacity() * std::mem::size_of::<ContactEvent>()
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
        let result = self.collide_inner(game, traffic, ground);
        if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    fn collide_inner(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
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
                self.pair(game, traffic, ground, a, b, &ca)?;
            }
        }
        Ok(())
    }
    fn pair(
        &mut self,
        game: &mut Game,
        traffic: &mut impl TrafficAccess,
        ground: &impl Ground,
        a: Key,
        b: Key,
        ca: &body_contact::Circles,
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
        let shunt = is_traffic && !kinematic_b && body_contact::center_closing(ac, bc) > 3.5;
        if self.events.len() == self.limits.events {
            return Err(Error::Limit);
        }
        if shunt && self.loose.len() == self.limits.loose {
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
            body_contact::smash(ac, bc, c, br != Role::Traffic, false).map_err(Error::Contact)?;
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
