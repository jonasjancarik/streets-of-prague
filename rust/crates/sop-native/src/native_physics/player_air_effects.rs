//! One late Source helicopter/car effect, backed by the same sole Scene step.
//! The sensor reserves pairs before that step and never pushes through Rapier.
use super::*;
use sop_core::{
    city_identity::CityActorId,
    helicopter::{Key, Snapshot},
};

/// Linear receipt; callers cannot fabricate, clone or change its Source owner.
pub struct CarContact {
    epoch: u64,
    sequence: u64,
    aircraft: Key,
    source: Option<CityActorId>,
    before: [f64; 8],
    delta: [f64; 2],
    closing: f64,
    matrix: [[f64; 4]; 4],
    proxy: bool,
}
impl CarContact {
    pub fn closing(&self) -> f64 {
        self.closing
    }
}
fn baseline(car: &Car) -> [f64; 8] {
    [
        car.x,
        car.y,
        car.h,
        car.vx,
        car.vy,
        car.w,
        car.damage,
        car.mass(),
    ]
}
impl Scene {
    pub fn player_air_car_contact(
        &self,
        epoch: u64,
        key: Key,
        source: Option<CityActorId>,
        air: Snapshot,
        car: &Car,
        matrix: [[f64; 4]; 4],
    ) -> Result<Option<CarContact>, Error> {
        self.check_epoch(epoch)?;
        RigidPose::from_matrix(matrix)?;
        let dz = air.z - matrix[3][1];
        if dz > car.dimensions().height
            || dz < -3.
            || car.interaction_vehicle().gap(air.point) > 1.3
        {
            return Ok(None);
        }
        let r = self.r2.as_ref().ok_or(Error::ForeignSource)?;
        if !self.player_air_readback(epoch, self.steps, key, air)
            || !r
                .contact_budget
                .contains(source, actors::Key::PlayerAir(key))
            || matrix.iter().flatten().any(|v| !v.is_finite())
            || baseline(car).into_iter().any(|v| !v.is_finite())
            || if car.external_motion.is_some(){
                // The Source reference is offset from the authored model
                // origin on a tilted chassis. Authenticate the real full model
                // readback rather than equating those two different points.
                let expected=sop_core::presentation::Transform{origin:car.origin,axes:car.axes}.render_matrix_f64().to_cols_array_2d();
                matrix.iter().flatten().zip(expected.iter().flatten()).any(|(a,b)|(a-b).abs()>1e-8)
            }else{(matrix[3][0]-car.x).abs()>1e-8||(matrix[3][2]+car.y).abs()>1e-8}
        {
            return Err(Error::ForeignSource);
        }
        let proxy = if let Some((snapshot, body)) = r.proxies.car_body(source) {
            let d = car.dimensions();
            if !self.backend.world.bodies[body.body].is_kinematic()
                || snapshot.primitive
                    != (actors::Primitive::Box {
                        half: [d.length / 2., d.height / 2., d.width / 2.],
                        offset: [0., d.height / 2., 0.],
                    })
            {
                return Err(Error::ForeignSource);
            }
            true
        } else {
            self.fire_body(
                epoch,
                source.map_or(sop_core::fire::Key::Original, sop_core::fire::Key::City),
                car,
            )?;
            false
        };
        let dx = air.point[0] - car.x;
        let dy = air.point[1] - car.y;
        let distance = dx.hypot(dy);
        let distance = if distance == 0. { 1. } else { distance };
        let normal = [dx / distance, dy / distance];
        let closing =
            (car.vx - air.velocity[0]) * normal[0] + (car.vy - air.velocity[1]) * normal[1];
        if closing <= 5. {
            return Ok(None);
        }
        Ok(Some(CarContact {
            epoch,
            sequence: self.steps,
            aircraft: key,
            source,
            before: baseline(car),
            delta: [-closing * normal[0], -closing * normal[1]],
            closing,
            matrix,
            proxy,
        }))
    }
    pub fn apply_player_air_car_contact(
        &mut self,
        proof: CarContact,
        car: &mut Car,
        touch_player: bool,
    ) -> Result<(), Error> {
        self.check_epoch(proof.epoch)?;
        let r = self.r2.as_ref().ok_or(Error::ForeignSource)?;
        if !r.pending_sequence(proof.sequence)
            || self.steps != proof.sequence
            || baseline(car) != proof.before
            || !r
                .contact_budget
                .contains(proof.source, actors::Key::PlayerAir(proof.aircraft))
            || r.player_air_body(proof.aircraft).is_none()
        {
            return Err(Error::ForeignSource);
        }
        if proof.proxy {
            // Explicit existing Source-AI relay. A kinematic car has no finite
            // solver mass: change the genuine Source velocity and synchronize
            // its SAME proxy, never apply a Rapier impulse to it.
            let (_, body) = r
                .proxies
                .car_body(proof.source)
                .ok_or(Error::ForeignSource)?;
            let next = [car.vx + proof.delta[0], car.vy + proof.delta[1]];
            let (_, rotation, translation) =
                glam::DMat4::from_cols_array_2d(&proof.matrix).to_scale_rotation_translation();
            let pose = rapier3d_f64::math::Pose::from_parts(
                Vector::from_array(translation.to_array()),
                rapier3d_f64::math::Rotation::from_array(rotation.to_array()),
            );
            let rb = &mut self.backend.world.bodies[body.body];
            if !rb.is_kinematic() {
                return Err(Error::ForeignSource);
            }
            rb.set_position(pose, true);
            rb.set_linvel(Vector::new(next[0], 0., -next[1]), true);
            let collider = &mut self.backend.world.colliders[body.collider];
            let local = *collider.position_wrt_parent().ok_or(Error::Backend)?;
            collider.set_position(pose * local);
            self.backend.world.broad_phase.set_aabb(
                &self.backend.world.integration_parameters,
                body.collider,
                collider.compute_aabb(),
            );
            [car.vx, car.vy] = next;
        } else {
            let key = proof
                .source
                .map_or(sop_core::fire::Key::Original, sop_core::fire::Key::City);
            let (body, _) = self.fire_body(proof.epoch, key, car)?;
            let rb = &mut self.backend.world.bodies[body.body];
            rb.apply_impulse(
                Vector::new(proof.delta[0], 0., -proof.delta[1]) * rb.mass(),
                true,
            );
            self.refresh_fire_body(proof.epoch, key, car)?;
        }
        car.damage += (proof.closing - 8.).max(0.)
            * if car.two_wheel().is_some() {
                1.
            } else if touch_player {
                0.7
            } else {
                0.85
            };
        Ok(())
    }
}
