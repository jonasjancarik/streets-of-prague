//! Source zoomBy/input scaling over the existing native100m overhead camera.
//! No clock, actor, saved field, ground query or renderer resource ownership.
use sop_core::Camera;
use winit::event::MouseScrollDelta;

const MIN: f64 = 0.5;
const MAX: f64 = 4.;
const BASE: f64 = 100.;
/// Native OS adapter: Winit line units are not browser WheelEvent.deltaY.
/// One line maps to100 CSS pixels; Source itself does not normalize deltaMode.
const LINE_PIXELS: f64 = 100.;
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
pub struct State {
    factor: f64,
}
impl Default for State {
    fn default() -> Self {
        Self { factor: 1. }
    }
}
impl State {
    pub fn factor(&self) -> f64 {
        self.factor
    }
    pub fn height(&self) -> f64 {
        BASE * self.factor
    }
    /// Actual Source main.ts2155–2162, with finite native input refusal before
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
/// Winit uses positive-up scrolling, Source uses positive-down deltaY. Pixel
/// events are physical pixels; browser CSS pixels are independent of DPR.
pub fn wheel_delta(delta: MouseScrollDelta, dpr: f64) -> Result<f64, Error> {
    if !dpr.is_finite() || dpr <= 0. {
        return Err(Error::Input);
    }
    let value = match delta {
        MouseScrollDelta::LineDelta(_, y) => -f64::from(y) * LINE_PIXELS,
        MouseScrollDelta::PixelDelta(p) => -p.y / dpr,
    };
    value.is_finite().then_some(value).ok_or(Error::Input)
}
