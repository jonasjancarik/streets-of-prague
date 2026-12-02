//! Actual host clock/season/weather snapshot and explicit base-lighting packet.
use anyhow::{Context, Result};
use sop_core::play::View;
use sop_render::{
    lighting::{
        GradeTune, LightTune, LightingWeather, SourceLightingInput, SourceLightingSnapshot,
        source_lighting,
    },
    shared_lighting::LightingUniform,
};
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
    let w = progress.weather.conditions();
    let state = source_lighting(
        SourceLightingInput {
            sec_of_day: progress.clock.t % 86400.,
            day_of_year: progress.season_day,
            weather: LightingWeather {
                cloud: w.cloud,
                mist: w.mist,
                cover: w.cover,
                flash: w.flash,
            },
            street,
            real_seconds,
            curve: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )?;
    Ok((state, LightingUniform::from_snapshot(&state)?))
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
pub fn sky_with_policy(
    progress: &sop_app::progress::Progress,
    street: bool,
    show_sky: bool,
    real_seconds: f64,
    camera: sop_core::Camera,
) -> Result<sop_render::atmosphere::SourceSkyFrame> {
    let w = progress.weather.conditions();
    sop_render::atmosphere::source_sky(
        sop_render::atmosphere::SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: progress.clock.t % 86400.,
                day_of_year: progress.season_day,
                weather: LightingWeather {
                    cloud: w.cloud,
                    mist: w.mist,
                    cover: w.cover,
                    flash: w.flash,
                },
                street,
                real_seconds,
                curve: true,
            },
            rain: w.rain,
            storm: w.storm,
            snow: w.snow,
            sky_height: if !street {
                camera.eye[1] - camera.target[1]
            } else {
                300.
            },
            eye_reach: 400.,
            mist_haze: 0.06,
            show_dome: show_sky,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
}
pub fn sky_frame(
    state: &sop_render::atmosphere::SourceSkyFrame,
    camera: sop_core::Camera,
    extent: sop_render::source_scene::SourceExtent,
    wet: f32,
) -> Result<sop_render::source_scene::SourceFramePacket> {
    let aspect = extent.width() as f32 / extent.height() as f32;
    let (projection, view) = camera.matrices(aspect);
    let view = sop_render::shared_atmosphere::AtmosphereView::new(
        sop_render::CameraUniform::new(camera, aspect),
        projection.inverse().to_cols_array_2d(),
        view.inverse().to_cols_array_2d(),
        extent,
    )?;
    sop_render::source_scene::SourceFramePacket::from_sky_frame(state, true, view)?
        .with_native_stone(camera, extent, wet, true)?
        .with_native_display(true)?
        .with_native_windows(true)?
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
    state:&sop_render::atmosphere::SourceSkyFrame,
    camera:sop_core::Camera,
    extent:sop_render::source_scene::SourceExtent,
    wet:f32,
    paint:Option<sop_render::native_paint::NativePaintInput>,
)->Result<sop_render::source_scene::SourceFramePacket>{
    let packet=sky_frame(state,camera,extent,wet)?;
    match paint {Some(input)=>packet.with_native_paint(input),None=>Ok(packet)}
}
pub fn sky_frame_with_surfaces(
    state:&sop_render::atmosphere::SourceSkyFrame,
    camera:sop_core::Camera,
    extent:sop_render::source_scene::SourceExtent,
    wet:f32,
    paint:Option<sop_render::native_paint::NativePaintInput>,
    asphalt:Option<sop_render::native_asphalt::Input>,
)->Result<sop_render::source_scene::SourceFramePacket>{
    let packet=sky_frame_with_paint(state,camera,extent,wet,paint)?.with_native_passages()?;
    match asphalt {Some(input)=>packet.with_native_asphalt(input)?.with_native_pavement()?.with_native_setts(),None=>Ok(packet)}
}
