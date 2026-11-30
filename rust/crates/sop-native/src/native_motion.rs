//! Native/MVP body contacts and loose ownership. This consumes the current real
//! Ground provider, not a fabricated source LiveMotionWorld registry.
use sop_core::{
    city_identity::CityActorId,
    driving::{
        body_contact::{self, Contact, Role},
        native_coast,
    },
    play::{Game, Ground, native_car},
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
}
impl LooseVehicle {
    pub fn vehicle(&self) -> &CityVehicle {
        &self.vehicle
    }
    pub fn settled(&self) -> bool {
        self.settled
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
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Counters {
    pub queries: usize,
    pub candidates: usize,
    pub pairs: usize,
    pub moved: usize,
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
    pub fn advance_loose(
        &mut self,
        ground: &impl Ground,
        dt: f64,
        paused: bool,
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
        if !self.ready(ground, dt) {
            return Err(Error::Unready);
        }
        self.active.clear();
        self.events.clear();
        self.counters = Default::default();
        for v in &mut self.loose {
            let moving = native_coast::moving(&v.vehicle.car);
            if moving || !v.settled {
                v.settled = !moving;
                self.active.push(v.vehicle.id());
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
            }
        }
        self.advanced = true;
        Ok(true)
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
        let (ac, az) = if let Some(i) = ai {
            (
                &self.loose[i].vehicle.car,
                self.loose[i].vehicle.support.height,
            )
        } else {
            (&game.car, game.car_support.height)
        };
        let (bc, bz, is_traffic) = match b {
            Key::Foreground => (&game.car, game.car_support.height, false),
            Key::City(id) => {
                if let Some(i) = bi {
                    (
                        &self.loose[i].vehicle.car,
                        self.loose[i].vehicle.support.height,
                        false,
                    )
                } else {
                    let v = traffic.vehicle(id).ok_or(Error::Provider)?;
                    (&v.car, v.support.height, true)
                }
            }
        };
        // Source main's near is an axis-aligned strict box, not a circle.
        let dx = ac.x - bc.x;
        let dy = ac.y - bc.y;
        if dx.abs() >= 7. || dy.abs() >= 7. || body_contact::apart(az, bz) {
            return Ok(());
        }
        let cb = bc.collision_circles().map_err(Error::Contact)?;
        if is_traffic && !body_contact::touching(ca, &cb) {
            return Ok(());
        }
        // Detached motion must have real loaded Native ground; do not shove a
        // body across an unavailable map boundary and later invent its floor.
        if !native_car::ready(ac, ground, 0.05) || !native_car::ready(bc, ground, 0.05) {
            return Ok(());
        }
        let shunt = is_traffic && body_contact::center_closing(ac, bc) > 3.5;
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
        let ia = 1. / ac.mass();
        let ib = if br == Role::Traffic {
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
        }
        Ok(())
    }
}
