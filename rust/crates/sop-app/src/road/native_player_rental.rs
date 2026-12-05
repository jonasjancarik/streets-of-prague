//! Ordinary E uses the same selector/seat/body. A rent hook can mutate only the
//! existing share association and Wallet, after real return capacity is reserved.
use super::cabin::CabinAction;
use super::*;
use sop_core::{bike_share::Share, crowd::Look, driving::cycle::bags, play::Ground};
pub trait CycleRent {
    type Prepared;
    fn prepare(&mut self, vehicle: &CityVehicle) -> Result<Self::Prepared, Error>;
    fn commit(
        &mut self,
        prepared: Self::Prepared,
        key: CityActorId,
        share: &mut Option<Share>,
    ) -> Result<(), Error>;
}
impl NativePlayerVehicle {
    #[allow(clippy::too_many_arguments)]
    pub fn try_interact_loose_with_rental(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        traffic: &(impl AsRef<[sop_core::traffic::Agent]> + ?Sized),
        world: &impl Ground,
        bags: &[bags::Bag],
        look: Look,
        ready: &mut impl FnMut(&CityVehicle) -> bool,
        rent: &mut impl CycleRent,
    ) -> Result<CabinAction, Error> {
        let best = super::seat::select_loose(game, motion, traffic, world, bags, self.original_present())?;
        self.interact_selected_with_rental(game,motion,world,best,look,ready,rent)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn interact_selected_with_rental(
        &mut self, game:&mut Game, motion:&mut NativeMotion, world:&impl Ground,
        best:Option<Key>, look:Look, ready:&mut impl FnMut(&CityVehicle)->bool,
        rent:&mut impl CycleRent,
    )->Result<CabinAction,Error>{
        let Some(Key::City(id)) = best else {
            return self.interact_selected_cabin(game, motion, world, best, look, ready);
        };
        let loose = motion
            .loose()
            .iter()
            .find(|v| v.vehicle().id() == id)
            .ok_or(Error::Occupied)?;
        if loose.vehicle().car.share.is_none() {
            return self.interact_selected_cabin(game, motion, world, best, look, ready);
        }
        if !loose.vehicle().is_source_shared_bike() || loose.vehicle().car.burnt == Some(true) {
            return Err(Error::Occupied);
        }
        if loose.held() {
            return Err(Error::Unready);
        }
        self.validate_seat(game, loose.vehicle(), world, look)?;
        if !ready(loose.vehicle()) {
            return Err(Error::Unready);
        }
        let prepared = rent.prepare(loose.vehicle())?;
        let mut transfer = motion.take_for_control(id).map_err(Error::Motion)?;
        if let Err(error) = rent.commit(prepared, id, &mut transfer.vehicle_mut().car.share) {
            if let Err(r) = motion.return_cancelled_entry(transfer) {
                let error = Error::Motion(r.error);
                self.stranded = Some(r.transfer);
                self.fault = Some(error);
                return Err(error);
            }
            return Err(error);
        }
        match self.adopt_restored(game, transfer, motion, world, look) {
            Ok(()) => Ok(CabinAction::Legacy(super::seat::MountAction::Mounted(id))),
            Err(r) => {
                let error = r.error;
                if let Err(r) = motion.return_cancelled_entry(r.transfer) {
                    let error = Error::Motion(r.error);
                    self.stranded = Some(r.transfer);
                    self.fault = Some(error);
                    return Err(error);
                }
                // A rent callback already committed. No silent retry of an
                // unexpected post-spend seat failure, even though its body stays.
                self.fault = Some(error);
                Err(error)
            }
        }
    }
}
