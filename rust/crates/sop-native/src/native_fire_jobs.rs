//! Borrow the existing global Fires/Source owners for a synchronous mission.
//! No second fire map, car owner, renderer or physics step is introduced.
use crate::{
    native_fire_sources, native_fires,
    native_mission_fire::FireJobs,
    native_motion::{Key, NativeMotion},
    native_physics_main,
};
use sop_core::{driving::Car, support::Support, taxi_mission::Error};
use std::cell::RefCell;
pub(crate) struct Jobs<'a, 'p> {
    pub epoch: u64,
    pub fires: &'a mut native_fires::State,
    pub sources: &'a mut native_fire_sources::Sources,
    #[cfg_attr(
        not(feature = "rapier-physics"),
        allow(dead_code, reason = "Source Fire jobs require the R2 Scene")
    )]
    pub physics: &'a RefCell<&'p mut native_physics_main::State>,
    pub offscreen: &'a dyn Fn([f64; 2]) -> bool,
}
/// Borrow only one actual Source store: effects when present, otherwise the
/// same inert mission references. No second Car/reference table is allocated.
pub(crate) fn borrow<'a,'p>(epoch:u64,fires:Option<&'a mut native_fires::State>,sources:Option<&'a mut native_fire_sources::Sources>,physics:&'a RefCell<&'p mut native_physics_main::State>,offscreen:&'a dyn Fn([f64;2])->bool)->(Option<Jobs<'a,'p>>,&'a [sop_core::traffic::CityVehicle]){
    match (fires,sources){
        (Some(fires),Some(sources))=>(Some(Jobs{epoch,fires,sources,physics,offscreen}),&[]),
        (None,Some(sources))=>(None,sources.retired()),
        _=>(None,&[]),
    }
}
pub(crate) fn borrow_complete<'a,'p>(epoch:u64,fires:Option<&'a mut native_fires::State>,sources:Option<&'a mut native_fire_sources::Sources>,physics:&'a RefCell<&'p mut native_physics_main::State>,offscreen:&'a dyn Fn([f64;2])->bool)->(Option<Jobs<'a,'p>>,&'a [sop_core::traffic::CityVehicle],Option<&'a native_fire_sources::Sources>){
    match (fires,sources){
        (None,Some(sources))=>(None,sources.retired(),Some(sources)),
        (fires,sources)=>{let (jobs,cars)=borrow(epoch,fires,sources,physics,offscreen);(jobs,cars,None)}
    }
}
fn invalid(_: impl std::fmt::Debug) -> Error {
    Error::Invalid("actual Fire job effects/retirement")
}
impl FireJobs for Jobs<'_, '_> {
    fn prepare_source_union(&mut self,ids:&sop_core::city_identity::CityIds)->Result<(),Error>{self.sources.ensure_live_room(ids).map_err(invalid)?;self.fires.prepare_source_union(ids).map_err(invalid)}
    fn retained_body(&self,key:Key)->Option<(&Car,&Support)>{match key{Key::City(id)=>self.sources.retained_body(id),_=>None}}
    fn ignite_retired(&mut self,epoch:u64,proof:&crate::native_mission_fire::Ignition)->Result<bool,Error>{
        self.ready(epoch)?;let Key::City(id)=proof.key else{return Ok(false);};
        let support=self.sources.retained_body(id).map(|b|b.1.clone());let Some(car)=self.sources.retained_car_mut(id)else{return Ok(false);};
        proof.validate(car)?;
        if !self.fires.contains(sop_core::fire::Key::City(id)){self.fires.preflight_new_check().map_err(invalid)?;}
        native_fire_sources::Sources::checked_body(sop_core::fire::Key::City(id),car,support.as_ref().unwrap()).map_err(invalid)?;
        if proof.raise{car.damage=car.damage.max(95.);}
        let body=native_fire_sources::Sources::checked_body(sop_core::fire::Key::City(id),car,support.as_ref().unwrap()).map_err(invalid)?;
        self.fires.check(body).map_err(invalid)?;Ok(true)
    }

    fn retired_cars(&self)->&[sop_core::traffic::CityVehicle]{self.sources.retired()}
    fn ready(&self, epoch: u64) -> Result<(), Error> {
        if !cfg!(feature = "rapier-physics") || epoch == 0 || epoch != self.epoch {
            return Err(Error::Unready("actual R2 Fire job effects"));
        }
        #[cfg(feature = "rapier-physics")]
        if self
            .physics
            .borrow()
            .r2_contacts_stamp()
            .map_err(invalid)?
            .0
            != epoch
        {
            return Err(Error::Invalid("foreign Fire job Scene"));
        }
        Ok(())
    }
    fn spawn_ready(&self, epoch: u64) -> Result<(), Error> {
        self.ready(epoch)?;
        self.fires.preflight_new_check().map_err(invalid)
    }
    fn preflight_remove(
        &self,
        epoch: u64,
        key: Key,
        motion: &NativeMotion,
        traffic: &crate::native_traffic::NativeTraffic,
    ) -> Result<(), Error> {
        self.ready(epoch)?;
        let Key::City(id) = key else {
            return Err(Error::Invalid("made Fire job must be City owner"));
        };
        if self.sources.retired().iter().any(|v|v.id()==id){return Ok(());}
        motion.mission_retirement_ready(id).map_err(invalid)?;
        self.sources.preflight_retire_actual(id).map_err(invalid)?;
        traffic
            .source_loose_retirement_ready(
                motion
                    .vehicle(id)
                    .ok_or(Error::Unready("actual Fire removal body"))?,
            )
            .map_err(invalid)
    }
    fn contains(&self, key: Key) -> bool {
        self.fires.contains(native_fire_sources::source_key(key))
    }
    fn preflight(&self, epoch: u64, key: Key, car: &Car, support: &Support) -> Result<(), Error> {
        self.ready(epoch)?;
        if !self.contains(key) {
            self.fires.preflight_new_check().map_err(invalid)?;
        }
        native_fire_sources::Sources::checked_body(
            native_fire_sources::source_key(key),
            car,
            support,
        )
        .map(|_| ())
        .map_err(invalid)
    }
    fn check(&mut self, epoch: u64, key: Key, car: &Car, support: &Support) -> Result<(), Error> {
        self.preflight(epoch, key, car, support)?;
        let body = native_fire_sources::Sources::checked_body(
            native_fire_sources::source_key(key),
            car,
            support,
        )
        .map_err(invalid)?;
        self.fires.check(body).map_err(invalid)
    }
    fn offscreen(&self, point: [f64; 2]) -> bool {
        (self.offscreen)(point)
    }
    fn remove(
        &mut self,
        epoch: u64,
        key: Key,
        motion: &mut NativeMotion,
        traffic: &mut crate::native_traffic::NativeTraffic,
    ) -> Result<(), Error> {
        self.ready(epoch)?;
        let Key::City(id) = key else {
            return Err(Error::Invalid("made Fire job must be genuine City owner"));
        };
        motion.mission_retirement_ready(id).map_err(invalid)?;
        self.sources.preflight_retire_actual(id).map_err(invalid)?;
        let actual = motion
            .vehicle(id)
            .ok_or(Error::Unready("actual Fire removal body"))?;
        traffic
            .source_loose_retirement_ready(actual)
            .map_err(invalid)?;
        traffic.mark_source_loose_retired(actual).map_err(invalid)?;
        #[cfg(feature = "rapier-physics")]
        self.physics
            .borrow_mut()
            .retire_r2_car(epoch, Some(id))
            .map_err(invalid)?;
        let vehicle = motion.retire_mission_loose(id).map_err(invalid)?;
        // Retain the SAME lease through this synchronous end callback. Ordinary
        // Source pruning drops it only after every blaze/brigade reference is gone.
        self.sources
            .retire_actual(vehicle, self.fires, true, false)
            .map_err(invalid)
    }
}

pub(crate) struct Placement<'a, 'p>(pub &'a RefCell<&'p mut native_physics_main::State>);
impl crate::native_mission_fetch::PlacementQueries for Placement<'_, '_> {
    fn region(&self, epoch: u64, bounds: [[f64; 2]; 2]) -> Result<bool, Error> {
        self.0
            .borrow()
            .car_placement_region_ready(epoch, bounds)
            .map_err(invalid)
    }
    fn clear(&self, epoch: u64, car: &Car, matrix: [[f64; 4]; 4]) -> Result<bool, Error> {
        self.0
            .borrow()
            .car_placement_clear(epoch, car, matrix)
            .map_err(invalid)
    }
}
