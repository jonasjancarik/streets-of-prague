//! Bounded instantaneous motion bridge for an explicitly transferred body.
//! No time step, terrain substitute, actor lease or logical-save state.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HandoffError {
    Invalid,
    RequiresFourWheel,
    Unreconciled,
    BentWheels,
}

/// Map axes [east,north,up]. Velocity belongs to the actual MODEL ORIGIN;
/// each destination solver derives its own COM velocity without losing spin.
#[derive(Clone, Copy, Debug)]
pub struct Handoff {
    pub origin: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub linear_velocity: [f64; 3],
    pub angular_velocity: [f64; 3],
    /// Logical Car.x/y reference above the model origin in body-local up.
    pub reference_up: f64,
    pub steer: f64,
    pub pedal: f64,
    pub gear: f64,
    pub reverse_wait: f64,
    pub travel: [f64; 4],
    pub rates: [f64; 4],
    pub contact: [bool; 4],
    pub wheel_damage:[crate::damage::WheelDamage;4],
    pub bent_by:Option<u64>,
}
const _: () = assert!(std::mem::size_of::<Handoff>() <= 512);
impl Handoff {
    pub fn validate(&self, car: &Car) -> Result<(), HandoffError> {
        let shape = car.dimensions();
        let r = DMat3::from_cols_array_2d(&self.axes);
        let finite = self
            .origin
            .into_iter()
            .chain(self.axes.into_iter().flatten())
            .chain(self.linear_velocity)
            .chain(self.angular_velocity)
            .chain([
                self.reference_up,
                self.steer,
                self.pedal,
                self.gear,
                self.reverse_wait,
            ])
            .chain(self.travel)
            .chain(self.rates)
            .all(f64::is_finite);
        if !finite
            || self.origin.into_iter().any(|v| v.abs() > 1.0e6)
            || !(0. ..=shape.height).contains(&self.reference_up)
            || self.steer.abs() > std::f64::consts::FRAC_PI_2
            || self.pedal.abs() > 1.
            || ![-1., 1.].contains(&self.gear)
            || self.reverse_wait < 0.
            || (r.determinant() - 1.).abs() > 1.0e-6
            || (r.transpose() * r - DMat3::IDENTITY)
                .to_cols_array()
                .into_iter()
                .any(|v| v.abs() > 1.0e-6)
        {
            return Err(HandoffError::Invalid);
        }
        for wheel in self.wheel_damage{wheel.validate().map_err(|_|HandoffError::Invalid)?;}
        if self.bent_by.is_none()&&self.wheel_damage.iter().any(|w|*w!=crate::damage::WheelDamage::default()){return Err(HandoffError::Invalid);}
        Ok(())
    }
}
pub(super) struct Motion {
    pub p: V,
    pub v: V,
    pub q: DQuat,
    pub omega: V,
    pub r: DMat3,
}
impl Physics {
    /// Current Source COM motion after the SAME absorbed Car correction used
    /// by handoff. Query-only: bent wheels do not remove a real moving peer.
    /// Map axes [east,north,up]; no integration or transfer is performed.
    pub fn query_motion(&self,car:&Car)->Option<([f64;3],[f64;3],[f64;3])>{
        let profile=car.four_wheel()?;
        if profile.physical_spec!=self.spec||profile.axles!=self.axles{return None;}
        let current=self.absorbed_motion(car)?;
        Some((current.p.to_array(),current.v.to_array(),current.omega.to_array()))
    }
    /// Apply already committed Source contact/heading deltas to temporary
    /// scalars, without touching the old owner, allocating or integrating.
    pub(super) fn absorbed_motion(&self, car: &Car) -> Option<Motion> {self.absorbed_source_motion(car,false)}
    fn absorbed_source_motion(&self,car:&Car,committed_contact:bool)->Option<Motion>{
        let (dx, dy) = (car.x - self.wrote[0], car.y - self.wrote[1]);
        if (!committed_contact && crate::interaction::distance(dx, dy) > 4.)
            || !(self.p.x + self.v.x + self.q.w).is_finite()
        {
            return None;
        }
        let (mut p, mut v, mut q, mut omega, mut r) = (self.p, self.v, self.q, self.omega, self.r);
        p.x += dx;
        p.y += dy;
        let dh = (car.h - self.wrote[2])
            .sin()
            .atan2((car.h - self.wrote[2]).cos());
        if dh.abs() > 1.0e-7 {
            let centre = if self.reference_up == self.cg.z {
                p - r.x_axis * self.cg.x
            } else {
                p - r * self.cg + r.z_axis * self.reference_up
            };
            q = normalise(mul(rotation(V::Z, dh), q));
            let d = p - centre;
            let (c, s) = (dh.cos(), dh.sin());
            p.x = centre.x + c * d.x - s * d.y;
            p.y = centre.y + s * d.x + c * d.y;
            r = matrix(q);
        }
        let (dvx, dvy) = (car.vx - self.wrote[3], car.vy - self.wrote[4]);
        if dvx * dvx + dvy * dvy > 1.0e-8 {
            let at = r * V::new(-self.cg.x, 0., self.cg.z.min(0.5) - self.cg.z);
            let j = V::new(dvx * self.mass, dvy * self.mass, 0.);
            v += j / self.mass;
            omega += r * ((r.transpose() * at.cross(j)) / self.inertia);
        }
        omega.z += car.w - self.wrote[5];
        Some(Motion { p, v, q, omega, r })
    }
    pub fn handoff(&self, car: &Car) -> Result<Handoff, HandoffError> {
        let c = car.four_wheel().ok_or(HandoffError::RequiresFourWheel)?;
        if c.physical_spec != self.spec || c.axles != self.axles {
            return Err(HandoffError::Invalid);
        }
        let s = self
            .absorbed_motion(car)
            .ok_or(HandoffError::Unreconciled)?;
        self.motion_handoff(car,&s)
    }
    fn motion_handoff(&self,car:&Car,s:&Motion)->Result<Handoff,HandoffError>{
        let out = Handoff {
            origin: (s.p - s.r * self.cg).to_array(),
            axes: [
                s.r.x_axis.to_array(),
                s.r.y_axis.to_array(),
                s.r.z_axis.to_array(),
            ],
            linear_velocity: velocity_at(s.v, s.omega, -s.r * self.cg).to_array(),
            angular_velocity: s.omega.to_array(),
            reference_up: self.reference_up,
            steer: self.steer,
            pedal: self.pedal,
            gear: self.gear,
            reverse_wait: self.reverse_wait,
            travel: std::array::from_fn(|i| self.wheels[i].x),
            rates: std::array::from_fn(|i| self.wheels[i].rate),
            contact: std::array::from_fn(|i| self.wheels[i].contact),
            wheel_damage:std::array::from_fn(|i|crate::damage::WheelDamage{toe:self.wheels[i].toe,grip:self.wheels[i].grip,scrub:self.wheels[i].scrub}),
            bent_by:self.bent_by,
        };
        out.validate(car)?;
        Ok(out)
    }
    /// Only the shared host's completed, authenticated contact batch may use
    /// this path. Unknown handoff corrections retain the ordinary4m refusal.
    fn source_contact_motion(&self,car:&Car)->Result<Motion,HandoffError>{
        let profile=car.four_wheel().ok_or(HandoffError::RequiresFourWheel)?;
        if profile.physical_spec!=self.spec||profile.axles!=self.axles||car.external_motion.is_some()
            ||![car.x,car.y,car.h,car.vx,car.vy,car.w,self.mass].into_iter()
                .chain(self.p.to_array()).chain(self.v.to_array()).chain(self.q.to_array())
                .chain(self.omega.to_array()).chain(self.inertia.to_array()).chain(self.wrote).all(f64::is_finite)
            ||self.mass<=0.||self.inertia.min_element()<=0.{return Err(HandoffError::Invalid);}
        let motion=self.absorbed_source_motion(car,true).ok_or(HandoffError::Unreconciled)?;
        self.motion_handoff(car,&motion)?;Ok(motion)
    }
    /// Allocate the normal Source body representation without planting it on
    /// terrain. The caller retains the old authority until this returns ready.
    pub fn from_handoff(car: &Car, frame: &Handoff) -> Result<Self, HandoffError> {
        frame.validate(car)?;
        let mut p = Self::unplaced(car).map_err(|_| HandoffError::RequiresFourWheel)?;
        p.r = DMat3::from_cols_array_2d(&frame.axes);
        p.q = DQuat::from_mat3(&p.r);
        p.p = V::from_array(frame.origin) + p.r * p.cg;
        p.omega = V::from_array(frame.angular_velocity);
        p.v = V::from_array(frame.linear_velocity) + p.omega.cross(p.r * p.cg);
        p.reference_up = frame.reference_up;
        p.steer = frame.steer;
        p.pedal = frame.pedal;
        p.gear = frame.gear;
        p.reverse_wait = frame.reverse_wait;
        for (i, w) in p.wheels.iter_mut().enumerate() {
            w.x = frame.travel[i];
            w.rate = frame.rates[i];
            w.contact = frame.contact[i];
            w.toe=frame.wheel_damage[i].toe;w.grip=frame.wheel_damage[i].grip;w.scrub=frame.wheel_damage[i].scrub;
        }
        p.bent_by=frame.bent_by;
        let at = V::from_array(frame.origin) + p.r.z_axis * p.reference_up;
        let velocity = velocity_at(p.v, p.omega, at - p.p);
        let heading = p.r.x_axis.y.atan2(p.r.x_axis.x);
        p.wrote = [at.x, at.y, heading, velocity.x, velocity.y, p.omega.z];
        Ok(p)
    }
    /// Commit only after the external host has released its exact old body.
    /// This writes the already validated pose; it does not advance physics.
    pub fn publish_handoff(&mut self, car: &mut Car) {
        let (x, y) = (car.x, car.y);
        self.publish(car, 0., x, y);
    }
}

impl Car{
    /// Read-only preflight for the shared authenticated completed-contact tail.
    /// No public handoff/unknown-correction guard is relaxed by this operation.
    pub fn validate_source_contact_correction(&self)->Result<bool,HandoffError>{
        self.physical.as_ref().map(|p|p.source_contact_motion(self)).transpose().map(|m|m.is_some())
    }
    /// The caller first validates the WHOLE completed contact union and retains
    /// exclusive actual owners through commit. The same Box is restored on all
    /// paths; no pose, wheel state, time or solver update is performed here.
    pub fn commit_source_contact_correction(&mut self)->Result<bool,HandoffError>{
        let Some(mut physical)=self.physical.take() else{return Ok(false);};
        let motion=physical.source_contact_motion(self);
        if let Ok(ref s)=motion{
            physical.p=s.p;physical.v=s.v;physical.q=s.q;physical.omega=s.omega;physical.r=s.r;
            physical.wrote=[self.x,self.y,self.h,self.vx,self.vy,self.w];
        }
        self.physical=Some(physical);motion.map(|_|true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            0.
        }
        fn solid(&self, _x: f64, _y: f64) -> bool {
            false
        }
    }
    #[test]
    fn genuine_police_body_handoff_preserves_spin_origin_velocity_and_committed_contacts() {
        use crate::vehicle::{BodyStyle, FourWheelClass};
        for style in [BodyStyle::Default, BodyStyle::PoliceCity] {
            let profile =
                crate::vehicle::profile_with_style(FourWheelClass::Police, style, None).unwrap();
            let mut car = Car::from_profile(profile, 11., 17., 0.4).unwrap();
            let mut old = Physics::new(&mut car, &Flat).unwrap();
            old.q = DQuat::from_euler(glam::EulerRot::ZYX, 0.4, 0.13, -0.17);
            old.r = matrix(old.q);
            old.p = V::new(11., 17., 2.);
            old.v = V::new(8., -3., 2.5);
            old.omega = V::new(0.3, -0.4, 0.7);
            old.steer = 0.1;
            old.pedal = 0.4;
            old.gear = -1.;
            old.reverse_wait = 0.07;
            let (x, y) = (car.x, car.y);
            old.publish(&mut car, 0., x, y);
            car.x += 0.12;
            car.y -= 0.07;
            car.vx += 1.3;
            car.vy -= 0.2;
            car.w += 0.03;
            old.bend([[0.; 3]; 4], 0).unwrap();
            let before = (old.p, old.v, old.q, old.omega, old.wrote);
            let frame = old.handoff(&car).unwrap();
            assert_eq!(
                before,
                (old.p, old.v, old.q, old.omega, old.wrote),
                "preflight cannot move the still-live Source owner"
            );
            assert_eq!(old.mass, 1500.);
            assert_eq!(old.spec.drive, crate::vehicle::Drive::Rwd);
            let mut returned = Physics::from_handoff(&car, &frame).unwrap();
            car.external_motion = None;
            returned.publish_handoff(&mut car);
            let next = returned.handoff(&car).unwrap();
            for (a, b) in frame.origin.into_iter().zip(next.origin) {
                assert!((a - b).abs() < 1e-10);
            }
            for (a, b) in frame
                .axes
                .into_iter()
                .flatten()
                .zip(next.axes.into_iter().flatten())
            {
                assert!((a - b).abs() < 1e-10);
            }
            for (a, b) in frame.linear_velocity.into_iter().zip(next.linear_velocity) {
                assert!((a - b).abs() < 1e-10);
            }
            for (a, b) in frame
                .angular_velocity
                .into_iter()
                .zip(next.angular_velocity)
            {
                assert!((a - b).abs() < 1e-10);
            }
            assert_eq!(
                (next.steer, next.pedal, next.gear, next.reverse_wait),
                (0.1, 0.4, -1., 0.07)
            );
            assert!(
                (car.x - (frame.origin[0] + frame.axes[2][0] * frame.reference_up)).abs() < 1e-10
            );
            assert!(
                (car.y - (frame.origin[1] + frame.axes[2][1] * frame.reference_up)).abs() < 1e-10
            );
            let mut foreign = frame;
            foreign.axes[0][0] = f64::NAN;
            assert!(Physics::from_handoff(&car, &foreign).is_err());
            old.bend([[0.02, 0., 0.]; 4], 1).unwrap();
            let bent=old.handoff(&car).unwrap();assert_eq!(bent.bent_by,Some(1));assert!(bent.wheel_damage.iter().any(|w|w.toe!=0.&&w.grip<1.&&w.scrub>0.));
            let returned=Physics::from_handoff(&car,&bent).unwrap();assert_eq!(returned.wheel_damage(),old.wheel_damage());assert_eq!(returned.bent_by(),old.bent_by());
            let mut invalid=bent;invalid.wheel_damage[0].grip=f64::NAN;assert!(Physics::from_handoff(&car,&invalid).is_err());
            car.physical=Some(Box::new(returned));
            car.x+=6.;car.vx+=0.7;car.w+=0.03;
            let pointer=std::ptr::from_ref(car.physical.as_deref().unwrap());
            assert_eq!(car.physical.as_ref().unwrap().handoff(&car).unwrap_err(),HandoffError::Unreconciled);
            let pose=(car.x,car.y,car.h,car.vx,car.vy,car.w,car.origin,car.axes);
            assert!(car.validate_source_contact_correction().unwrap());assert!(car.commit_source_contact_correction().unwrap());
            assert_eq!(std::ptr::from_ref(car.physical.as_deref().unwrap()),pointer);
            assert_eq!((car.x,car.y,car.h,car.vx,car.vy,car.w,car.origin,car.axes),pose);
            let committed=car.physical.as_ref().unwrap().handoff(&car).unwrap();
            car.vx=f64::NAN;assert!(car.validate_source_contact_correction().is_err());assert!(car.commit_source_contact_correction().is_err());
            assert_eq!(std::ptr::from_ref(car.physical.as_deref().unwrap()),pointer);car.vx=pose.3;
            let same=car.physical.as_ref().unwrap().handoff(&car).unwrap();assert_eq!(same.origin,committed.origin);assert_eq!(same.linear_velocity,committed.linear_velocity);
            eprintln!(
                "police hot handoff {style:?}: Physics={} Handoff={} Controls={}",
                std::mem::size_of::<Physics>(),
                std::mem::size_of::<Handoff>(),
                std::mem::size_of::<Controls>()
            );
        }
    }
}
