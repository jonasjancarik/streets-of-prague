//! Source main.tipBike and CarPool.lean, with no actor/rider allocation.
use super::{Car, Chassis, body_contact::Error};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiderLook {
    pub look: crate::crowd::Look,
    pub seed: Option<u64>,
}
impl Car {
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
    /// Call once per actual render refresh, matching CarPool.render's first
    /// loop. Traffic/controller fixed steps must not advance this visual spring.
    pub fn advance_cycle_lean(&mut self, dt: f64) -> Result<(), Error> {
        if ![dt, self.h, self.vx, self.vy, self.lean()]
            .into_iter()
            .all(f64::is_finite)
            || dt < 0.
        {
            return Err(Error::Invalid);
        }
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
        s.last_h = Some(self.h);
        let want = if let Some(side) = s.tipped {
            f64::from(side) * std::f64::consts::FRAC_PI_2
        } else if self.rider.is_none() && speed < 0.3 {
            0.2
        } else {
            (forward * yaw / 9.81).atan().clamp(-0.7, 0.7)
        };
        s.lean += (want - s.lean) * (dt * 6.).min(1.);
        Ok(())
    }
    pub(super) fn clear_cycle_controller(&mut self) {
        if let Chassis::TwoWheel(_, s) = &mut self.chassis {
            s.wheels = None;
            s.pedaling = false;
        }
    }
}
