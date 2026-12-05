//! Thin shared host adapter. Solar, atmosphere, material and camera math stays
//! in its existing Source modules; callers supply their actual accepted state.
use crate::{
    CameraUniform,
    lighting::{
        GradeTune, LightTune, LightingWeather, SourceLightingInput, SourceLightingSnapshot,
    },
    shared_atmosphere::AtmosphereView,
    shared_lighting::LightingUniform,
    source_scene::{SourceExtent, SourceFramePacket},
};
use anyhow::Result;
#[derive(Clone, Copy)]
pub struct Input {
    pub clock: f64,
    pub season: f64,
    pub phase: f64,
    pub weather: sop_core::weather::Conditions,
    pub street: bool,
    pub show_sky: bool,
}
impl Input {
    fn lighting(self) -> SourceLightingInput {
        SourceLightingInput {
            sec_of_day: self.clock % 86400.,
            day_of_year: self.season,
            weather: LightingWeather {
                cloud: self.weather.cloud,
                mist: self.weather.mist,
                cover: self.weather.cover,
                flash: self.weather.flash,
            },
            street: self.street,
            real_seconds: self.phase,
            curve: true,
        }
    }
    pub fn sample(self) -> Result<(SourceLightingSnapshot, LightingUniform)> {
        let state = crate::lighting::source_lighting(
            self.lighting(),
            LightTune::SOURCE,
            GradeTune::SOURCE,
        )?;
        Ok((state, LightingUniform::from_snapshot(&state)?))
    }
    /// What the car materials hear (car.ts CAR_STREET, uWet, uSnow) on a
    /// portable Source host. Strips are wanted: the Source profile is High.
    pub fn car_environment(self) -> crate::car_environment::EnvironmentFrame {
        crate::car_environment::EnvironmentFrame {
            strips_wanted: true,
            street_view: self.street,
            wet: self.weather.wet.clamp(0., 1.) as f32,
            snow: self.weather.cover.clamp(0., 1.) as f32,
        }
    }
    pub fn sky(self, camera: sop_core::Camera) -> Result<crate::atmosphere::SourceSkyFrame> {
        crate::atmosphere::source_sky(
            crate::atmosphere::SourceAtmosphereInput {
                lighting: self.lighting(),
                rain: self.weather.rain,
                storm: self.weather.storm,
                snow: self.weather.snow,
                sky_height: if self.street {
                    300.
                } else {
                    camera.eye[1] - camera.target[1]
                },
                eye_reach: 400.,
                mist_haze: 0.06,
                show_dome: self.show_sky,
            },
            LightTune::SOURCE,
            GradeTune::SOURCE,
        )
    }
}
pub fn facade_frame(
    sky: &crate::atmosphere::SourceSkyFrame,
    camera: sop_core::Camera,
    extent: SourceExtent,
    wet: f32,
) -> Result<SourceFramePacket> {
    let aspect = extent.width() as f32 / extent.height() as f32;
    let (projection, view) = camera.matrices(aspect);
    let view = AtmosphereView::new(
        CameraUniform::new(camera, aspect),
        projection.inverse().to_cols_array_2d(),
        view.inverse().to_cols_array_2d(),
        extent,
    )?;
    SourceFramePacket::from_sky_frame(sky, true, view)?
        .with_native_stone(camera, extent, wet, true)?
        .with_native_display(true)?
        .with_native_windows(true)
}
