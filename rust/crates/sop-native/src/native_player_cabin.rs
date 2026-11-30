//! Native owned-cabin admission. Timed entry/exit uses the same Core Game and
//! Boarding state; this cold source restore path quick-seats only a proven body.
use super::*;
use sop_core::{
    crowd::Look,
    play::{Ground, native_car},
    presentation,
};

impl NativePlayerVehicle {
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
        let prepared = (|| {
            self.validate_adoption_state(game, look)?;
            if !transfer.vehicle().has_empty_cabin() {
                return Err(Error::Occupied);
            }
            if !CityVehicle::supported_player_four_wheel(&transfer.vehicle().car) {
                return Err(Error::InvalidGame);
            }
            if self.retained_transform(Key::Foreground).is_none() {
                return Err(Error::Unready);
            }
            native_car::readiness(&transfer.vehicle().car, world, 0.05).map_err(|e| match e {
                native_car::Error::Unready => Error::Unready,
                _ => Error::InvalidGame,
            })?;
            let support =
                super::seat::tracked(&transfer.vehicle().car, &transfer.vehicle().support, world)?;
            let pose = presentation::car_transform(&transfer.vehicle().car, &support, world)
                .map_err(|e| match e {
                    presentation::ExtractError::Unready => Error::Unready,
                    _ => Error::InvalidGame,
                })?;
            Ok((support, pose))
        })();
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
