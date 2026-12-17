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
        controls: Controls,
        driving: bool,
        heading: f64,
        forward: f64,
    ) -> Controls {
        self.merge_vehicle(controls,driving,heading,forward,false)
    }
    pub fn merge_vehicle(self, mut controls:Controls, driving:bool, heading:f64, forward:f64, wheel:bool)->Controls {
        let mag = self.x.hypot(self.y).min(1.);
        let mut aim = (mag > 0.12).then(|| Aim {
            h: self.y.atan2(self.x),
            mag: (mag - 0.12) / 0.88,
        });
        let mut move_by = self.pedal;
        if driving && self.stick_only {
            move_by = 0.;
            if wheel {
                move_by=aim.map_or(0.,|a|a.h.sin()*a.mag);
            } else if let Some(ref mut a) = aim {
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

/// Source main.ts applies the rotating view after merging all input devices.
pub fn wheel_controls(controls:&mut Controls,vehicle:bool,tram_heading:Option<f64>) {
    if let Some(a)=controls.aim.as_mut() {
        if vehicle {
            controls.steer=-a.h.cos()*a.mag;
            controls.aim=None;
        } else if let Some(nose)=tram_heading {
            a.h=nose+a.h-std::f64::consts::FRAC_PI_2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_wheel_retains_pedals_and_rotates_manual_tram_aim() {
        let raw=Raw{x:0.6,y:-0.8,stick_only:true,..Default::default()};
        let mut c=raw.merge_vehicle(Controls::default(),true,1.3,-1.,true);
        wheel_controls(&mut c,true,None);
        assert!(c.aim.is_none() && (c.throttle+0.8).abs()<1e-12 && (c.steer+0.6).abs()<1e-12);
        let mut t=Raw{y:1.,..Default::default()}.merge(Controls::default(),false,0.,0.);
        wheel_controls(&mut t,false,Some(0.7));
        assert!((t.aim.unwrap().h-0.7).abs()<1e-12);
    }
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
