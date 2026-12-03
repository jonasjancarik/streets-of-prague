//! Source main.ts busted()/taken(): only the body actually occupied at busted
//! is kept. A foot arrest never identifies a parked car by proximity or key.
use super::*;
use std::sync::Arc;

/// Private same-owner witness, captured before the genuine Source exit.
#[derive(Debug)]
pub struct KeptVehicle {
    scope: Arc<()>,
    epoch: u64,
    key: Key,
    motion: Option<crate::native_motion::ReturnOwner>,
}
impl KeptVehicle {
    pub fn key(&self) -> Key {
        self.key
    }
}

/// Consumers remove the exact original registry/proxy/pins, then drop this
/// witness. The genuine retired Car remains inert storage in Game.
#[derive(Debug)]
pub struct OriginalRetired {
    epoch: u64,
    scope: Arc<()>,
}
impl OriginalRetired {
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn key(&self) -> Key {
        Key::Foreground
    }
    pub fn owns(&self, player: &NativePlayerVehicle) -> bool {
        Arc::ptr_eq(&self.scope, &player.retirement_scope) && !player.original_present()
    }
}
/// Keeps the actual removed body/lease alive until all consumers have removed
/// that full generation from contacts, rendering and external physics.
#[derive(Debug)]
pub struct CityRetired {
    epoch: u64,
    vehicle: CityVehicle,
}
impl CityRetired {
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn key(&self) -> Key {
        Key::City(self.vehicle.id())
    }
    pub fn vehicle(&self) -> &CityVehicle {
        &self.vehicle
    }
    pub(crate) fn vehicle_mut(&mut self)->&mut CityVehicle{&mut self.vehicle}
    pub(crate) fn into_vehicle(self)->CityVehicle{self.vehicle}
}
#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "Taken commits without allocation and retains the actual linear body until proxy teardown"
)]
pub enum Retired {
    None,
    Original(OriginalRetired),
    City(CityRetired),
}

impl NativePlayerVehicle {
    /// Called only at the actual busted callback, before leaving. No actor,
    /// reservation, randomness or replacement car is constructed.
    pub fn keep_if_driving(&self, epoch: u64, game: &Game) -> Result<Option<KeptVehicle>, Error> {
        if self.fault.is_some() || !self.current_present() && game.driving {
            return Err(Error::InvalidGame);
        }
        let motion = if game.driving && self.city.is_some() {
            let slot = self.return_slot.as_ref().ok_or(Error::Reservation)?;
            if self.city_id() != Some(slot.id()) {
                return Err(Error::Reservation);
            }
            Some(slot.owner())
        } else {
            None
        };
        Ok(game.driving.then(|| KeptVehicle {
            scope: self.retirement_scope.clone(),
            epoch,
            key: self.controlled_key(),
            motion,
        }))
    }

    /// Preflight all fallible ownership/phase checks before removing anything.
    /// Refusal retains the SAME kept witness and every body/lease. Source exit
    /// and boarding animation must have completed before taken() commits.
    pub fn retire_kept(
        &mut self,
        epoch: u64,
        game: &Game,
        motion: &mut NativeMotion,
        kept: &mut Option<KeptVehicle>,
    ) -> Result<Retired, Error> {
        let Some(k) = kept.as_ref() else {
            return Ok(Retired::None);
        };
        if k.epoch != epoch
            || !Arc::ptr_eq(&k.scope, &self.retirement_scope)
            || self.fault.is_some()
            || game.driving
            || game.boarding.active()
            || self.city.is_some()
            || self.return_slot.is_some()
            || self.parked.is_some()
        {
            return Err(Error::InvalidGame);
        }
        motion.taken_ready().map_err(Error::Motion)?;
        let retired = match k.key {
            Key::Foreground => {
                if !self.original_present() {
                    return Err(Error::InvalidGame);
                }
                if self.original_motion.transform.is_none() {
                    return Err(Error::Unready);
                }
                self.original_absent = true;
                Retired::Original(OriginalRetired {
                    epoch,
                    scope: self.retirement_scope.clone(),
                })
            }
            Key::City(id) => Retired::City(CityRetired {
                epoch,
                vehicle: motion
                    .retire_taken(id, k.motion.as_ref().ok_or(Error::Reservation)?)
                    .map_err(Error::Motion)?,
            }),
        };
        *kept = None;
        Ok(retired)
    }
    /// Actual storage, distinct from a world body. Presentation may retain its
    /// last genuine hidden frame after retirement, without querying terrain.
    pub(crate) fn original_storage<'a>(&'a self, game: &'a Game) -> (&'a Car, &'a Support) {
        self.parked
            .as_ref()
            .map_or((&game.car, &game.car_support), |p| (&p.car, &p.support))
    }
    pub(crate) fn retired_original_pose(&self) -> Option<sop_core::presentation::Transform> {
        self.original_absent
            .then_some(self.original_motion.transform)
            .flatten()
    }
}
