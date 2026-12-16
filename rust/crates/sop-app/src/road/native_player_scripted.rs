//! Source GetIn.cancel / leaveCar for actual Arrest. No second boarding path.
use super::*;
use sop_core::play::Ground;
#[derive(Debug)]
pub struct ScriptLeave {
    pub key: Key,
    pub outcome: Option<PlayerOutcome>,
}
pub struct ScriptReturn {
    permit: Option<crate::native_motion::PreSnapshotReturn>,
    epoch: u64,
    stamp: u64,
}
impl ScriptReturn {
    pub fn new(permit: crate::native_motion::PreSnapshotReturn, epoch: u64, stamp: u64) -> Self {
        Self {
            permit: Some(permit),
            epoch,
            stamp,
        }
    }
}
impl NativePlayerVehicle {
    pub(super) fn script_return_ready(
        &self,
        motion: &NativeMotion,
        reservation: &ReturnReservation,
        step: Option<&ScriptReturn>,
    ) -> Result<(), Error> {
        if let Some(step) = step {
            motion
                .pre_snapshot_ready(
                    step.permit.as_ref().ok_or(Error::Reservation)?,
                    step.epoch,
                    step.stamp,
                    reservation.id(),
                )
                .map_err(Error::Motion)
        } else {
            motion.return_ready(reservation).map_err(Error::Motion)
        }
    }
    pub(super) fn publish_script_return(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
        step: Option<&mut ScriptReturn>,
        completed: bool,
        original: bool,
    ) -> Result<(), Error> {
        if let Some(step) = step {
            let reservation = self.return_slot.as_ref().ok_or(Error::Reservation)?;
            self.script_return_ready(motion, reservation, Some(step))?;
            let pose = sop_core::presentation::car_transform(&game.car, &game.car_support, world)
                .map_err(|_| Error::Unready)?;
            let vehicle = self.release_control_body_after(game, completed)?;
            self.return_motion.transform = Some(pose);
            let transfer = self
                .return_slot
                .take()
                .ok_or(Error::Reservation)?
                .attach_with_state(vehicle, self.return_motion);
            let permit = step.permit.take().ok_or(Error::Reservation)?;
            if let Err(rejected) =
                motion.return_before_snapshot(transfer, permit, step.epoch, step.stamp, original)
            {
                let error = Error::Motion(rejected.error);
                self.stranded = Some(rejected.transfer);
                self.fault = Some(error);
                return Err(error);
            }
        } else {
            let transfer = self.release_control(game, motion)?;
            if let Err(rejected) = motion.return_controlled(transfer) {
                let error = Error::Motion(rejected.error);
                self.stranded = Some(rejected.transfer);
                self.fault = Some(error);
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn cancel_for_script(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
    ) -> Result<(), Error> {
        self.cancel_for_script_step(game, motion, None)
    }
    fn cancel_for_script_step(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        step: Option<&mut ScriptReturn>,
    ) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::InvalidGame);
        }
        let returning = self.city.is_some() && !game.driving;
        if let Some(step) = step {
            if returning {
                let slot = self.return_slot.as_ref().ok_or(Error::Reservation)?;
                self.script_return_ready(motion, slot, Some(step))?;
                self.prepare_cabin_source_order(game,motion)?;
                if self
                    .return_motion
                    .source_index
                    .is_none_or(|i| i > motion.loose().len())
                    || !matches!(
                        self.phase,
                        Some(ControlPhase::Entering | ControlPhase::Exiting)
                    )
                {
                    return Err(Error::InvalidGame);
                }
                // Support/pose was prepared by the same actual Game tick. No
                // world query or new constructor occurs in cancellation.
                if self.return_motion.transform.is_none() {
                    return Err(Error::Unready);
                }
            }
            game.cancel_boarding();
            if returning {
                if self.phase == Some(ControlPhase::Exiting) {
                    game.car.leave_seat().map_err(|_| Error::InvalidGame)?;
                }
                let vehicle = self.release_control_body_after(game, true)?;
                let transfer = self
                    .return_slot
                    .take()
                    .ok_or(Error::Reservation)?
                    .attach_with_state(vehicle, self.return_motion);
                let permit = step.permit.take().ok_or(Error::Reservation)?;
                if let Err(rejected) =
                    motion.return_before_snapshot(transfer, permit, step.epoch, step.stamp, true)
                {
                    let error = Error::Motion(rejected.error);
                    self.stranded = Some(rejected.transfer);
                    self.fault = Some(error);
                    return Err(error);
                }
            } else if self.city.is_some() {
                self.phase = Some(ControlPhase::Seated);
            }
        } else {
            if returning {
                motion
                    .return_ready(self.return_slot.as_ref().ok_or(Error::Reservation)?)
                    .map_err(Error::Motion)?;
            }
            game.cancel_boarding();
            if self.city.is_some() {
                self.reconcile_boarding(game, motion)?;
            }
        }
        Ok(())
    }
    /// E in the startup hatch when GetIn.exit declines. A scripted leave
    /// uses the same placement and loose-car ownership, without fallOut.
    pub fn original_immediate_exit(
        &mut self, game:&mut Game, world:&impl Ground,
    ) -> Result<Option<FallOut>, Error> {
        if self.city.is_some() || !self.original_present() || game.paused ||
            !game.driving || game.boarding.active() || game.walker.flight.is_some() {
            return Ok(None);
        }
        if !game.car.overturned() && game.interaction_plan(world).is_some() {
            return Ok(None);
        }
        let impact = FallOut::from_car(&game.car)?;
        let placement = seat::prepare_exit(game,world)?;
        self.leave_original(game,placement)?;
        if let Some([vx,vy])=impact.knock_velocity { game.walker.knock(vx,vy); }
        Ok(Some(impact))
    }
    fn leave_original(&mut self,game:&mut Game, placement:seat::ExitPlacement)->Result<(),Error>{
        if self.fault.is_some() {return Err(Error::InvalidGame);}
        sop_core::driving::body_contact::validate(&game.car).map_err(|_|Error::InvalidGame)?;
        if game.car.source_loose().is_bound() && !game.car.source_loose().is_member() {
            game.car.reappend_source_loose().map_err(|_|Error::Reservation)?;
        }
        game.car.leave_seat().map_err(|_|Error::InvalidGame)?;
        game.car_support=placement.car_support;
        game.driving=false;
        self.original_motion.settled=false;
        [game.walker.x,game.walker.y]=placement.point;
        game.walker.h=placement.heading;
        game.walker_support=placement.support;
        game.boarding_camera_transition();
        Ok(())
    }
    pub fn leave_for_script(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
        at: Option<[f64; 2]>,
    ) -> Result<ScriptLeave, Error> {
        self.leave_for_script_step(game, motion, world, at, None)
    }
    fn leave_for_script_step(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
        at: Option<[f64; 2]>,
        step: Option<&mut ScriptReturn>,
    ) -> Result<ScriptLeave, Error> {
        if self.fault.is_some()
            || !game.driving
            || game.boarding.active()
            || !self.current_present()
        {
            return Err(Error::InvalidGame);
        }
        let key = self.controlled_key();
        if game.car.two_wheel().is_some() {
            // Actual Source enterOrExit for a bike, including its genuine
            // velocity-dependent ordinary fall/health outcome.
            let outcome = self.quick_exit_scripted(
                game,
                motion,
                world,
                ExitCause::Exit,
                step,
            )?;
            return Ok(ScriptLeave {
                key,
                outcome: Some(outcome),
            });
        }
        let placement = super::seat::prepare_exit_at(game, world, at)?;
        if self.city.is_none() {
            self.leave_original(game,placement)?;
            return Ok(ScriptLeave { key, outcome:None });
        }
        {
            self.script_return_ready(
                motion,
                self.return_slot.as_ref().ok_or(Error::Reservation)?,
                step.as_deref(),
            )?;
        }
        sop_core::driving::body_contact::validate(&game.car).map_err(|_| Error::InvalidGame)?;
        game.car_support = placement.car_support;
        game.car.leave_seat().map_err(|_| Error::InvalidGame)?;
        self.publish_script_return(game, motion, world, step, false, false)?;
        [game.walker.x, game.walker.y] = placement.point;
        game.walker.h = placement.heading;
        game.walker_support = placement.support;
        game.boarding_camera_transition();
        Ok(ScriptLeave { key, outcome: None })
    }
}
impl bodies::Bodies<'_> {
    pub fn arrest_with_car_walker<T>(
        &mut self,
        key: Key,
        f: impl FnOnce(&Car, &mut sop_core::player::Walker) -> T,
    ) -> Result<T, Error> {
        if key == self.player.controlled_key() && self.player.current_present() {
            return Ok(f(&self.game.car, &mut self.game.walker));
        }
        if key == Key::Foreground
            && self.player.original_present()
            && let Some(p) = &self.player.parked
        {
            return Ok(f(&p.car, &mut self.game.walker));
        }
        Err(Error::NotControlled)
    }

    pub fn arrest_cancel(
        &mut self,
        motion: &mut NativeMotion,
        step: Option<&mut ScriptReturn>,
    ) -> Result<(), Error> {
        self.player.cancel_for_script_step(self.game, motion, step)
    }
    pub fn arrest_keep(&self, epoch: u64) -> Result<Option<KeptVehicle>, Error> {
        self.player.keep_if_driving(epoch, self.game)
    }
    pub fn arrest_leave(
        &mut self,
        motion: &mut NativeMotion,
        world: &impl Ground,
        at: Option<[f64; 2]>,
        step: Option<&mut ScriptReturn>,
    ) -> Result<ScriptLeave, Error> {
        self.player
            .leave_for_script_step(self.game, motion, world, at, step)
    }
    pub fn arrest_take(
        &mut self,
        epoch: u64,
        motion: &mut NativeMotion,
        kept: &mut Option<KeptVehicle>,
    ) -> Result<Retired, Error> {
        self.player.retire_kept(epoch, self.game, motion, kept)
    }
}
