//! Source app-taxi refit at an acknowledged R2 boundary. Keep the sole
//! chassis, collider, motion, tyre history and wheel contact state.
use super::super::Scene;
use super::*;
use sop_core::{
    network::{DriveGraph, NetworkError},
    traffic::{Traffic, taxi::Booking},
    vehicle::Profile,
};

impl Scene {
    pub fn hire_taxi(
        &mut self,
        epoch: u64,
        graph: &DriveGraph,
        traffic: &mut Traffic,
        booking: Booking,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if r.pending {
            return Err(Error::ForeignSource);
        }
        let id = booking.id();
        let car = &traffic
            .agents()
            .iter()
            .find(|a| a.vehicle().id() == id)
            .ok_or(Error::ForeignSource)?
            .vehicle()
            .car;
        let rider = r.taxi_chassis(id, self.steps)?;
        let Some(motion) = car.external_motion else {
            if rider.is_some() {
                return Err(Error::ForeignSource);
            }
            return traffic
                .hire_taxi(graph, booking, random)
                .map_err(|_| Error::ForeignSource);
        };
        let h = rider.ok_or(Error::ForeignSource)?;
        if h.class != FourWheelClass::Taxi
            || !h.matches(car)
            || h.importing
            || h.mass != car.mass()
            || car.physical.is_some()
            || motion.owner != epoch
            || motion.sequence != self.steps
            || h.sequence != self.steps
            || motion.wheel_count != 4
            || !motion.valid_wheels()
        {
            return Err(Error::ForeignSource);
        }
        let backend = &mut self.backend;
        traffic
            .bind_taxi(
                graph,
                booking,
                random,
                Some(move |profile: &Profile| {
                    let (h, backend) = (h, backend);
                    h.prepare_taxi_refit(backend, profile)
                }),
            )
            .map_err(|_| Error::ForeignSource)
    }
}

impl Hatch {
    fn prepare_taxi_refit<'a>(
        &'a mut self,
        backend: &'a mut Backend,
        profile: &Profile,
    ) -> Result<impl FnOnce() + use<'a>, NetworkError> {
        let invalid = NetworkError::Invalid("taxi R2 refit");
        let body = self.body();
        let collider = self.collider();
        let world = &mut backend.world;
        let Some(old) = world.bodies.get(body) else {
            return Err(invalid);
        };
        let spec = profile.spec;
        if old.colliders() != [collider]
            || old.mass_properties().additional_local_mprops.is_some()
            || (old.mass() - self.mass).abs() > 1e-8
            || self.spec.grip != spec.grip
            || self.vehicle.controller().wheels().len() != 4
        {
            return Err(invalid);
        }
        let d = profile.dimensions();
        let Ok(setup) = suspension(spec, profile.axles, d) else {
            return Err(invalid);
        };
        let props = rapier3d_f64::prelude::MassProperties::new(
            setup.cg - Vector::new(0., (d.height + setup.ground_floor) / 2., 0.),
            spec.mass,
            setup.inertia,
        );
        let origin_velocity = old.velocity_at_point(old.position().translation);
        let asleep = old.is_sleeping();
        Ok(move || {
            world.colliders[collider].set_mass_properties(props);
            let rigid = &mut world.bodies[body];
            rigid.recompute_mass_properties_from_colliders(&world.colliders);
            // The centre of mass changes with drive layout. Preserve model
            // origin velocity, not the velocity of the previous mass centre.
            let velocity = origin_velocity
                + rigid
                    .angvel()
                    .cross(rigid.center_of_mass() - rigid.position().translation);
            rigid.set_linvel(velocity, false);
            if asleep {
                rigid.sleep();
            }
            for (i, w) in self
                .vehicle
                .controller_mut()
                .wheels_mut()
                .iter_mut()
                .enumerate()
            {
                let t = &setup.tuning[i];
                w.suspension_stiffness = t.suspension_stiffness;
                w.damping_compression = t.suspension_compression;
                w.damping_relaxation = t.suspension_damping;
                w.max_suspension_force = t.max_suspension_force;
                w.chassis_connection_point_cs.y = self.axles.radius + setup.neutral[i];
            }
            self.neutral = setup.neutral;
            self.mass = spec.mass;
            self.base_props = props;
            self.spec = spec;
        })
    }
}
