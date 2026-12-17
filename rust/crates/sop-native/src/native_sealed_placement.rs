//! Synchronous query capability for the existing post-solve Source phase.
//! The RefCell is the SAME bridge-owned Scene; no extra owner or receipt copy.
use crate::{native_mission_fetch::PlacementQueries, native_physics_main::State};
use sop_core::{driving::Car, taxi_mission::Error};
use std::cell::RefCell;
pub(crate) struct Queries<'a, 'b> {
    physics: &'a RefCell<&'b mut State>,
    stamp: (u64, u64),
}
impl<'a, 'b> Queries<'a, 'b> {
    pub fn new(physics: &'a RefCell<&'b mut State>, epoch: u64) -> anyhow::Result<Self> {
        let stamp = physics.borrow().sealed_placement_stamp(epoch)?;
        Ok(Self { physics, stamp })
    }
    fn epoch(&self, epoch: u64) -> Result<(), Error> {
        if epoch == self.stamp.0 {
            Ok(())
        } else {
            Err(Error::Invalid("sealed placement Source epoch"))
        }
    }
}
impl PlacementQueries for Queries<'_, '_> {
    fn region(&self, epoch: u64, bounds: [[f64; 2]; 2]) -> Result<bool, Error> {
        self.epoch(epoch)?;
        self.physics
            .borrow()
            .sealed_car_placement_region_ready(self.stamp, bounds)
            .map_err(|_| Error::Unready("sealed placement actual Source region"))
    }
    #[cfg(feature="rapier-physics")]
    fn mission_region(&self, epoch: u64, bounds: [[f64; 2]; 2]) -> Result<bool, Error> {
        self.epoch(epoch)?;
        self.physics.borrow().sealed_mission_region_ready(self.stamp, bounds)
            .map_err(|_| Error::Unready("sealed mission placement region"))
    }
    fn clear(&self, epoch: u64, car: &Car, matrix: [[f64; 4]; 4]) -> Result<bool, Error> {
        self.epoch(epoch)?;
        self.physics
            .borrow()
            .sealed_car_placement_clear(self.stamp, car, matrix)
            .map_err(|_| Error::Invalid("sealed placement current receipt/geometry"))
    }
}
