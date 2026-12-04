//! Sealed Source roadblock mass on the SAME canonical collider/body.
use super::*;
pub(in crate::native_physics) fn validate_source_mass(
    car: &Car,
    epoch: u64,
    id: sop_core::city_identity::CityActorId,
) -> Result<(), Error> {
    if let Some((key, owner)) = car.source_roadblock_owner() {
        let spec = car.four_wheel().ok_or(Error::ForeignSource)?;
        if u64::from(key.epoch) != epoch
            || owner != id
            || spec.class != FourWheelClass::Police
            || !car.mass().is_finite()
            || car.mass() != spec.physical_spec.mass * 1.6
        {
            return Err(Error::ForeignSource);
        }
    }
    Ok(())
}

impl Hatch {
    pub(in crate::native_physics) fn sync_source_mass(
        &mut self,
        backend: &mut Backend,
        car: &Car,
        epoch: u64,
        id: sop_core::city_identity::CityActorId,
    ) -> Result<(), Error> {
        self.sync_mass(backend, car, epoch, id, false)
    }
    pub(in crate::native_physics) fn sync_roadblock_transition(
        &mut self,
        effect: sop_core::police::roadblock::MassEffect,
        backend: &mut Backend,
        car: &Car,
        epoch: u64,
        id: sop_core::city_identity::CityActorId,
    ) -> Result<(), Error> {
        let (key, owner) = effect.owner();
        if u64::from(key.epoch) != epoch || owner != id || !effect.authenticates(car) {
            return Err(Error::ForeignSource);
        }
        self.sync_mass(backend, car, epoch, id, !effect.parked())
    }
    fn sync_mass(
        &mut self,
        backend: &mut Backend,
        car: &Car,
        epoch: u64,
        id: sop_core::city_identity::CityActorId,
        clearing: bool,
    ) -> Result<(), Error> {
        let mass = car.mass();
        let canonical = self.spec.mass;
        if !self.matches(car) || !mass.is_finite() || mass <= 0. {
            return Err(Error::ForeignSource);
        }
        if let Some((key, owner)) = car.source_roadblock_owner() {
            if u64::from(key.epoch) != epoch
                || owner != id
                || self.class != FourWheelClass::Police
                || mass != canonical * 1.6
            {
                return Err(Error::ForeignSource);
            }
        } else if mass != canonical || self.mass != canonical && !clearing {
            return Err(Error::ForeignSource);
        }
        if mass == self.mass {
            return Ok(());
        }
        let handle = self.body();
        let collider = self.vehicle.collider_handle();
        let actual = backend.world.bodies.get(handle).ok_or(Error::Backend)?;
        if actual.colliders() != [collider]
            || actual.mass_properties().additional_local_mprops.is_some()
            || (actual.mass() - self.mass).abs() > 1e-8
        {
            return Err(Error::ForeignSource);
        }
        // Retain original authored custom CoM/principal frame/inertia exactly. No
        // density-derived cuboid approximation and no added mass over this collider.
        let mut props = self.base_props;
        if mass != canonical {
            props.set_mass(mass, true);
        }
        backend
            .world
            .colliders
            .get_mut(collider)
            .ok_or(Error::Backend)?
            .set_mass_properties(props);
        let body = backend.world.bodies.get_mut(handle).ok_or(Error::Backend)?;
        body.recompute_mass_properties_from_colliders(&backend.world.colliders);
        body.wake_up(true);
        if (body.mass() - mass).abs() > 1e-8 {
            return Err(Error::Backend);
        }
        let share = match self.spec.drive {
            Drive::Fwd => 0.6,
            Drive::Rwd => 0.51,
            Drive::Awd => 0.55,
        };
        for (i, wheel) in self
            .vehicle
            .controller_mut()
            .wheels_mut()
            .iter_mut()
            .enumerate()
        {
            let load = if i < 2 { share / 2. } else { (1. - share) / 2. };
            wheel.max_suspension_force = mass * 9.81 * load * 3.;
        }
        self.mass = mass;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
        police::roadblock::{Block, Key, Spot},
        vehicle::{BodyStyle, profile_with_style},
    };
    #[test]
    fn source_block_mass_keeps_one_body_custom_inertia_and_restores_exactly() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 4).unwrap();
        let owner = ids.allocate().unwrap();
        let other = ids.allocate().unwrap();
        let mut car = Car::from_profile(
            profile_with_style(FourWheelClass::Police, BodyStyle::Default, None).unwrap(),
            0.,
            0.,
            0.,
        )
        .unwrap();
        let mut backend = Backend::new();
        let mut controller = Hatch::insert_responder(
            &mut backend,
            &car,
            glam::DMat4::IDENTITY.to_cols_array_2d(),
            0,
        )
        .unwrap();
        let handle = controller.body();
        let collider = controller.vehicle.collider_handle();
        let base = backend.world.colliders[collider].mass_properties();
        let pose = *backend.world.bodies[handle].position();
        let linear = backend.world.bodies[handle].linvel();
        let angular = backend.world.bodies[handle].angvel();
        let mut block = Block::new(
            Key {
                epoch: 7,
                serial: 1,
            },
            Spot {
                point: [0., 0.],
                heading: 0.,
                right: 5.,
                left: 5.,
                distance: 110.,
            },
        )
        .unwrap();
        let stand = block.stand(&car, owner.id()).unwrap();
        let stand = car.park_from_roadblock(stand).unwrap();
        let canonical = car.four_wheel().unwrap().physical_spec.mass;
        assert_eq!(car.mass(), canonical * 1.6);
        assert!(
            controller
                .sync_source_mass(&mut backend, &car, 7, other.id())
                .is_err()
        );
        assert!(
            controller
                .sync_source_mass(&mut backend, &car, 8, owner.id())
                .is_err()
        );
        assert_eq!(backend.world.colliders[collider].mass_properties(), base);
        controller
            .sync_roadblock_transition(stand, &mut backend, &car, 7, owner.id())
            .unwrap();
        assert!((backend.world.bodies[handle].mass() - canonical * 1.6).abs() < 1e-8);
        assert_eq!(backend.world.bodies[handle].position(), &pose);
        assert_eq!(backend.world.bodies[handle].linvel(), linear);
        assert_eq!(backend.world.bodies[handle].angvel(), angular);
        assert_eq!(
            backend.world.colliders[collider]
                .mass_properties()
                .local_com,
            base.local_com
        );
        assert_eq!(backend.world.bodies.len(), 1);
        assert!(block.advance(1. / 60., 0., [0., 0.]).unwrap());
        let clear = car
            .clear_from_roadblock(block.release(owner.id()).unwrap())
            .unwrap();
        controller
            .sync_roadblock_transition(clear, &mut backend, &car, 7, owner.id())
            .unwrap();
        assert_eq!(backend.world.colliders[collider].mass_properties(), base);
        assert_eq!(backend.world.bodies[handle].position(), &pose);
        assert_eq!(car.mass(), canonical);
        assert_eq!(backend.world.bodies.len(), 1);
    }
}
