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
    fn source_membership(&self,_key:Key)->Result<(bool,Option<u64>),Error>{Ok((false,None))}
    fn current(&self) -> Option<Key>;
    fn body(&self, key: Key) -> Option<&Car>;
    fn existing_fire(&self,_me:[f64;2],_spot:[f64;2],_blazing:&mut dyn FnMut(Key)->bool)->Result<Option<Found<Key>>,Error>{Err(Error::Unready("actual Fire parked membership"))}
    fn existing(&self, me: [f64; 2], spot: [f64; 2]) -> Result<Option<Found<Key>>, Error>;
}
pub struct Actual<'a, B> {
    bodies: &'a B,
    motion: &'a NativeMotion,
    retired: &'a [sop_core::traffic::CityVehicle],
    parked: Option<&'a crate::native_parking_registry::Registry>,
    traffic:Option<&'a crate::native_traffic::NativeTraffic>,
    retained_parked:Option<&'a crate::native_fire_sources::Sources>,
    retained_provider:Option<&'a dyn crate::native_mission_fire::FireJobs>,
    scope: Option<sop_core::city_identity::SourceLooseScope>,
}
impl<'a, B: HostBodies> Actual<'a, B> {
    pub fn new(bodies: &'a B, motion: &'a NativeMotion) -> Self {
        Self { bodies, motion, retired: &[], parked:None, scope:None,traffic:None,retained_parked:None,retained_provider:None }
    }
}
impl<'a,B:HostBodies> Actual<'a,B>{
    pub fn with_traffic(mut self,traffic:&'a crate::native_traffic::NativeTraffic)->Self{self.traffic=Some(traffic);self}
    pub fn with_parked_retained(mut self,source:Option<&'a crate::native_fire_sources::Sources>)->Self{self.retained_parked=source;self}
    pub fn with_retained_provider(mut self,source:Option<&'a dyn crate::native_mission_fire::FireJobs>)->Self{self.retained_provider=source;self}
    pub fn with_source_union(mut self,ids:&sop_core::city_identity::CityIds,epoch:u64,parked:Option<&'a crate::native_parking_registry::Registry>)->Result<Self,Error>{
        if let Some(p)=parked{p.mission_ready(ids,epoch)?;}
        self.scope=Some(ids.source_loose_scope().map_err(|_|Error::Invalid("mission actual Source union"))?);self.parked=parked;Ok(self)
    }
    pub fn with_retired(mut self,retired:&'a [sop_core::traffic::CityVehicle])->Self{self.retired=retired;self}}
impl<B: HostBodies> Cars for Actual<'_, B> {
    fn source_membership(&self,key:Key)->Result<(bool,Option<u64>),Error>{
        let car=self.body(key).ok_or(Error::Unready("mission actual selected body"))?;
        let order=self.scope.as_ref().map(|s|s.position(car.source_loose())).transpose().map_err(|_|Error::Invalid("mission selected Source membership"))?.flatten();
        Ok((matches!(key,Key::City(id) if self.parked.is_some_and(|p|p.mission_body(id).is_some())),order))
    }
    fn current(&self) -> Option<Key> {
        self.bodies
            .game()
            .driving
            .then_some(self.bodies.controlled_key())
    }
    fn body(&self, key: Key) -> Option<&Car> {
        self.bodies.body(key).map(|b| b.car).or_else(||self.bodies.source_storage(key).map(|b|b.0)).or_else(|| match key {
            Key::City(id) => self.motion.vehicle(id).or_else(||self.traffic.and_then(|t|t.vehicle(id))).or_else(||self.retired.iter().find(|v|v.id()==id)).map(|v| &v.car),
            Key::Foreground => None,
        }).or_else(||match key{Key::City(id)=>self.parked.and_then(|p|p.mission_body(id)).map(|b|b.car),Key::Foreground=>None}).or_else(||self.retained_provider.and_then(|p|p.retained_body(key)).map(|b|b.0)).or_else(||match key{Key::City(id)=>self.retained_parked.and_then(|s|s.retained_body(id)).map(|b|b.0),_=>None})
    }
    fn existing_fire(&self,me:[f64;2],spot:[f64;2],blazing:&mut dyn FnMut(Key)->bool)->Result<Option<Found<Key>>,Error>{self.select(|ordered|if let Some(scope)=&self.scope{sop_core::fire_mission::existing_complete(scope,me,self.current(),spot,blazing,ordered)}else{sop_core::fire_mission::existing(me,self.current(),spot,blazing,ordered)})}
    fn existing(&self, me: [f64; 2], spot: [f64; 2]) -> Result<Option<Found<Key>>, Error> {
        self.select(|ordered|if let Some(scope)=&self.scope{fetch_mission::existing_complete(scope,me,self.current(),spot,ordered)}else{fetch_mission::existing(me,self.current(),spot,ordered)})
    }
}
impl<B:HostBodies> Actual<'_,B>{
    fn select<R>(&self,choose:impl FnOnce(&mut dyn Iterator<Item=Existing<'_,Key>>)->Result<R,Error>)->Result<R,Error>{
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
        let parked=self.parked.into_iter().flat_map(|p|p.logical()).map(|p|Existing{key:Key::City(p.id()),car:p.car()});
        let mut ordered=hosts.into_iter().flatten().chain(loose).chain(parked);
        choose(&mut ordered)
    }
}
/// Borrows the existing Rapier Scene; implementations cannot move/allocate a car.
pub trait PlacementQueries {
    fn region(&self, epoch: u64, bounds: [[f64; 2]; 2]) -> Result<bool, Error>;
    #[cfg(feature="rapier-physics")]
    fn mission_region(&self, epoch: u64, bounds: [[f64; 2]; 2]) -> Result<bool, Error> {
        self.region(epoch, bounds)
    }
    fn clear(&self, epoch: u64, car: &Car, matrix: [[f64; 4]; 4]) -> Result<bool, Error>;
}
pub struct Placement<'a> {
    pub queries: &'a dyn PlacementQueries,
    pub epoch: u64,
    pub budget: &'a sop_core::network::GraphBudget,
    pub ids: &'a sop_core::city_identity::CityIds,
    pub pictures: bool,
}
/// Exact Source placement into the same actual loose owner used by ordinary E,
/// movement, R2 adoption, rendering and saves. No parallel body/ID registry.
#[allow(
    clippy::too_many_arguments,
    reason = "Actual host owners are borrowed together for one synchronous Source constructor"
)]
pub fn place_car<G: Ground, B: HostBodies>(
    at: [f64; 2],
    class: sop_core::vehicle::FourWheelClass,
    paint: Option<&str>,
    world: &G,
    bodies: &B,
    motion: &mut NativeMotion,
    resources: Placement<'_>,
    random: &mut dyn FnMut() -> f64,
) -> Result<Option<Found<Key>>, Error> {
    place_car_inner(at,class,paint,world,bodies,None,motion,resources,random)
}
#[allow(clippy::too_many_arguments,reason="Same full Source parked union and existing placement transaction")]
pub fn place_car_with_parked<G: Ground, B: HostBodies>(
    at: [f64; 2],
    class: sop_core::vehicle::FourWheelClass,
    paint: Option<&str>,
    world: &G,
    bodies: &B,
    parked: Option<&crate::native_parking_registry::Registry>,
    motion: &mut NativeMotion,
    resources: Placement<'_>,
    random: &mut dyn FnMut() -> f64,
) -> Result<Option<Found<Key>>, Error> {
    if parked.is_none(){place_car(at,class,paint,world,bodies,motion,resources,random)}else{place_car_inner(at,class,paint,world,bodies,parked,motion,resources,random)}
}
#[allow(clippy::too_many_arguments,reason="One actual placement transaction borrows the complete parked union")]
fn place_car_inner<G: Ground, B: HostBodies>(
    at: [f64; 2],
    class: sop_core::vehicle::FourWheelClass,
    paint: Option<&str>,
    world: &G,
    bodies: &B,
    parked: Option<&crate::native_parking_registry::Registry>,
    motion: &mut NativeMotion,
    resources: Placement<'_>,
    random: &mut dyn FnMut() -> f64,
) -> Result<Option<Found<Key>>, Error> {
    let bounds = sop_core::mission_car::bounds(at)?;
    if !resources.pictures
        || !world.placement_region_ready(bounds)
        || !resources.queries.region(resources.epoch, bounds)?
    {
        return Ok(None);
    }
    motion
        .source_loose_room()
        .map_err(|_| Error::Unready("mission loose destination"))?;
    let reserved =
        sop_core::traffic::CityVehicle::reserve_source_loose(resources.budget, resources.ids)
            .map_err(|_| Error::Unready("mission car prepaid identity/body"))?;
    let candidate = sop_core::mission_car::place(
        class,
        at,
        paint,
        world,
        random,
        &mut |p, r| {
            let hit = |c: &Car| {
                (c.x - p[0]).abs() < r
                    && (c.y - p[1]).abs() < r
                    && (c.x - p[0]).hypot(c.y - p[1]) < r
            };
            for key in bodies.keys().into_iter().flatten() {
                let body = bodies
                    .body(key)
                    .ok_or(Error::Unready("mission parked host"))?;
                if hit(body.car) {
                    return Ok(true);
                }
            }
            Ok(motion.loose().iter().any(|b|hit(&b.vehicle().car))||parked.is_some_and(|p|p.logical().any(|c|hit(c.car()))))
        },
        &mut |car| {
            // The broad search may overlap a permanent hole. A winning
            // body must still retain its complete R2 support footprint.
            let region = sop_core::play::native_car::readiness_region(car, 0.)
                .map_err(|_| Error::Invalid("mission car support footprint"))?;
            if !world.ready_region(region) {
                return Ok(false);
            }
            let mut support = sop_core::support::Support::default();
            support.track(world, car.x, car.y);
            let transform = sop_core::presentation::car_transform(car, &support, world)
                .map_err(|_| Error::Unready("mission car actual support"))?;
            resources.queries.clear(
                resources.epoch,
                car,
                transform.render_matrix_f64().to_cols_array_2d(),
            )
        },
    )?;
    let Some((car, colour)) = candidate else {
        return Ok(None);
    };
    let point = [car.x, car.y];
    let mut support = sop_core::support::Support::default();
    support.track(world, car.x, car.y);
    let vehicle = reserved
        .finish(car, support, colour)
        .map_err(|_| Error::Invalid("mission prepared Source car"))?;
    let key = Key::City(vehicle.id());
    motion
        .insert_source_loose(vehicle, resources.ids, world)
        .map_err(|_| Error::Invalid("mission exact loose publication"))?;
    Ok(Some(Found { key, at: point }))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Loading,
    SpawnPostsUnavailable,
}
#[derive(Default)]
pub struct NativeMissionFetch {
    selected_parked:bool,
    selected_order:Option<u64>,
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
        if run == 0 || self.run.is_some_and(|r| r != run) || !matches!(plan.family(), Family::Fetch | Family::Wreck) {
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
            if !world.ready(spot.x, spot.y) || world.grid_at(spot.x, spot.y) == 255 {
                self.hold = Some(Hold::Loading);
                return Ok(FetchOutcome::Pending);
            }
            if let Some(found) = cars.existing(me, [spot.x, spot.y])? {
                self.marks = self
                    .marks
                    .checked_add(1)
                    .ok_or(Error::Limit("Fetch mark receipt"))?;
                (self.selected_parked,self.selected_order)=cars.source_membership(found.key)?;
                self.mark = Some(found.key);
                self.last_mark = self.mark;
                self.at = Some(found.at);
            } else {
                // The actual host may synchronously install the canonical car
                // after this lookup, with prepaid support/pictures/ownership.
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
        if plan.family() == Family::Wreck {
            return Ok(if sop_core::wreck_mission::finished(car)? { FetchOutcome::Done { cargo: None, pay: None } } else { FetchOutcome::Pending });
        }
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
    pub fn spawn_target(&self) -> Option<[f64; 2]> {
        (self.mark.is_none() && self.hold == Some(Hold::SpawnPostsUnavailable))
            .then_some(self.at)
            .flatten()
    }
    pub fn preflight_spawn(&self) -> Result<Option<[f64; 2]>, Error> {
        if self.spawn_target().is_some() && self.marks == u64::MAX {
            return Err(Error::Limit("Fetch mark receipt"));
        }
        Ok(self.spawn_target())
    }
    pub fn accept_spawn(&mut self, found: Found<Key>) -> Result<(), Error> {
        if self.spawn_target().is_none() {
            return Err(Error::Invalid("mission spawn publication phase"));
        }
        self.marks = self
            .marks
            .checked_add(1)
            .ok_or(Error::Limit("Fetch mark receipt"))?;
        self.selected_parked=false;self.selected_order=None;
        self.mark = Some(found.key);
        self.last_mark = self.mark;
        self.at = Some(found.at);
        self.hold = None;
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_complete_source_fetch","selected_parked":self.selected_parked,"selected_order":self.selected_order,"run":self.run,"mark":self.mark,"target":self.at,"hold":self.hold.map(|h|match h{Hold::Loading=>"loading",Hold::SpawnPostsUnavailable=>"spawn_posts_unavailable"}),"last_mark":self.last_mark,"marks":self.marks,"spawn_ready":false})
    }
}
