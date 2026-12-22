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
    fn lighting(self, look:bool) -> SourceLightingInput {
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
            curve: look,
        }
    }
    pub fn sample(self) -> Result<(SourceLightingSnapshot, LightingUniform)> {self.sample_with_look(true)}
    /// Actual Source graphics.ts sky.curve; existing hosts retain High defaults.
    pub fn sample_with_look(self,look:bool) -> Result<(SourceLightingSnapshot, LightingUniform)> {
        self.sample_with_grade(look, GradeTune::SOURCE)
    }
    pub fn sample_with_grade(self, look: bool, grade: GradeTune) -> Result<(SourceLightingSnapshot, LightingUniform)> {
        let (state, _) = crate::lighting::source_light_parts(
            self.lighting(look),
            LightTune::SOURCE,
            grade,
            self.weather.rain.max(self.weather.storm),
        )?;
        Ok((state, LightingUniform::from_snapshot(&state)?.with_look(look)))
    }
    /// What the car materials hear (car.ts CAR_STREET, uWet, uSnow) on a
    /// portable Source host. Strips are wanted: the Source profile is High.
    pub fn car_environment(self) -> crate::car_environment::EnvironmentFrame {self.car_environment_with_look(true)}
    pub fn car_environment_with_look(self,look:bool) -> crate::car_environment::EnvironmentFrame {
        crate::car_environment::EnvironmentFrame {
            strips_wanted: look,
            street_view: self.street,
            wet: self.weather.wet.clamp(0., 1.) as f32,
            snow: self.weather.cover.clamp(0., 1.) as f32,
        }
    }
    pub fn sky(self, camera: sop_core::Camera) -> Result<crate::atmosphere::SourceSkyFrame> {self.sky_with_look(camera,true)}
    pub fn sky_with_look(self,camera:sop_core::Camera,look:bool)->Result<crate::atmosphere::SourceSkyFrame>{self.sky_with_view(camera,look,400.)}
    /// Genuine accepted Source graphics.view; default/other hosts retain400m.
    pub fn sky_with_view(self,camera:sop_core::Camera,look:bool,eye_reach:f64)->Result<crate::atmosphere::SourceSkyFrame>{
        self.sky_at_height(camera.eye[1] - camera.target[1], look, eye_reach)
    }
    /// main.ts keeps the actor zoom spring independent of free-camera altitude.
    pub fn sky_at_height(self,height:f64,look:bool,eye_reach:f64)->Result<crate::atmosphere::SourceSkyFrame>{
        self.sky_with_grade(height, look, eye_reach, GradeTune::SOURCE)
    }
    pub fn sky_with_grade(self, height: f64, look: bool, eye_reach: f64, grade: GradeTune) -> Result<crate::atmosphere::SourceSkyFrame> {
        self.sky_with_haze(height,look,eye_reach,grade,0.06)
    }
    pub fn sky_with_haze(self, height: f64, look: bool, eye_reach: f64, grade: GradeTune, mist_haze:f64) -> Result<crate::atmosphere::SourceSkyFrame> {
        anyhow::ensure!([250.,300.,400.,500.,700.,1000.].contains(&eye_reach),"Source street distance unsupported");
        crate::atmosphere::source_sky(
            crate::atmosphere::SourceAtmosphereInput {
                lighting: self.lighting(look),
                rain: self.weather.rain,
                storm: self.weather.storm,
                snow: self.weather.snow,
                sky_height: if self.street {
                    300.
                } else {
                    height
                },
                eye_reach,
                mist_haze,
                show_dome: self.show_sky,
            },
            LightTune::SOURCE,
            grade,
        )
    }
}
pub fn facade_frame(
    sky: &crate::atmosphere::SourceSkyFrame,
    camera: sop_core::Camera,
    extent: SourceExtent,
    wet: f32,
) -> Result<SourceFramePacket> {
    facade_frame_with_look(sky,camera,extent,wet,true)
}
pub fn facade_frame_with_look(sky:&crate::atmosphere::SourceSkyFrame,camera:sop_core::Camera,extent:SourceExtent,wet:f32,look:bool)->Result<SourceFramePacket>{
    let aspect = extent.aspect();
    let (projection, view) = camera.matrices(aspect);
    let view = AtmosphereView::new(
        CameraUniform::new(camera, aspect),
        projection.inverse().to_cols_array_2d(),
        view.inverse().to_cols_array_2d(),
        extent,
    )?;
    SourceFramePacket::from_sky_frame(sky, look, view)?
        .with_native_stone(camera, extent, wet, look)?
        .with_native_display(true)?
        .with_native_windows(true)
}
