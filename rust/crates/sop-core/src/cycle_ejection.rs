//! Ordered source main.throwRider coordinator. The native contact owner must
//! pre-reserve actual Crowd/render/bag resources before the same leased shunt.
use crate::driving::{Car, body_contact, cycle::bags};
use crate::{
    city_identity::{CityActorId, CityIds},
    crowd::{Crowd, Environment, Person, Wardrobe},
    network::{NetworkError, WalkGraph},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    AssetNotReady,
    Contact(body_contact::Error),
    Crowd(NetworkError),
    Bag(bags::Error),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ejected {
    pub person: CityActorId,
    pub bag: Option<u64>,
}
pub struct Context<'a> {
    pub graph: &'a WalkGraph,
    pub env: &'a dyn Environment,
    pub ids: &'a CityIds,
    pub crowd: &'a mut Crowd,
    pub bags: &'a mut bags::Bags,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub ready: &'a mut dyn FnMut(&Person) -> bool,
    pub height: &'a mut dyn FnMut(f64, f64) -> Result<f64, bags::Error>,
}
#[derive(Default)]
pub struct ThrowRider {
    fault: Option<Error>,
    work: usize,
}
/// One actual callback, never a speculative rider. Native retains its full ID
/// and linear contact stamp separately. No person lease is issued here.
pub struct PreparedThrow {
    position: [f64; 3],
    velocity: [f64; 2],
    hurt: u8,
    rider: crate::driving::cycle::RiderLook,
    left: [f64; 2],
    point: [f64; 2],
    probe_work: usize,
    cursor: crate::crowd::SpawnAtCursor,
}
impl PreparedThrow {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() - std::mem::size_of::<crate::crowd::SpawnAtCursor>()
            + self.cursor.retained_bytes()
    }
    pub fn work(&self) -> usize {
        self.probe_work + self.cursor.work()
    }
    pub fn complete(&self) -> bool {
        self.cursor.complete()
    }
    pub fn matches(&self, car: &Car, velocity: [f64; 2], hurt: u8) -> bool {
        [car.x, car.y, car.h] == self.position
            && velocity == self.velocity
            && hurt == self.hurt
            && car.cycle_rider() == Some(self.rider)
    }
    pub fn advance(
        &mut self,
        c: &mut Context<'_>,
        support: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<crate::crowd::SpawnProgress, Error> {
        c.crowd
            .advance_spawn_at_cursor(&mut self.cursor, c.env, c.wardrobe, c.random, support)
            .map_err(Error::Crowd)
    }
    pub fn cancel(self, crowd: &mut Crowd) -> Result<(), Error> {
        crowd
            .cancel_spawn_at_cursor(self.cursor)
            .map_err(Error::Crowd)
    }
}
impl ThrowRider {
    pub fn prepare_actual(
        car: &Car,
        velocity: [f64; 2],
        hurt: u8,
        c: &mut Context<'_>,
    ) -> Result<PreparedThrow, Error> {
        body_contact::validate(car).map_err(Error::Contact)?;
        let rider = car.cycle_rider().ok_or(Error::Invalid)?;
        if !velocity.into_iter().all(f64::is_finite) || hurt > 2 {
            return Err(Error::Invalid);
        }
        let off = car.dimensions().width / 2. + 0.5;
        let mut left = [-car.h.sin(), car.h.cos()];
        if velocity[0] * left[0] + velocity[1] * left[1] < 0. {
            left[0] = -left[0];
            left[1] = -left[1];
        }
        let probe = [car.x + left[0] * off, car.y + left[1] * off];
        let mut probe_work = 1;
        let blocked = if c.env.cell(probe[0], probe[1]).map_err(Error::Crowd)? != 0 {
            true
        } else {
            probe_work += 1;
            c.env
                .fence(probe[0], probe[1], 0.15, 0.)
                .map_err(Error::Crowd)?
        };
        if blocked {
            left[0] = -left[0];
            left[1] = -left[1];
        }
        let point = [car.x + left[0] * off, car.y + left[1] * off];
        let cursor = c
            .crowd
            .begin_spawn_at_cursor(c.graph, point, Some(rider))
            .map_err(Error::Crowd)?;
        Ok(PreparedThrow {
            position: [car.x, car.y, car.h],
            velocity,
            hurt,
            rider,
            left,
            point,
            probe_work,
            cursor,
        })
    }
    pub fn run_prepared(
        &mut self,
        car: &mut Car,
        c: &mut Context<'_>,
        capacity: &mut crate::city_identity::ActorCapacity,
        prepared: &PreparedThrow,
    ) -> Result<Option<Ejected>, Error> {
        if !prepared.matches(car, prepared.velocity, prepared.hurt) || !prepared.complete() {
            return Err(Error::Invalid);
        }
        self.run_inner(
            car,
            prepared.velocity,
            prepared.hurt,
            c,
            Some(capacity),
            Some(prepared),
        )
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    /// Charge this actual work into the owning whole contact-step budget.
    pub fn work(&self) -> usize {
        self.work
    }
    pub fn run(
        &mut self,
        car: &mut Car,
        velocity: [f64; 2],
        hurt: u8,
        c: &mut Context<'_>,
    ) -> Result<Option<Ejected>, Error> {
        self.run_inner(car, velocity, hurt, c, None, None)
    }
    pub fn run_with_capacity(
        &mut self,
        car: &mut Car,
        velocity: [f64; 2],
        hurt: u8,
        c: &mut Context<'_>,
        capacity: &mut crate::city_identity::ActorCapacity,
    ) -> Result<Option<Ejected>, Error> {
        self.run_inner(car, velocity, hurt, c, Some(capacity), None)
    }
    fn run_inner(
        &mut self,
        car: &mut Car,
        velocity: [f64; 2],
        hurt: u8,
        c: &mut Context<'_>,
        mut capacity: Option<&mut crate::city_identity::ActorCapacity>,
        prepared: Option<&PreparedThrow>,
    ) -> Result<Option<Ejected>, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        self.work = 0;
        if car.two_wheel().is_none() {
            return Ok(None);
        }
        if !velocity.into_iter().all(f64::is_finite) || hurt > 2 {
            return Err(Error::Invalid);
        }
        body_contact::validate(car).map_err(Error::Contact)?;
        let rider = car.cycle_rider();
        if rider.is_some() && prepared.is_none() {
            if let Some(capacity) = capacity.as_deref() {
                c.crowd
                    .preflight_spawn_at_with_capacity(c.graph, c.ids, capacity)
            } else {
                c.crowd.preflight_spawn_at(c.graph, c.ids)
            }
            .map_err(Error::Crowd)?;
            if car.courier.is_some() {
                c.bags.can_drop().map_err(Error::Bag)?;
            }
        }
        // Everything below is source-execution phase. Unexpected failure latches a
        // nonretryable owner while all already-created leases/state stay retained.
        let result = (|| {
            car.tip_cycle(velocity[0], velocity[1])
                .map_err(Error::Contact)?;
            let Some(rider) = rider else {
                return Ok(None);
            };
            let (left, point) = if let Some(prepared) = prepared {
                if !c
                    .crowd
                    .prepared_spawn_at_matches(prepared.point, Some(prepared.rider))
                {
                    return Err(Error::Invalid);
                }
                self.work = prepared.work();
                (prepared.left, prepared.point)
            } else {
                let off = car.dimensions().width / 2. + 0.5;
                let mut left = [-car.h.sin(), car.h.cos()];
                if velocity[0] * left[0] + velocity[1] * left[1] < 0. {
                    left[0] = -left[0];
                    left[1] = -left[1];
                }
                let probe = [car.x + left[0] * off, car.y + left[1] * off];
                self.work += 1;
                let blocked = if c.env.cell(probe[0], probe[1]).map_err(Error::Crowd)? != 0 {
                    true
                } else {
                    self.work += 1;
                    c.env
                        .fence(probe[0], probe[1], 0.15, 0.)
                        .map_err(Error::Crowd)?
                };
                if blocked {
                    left[0] = -left[0];
                    left[1] = -left[1];
                }
                let point = [car.x + left[0] * off, car.y + left[1] * off];
                let prepared = c
                    .crowd
                    .prepare_spawn_at(c.graph, c.env, point, Some(rider), c.wardrobe, c.random)
                    .map(|_| ());
                self.work += c.crowd.last_work();
                prepared.map_err(Error::Crowd)?;
                (left, point)
            };
            let _ = point;
            let person = if let Some(capacity) = capacity.as_deref_mut() {
                c.crowd.admit_with_capacity(c.ids, capacity, c.ready)
            } else {
                c.crowd.admit(c.ids, c.ready)
            }
            .map_err(Error::Crowd)?
            .ok_or(Error::AssetNotReady)?;
            self.work += 1;
            c.crowd
                .knock(
                    person,
                    [
                        velocity[0] * 0.7 + left[0] * 2.,
                        velocity[1] * 0.7 + left[1] * 2.,
                    ],
                    hurt,
                    c.random,
                )
                .map_err(Error::Crowd)?;
            c.crowd
                .run_after_getup(person, [left[0] * 5., left[1] * 5.])
                .map_err(Error::Crowd)?;
            let bag = if let Some(colour) = car.courier {
                self.work += 1;
                Some(
                    c.bags
                        .drop_at(
                            [
                                car.x + left[0] * (car.dimensions().width / 2. + 0.35)
                                    - car.h.cos() * 0.4,
                                car.y + left[1] * (car.dimensions().width / 2. + 0.35)
                                    - car.h.sin() * 0.4,
                            ],
                            colour,
                            car.h,
                            c.height,
                        )
                        .map_err(Error::Bag)?,
                )
            } else {
                None
            };
            car.courier = None;
            car.rider = None;
            car.rider_seed = None;
            Ok(Some(Ejected { person, bag }))
        })();
        if let Err(e) = result {
            self.fault = Some(e);
        }
        result
    }
}
