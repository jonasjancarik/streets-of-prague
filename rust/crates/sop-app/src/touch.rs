//! Source thumb/pedal intent; hosts own pointers, Core owns all movement.
use sop_core::driving::{Aim, Controls};

#[derive(Clone, Copy, Debug, Default)]
pub struct Raw {
    /// Screen right and screen up, normalized over the Source48px stick travel.
    pub x: f64,
    pub y: f64,
    pub pedal: f64,
    pub brake: bool,
    pub stick_only: bool,
}
impl Raw {
    pub fn valid(self) -> bool {
        [self.x, self.y, self.pedal]
            .into_iter()
            .all(|v| v.is_finite() && (-1. ..=1.).contains(&v))
    }
    /// Source touch.move || pad.move || keyboard, with shared Core aim handling.
    pub fn merge(
        self,
        mut controls: Controls,
        driving: bool,
        heading: f64,
        forward: f64,
    ) -> Controls {
        let mag = self.x.hypot(self.y).min(1.);
        let mut aim = (mag > 0.12).then(|| Aim {
            h: self.y.atan2(self.x),
            mag: (mag - 0.12) / 0.88,
        });
        let mut move_by = self.pedal;
        if driving && self.stick_only {
            move_by = 0.;
            if let Some(ref mut a) = aim {
                let reversing = forward < -0.3;
                let angle = a.h - heading;
                let off = angle.sin().atan2(angle.cos()).abs();
                let back = off > if reversing { 1.05 } else { 2.1 };
                move_by = if back { -a.mag } else { a.mag };
                if back || reversing {
                    a.h += std::f64::consts::PI;
                }
            }
        }
        if move_by != 0. {
            controls.throttle = move_by;
        }
        if aim.is_some() {
            controls.aim = aim;
        }
        controls.handbrake |= driving && self.brake;
        controls
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_thumb_dead_zone_priority_and_reverse_hysteresis() {
        let keyboard = Controls {
            throttle: 0.5,
            ..Default::default()
        };
        assert!(
            !Raw {
                x: f64::NAN,
                ..Default::default()
            }
            .valid()
        );
        assert!(
            Raw {
                x: 0.12,
                ..Default::default()
            }
            .merge(keyboard, false, 0., 0.)
            .aim
            .is_none()
        );
        let full = Raw {
            x: 1.,
            pedal: -1.,
            ..Default::default()
        }
        .merge(keyboard, true, 0., 0.);
        assert_eq!(full.aim.unwrap().mag, 1.);
        assert_eq!(full.throttle, -1.);
        let stick = |h: f64, v| {
            Raw {
                x: h.cos(),
                y: h.sin(),
                stick_only: true,
                ..Default::default()
            }
            .merge(keyboard, true, 0., v)
        };
        assert!(stick(1.5, 1.).throttle > 0.);
        assert!(stick(1.5, -1.).throttle < 0.);
        assert!(stick(std::f64::consts::PI, 1.).throttle < 0.);
        assert_eq!(Raw::default().merge(keyboard, false, 0., 0.).throttle, 0.5);
    }
}
