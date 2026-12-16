//! Native owned-cabin admission. Timed entry/exit uses the same Core Game and
//! Boarding state; this cold source restore path quick-seats only a proven body.
use super::seat::{ExitCause, MountAction, PlayerOutcome};
use super::*;
use sop_core::{
    crowd::Look,
    play::{Ground, native_car},
    presentation,
};
#[derive(Clone, Copy)]
enum DriverKind { Bus, StreetBus, Refuse, Ordinary }

impl NativePlayerVehicle {
    fn prepare_cabin(
        &self,
        game: &Game,
        vehicle: &CityVehicle,
        world: &impl Ground,
        look: Look,
    ) -> Result<(Support, presentation::Transform), Error> {
        self.validate_adoption_state(game, look)?;
        if !(vehicle.has_empty_cabin() || vehicle.empty_source_bus() || vehicle.empty_source_ambulance() || vehicle.empty_source_fire()) {
            return Err(Error::Occupied);
        }
        if !(CityVehicle::supported_player_four_wheel(&vehicle.car) || CityVehicle::supported_heavy_road_body(&vehicle.car) || vehicle.source_police_taken() && CityVehicle::supported_police_body(&vehicle.car) || vehicle.empty_source_bus() || vehicle.empty_source_ambulance() || vehicle.empty_source_fire()) {
            return Err(Error::InvalidGame);
        }
        if self.original_present() && self.retained_transform(Key::Foreground).is_none() {
            return Err(Error::Unready);
        }
        native_car::readiness(&vehicle.car, world, 0.05).map_err(|e| match e {
            native_car::Error::Unready => Error::Unready,
            _ => Error::InvalidGame,
        })?;
        let support = super::seat::tracked(&vehicle.car, &vehicle.support, world)?;
        let pose =
            presentation::car_transform(&vehicle.car, &support, world).map_err(|e| match e {
                presentation::ExtractError::Unready => Error::Unready,
                _ => Error::InvalidGame,
            })?;
        Ok((support, pose))
    }

    /// Street E and passenger F share the same body preflight before
    /// detachment. Only the passenger shortcut omits the door comparison.
    pub fn preflight_bus_entry(&self, game:&Game, vehicle:&CityVehicle, world:&impl Ground, quick:bool)->Result<(),Error>{
        if !CityVehicle::supported_bus_body(&vehicle.car) {return Err(Error::InvalidGame);}
        self.prepare_occupied_entry(game,vehicle,world,Look::SOURCE_SELF,quick).map(|_|())
    }
    fn prepare_occupied_entry(&self,game:&Game,vehicle:&CityVehicle,world:&impl Ground,look:Look,quick:bool)->Result<(Support,presentation::Transform),Error>{
        self.validate_adoption_state(game,look)?;
        if self.original_present() && self.retained_transform(Key::Foreground).is_none(){return Err(Error::Unready);}
        native_car::readiness(&vehicle.car,world,0.05).map_err(|_|Error::Unready)?;
        let support=super::seat::tracked(&vehicle.car,&vehicle.support,world)?;
        let pose=presentation::car_transform(&vehicle.car,&support,world).map_err(|_|Error::Unready)?;
        let reachable=if quick {game.quick_entry_available(&vehicle.car,&support,world)}
            else {matches!(game.interaction_plan_for_car(&vehicle.car,&support,world),Some(sop_core::interaction::Plan::Enter{..}))};
        if !reachable {return Err(Error::Unreachable);}
        Ok((support,pose))
    }
    #[allow(clippy::result_large_err)]
    pub fn enter_street_bus(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground)->Result<(),RejectedControl>{
        self.enter_source_driver(game,transfer,motion,world,Look::SOURCE_SELF,DriverKind::StreetBus)
    }
    /// Source F has left the actual passenger ride and released this exact lease.
    /// Its driver leaves directly before takeSeat, without a GetIn door phase.
    #[allow(clippy::result_large_err)]
    pub fn enter_scheduled_bus(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground,look:Look)->Result<(),RejectedControl>{self.enter_source_driver(game,transfer,motion,world,look,DriverKind::Bus)}
    #[allow(clippy::result_large_err)]
    pub fn enter_refuse(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground,look:Look)->Result<(),RejectedControl>{self.enter_source_driver(game,transfer,motion,world,look,DriverKind::Refuse)}
    #[allow(clippy::result_large_err)]
    pub fn enter_ordinary_traffic(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground,look:Look)->Result<(),RejectedControl>{self.enter_source_driver(game,transfer,motion,world,look,DriverKind::Ordinary)}
    #[allow(clippy::result_large_err)]
    fn enter_source_driver(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground,look:Look,kind:DriverKind)->Result<(),RejectedControl>{
        let quick = matches!(kind,DriverKind::Bus);
        let prepared=(|| {
            let v=transfer.vehicle();
            let pending=match kind {DriverKind::Bus|DriverKind::StreetBus=>v.pending_bus_driver(),DriverKind::Refuse=>v.pending_refuse_driver()&&v.car.four_wheel().is_some_and(|p|p.class==FourWheelClass::Garbage),DriverKind::Ordinary=>v.pending_ordinary_driver()};
            if !pending{return Err(Error::Occupied);}
            self.prepare_occupied_entry(game,v,world,look,quick)
        })();
        let (support,pose)=match prepared {Ok(p)=>p,Err(error)=>return Err(RejectedControl{error,transfer})};
        self.take_control_for_phase(game,transfer,motion,ControlPhase::Entering)?;
        self.return_motion.source_index=Some(motion.loose().len());
        self.return_motion.transform=Some(pose);self.self_look=Some(look);game.car_support=support;
        let started = if quick {game.take_over_bus(world)} else {game.interact_with_driver(world)};
        assert!(started,"preflighted occupied approach changed");
        Ok(())
    }
    pub fn retain_bus_refusal(&mut self,rejected:RejectedControl)->Error{let error=rejected.error;self.stranded=Some(rejected.transfer);self.fault=Some(error);error}
    // A vacated service cabin with no reachable front door goes directly
    // to takeSeat. Reconcile here before the next physical admission can
    // mistake the completed transfer for an outstanding door animation.
    fn finish_service_entry(&mut self, game:&mut Game, world:&impl Ground) {
        assert!(game.interact(world), "preflighted service entry changed");
        if game.driving {
            self.phase = Some(ControlPhase::Seated);
            self.return_motion.source_index = None;
        }
    }
    /// Read-only ordinary entry proof before the service releases either crew
    /// member or transfers its linear body. Vacancy itself is still sealed by
    /// AmbulanceCrew after the two genuine leases have been published.
    pub fn preflight_medical_entry(&self,game:&Game,vehicle:&CityVehicle,world:&impl Ground,look:Look)->Result<(),Error>{
        self.validate_adoption_state(game,look)?;
        if !CityVehicle::supported_ambulance_body(&vehicle.car){return Err(Error::InvalidGame);}
        if self.original_present()&&self.retained_transform(Key::Foreground).is_none(){return Err(Error::Unready);}
        native_car::readiness(&vehicle.car,world,0.05).map_err(|_|Error::Unready)?;
        let support=super::seat::tracked(&vehicle.car,&vehicle.support,world)?;
        game.interaction_plan_for_car(&vehicle.car,&support,world).ok_or(Error::Unreachable)?;
        Ok(())
    }
    /// Actual ambulance service released both real crew before this transfer.
    /// Logical Source doors remain real=false; no donor driver is manufactured.
    #[allow(clippy::result_large_err)]
    pub fn enter_medical(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground,look:Look)->Result<(),RejectedControl>{
        let prepared=(||{
            if !transfer.vehicle().empty_source_ambulance(){return Err(Error::Occupied);}
            let (support,pose)=self.prepare_cabin(game,transfer.vehicle(),world,look)?;
            game.interaction_plan_for_car(&transfer.vehicle().car,&support,world).ok_or(Error::Unreachable)?;
            Ok((support,pose))
        })();
        let (support,pose)=match prepared{Ok(v)=>v,Err(error)=>return Err(RejectedControl{error,transfer})};
        self.take_control_for_phase(game,transfer,motion,ControlPhase::Entering)?;
        self.return_motion.source_index=Some(motion.loose().len());self.return_motion.transform=Some(pose);
        self.self_look=Some(look);game.car_support=support;
        self.finish_service_entry(game,world);Ok(())
    }
    pub fn preflight_fire_entry(&self,game:&Game,vehicle:&CityVehicle,world:&impl Ground,look:Look)->Result<(),Error>{
        self.validate_adoption_state(game,look)?;
        if !CityVehicle::supported_fire_body(&vehicle.car){return Err(Error::InvalidGame);}
        if self.original_present()&&self.retained_transform(Key::Foreground).is_none(){return Err(Error::Unready);}
        native_car::readiness(&vehicle.car,world,0.05).map_err(|_|Error::Unready)?;
        let support=super::seat::tracked(&vehicle.car,&vehicle.support,world)?;
        game.interaction_plan_for_car(&vehicle.car,&support,world).ok_or(Error::Unreachable)?;
        Ok(())
    }
    /// Actual fire service released all three real crew before this transfer.
    /// Logical Source doors remain real=false; no donor driver is manufactured.
    #[allow(clippy::result_large_err)]
    pub fn enter_fire(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground,look:Look)->Result<(),RejectedControl>{
        let prepared=(||{
            if !transfer.vehicle().empty_source_fire(){return Err(Error::Occupied);}
            let (support,pose)=self.prepare_cabin(game,transfer.vehicle(),world,look)?;
            game.interaction_plan_for_car(&transfer.vehicle().car,&support,world).ok_or(Error::Unreachable)?;
            Ok((support,pose))
        })();
        let (support,pose)=match prepared{Ok(v)=>v,Err(error)=>return Err(RejectedControl{error,transfer})};
        self.take_control_for_phase(game,transfer,motion,ControlPhase::Entering)?;
        self.return_motion.source_index=Some(motion.loose().len());self.return_motion.transform=Some(pose);
        self.self_look=Some(look);game.car_support=support;
        self.finish_service_entry(game,world);Ok(())
    }
    pub fn preflight_police_entry(&self,game:&Game,vehicle:&CityVehicle,world:&impl Ground,look:Look)->Result<(),Error>{
        self.validate_adoption_state(game,look)?;
        if !CityVehicle::supported_police_body(&vehicle.car){return Err(Error::InvalidGame);}
        if self.original_present()&&self.retained_transform(Key::Foreground).is_none(){return Err(Error::Unready);}
        native_car::readiness(&vehicle.car,world,0.05).map_err(|_|Error::Unready)?;
        let support=super::seat::tracked(&vehicle.car,&vehicle.support,world)?;
        game.interaction_plan_for_car(&vehicle.car,&support,world).ok_or(Error::Unreachable)?;
        Ok(())
    }
    /// Actual Police.take released its real crew before this transfer.
    /// The same Core Boarding door animation owns entry and cancellation.
    #[allow(clippy::result_large_err)]
    pub fn enter_police(&mut self,game:&mut Game,transfer:ControlTransfer,motion:&NativeMotion,world:&impl Ground,look:Look)->Result<(),RejectedControl>{
        let prepared=(||{
            if !transfer.vehicle().source_police_taken(){return Err(Error::Occupied);}
            let (support,pose)=self.prepare_cabin(game,transfer.vehicle(),world,look)?;
            game.interaction_plan_for_car(&transfer.vehicle().car,&support,world).ok_or(Error::Unreachable)?;
            Ok((support,pose))
        })();
        let (support,pose)=match prepared{Ok(v)=>v,Err(error)=>return Err(RejectedControl{error,transfer})};
        self.take_control_for_phase(game,transfer,motion,ControlPhase::Entering)?;
        self.return_motion.source_index=Some(motion.loose().len());self.return_motion.transform=Some(pose);
        self.self_look=Some(look);game.car_support=support;
        self.finish_service_entry(game,world);Ok(())
    }
    pub fn refuse_driver_released(&mut self,driver:sop_core::traffic::RefuseDriver)->Result<(),Error>{
        self.city.as_mut().ok_or(Error::NotControlled)?.release_refuse_driver(driver).map_err(|_|Error::InvalidGame)
    }
    pub fn preflight_refuse_entry(&self,game:&Game,vehicle:&CityVehicle,world:&impl Ground,look:Look)->Result<(),Error>{
        self.validate_adoption_state(game,look)?;
        if !vehicle.car.four_wheel().is_some_and(|p|p.class==FourWheelClass::Garbage){return Err(Error::InvalidGame);}
        if self.original_present()&&self.retained_transform(Key::Foreground).is_none(){return Err(Error::Unready);}
        native_car::readiness(&vehicle.car,world,0.05).map_err(|_|Error::Unready)?;
        let support=super::seat::tracked(&vehicle.car,&vehicle.support,world)?;
        if !matches!(game.interaction_plan_for_car(&vehicle.car,&support,world),Some(sop_core::interaction::Plan::Enter{..})){return Err(Error::Unreachable);}
        Ok(())
    }
    pub fn bus_driver_released(&mut self,driver:sop_core::traffic::BusDriver)->Result<(),Error>{
        self.city.as_mut().ok_or(Error::NotControlled)?.release_bus_driver(driver).map_err(|_|Error::InvalidGame)
    }
    pub fn preflight_ordinary_entry(&self,game:&Game,vehicle:&CityVehicle,world:&impl Ground,look:Look)->Result<(),Error>{
        self.validate_adoption_state(game,look)?;
        if !CityVehicle::supported_player_four_wheel(&vehicle.car)||!vehicle.car.four_wheel().is_some_and(|p|p.class.ordinary()){return Err(Error::InvalidGame);}
        if self.original_present()&&self.retained_transform(Key::Foreground).is_none(){return Err(Error::Unready);}
        native_car::readiness(&vehicle.car,world,0.05).map_err(|_|Error::Unready)?;
        let support=super::seat::tracked(&vehicle.car,&vehicle.support,world)?;
        if !matches!(game.interaction_plan_for_car(&vehicle.car,&support,world),Some(sop_core::interaction::Plan::Enter{..})){return Err(Error::Unreachable);}
        Ok(())
    }
    pub fn ordinary_driver_released(&mut self,driver:sop_core::traffic::OrdinaryDriver)->Result<(),sop_core::traffic::OrdinaryDriverReturn>{
        let Some(owner)=self.city.as_mut()else{return Err(sop_core::traffic::OrdinaryDriverReturn{error:sop_core::network::NetworkError::Invalid("ordinary driver current player owner"),driver});};
        owner.release_ordinary_driver(driver)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains the actual body and linear slot permit"
    )]
    pub fn adopt_restored_four_wheel(
        &mut self,
        game: &mut Game,
        transfer: ControlTransfer,
        motion: &NativeMotion,
        world: &impl Ground,
        look: Look,
    ) -> Result<(), RejectedControl> {
        let prepared = self.prepare_cabin(game, transfer.vehicle(), world, look);
        let (support, pose) = match prepared {
            Ok(v) => v,
            Err(error) => return Err(RejectedControl { error, transfer }),
        };
        self.take_control(game, transfer, motion)?;
        game.car_support = support;
        self.return_motion.transform = Some(pose);
        self.self_look = Some(look);
        game.take_seat();
        Ok(())
    }
}

#[derive(Debug)]
pub enum CabinAction {
    Legacy(MountAction),
    Progress(CabinProgress),
    ImmediateExit(PlayerOutcome),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum CabinProgress {
    None,
    Entering(CityActorId),
    Exiting(CityActorId),
    Seated(CityActorId),
    Returned { id: CityActorId, cancelled: bool },
}
impl NativePlayerVehicle {
    /// Query-only frame preflight, before external/R2 snapshot preparation.
    /// No world, clock, constructor or append runs here. The car's existing
    /// same-issuer Source ordinal anchors the cached rank and final publication.
    pub fn prepare_cabin_source_order(&mut self,game:&Game,motion:&NativeMotion)->Result<(),Error>{
        if !game.driving&&matches!(self.phase,Some(ControlPhase::Entering|ControlPhase::Exiting)){
            let owner=self.city.as_ref().ok_or(Error::NotControlled)?;
            let scope=owner.source_loose_scope().map_err(|_|Error::InvalidGame)?;
            let permit=self.return_slot.as_ref().ok_or(Error::Reservation)?;
            if permit.id()!=owner.id()||!permit.owner().same(motion){return Err(Error::Reservation);}
            self.return_motion.source_index=Some(motion.source_return_index(&scope,&game.car).map_err(Error::Motion)?);
        }
        Ok(())
    }
    /// Call only after the actual ready-step admission, immediately before the
    /// shared Game tick. No movement, health, animation or world clock lives here.
    pub fn prepare_boarding_step(
        &mut self,
        game: &Game,
        motion: &NativeMotion,
    ) -> Result<(), Error> {
        self.prepared_elapsed = None;
        if game.paused {
            return Ok(());
        }
        self.prepare_cabin_source_order(game,motion)?;
        if self.phase == Some(ControlPhase::Entering) {
            motion
                .return_ready(self.return_slot.as_ref().ok_or(Error::Reservation)?)
                .map_err(Error::Motion)?;
            if !game.boarding.active() || game.driving {
                return Err(Error::InvalidGame);
            }
            let moving = sop_core::driving::native_coast::moving(&game.car);
            self.return_motion.active = moving || !self.return_motion.settled;
            self.return_motion.settled = !moving;
            self.prepared_elapsed = Some(game.elapsed);
        } else if self.phase == Some(ControlPhase::Exiting) {
            let moving = sop_core::driving::native_coast::moving(&game.car);
            self.return_motion.active = moving || !self.return_motion.settled;
            self.return_motion.settled = !moving;
            self.prepared_elapsed = Some(game.elapsed);
            motion
                .return_ready(self.return_slot.as_ref().ok_or(Error::Reservation)?)
                .map_err(Error::Motion)?;
        }
        Ok(())
    }
    /// Immediately after E or the shared Game tick, after consuming that actual
    /// body's impact notifications, before the next loose/traffic phase.
    pub fn reconcile_boarding(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
    ) -> Result<CabinProgress, Error> {
        let advanced = self
            .prepared_elapsed
            .take()
            .is_some_and(|t| game.elapsed > t);
        let Some(id) = self.city_id() else {
            return Ok(CabinProgress::None);
        };
        if game.car.two_wheel().is_some() || game.paused {
            return Ok(CabinProgress::None);
        }
        // Project the same authenticated Source append anchor after the actual
        // Game transition, before snapshot/proxy preparation or final return.
        self.prepare_cabin_source_order(game,motion)?;
        match self.phase {
            Some(ControlPhase::Entering) if game.driving && !game.boarding.active() => {
                self.phase = Some(ControlPhase::Seated);
                self.return_motion.source_index = None;
                Ok(CabinProgress::Seated(id))
            }
            Some(ControlPhase::Entering) if !game.driving && !game.boarding.active() => {
                self.return_cabin(game, motion, true, advanced)
            }
            Some(ControlPhase::Exiting) if !game.driving && !game.boarding.active() => {
                self.return_cabin(game, motion, false, advanced)
            }
            Some(ControlPhase::Exiting) if game.driving && !game.boarding.active() => {
                self.phase = Some(ControlPhase::Seated);
                Ok(CabinProgress::Seated(id))
            }
            _ => Ok(CabinProgress::None),
        }
    }
    fn return_cabin(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        cancelled: bool,
        advanced: bool,
    ) -> Result<CabinProgress, Error> {
        let id = self.city_id().ok_or(Error::NotControlled)?;
        if self.city_kind() != Some(game.car.kind())
            || game.driving
            || game.boarding.active()
            || self.phase
                != Some(if cancelled {
                    ControlPhase::Entering
                } else {
                    ControlPhase::Exiting
                })
        {
            return Err(Error::InvalidGame);
        }
        let permit = self.return_slot.as_ref().ok_or(Error::Reservation)?;
        motion.return_ready(permit).map_err(Error::Motion)?;
        if self
            .return_motion
            .source_index
            .is_none_or(|i| i > motion.loose().len())
        {
            return Err(Error::Reservation);
        }
        sop_core::driving::body_contact::validate(&game.car).map_err(|_| Error::InvalidGame)?;
        if !cancelled {
            game.car.leave_seat().map_err(|_| Error::InvalidGame)?;
        }
        let vehicle = self.release_control_body_after(game, true)?;
        let permit = self
            .return_slot
            .take()
            .expect("validated cabin return permit");
        self.return_motion.already_advanced = advanced;
        let transfer = permit.attach_with_state(vehicle, self.return_motion);
        let result = if cancelled {
            motion.return_cancelled_entry(transfer)
        } else {
            motion.return_borrowed_loose(transfer)
        };
        if let Err(r) = result {
            let error = Error::Motion(r.error);
            self.stranded = Some(r.transfer);
            self.fault = Some(error);
            return Err(error);
        }
        Ok(CabinProgress::Returned { id, cancelled })
    }
    /// Shared source E selection, extended only when the chosen real cabin has
    /// qualified body/SELF/door resources. A nearer unknown occupant is refused,
    /// never filtered out in favour of a different convenient empty vehicle.
    #[allow(clippy::too_many_arguments)]
    pub fn try_interact_loose_with_cabins(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        traffic: &(impl AsRef<[sop_core::traffic::Agent]> + ?Sized),
        world: &impl Ground,
        bags: &[sop_core::driving::cycle::bags::Bag],
        look: Look,
        ready: &mut impl FnMut(&CityVehicle) -> bool,
    ) -> Result<CabinAction, Error> {
        let best = super::seat::select_loose(game, motion, traffic, world, bags, self.original_present())?;
        self.interact_selected_cabin(game, motion, world, best, look, ready)
    }
    pub fn interact_selected_cabin(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
        best: Option<Key>,
        look: Look,
        ready: &mut impl FnMut(&CityVehicle) -> bool,
    ) -> Result<CabinAction, Error> {
        let Some(Key::City(id)) = best else {
            return self
                .mount_selected_cycle(game, motion, world, best, look)
                .map(CabinAction::Legacy);
        };
        let loose = motion
            .loose()
            .iter()
            .find(|v| v.vehicle().id() == id)
            .ok_or(Error::Occupied)?;
        if loose.vehicle().car.two_wheel().is_some() {
            if !ready(loose.vehicle()){return Err(Error::Unready)}
            return self
                .mount_selected_cycle(game, motion, world, best, look)
                .map(CabinAction::Legacy);
        }
        if loose.held() {
            return Err(Error::Unready);
        }
        let (support, pose) = self.prepare_cabin(game, loose.vehicle(), world, look)?;
        if !ready(loose.vehicle()) {
            return Err(Error::Unready);
        }
        let _plan = game
            .interaction_plan_for_car(&loose.vehicle().car, &support, world)
            .ok_or(Error::Unreachable)?;
        let transfer = motion.take_for_control(id).map_err(Error::Motion)?;
        if let Err(r) = self.take_control_for_phase(game, transfer, motion, ControlPhase::Entering)
        {
            let error = r.error;
            if let Err(r) = motion.return_cancelled_entry(r.transfer) {
                self.fault = Some(Error::Motion(r.error));
                self.stranded = Some(r.transfer);
                return Err(self.fault.unwrap());
            }
            return Err(error);
        }
        game.car_support = support;
        self.return_motion.transform = Some(pose);
        self.self_look = Some(look);
        if !game.interact(world) {
            self.return_cabin(game, motion, true, false)?;
            return Err(Error::Unreachable);
        }
        let completed = self.reconcile_boarding(game, motion)?;
        Ok(CabinAction::Progress(if completed == CabinProgress::None {
            CabinProgress::Entering(id)
        } else {
            completed
        }))
    }
    pub fn interact_owned_cabin(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
    ) -> Result<CabinAction, Error> {
        if self.city_id().is_none() || game.car.four_wheel().is_none() || self.fault.is_some() {
            return Err(Error::NotControlled);
        }
        if game.paused {
            return Ok(CabinAction::Progress(CabinProgress::None));
        }
        motion
            .return_ready(self.return_slot.as_ref().ok_or(Error::Reservation)?)
            .map_err(Error::Motion)?;
        if game.driving && !game.boarding.active() && game.car.overturned() {
            return self
                .leave_cabin_now(game, motion, world)
                .map(CabinAction::ImmediateExit);
        }
        game.interact(world);
        if game.boarding.active() {
            if matches!(
                game.boarding.play,
                Some(sop_core::boarding::Play::Out { .. })
            ) {
                if self.phase != Some(ControlPhase::Exiting) {
                    self.return_motion.source_index = None;
                }
                self.phase = Some(ControlPhase::Exiting);
                return Ok(CabinAction::Progress(CabinProgress::Exiting(
                    self.city_id().unwrap(),
                )));
            }
            return Ok(CabinAction::Progress(CabinProgress::None));
        }
        if !game.driving {
            return self
                .reconcile_boarding(game, motion)
                .map(CabinAction::Progress);
        }
        // Source GetIn.exit refused (e.g. moving too fast): actual leaveCar and
        // fallOut follow, rather than inventing a faster animation/controller.
        self.leave_cabin_now(game, motion, world)
            .map(CabinAction::ImmediateExit)
    }
    fn leave_cabin_now(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
    ) -> Result<PlayerOutcome, Error> {
        let id = self.city_id().ok_or(Error::NotControlled)?;
        let placement = super::seat::prepare_exit(game, world)?;
        let speed = sop_core::interaction::distance(game.car.vx, game.car.vy);
        let outcome = PlayerOutcome {
            vehicle: id,
            cause: ExitCause::Exit,
            hurt_points: if speed >= 4. { speed * 1.2 } else { 0. },
            shake: if speed >= 4. { 0.6 } else { 0. },
            knock_velocity: (speed >= 4.).then_some([game.car.vx * 0.6, game.car.vy * 0.6]),
        };
        if !speed.is_finite() || !outcome.hurt_points.is_finite() {
            return Err(Error::InvalidGame);
        }
        motion
            .return_ready(self.return_slot.as_ref().ok_or(Error::Reservation)?)
            .map_err(Error::Motion)?;
        game.car_support = placement.car_support;
        game.car.leave_seat().map_err(|_| Error::InvalidGame)?;
        let transfer = self.release_control(game, motion)?;
        if let Err(r) = motion.return_controlled(transfer) {
            let error = Error::Motion(r.error);
            self.fault = Some(error);
            self.stranded = Some(r.transfer);
            return Err(error);
        }
        [game.walker.x, game.walker.y] = placement.point;
        game.walker.h = placement.heading;
        game.walker_support = placement.support;
        if let Some([vx, vy]) = outcome.knock_velocity {
            game.walker.knock(vx, vy)
        }
        game.boarding_camera_transition();
        Ok(outcome)
    }
}
