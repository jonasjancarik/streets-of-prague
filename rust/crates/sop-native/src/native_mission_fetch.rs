//! Source takeCar/bringCar over actual borrowed city/original owners. This owner
//! stores only a run/mark key, never a cloned body/lease or a movement controller.
use crate::native_motion::{HostBodies, Key, NativeMotion};
use sop_core::{
    driving::Car,
    fetch_mission::{self, Existing, Found},
    play::Ground,
    taxi_mission::{Error, Failure, Family, FetchOutcome, FetchStep, Plan},
};
/// Read-only genuine body lookup. Production uses Actual, borrowing the SAME
/// HostBodies/Motion that participate in normal movement/contacts/ordinary E.
pub trait Cars {
    fn current(&self) -> Option<Key>;
    fn body(&self, key: Key) -> Option<&Car>;
    fn existing(&self, me: [f64; 2], spot: [f64; 2]) -> Result<Option<Found<Key>>, Error>;
}
pub struct Actual<'a, B> {
    bodies: &'a B,
    motion: &'a NativeMotion,
}
impl<'a, B: HostBodies> Actual<'a, B> {
    pub fn new(bodies: &'a B, motion: &'a NativeMotion) -> Self {
        Self { bodies, motion }
    }
}
impl<B: HostBodies> Cars for Actual<'_, B> {
    fn current(&self) -> Option<Key> {
        self.bodies
            .game()
            .driving
            .then_some(self.bodies.controlled_key())
    }
    fn body(&self, key: Key) -> Option<&Car> {
        self.bodies.body(key).map(|b| b.car).or_else(|| match key {
            Key::City(id) => self.motion.vehicle(id).map(|v| &v.car),
            Key::Foreground => None,
        })
    }
    fn existing(&self, me: [f64; 2], spot: [f64; 2]) -> Result<Option<Found<Key>>, Error> {
        if self.motion.fatal().is_some() {
            return Err(Error::Unready("actual Fetch loose owner fault"));
        }
        let keys = self.bodies.keys();
        let mut hosts = [None; 2];
        let mut borrowed = None;
        for (i, key) in keys.into_iter().enumerate() {
            if let Some(key) = key {
                let body = self
                    .bodies
                    .body(key)
                    .ok_or(Error::Unready("actual Fetch hosted body"))?;
                if keys[..i].contains(&Some(key))
                    || self
                        .motion
                        .loose()
                        .iter()
                        .any(|b| Key::City(b.vehicle().id()) == key)
                {
                    return Err(Error::Invalid("duplicate Fetch body ownership"));
                }
                let item = Existing { key, car: body.car };
                if let Some(index) = self.bodies.borrowed_loose_index(key) {
                    if borrowed.is_some() || index > self.motion.loose().len() {
                        return Err(Error::Invalid("Fetch hosted loose insertion"));
                    }
                    borrowed = Some((index, item));
                } else {
                    hosts[i] = Some(item);
                }
            }
        }
        // A body retained through timed In/Out keeps its actual source loose
        // position. No extra scan/replay or tie-order change at GetIn.left.
        let loose = (0..self.motion.loose().len() + usize::from(borrowed.is_some())).map(|i| {
            if borrowed.is_some_and(|(at, _)| at == i) {
                borrowed.expect("matched hosted loose member").1
            } else {
                let b =
                    &self.motion.loose()[i - usize::from(borrowed.is_some_and(|(at, _)| i > at))];
                Existing {
                    key: Key::City(b.vehicle().id()),
                    car: &b.vehicle().car,
                }
            }
        });
        fetch_mission::existing(
            me,
            self.current(),
            spot,
            hosts.into_iter().flatten().chain(loose),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Loading,
    SpawnPostsUnavailable,
}
#[derive(Default)]
pub struct NativeMissionFetch {
    run: Option<u64>,
    mark: Option<Key>,
    at: Option<[f64; 2]>,
    hold: Option<Hold>,
    last_mark: Option<Key>,
    marks: u64,
}
impl NativeMissionFetch {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn owns(&self, key: Key) -> bool {
        self.mark == Some(key)
    }
    pub fn mark(&self) -> Option<Key> {
        self.mark
    }
    pub fn at(&self) -> Option<[f64; 2]> {
        self.at
    }
    pub fn end(&mut self, run: u64) -> Result<(), Error> {
        if self.run.is_some_and(|r| r != run) {
            return Err(Error::Invalid("foreign Fetch cleanup run"));
        }
        // Source does not remove/alter the delivered or abandoned job car.
        self.run = None;
        self.mark = None;
        self.at = None;
        self.hold = None;
        Ok(())
    }
    pub fn tick(
        &mut self,
        run: u64,
        step: FetchStep,
        plan: &Plan,
        me: [f64; 2],
        world: &impl Ground,
        cars: &dyn Cars,
    ) -> Result<FetchOutcome<Key>, Error> {
        if run == 0 || self.run.is_some_and(|r| r != run) || plan.family() != Family::Fetch {
            return Err(Error::Invalid("foreign Fetch run/plan"));
        }
        self.run = Some(run);
        self.hold = None;
        let spot = if step == FetchStep::Take {
            plan.from()
        } else {
            plan.to()
        };
        if step == FetchStep::Take && self.mark.is_none() {
            self.at = Some([spot.x, spot.y]);
            if (me[0] - spot.x).hypot(me[1] - spot.y) > 170. {
                return Ok(FetchOutcome::Pending);
            }
            if !world.ready(spot.x, spot.y) || world.base_cell(spot.x, spot.y) == 255 {
                self.hold = Some(Hold::Loading);
                return Ok(FetchOutcome::Pending);
            }
            if let Some(found) = cars.existing(me, [spot.x, spot.y])? {
                self.marks = self
                    .marks
                    .checked_add(1)
                    .ok_or(Error::Limit("Fetch mark receipt"))?;
                self.mark = Some(found.key);
                self.last_mark = self.mark;
                self.at = Some(found.at);
            } else {
                // No standing-Posts coverage owner is installed. Do not return
                // false clearance, construct a guessed Sedan, or consume/retry RNG.
                self.hold = Some(Hold::SpawnPostsUnavailable);
            }
            // Source first publishes the mark and returns false, even when the
            // same car happens to be occupied already. No same-tick pickup.
            return Ok(FetchOutcome::Pending);
        }
        let key = self
            .mark
            .ok_or(Error::Invalid("Fetch delivery has no real mark"))?;
        let car = cars
            .body(key)
            .ok_or(Error::Unready("actual marked Fetch body"))?;
        self.at = Some(if step == FetchStep::Take {
            [car.x, car.y]
        } else {
            [spot.x, spot.y]
        });
        if car.burnt == Some(true) {
            return Ok(FetchOutcome::Failed(Failure::CarWreck));
        }
        if step == FetchStep::Take {
            return Ok(if cars.current() == Some(key) {
                FetchOutcome::Done {
                    cargo: Some(key),
                    pay: None,
                }
            } else {
                FetchOutcome::Pending
            });
        }
        if fetch_mission::delivered(car, cars.current() == Some(key), [spot.x, spot.y])? {
            Ok(FetchOutcome::Done {
                cargo: None,
                pay: Some(fetch_mission::damage_pay(plan.pay, car.damage)?),
            })
        } else {
            Ok(FetchOutcome::Pending)
        }
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_existing_source_fetch","run":self.run,"mark":self.mark,"target":self.at,"hold":self.hold.map(|h|match h{Hold::Loading=>"loading",Hold::SpawnPostsUnavailable=>"spawn_posts_unavailable"}),"last_mark":self.last_mark,"marks":self.marks,"spawn_ready":false})
    }
}
