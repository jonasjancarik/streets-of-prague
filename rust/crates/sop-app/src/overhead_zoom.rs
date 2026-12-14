//! Source zoomBy/input scaling and ground vehicle height over the Core overhead camera.
//! No clock, actor, saved field, ground query or renderer resource ownership.
use sop_core::Camera;

const MIN: f64 = 0.5;
const MAX: f64 = 4.;
const BASE: f64 = 100.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Input,
    Camera,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "overhead zoom {self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy)]
pub struct State {
    factor: f64,
    drive: Option<(u32, f64)>,
    centre: Option<[f64; 3]>,
}
impl Default for State {
    fn default() -> Self {
        Self { factor: 1., drive: None, centre: None }
    }
}
impl State {
    pub fn factor(&self) -> f64 {
        self.factor
    }
    pub fn height(&self) -> f64 {
        self.drive.map_or(BASE * self.factor, |(_, height)| height)
    }
    /// main.ts uses the actual car or manual tram speed even while viewing
    /// the street. Retain the same height for later visibility queries.
    pub fn advance_drive(&mut self, epoch: u32, speed: Option<f64>, dt: f64) -> Result<(), Error> {
        if !dt.is_finite() || dt < 0. || speed.is_some_and(|s| !s.is_finite() || s < 0.) {
            return Err(Error::Input);
        }
        let previous = self.drive.filter(|(scene, _)| *scene == epoch);
        if speed.is_none() && previous.is_none() {
            self.drive = None;
            self.centre = None;
            return Ok(());
        }
        let current = previous.map_or(BASE * self.factor, |(_, h)| h);
        let wanted = speed.map_or(BASE, |s| 120. + s * 3.4) * self.factor;
        if !wanted.is_finite() {
            return Err(Error::Camera);
        }
        let rate = if wanted > current { 1.6 } else { 0.9 };
        let height = current + (wanted - current) * (dt * rate).min(1.);
        if !height.is_finite() || height <= 0. {
            return Err(Error::Camera);
        }
        // End the return to Foot once floating-point interpolation settles.
        let settled = height == wanted || (dt > 0. && current == height);
        if previous.is_none() || speed.is_none() {
            self.centre = None;
        }
        self.drive = (speed.is_some() || !settled).then_some((epoch, height));
        Ok(())
    }
    /// Source ground vehicle look-ahead and camGround. The caller supplies
    /// the selected support at the interpolated position, never a new track.
    pub fn follow_drive(
        &mut self,
        actor: [f64; 2],
        velocity: [f64; 2],
        dt: f64,
        floor: impl Fn(f64, f64) -> Option<f64>,
    ) -> Result<(), Error> {
        if self.drive.is_none() || !actor.into_iter().chain(velocity).all(f64::is_finite)
            || !dt.is_finite() || dt < 0. {
            return Err(Error::Input);
        }
        let [x, y, z] = match self.centre {
            Some(p) => p,
            None => [actor[0], actor[1], floor(actor[0], actor[1]).ok_or(Error::Camera)?],
        };
        let k = (dt * 4.).min(1.);
        let x = x + (actor[0] + velocity[0] * 0.7 - x) * k;
        let y = y + (actor[1] + velocity[1] * 0.7 - y) * k;
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Camera);
        }
        let below = floor(x, y).ok_or(Error::Camera)?;
        let z = z + (below - z) * (dt * 3.).min(1.);
        if !z.is_finite() {
            return Err(Error::Camera);
        }
        self.centre = Some([x, y, z]);
        Ok(())
    }
    /// Actual Source main.ts2155–2162, with finite input refusal before
    /// mutation. Infinite exp results clamp exactly as Source; none is retained.
    pub fn wheel(&mut self, delta_y: f64) -> Result<bool, Error> {
        if !delta_y.is_finite() {
            return Err(Error::Input);
        }
        let next = (self.factor * (delta_y * 0.0012).exp()).clamp(MIN, MAX);
        let changed = next != self.factor;
        self.factor = next;
        Ok(changed)
    }
    /// Frame.zoom already contains gamepad.ts's exact dead-zone/exp mapping.
    pub fn pad(&mut self, factor: f64) -> Result<bool, Error> {
        if !factor.is_finite() || factor <= 0. {
            return Err(Error::Input);
        }
        let next = (self.factor * factor).clamp(MIN, MAX);
        let changed = next != self.factor;
        self.factor = next;
        Ok(changed)
    }
    /// Only the genuine ready Core overhead frame may enter. Its real target
    /// height is retained; no ground0, street camera scaling or second spring.
    pub fn frame(&self, mut camera: Camera) -> Result<Camera, Error> {
        if !camera
            .eye
            .into_iter()
            .chain(camera.target)
            .chain(camera.up)
            .all(f64::is_finite)
            || !camera.fov.is_finite()
            || !camera.near.is_finite()
            || (camera.eye[1] - camera.target[1] - BASE).abs() > 1e-6
            || (camera.eye[0] - camera.target[0]).abs() > 1e-6
            || (camera.eye[2] - camera.target[2] - 0.001).abs() > 1e-6
            || camera.up != [0., 0., -1.]
        {
            return Err(Error::Camera);
        }
        if let Some([x, y, z]) = self.centre {
            camera.target = [x, z, -y];
            camera.eye = [x, z, -y + 0.001];
        }
        camera.eye[1] = camera.target[1] + self.height();
        Ok(camera)
    }
    /// Source passenger overhead height follows the actual shared ride scale.
    /// Validate the genuine Core100m frame before applying that transit height;
    /// feeding a125m+ frame to `frame` would retain the previous street camera.
    #[cfg_attr(test, allow(dead_code, reason = "Other standalone carriers exclude the live passenger host"))]
    pub fn tram_frame(&self, camera: Camera, scale: f64) -> Result<Camera, Error> {
        if !scale.is_finite() || !(1. ..=12.).contains(&scale) {
            return Err(Error::Input);
        }
        let mut camera = self.frame(camera)?;
        camera.eye[1] = camera.target[1] + (125. + (scale - 1.) * 12.) * self.factor;
        Ok(camera)
    }
    /// Existing NativeKnown Source offscreen radius, now using its actual
    /// overhead input height rather than a stale100m literal. No world demand.
    pub fn offscreen_radius(&self, fov: f64, aspect: f64) -> Result<f64, Error> {
        if !fov.is_finite()
            || !(0. ..179.).contains(&fov)
            || fov == 0.
            || !aspect.is_finite()
            || aspect <= 0.
        {
            return Err(Error::Camera);
        }
        let radius = self.height() * (fov.to_radians() / 2.).tan() * 1f64.hypot(aspect) + 15.;
        if !radius.is_finite() {
            return Err(Error::Camera);
        }
        Ok(radius)
    }
}
