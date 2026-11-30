//! Source main.ts first-person lens producer, independent of avatar visibility.
use crate::Camera;
#[derive(Clone, Copy, Debug)]
pub struct EyeCamera {
    height: f64,
    ahead: f64,
}
impl Default for EyeCamera {
    fn default() -> Self {
        Self {
            height: 0.,
            ahead: 0.30,
        }
    }
}
#[derive(Clone, Copy)]
pub struct EyeInput {
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub dt: f64,
    pub aspect: f64,
    /// Actual source foot-view predicate, flight/roof/perch guard supplied by owner.
    pub wall_probe: bool,
    pub gait_active: bool,
    pub motion: bool,
    pub rise: f64,
    pub sway: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct EyeFrame {
    pub camera: Camera,
    pub close_wall: bool,
}
impl EyeCamera {
    /// Called for every street view, including chase/TPV, like source eyeH.
    pub fn follow_height(&mut self, base: f64, dt: f64) -> bool {
        if !base.is_finite() || !dt.is_finite() || !(0. ..=3600.).contains(&dt) {
            return false;
        }
        self.height += (base - self.height)
            * if (base - self.height).abs() > 5. {
                1.
            } else {
                (dt * 12.).min(1.)
            };
        true
    }
    pub fn height(&self) -> f64 {
        self.height
    }
    pub fn ahead(&self) -> f64 {
        self.ahead
    }
    /// Missing tile/layer is an error, never an invented empty camera probe.
    pub fn frame<E>(
        &mut self,
        input: EyeInput,
        mut blocked: impl FnMut(f64, f64) -> Result<bool, E>,
    ) -> Result<Option<EyeFrame>, E> {
        let i = input;
        if ![
            i.x, i.y, i.heading, i.yaw, i.pitch, i.dt, i.aspect, i.rise, i.sway,
        ]
        .iter()
        .all(|v| v.is_finite())
            || !(0. ..=3600.).contains(&i.dt)
            || i.aspect <= 0.
        {
            return Ok(None);
        }
        let (fx, fy) = (i.heading.cos(), i.heading.sin());
        let close_wall = if i.wall_probe {
            let (x, y) = (i.x + fx * 0.64, i.y + fy * 0.64);
            let side = 0.32f64.min(0.13 * i.aspect);
            blocked(x, y)?
                || blocked(x - fy * side, y + fx * side)?
                || blocked(x + fy * side, y - fx * side)?
        } else {
            false
        };
        let ahead = if close_wall {
            0.16
        } else {
            self.ahead + (0.30 - self.ahead) * (1. - (-14. * i.dt).exp())
        };
        let moving = i.gait_active && i.motion;
        let sway = if moving { i.sway } else { 0. };
        let eye = self.height + if moving { i.rise } else { 0. };
        let (ex, ey) = (i.x + fx * ahead - fy * sway, i.y + fy * ahead + fx * sway);
        let aim = i.heading + i.yaw;
        let camera = Camera {
            eye: [ex, eye, -ey],
            target: [
                ex + aim.cos() * i.pitch.cos(),
                eye + i.pitch.sin(),
                -(ey + aim.sin() * i.pitch.cos()),
            ],
            up: [0., 1., 0.],
            fov: 55.,
            near: if close_wall { 0.055 } else { 0.2 },
        };
        self.ahead = ahead;
        Ok(Some(EyeFrame { camera, close_wall }))
    }
}
