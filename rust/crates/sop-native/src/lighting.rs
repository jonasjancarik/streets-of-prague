//! Actual host clock/season/weather snapshot and explicit base-lighting packet.
use anyhow::{Context, Result};
use sop_core::play::View;
use sop_render::{lighting::SourceLightingSnapshot, shared_lighting::LightingUniform};
pub fn sample(
    progress: &sop_app::progress::Progress,
    view: View,
    real_seconds: f64,
) -> Result<(SourceLightingSnapshot, LightingUniform)> {
    sample_with_street(progress, view != View::Overhead, real_seconds)
}
pub fn sample_with_street(
    progress: &sop_app::progress::Progress,
    street: bool,
    real_seconds: f64,
) -> Result<(SourceLightingSnapshot, LightingUniform)> {
    sample_with_street_look(progress,street,real_seconds,true,sop_render::lighting::GradeTune::SOURCE)
}
pub fn sample_with_street_look(progress:&sop_app::progress::Progress,street:bool,real_seconds:f64,look:bool,grade:sop_render::lighting::GradeTune)->Result<(SourceLightingSnapshot,LightingUniform)>{
    sop_render::source_host::Input {
        clock: progress.clock.t,
        season: progress.season_day,
        phase: real_seconds,
        weather: progress.weather.conditions(),
        street,
        show_sky: street,
    }
    .sample_with_grade(look,grade)
}
pub fn frame(
    state: &SourceLightingSnapshot,
) -> Result<sop_render::source_scene::SourceFramePacket> {
    // Deliberately the old diagnostic clear color. This solid background does
    // not stand in for source sky dome, clouds or fog parity.
    sop_render::source_scene::SourceFramePacket::from_snapshot(state, true, [0.38, 0.55, 0.72])
}
/// Explicit partial native atmosphere choice: source High's view=400 and the
/// source MIST.haze=.06. This does not claim the other High graphics settings.
#[allow(
    dead_code,
    reason = "Legacy view-coupled wrapper retained for existing probes"
)]
pub fn sky(
    progress: &sop_app::progress::Progress,
    view: View,
    real_seconds: f64,
    camera: sop_core::Camera,
) -> Result<sop_render::atmosphere::SourceSkyFrame> {
    sky_with_policy(
        progress,
        view != View::Overhead,
        view != View::Overhead,
        real_seconds,
        camera,
    )
}
/// Source Photo independently selects close detail and sky, but is never street/life-size.
#[allow(dead_code,reason="Legacy camera/Photo adapter retained for existing probes")]
pub fn sky_with_policy(
    progress: &sop_app::progress::Progress,
    street: bool,
    show_sky: bool,
    real_seconds: f64,
    camera: sop_core::Camera,
) -> Result<sop_render::atmosphere::SourceSkyFrame> {
    sky_with_policy_look(progress,street,show_sky,real_seconds,camera,true)
}
#[allow(dead_code,reason="Default400m compatibility adapter retained for existing probes")]
pub fn sky_with_policy_look(progress:&sop_app::progress::Progress,street:bool,show_sky:bool,real_seconds:f64,camera:sop_core::Camera,look:bool)->Result<sop_render::atmosphere::SourceSkyFrame>{sky_with_policy_view(progress,street,show_sky,real_seconds,camera.eye[1]-camera.target[1],(look,sop_render::lighting::GradeTune::SOURCE,0.06),400.)}
pub fn sky_with_policy_view(progress:&sop_app::progress::Progress,street:bool,show_sky:bool,real_seconds:f64,height:f64,(look,grade,mist_haze):(bool,sop_render::lighting::GradeTune,f64),distance:f64)->Result<sop_render::atmosphere::SourceSkyFrame>{
    sop_render::source_host::Input {
        clock: progress.clock.t,
        season: progress.season_day,
        phase: real_seconds,
        weather: progress.weather.conditions(),
        street,
        show_sky,
    }
    .sky_with_haze(height,look,distance,grade,mist_haze)
}
pub fn sky_frame(
    state: &sop_render::atmosphere::SourceSkyFrame,
    camera: sop_core::Camera,
    extent: sop_render::source_scene::SourceExtent,
    wet: f32,
) -> Result<sop_render::source_scene::SourceFramePacket> {
    sop_render::source_host::facade_frame(state, camera, extent, wet)?
        .with_native_masonry()?
        .with_native_metals()?
        .with_native_finish()?
        .with_native_shop_signs()
}

/// Same actual progress snapshot as current lighting/weather; no fallback season.
pub fn paint_input(
    progress: &sop_app::progress::Progress,
) -> Result<sop_render::native_paint::NativePaintInput> {
    let season = sop_core::season::Season::at(progress.season_day)
        .context("paint source season unavailable or invalid")?;
    sop_render::native_paint::NativePaintInput::from_source(
        season.leaf,
        progress.weather.conditions().cover,
    )
}
pub fn sky_frame_with_paint(
    state: &sop_render::atmosphere::SourceSkyFrame,
    camera: sop_core::Camera,
    extent: sop_render::source_scene::SourceExtent,
    wet: f32,
    paint: Option<sop_render::native_paint::NativePaintInput>,
) -> Result<sop_render::source_scene::SourceFramePacket> {
    let packet = sky_frame(state, camera, extent, wet)?;
    match paint {
        Some(input) => packet.with_native_paint(input),
        None => Ok(packet),
    }
}
pub fn sky_frame_with_surfaces(
    state: &sop_render::atmosphere::SourceSkyFrame,
    camera: sop_core::Camera,
    extent: sop_render::source_scene::SourceExtent,
    wet: f32,
    paint: Option<sop_render::native_paint::NativePaintInput>,
    asphalt: Option<sop_render::native_asphalt::Input>,
) -> Result<sop_render::source_scene::SourceFramePacket> {
    let packet = sky_frame_with_paint(state, camera, extent, wet, paint)?.with_native_passages()?;
    match asphalt {
        Some(input) => packet
            .with_native_asphalt(input)?
            .with_native_pavement()?
            .with_native_setts(),
        None => Ok(packet),
    }
}
