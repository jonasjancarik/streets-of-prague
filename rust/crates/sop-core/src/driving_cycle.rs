//! Source main.tipBike and CarPool.lean, with no actor/rider allocation.
use super::{Car, Chassis, body_contact::Error};
#[path = "cycle_bags.rs"]
pub mod bags;
#[path = "cycle_ejection.rs"]
pub mod ejection;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct RiderLook {
    pub look: crate::crowd::Look,
    pub seed: Option<u64>,
}
/// Exact mounted source Anim clock; static riding clips never gait-crossfade.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Ride {
    pub kind: crate::two_wheel::Kind,
    pub time: f64,
    pub foot_down: f64,
}
impl Ride {
    pub fn name(self) -> &'static str {
        match self.kind {
            crate::two_wheel::Kind::Bike => "bike",
            crate::two_wheel::Kind::Moto => "moto",
        }
    }
    pub fn duration(self) -> f64 {
        match self.kind {
            crate::two_wheel::Kind::Bike => 1.,
            crate::two_wheel::Kind::Moto => 2.,
        }
    }
    pub fn crank_phase(self) -> f64 {
        self.time / self.duration()
    }
}
impl crate::crowd::Look {
    /// Actual Walker constructor in people.ts. Wardrobe changes must supply
    /// their qualified SELF Look explicitly; no incoming NPC appearance reuse.
    pub const SOURCE_SELF: Self = Self {
        hex: [0xd9612c, 0x2f3a4f, 0xe3b99a, 0x3a2618],
        sleeves: false,
    };
}
impl Car {
    pub fn external_cycle_wheels(&self)->Option<super::CycleWheels>{
        let m=self.external_motion?;
        if self.two_wheel().is_none()||m.wheel_count!=2||!m.valid_wheels(){return None;}
        Some(super::CycleWheels{rotation:[m.wheel_rotation[0],m.wheel_rotation[1]],steering:[m.wheel_steering[0],m.wheel_steering[1]],travel:[self.travel[0],self.travel[1]]})
    }
    /// Publish only the visual/gameplay state of a real external two-wheel mover.
    /// Position, velocity and the shared Scene clock remain owned by that mover.
    pub fn publish_external_cycle(&mut self,lean:f64,pedaling:bool,fall:Option<crate::two_wheel::Fall>)->Result<(),Error>{
        if !lean.is_finite() || self.external_motion.is_none_or(|m|m.wheel_count!=2||!m.valid_wheels()) {return Err(Error::Invalid);}
        let Chassis::TwoWheel(_,s)=&mut self.chassis else{return Err(Error::Invalid);};
        s.wheels=None;s.lean=lean;s.pedaling=pedaling;s.last_h=Some(self.h);
        s.fell=fall;
        Ok(())
    }
    /// Source immediate two-wheel takeSeat. Controller/wheel state survives;
    /// only an existing tip clears lean. SELF never receives an NPC render seed.
    pub fn seat_cycle(&mut self, look: crate::crowd::Look) -> Result<(), Error> {
        if self.two_wheel().is_none() || look.hex.into_iter().any(|c| c > 0xffffff) {
            return Err(Error::Invalid);
        }
        super::body_contact::validate(self)?;
        let Chassis::TwoWheel(_, s) = &mut self.chassis else {
            unreachable!()
        };
        if s.tipped.take().is_some() {
            s.lean = 0.;
        }
        self.rider = Some(look);
        self.rider_seed = None;
        Ok(())
    }
    /// Source leaveCar clears suspension/tree escape/rider/box, not wheels or
    /// settled. The next actual null-control update clears its TwoWheel solver.
    pub fn leave_cycle(&mut self) -> Result<(), Error> {
        if self.two_wheel().is_none() {
            return Err(Error::Invalid);
        }
        self.leave_seat()?;
        Ok(())
    }
    pub fn clear_cycle_fall(&mut self) {
        if let Chassis::TwoWheel(_, s) = &mut self.chassis {
            s.fell = None;
        }
    }
    /// Call at source ride() only when its actual rider/slot is render-eligible.
    /// This does not claim an asset, appearance ordinal or GPU readiness.
    pub fn advance_cycle_rider(&mut self, dt: f64, driven: bool) -> Result<Option<Ride>, Error> {
        if ![dt, self.vx, self.vy, self.h]
            .into_iter()
            .all(f64::is_finite)
            || dt < 0.
        {
            return Err(Error::Invalid);
        }
        let super::VehicleKind::TwoWheel(kind) = self.kind() else {
            return Ok(None);
        };
        if self.rider.is_none() {
            return Ok(None);
        }
        let pedaling = self.two_wheel().unwrap().pedaling;
        let speed = crate::interaction::distance(self.vx, self.vy);
        let forward = self.vx * self.h.cos() + self.vy * self.h.sin();
        let mut a = self.cycle_animation.unwrap_or(Ride {
            kind,
            time: if kind == crate::two_wheel::Kind::Bike {
                0.25
            } else {
                0.
            },
            foot_down: 0.,
        });
        let x = ((speed - 0.15) / (1.6 - 0.15)).clamp(0., 1.);
        a.foot_down = 1. - x * x * (3. - 2. * x);
        let cadence = if driven && !pedaling {
            0.
        } else {
            forward.max(0.) / 6.
        };
        a.time += dt
            * if kind == crate::two_wheel::Kind::Bike {
                cadence * a.duration()
            } else {
                1.
            };
        if ![a.time, a.foot_down].into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        self.cycle_animation = Some(a);
        Ok(Some(a))
    }
    pub fn parked_stand(&self)->Option<f32>{
        let state=self.two_wheel()?;
        (self.rider.is_none() && state.tipped.is_none() && !self.overturned() && self.speed()<0.3)
            .then_some(self.lean() as f32)
    }
    pub fn cycle_animation(&self) -> Option<Ride> {
        self.cycle_animation
    }
    pub fn cycle_crank_phase(&self) -> f64 {
        self.cycle_animation.map_or(0.25, Ride::crank_phase)
    }

    pub fn cycle_rider(&self) -> Option<RiderLook> {
        self.rider.map(|look| RiderLook {
            look,
            seed: self.rider_seed,
        })
    }
    /// Host calls only after actual source close-rider asset/slot claim. The
    /// ordinal belongs to that retained source render owner, never the CityId.
    pub fn claim_cycle_rider_seed(&mut self, ordinal: u64) -> Result<Option<u64>, Error> {
        if self.two_wheel().is_none() || self.rider.is_none() {
            return Ok(None);
        }
        if self.rider_seed.is_none() {
            self.rider_seed = Some(
                ordinal
                    .checked_add(1)
                    .and_then(|v| v.checked_mul(104729))
                    .filter(|v| *v <= 9007199254740991)
                    .ok_or(Error::Invalid)?,
            );
        }
        Ok(self.rider_seed)
    }
    /// A knocked-down bike stays tipped until the actual pickup interaction.
    /// Returns true only for the first tip, not repeated collision replays.
    pub fn tip_cycle(&mut self, dx: f64, dy: f64) -> Result<bool, Error> {
        if ![dx, dy, self.h, self.lean()]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(Error::Invalid);
        }
        let Chassis::TwoWheel(_, s) = &mut self.chassis else {
            return Ok(false);
        };
        if s.tipped.is_some() {
            return Ok(false);
        }
        let across = dy * self.h.cos() - dx * self.h.sin();
        s.tipped = Some(
            if (if across.abs() > 0.01 { across } else { s.lean }) < 0. {
                -1
            } else {
                1
            },
        );
        Ok(true)
    }
    /// Source see(c) clears the visual yaw sample outside the picture.
    /// No cadence or lean integration is due until CarPool draws it again.
    pub fn advance_peer_cycle(&mut self, dt: f64, rigid_owner: bool, drawn: bool) -> Result<(), Error> {
        if drawn {
            self.advance_cycle_lean_with_owner(dt, rigid_owner)?;
            self.advance_cycle_rider(dt, false)?;
        } else {
            if !dt.is_finite() || dt < 0. {
                return Err(Error::Invalid);
            }
            if let Chassis::TwoWheel(_, state) = &mut self.chassis {
                state.last_h = None;
            }
        }
        Ok(())
    }

    /// Call once per actual render refresh, matching CarPool.render's first
    /// loop. Traffic/controller fixed steps must not advance this visual spring.
    pub fn advance_cycle_lean(&mut self, dt: f64) -> Result<(), Error> {
        self.advance_cycle_lean_with_owner(dt, false)
    }

    /// A rigid body owns orientation from admission, even before its first
    /// readback. A delayed render can carry time from earlier completed steps.
    pub fn advance_cycle_lean_with_owner(&mut self, dt: f64, rigid_owner: bool) -> Result<(), Error> {
        if ![dt, self.h, self.vx, self.vy, self.lean()]
            .into_iter()
            .all(f64::is_finite)
            || dt < 0.
        {
            return Err(Error::Invalid);
        }
        if rigid_owner || self.external_motion.is_some() { return Ok(()); }
        let speed = crate::interaction::distance(self.vx, self.vy);
        let forward = self.vx * self.h.cos() + self.vy * self.h.sin();
        let Chassis::TwoWheel(_, s) = &mut self.chassis else {
            return Ok(());
        };
        if s.wheels.is_some() && s.tipped.is_none() {
            s.last_h = Some(self.h);
            return Ok(());
        }
        let yaw = if dt > 0. {
            s.last_h.map_or(0., |h| {
                let a = self.h - h;
                a.sin().atan2(a.cos()) / dt
            })
        } else {
            0.
        };
        let want = if let Some(side) = s.tipped {
            f64::from(side) * std::f64::consts::FRAC_PI_2
        } else if self.rider.is_none() && speed < 0.3 {
            0.2
        } else {
            (forward * yaw / 9.81).atan().clamp(-0.7, 0.7)
        };
        let lean = s.lean + (want - s.lean) * (dt * 6.).min(1.);
        if !lean.is_finite() {
            return Err(Error::Invalid);
        }
        s.lean = lean;
        s.last_h = Some(self.h);
        Ok(())
    }
    pub(super) fn clear_cycle_controller(&mut self) {
        if let Chassis::TwoWheel(_, s) = &mut self.chassis {
            s.wheels = None;
            s.pedaling = false;
        }
    }
}

/// Exact source CycleCranks.add matrices, four retained source box instances.
/// Source instance buffers are Float32; all local/world composition is f64.
pub fn crank_matrices(frame: glam::DMat4, phase: f64, scale: f64) -> Result<[[f32; 16]; 4], Error> {
    pedal_matrices(frame,phase,scale,0.)
}
pub fn pedal_matrices(frame: glam::DMat4, phase:f64, scale:f64, bracing:f64)->Result<[[f32;16];4],Error>{
    if !frame.is_finite() || !(0. ..=1.).contains(&bracing) || ![phase, scale].into_iter().all(f64::is_finite) || scale <= 0. {
        return Err(Error::Invalid);
    }
    let angle = std::f64::consts::FRAC_PI_2 - 2. * std::f64::consts::PI * phase;
    let x = 0.17 * angle.cos();
    let y = 0.17 * angle.sin();
    let mut out = [[0.; 16]; 4];
    for (i, side) in [1., -1.].into_iter().enumerate() {
        let mut arm = glam::DMat4::from_rotation_z(angle)
            * glam::DMat4::from_scale(glam::DVec3::new(0.17 * scale, 0.021 * scale, 0.019 * scale));
        arm.w_axis = glam::DVec4::new(
            (-0.03 + side * x * 0.5) * scale,
            (0.30 + side * y * 0.5) * scale,
            -side * 0.075 * scale,
            1.,
        );
        let a=if side<0. {angle+std::f64::consts::PI} else {angle};
        let forward=a.cos();
        let pitch=-0.27+0.205*forward-0.125*a.sin()
            -if side<0. {bracing*(0.22-0.09*forward)}else{0.};
        let mut pedal = glam::DMat4::from_rotation_z(pitch)*glam::DMat4::from_scale(glam::DVec3::new(
            0.084 * scale,
            0.020 * scale,
            0.108 * scale,
        ));
        pedal.w_axis = glam::DVec4::new(
            (-0.03 + side * x) * scale,
            (0.30 + side * y) * scale,
            -side * 0.135 * scale,
            1.,
        );
        out[i * 2] = (frame * arm).as_mat4().to_cols_array();
        out[i * 2 + 1] = (frame * pedal).as_mat4().to_cols_array();
    }
    if !out.into_iter().flatten().all(f32::is_finite) {
        return Err(Error::Invalid);
    }
    Ok(out)
}

#[cfg(test)]
mod peer_picture {
    use super::*;
    use crate::two_wheel::Kind;

    #[test]
    fn hidden_turn_clears_yaw_without_advancing_rider_or_lean() {
        for kind in [Kind::Bike, Kind::Moto] {
            let mut car = Car::from_two_wheel(kind, 0., 0., 0.).unwrap();
            car.seat_cycle(crate::crowd::Look::SOURCE_SELF).unwrap();
            car.vx = 6.;
            car.advance_peer_cycle(0.1, false, true).unwrap();
            let rider = car.cycle_animation().unwrap();
            assert_eq!(car.two_wheel().unwrap().last_h, Some(0.));
            car.h = 0.6;
            car.advance_peer_cycle(0.2, false, false).unwrap();
            assert_eq!(car.two_wheel().unwrap().last_h, None);
            assert_eq!(car.cycle_animation(), Some(rider));
            assert_eq!(car.lean(), 0.);
            car.advance_peer_cycle(0.1, false, true).unwrap();
            assert_eq!(car.lean(), 0.);
            assert_ne!(car.cycle_animation(), Some(rider));
            car.h = 0.7;
            car.advance_peer_cycle(0.1, false, true).unwrap();
            let lean = car.lean();
            assert!(lean > 0.);
            car.h = -0.5;
            car.advance_peer_cycle(0.1, true, false).unwrap();
            car.advance_peer_cycle(0.1, true, true).unwrap();
            assert_eq!(car.lean(), lean);
            assert_eq!(car.two_wheel().unwrap().last_h, None);
        }
    }
}
