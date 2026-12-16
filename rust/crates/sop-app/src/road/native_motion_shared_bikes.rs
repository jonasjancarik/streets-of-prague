//! Only genuine completed Source station stock enters this actual loose owner.
use super::*;
impl NativeMotion {
    pub fn loose_order(&self, id: sop_core::city_identity::CityActorId) -> Option<usize> {
        self.index(id)
    }
    pub fn stock_room(&self) -> Result<(), Error> {
        self.return_phase()?;
        if self.loose.len() + self.reserved_returns() >= self.limits.loose {
            return Err(Error::Limit);
        }
        Ok(())
    }
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains the actual stock body and city lease"
    )]
    pub fn insert_stocked_bike(
        &mut self,
        vehicle: CityVehicle,
        world: &impl Ground,
    ) -> Result<(), RejectedVehicle> {
        self.insert_source_bike(vehicle, world, CityVehicle::is_source_shared_bike)
    }
    #[allow(clippy::result_large_err, reason = "Refusal retains the actual startup body and lease")]
    pub fn insert_startup_bike(&mut self, vehicle: CityVehicle, world: &impl Ground) -> Result<(), RejectedVehicle> {
        self.insert_source_bike(vehicle, world, CityVehicle::is_source_startup_bike)
    }
    #[allow(clippy::result_large_err, reason = "Refusal preserves the sampled street cycle")]
    pub fn insert_street_cycle(&mut self, vehicle: CityVehicle, world: &impl Ground) -> Result<(), RejectedVehicle> {
        self.insert_source_bike(vehicle, world, CityVehicle::is_source_street_cycle)
    }
    #[allow(clippy::result_large_err, reason = "Refusal retains the actual body and lease")]
    fn insert_source_bike(&mut self, mut vehicle: CityVehicle, world: &impl Ground, accept: fn(&CityVehicle) -> bool) -> Result<(), RejectedVehicle> {
        let result = (|| {
            self.stock_room()?;
            if !accept(&vehicle)
                || self
                    .indices
                    .contains_key(&vehicle.id())
            {
                return Err(Error::Provider);
            }
            body_contact::validate(&vehicle.car).map_err(Error::Contact)?;
            if !native_car::ready(&vehicle.car, world, 0.05) {
                return Err(Error::Unready);
            }
            presentation::car_transform(&vehicle.car, &vehicle.support, world).map_err(
                |e| match e {
                    presentation::ExtractError::Unready => Error::Unready,
                    _ => Error::Invalid,
                },
            )
        })();
        let transform = match result {
            Ok(t) => t,
            Err(error) => return Err(RejectedVehicle { error, vehicle }),
        };
        if vehicle.publish_source_loose().is_err(){return Err(RejectedVehicle{error:Error::Provider,vehicle});}
        let id = vehicle.id();
        self.indices.insert(id,self.loose.len());
        self.loose.push(LooseVehicle {
            standing: Default::default(),
            vehicle,
            settled: false,
            held: false,
            transform: Some(transform),
            active: false,
            already_advanced: false,
        });
        Ok(())
    }
    /// Actual Source life-branch far-loose removal. Call backwards in insertion
    /// order, before charge/update/abandon. No failed lookup is a removal witness.
    pub fn retire_shared_far(&mut self, index: usize, me: [f64; 2]) -> Result<CityVehicle, Error> {
        self.return_phase()?;
        let body = self.loose.get(index).ok_or(Error::MissingBody)?;
        if !me.into_iter().all(f64::is_finite)
            || !body.vehicle.is_source_shared_bike()
            || (body.vehicle.car.x - me[0]).hypot(body.vehicle.car.y - me[1]) <= 600.
        {
            return Err(Error::Provider);
        }
        let body = self.loose.remove(index);
        self.indices.remove(&body.vehicle.id());
        for (i, b) in self.loose.iter().enumerate().skip(index) {
            self.indices.insert(b.vehicle.id(),i);
        }
        Ok(body.vehicle)
    }
}
