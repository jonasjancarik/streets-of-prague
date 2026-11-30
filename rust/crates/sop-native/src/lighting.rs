//! Actual host clock/season/weather snapshot for inactive shared GPU readiness.
use anyhow::Result;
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
            street: view != View::Overhead,
            real_seconds,
            curve: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )?;
    Ok((state, LightingUniform::from_snapshot(&state)?))
}
