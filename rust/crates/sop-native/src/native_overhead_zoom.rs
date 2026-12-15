//! Native OS scroll adapter; camera policy is shared with the browser.
pub use sop_app::overhead_zoom::{Error, State};
use winit::event::MouseScrollDelta;
/// Source world.heightAt for the untracked aircraft and its lead point.
/// Tracked walkers/cars use groundFor instead, including inside tunnels.
pub fn flight_height(world: &impl sop_core::play::Ground, x: f64, y: f64) -> Option<f64> {
    world.ready(x, y).then(|| sop_core::support::guess(world, x, y).1)
        .filter(|h| h.is_finite())
}
// Native line units become CSS pixels; Source uses raw browser deltaY.
const LINE_PIXELS:f64=100.;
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
