//! Actual canonical Source four-wheel authority transfer. Old motion is retained until a real
//! replacement body exists; return is limited to genuine Source ground support.
use super::*;
use sop_core::{
    physical::{Handoff, Physics},
    play::Ground,
};
fn render(v: [f64; 3]) -> Vector {
    Vector::new(v[0], v[2], -v[1])
}
fn matrix(frame: &Handoff) -> [[f64; 4]; 4] {
    sop_core::presentation::Transform {
        origin: frame.origin,
        axes: frame.axes,
    }
    .render_matrix_f64()
    .to_cols_array_2d()
}
impl Hatch {
    pub(in super::super) fn insert_responder(backend:&mut Backend,car:&Car,m:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        if !(super::super::ridden::responder_profile(car)||super::super::ridden::live_burn_profile(car)){return Err(Error::ForeignSource);}
        Self::insert_source_four_wheel(backend,car,m,sequence)
    }
    pub(in super::super) fn insert_source_four_wheel(
        backend: &mut Backend,
        car: &Car,
        m: [[f64; 4]; 4],
        sequence: u64,
    ) -> Result<Self, Error> {
        if !super::super::ridden::four_wheel_profile(car){return Err(Error::ForeignSource);}
        let frame = car
            .physical
            .as_ref()
            .map(|p| p.handoff(car))
            .transpose()
            .map_err(|_| Error::ForeignSource)?;
        if let Some(frame) = &frame {
            let expected = matrix(frame);
            if expected
                .into_iter()
                .flatten()
                .zip(m.into_iter().flatten())
                .any(|(a, b)| (a - b).abs() > 1e-8)
            {
                return Err(Error::ForeignSource);
            }
        }
        let mut h = Self::insert_class(backend, car, m, car.four_wheel().ok_or(Error::ForeignSource)?.class, frame.is_some())?;
        h.sequence = sequence;
        if let Some(frame) = frame {
            h.wheel_damage=frame.bent_by.map(|version|super::super::wheel_damage::Cache{version,wheels:frame.wheel_damage});
            h.reference_up = frame.reference_up;
            h.steer = frame.steer;
            h.pedal = frame.pedal;
            h.gear = frame.gear;
            h.reverse_wait = frame.reverse_wait;
            h.had_ground = frame.contact.into_iter().any(|v| v);
            let b = &mut backend.world.bodies[h.body()];
            let omega = render(frame.angular_velocity);
            b.set_angvel(omega, false);
            b.set_linvel(
                render(frame.linear_velocity)
                    + omega.cross(b.rotation() * b.local_center_of_mass()),
                false,
            );
            for (i, w) in h
                .vehicle
                .controller_mut()
                .wheels_mut()
                .iter_mut()
                .enumerate()
            {
                w.steering = if i < 2 { frame.steer+frame.wheel_damage[i].toe } else { frame.wheel_damage[i].toe };
            }
        }
        Ok(h)
    }
    pub(in super::super) fn import_pending(&self) -> bool {
        self.importing
    }
    /// A retry reads the SAME unstepped body. It cannot discard or advance the
    /// old Source solver while readiness/phase credit remains held.
    pub(in super::super) fn validate_import(
        &self,
        backend: &Backend,
        car: &Car,
    ) -> Result<(), Error> {
        if !self.importing {
            return if car.physical.is_none() {
                Ok(())
            } else {
                Err(Error::ForeignSource)
            };
        }
        if !self.matches(car)
            || !super::super::ridden::four_wheel_profile(car)
            || car.external_motion.is_some()
        {
            return Err(Error::ForeignSource);
        }
        let frame = car
            .physical
            .as_ref()
            .ok_or(Error::ForeignSource)?
            .handoff(car)
            .map_err(|_| Error::ForeignSource)?;
        if self.wheel_damage.map(|c|c.version)!=frame.bent_by||self.wheel_damage.map_or([sop_core::damage::WheelDamage::default();4],|c|c.wheels)!=frame.wheel_damage{return Err(Error::ForeignSource);}
        let b = &backend.world.bodies[self.body()];
        let wanted = glam::DMat4::from_cols_array_2d(&matrix(&frame));
        let (_, q, t) = wanted.to_scale_rotation_translation();
        let actual = b.position();
        let velocity = b.velocity_at_point(actual.translation);
        if [self.reference_up-frame.reference_up,self.steer-frame.steer,self.pedal-frame.pedal,self.gear-frame.gear,self.reverse_wait-frame.reverse_wait].into_iter().any(|v|v.abs()>1e-8)
            ||self.had_ground!=frame.contact.into_iter().any(|v|v)
            || (Vector::from_array(t.to_array()) - actual.translation).length() > 1e-8
            || (Rotation::from_array(q.to_array()) * Vector::X - actual.rotation * Vector::X)
                .length()
                > 1e-8
            || (Rotation::from_array(q.to_array()) * Vector::Y - actual.rotation * Vector::Y)
                .length()
                > 1e-8
            || (velocity - render(frame.linear_velocity)).length() > 1e-8
            || (b.angvel() - render(frame.angular_velocity)).length() > 1e-8
        {
            return Err(Error::ForeignSource);
        }
        Ok(())
    }
    pub(in super::super) fn validate_import_at(&self,backend:&Backend,car:&Car,m:[[f64;4];4])->Result<(),Error>{
        self.validate_import(backend,car)?;
        if self.importing{
            let b=&backend.world.bodies[self.body()];
            let actual=glam::DMat4::from_rotation_translation(glam::DQuat::from_array(b.rotation().to_array()),glam::DVec3::from_array(b.position().translation.to_array())).to_cols_array_2d();
            if actual.into_iter().flatten().zip(m.into_iter().flatten()).any(|(a,b)|!b.is_finite()||(a-b).abs()>1e-8){return Err(Error::ForeignSource);}
        }
        Ok(())
    }
    pub(in super::super) fn commit_import(
        &mut self,
        backend: &Backend,
        car: &mut Car,
    ) -> Result<(), Error> {
        self.validate_import(backend, car)?;
        if self.importing {
            let old = car.physical.take().ok_or(Error::ForeignSource)?;
            self.importing = false;
            drop(old);
        }
        Ok(())
    }
    pub(in super::super) fn legacy_frame(
        &self,
        backend: &Backend,
        car: &Car,
    ) -> Result<Handoff, Error> {
        if self.importing
            || car.physical.is_some()
            || !self.matches(car)
            || !super::super::ridden::responder_profile(car)
        {
            return Err(Error::ForeignSource);
        }
        let s = self
            .vehicle
            .snapshot_after_step(&backend.world)
            .map_err(|_| Error::Backend)?;
        let m = glam::DMat4::from_rotation_translation(
            glam::DQuat::from_array(s.pose.rotation.to_array()),
            glam::DVec3::from_array(s.pose.translation.to_array()),
        );
        let map = |v: glam::DVec4| [v.x, -v.z, v.y];
        let b = &backend.world.bodies[self.body()];
        let v = b.velocity_at_point(s.pose.translation);
        let up = b.rotation() * Vector::Y;
        let frame = Handoff {
            origin: map(m.w_axis),
            axes: [map(m.x_axis), map(-m.z_axis), map(m.y_axis)],
            linear_velocity: [v.x, -v.z, v.y],
            angular_velocity: [s.angvel.x, -s.angvel.z, s.angvel.y],
            reference_up: self.reference_up,
            steer: self.steer,
            pedal: self.pedal,
            gear: self.gear,
            reverse_wait: self.reverse_wait,
            travel: std::array::from_fn(|i| self.neutral[i] - s.wheels[i].suspension_length),
            rates: std::array::from_fn(|i| {
                let w = s.wheels[i];
                let d = w.contact_normal_ws.dot(up);
                if w.in_contact && d > 0.1 {
                    (-b.velocity_at_point(w.contact_point_ws)
                        .dot(w.contact_normal_ws)
                        / d)
                        .clamp(-4., 4.)
                } else {
                    0.
                }
            }),
            contact: s.wheels.map(|w| w.in_contact),
            wheel_damage:self.wheel_damage.map_or([sop_core::damage::WheelDamage::default();4],|c|c.wheels),
            bent_by:self.wheel_damage.map(|c|c.version),
        };
        frame.validate(car).map_err(|_| Error::Invalid)?;
        Ok(frame)
    }
    pub(in super::super) fn prepare_legacy_return(
        &self,
        backend: &Backend,
        car: &Car,
        ground: &impl Ground,
        is_source: impl Fn(rapier3d_f64::geometry::ColliderHandle) -> bool,
    ) -> Result<Option<Box<Physics>>, Error> {
        let snap = self
            .vehicle
            .snapshot_after_step(&backend.world)
            .map_err(|_| Error::Backend)?;
        if !snap.wheels.into_iter().all(|w| {
            w.in_contact
                && w.ground_collider.is_some_and(&is_source)
                && ground.ready(w.contact_point_ws.x, -w.contact_point_ws.z)
                && {
                    let height = ground.height(w.contact_point_ws.x, -w.contact_point_ws.z);
                    height.is_finite() && (height - w.contact_point_ws.y).abs() <= 0.03
                }
        }) {
            return Ok(None);
        }
        let frame = self.legacy_frame(backend, car)?;
        Ok(Some(Box::new(
            Physics::from_handoff(car, &frame).map_err(|_| Error::Invalid)?,
        )))
    }
}
