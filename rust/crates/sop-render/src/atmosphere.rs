//! Actual source CPU Sky state and depth-fog math only. No rendering admission.
use crate::lighting::{
    GradeTune, LightTune, SourceLightingInput, SourceLightingSnapshot, color, mix, scale,
    source_light_parts, srgb, step,
};
use anyhow::{Result, ensure};
use std::f64::consts::PI;
pub(crate) mod skyline;
pub const FOG_WGSL: &str = include_str!("../../../shaders/atmosphere_fog.wgsl");
#[derive(Clone, Copy, Debug)]
pub struct SourceAtmosphereInput {
    pub lighting: SourceLightingInput,
    pub rain: f64,
    pub storm: f64,
    pub snow: f64,
    /// Exact raw Sky.update height parameter: caller owns street 300/overhead policy.
    pub sky_height: f64,
    /// Actual source graphics/VR eyeReach, never substituted by loaded tile radius.
    pub eye_reach: f64,
    /// Actual MIST.haze setting, explicit rather than an implicit frame default.
    pub mist_haze: f64,
    /// Source main's independent eyes/free-tilt policy, not the street flag.
    pub show_dome: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogState {
    pub color: [f64; 3],
    pub near: f64,
    pub far: f64,
    pub enabled: bool,
}
impl FogState {
    /// The source no-fog sentinel has equal edges. Its exact-edge/beyond domain is
    /// undefined; admit only camera-visible nonnegative view depths below 100000.
    pub fn factor(self, view_depth: f64) -> Result<f64> {
        ensure!(
            view_depth.is_finite() && view_depth >= 0.,
            "fog requires finite nonnegative view depth"
        );
        ensure!(
            self.near.is_finite()
                && self.far.is_finite()
                && self.near >= 0.
                && self.far >= self.near,
            "fog range invalid"
        );
        if !self.enabled {
            ensure!(
                self.near == 100000. && self.far == 100000.,
                "unsupported disabled fog sentinel"
            );
            ensure!(
                view_depth < 100000.,
                "no-fog sentinel depth outside qualified source domain"
            );
            return Ok(0.);
        }
        ensure!(
            self.far > self.near,
            "active fog needs distinct range edges"
        );
        Ok(step(view_depth, self.near, self.far))
    }
    pub fn blend(self, rgba: [f64; 4], view_depth: f64) -> Result<[f64; 4]> {
        ensure!(
            rgba.into_iter().chain(self.color).all(f64::is_finite),
            "fog color must be finite"
        );
        let factor = self.factor(view_depth)?;
        let rgb = mix([rgba[0], rgba[1], rgba[2]], self.color, factor);
        Ok([rgb[0], rgb[1], rgb[2], rgba[3]])
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DomeState {
    pub zenith: [f64; 3],
    pub horizon: [f64; 3],
    pub cloud_lit: [f64; 3],
    pub cloud_base: [f64; 3],
    pub disc: [f64; 3],
    pub glow: [f64; 3],
    pub dusk: [f64; 3],
    pub sun: [f64; 4],
    pub shade: [f64; 4],
    pub air: [f64; 4],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereSnapshot {
    pub fog: FogState,
    pub dome: DomeState,
    pub haze: [f64; 3],
    pub tint: [f64; 3],
    pub murk: f64,
    /// Exact scene.background Color channels when the dome is not selected.
    pub plain_background: [f64; 3],
    pub show_dome: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceSkyFrame {
    pub lighting: SourceLightingSnapshot,
    pub atmosphere: AtmosphereSnapshot,
}
pub(crate) fn before_curve(seen: [f64; 3], exposure: f64) -> [f64; 3] {
    if exposure < 0. {
        return scale(seen, 1. / -exposure);
    }
    let luma = 0.2126 * seen[0] + 0.7152 * seen[1] + 0.0722 * seen[2];
    seen.map(|v| {
        let y = (luma + (v - luma) / 0.9).clamp(0., 0.999);
        let a = 2.51 - 2.43 * y;
        let b = 0.15 - 0.59 * y;
        (-b + (b * b + 4. * a * 0.14 * y).sqrt()) / (2. * a) / exposure
    })
}
/// Current source WebGPU grade profile; optional old grade remains unadmitted.
pub fn source_sky(
    input: SourceAtmosphereInput,
    light: LightTune,
    grade: GradeTune,
) -> Result<SourceSkyFrame> {
    let mut frame = base_sky(input, light, grade)?;
    if input.lighting.street && skyline::enabled() {
        skyline::low_clouds(input, &mut frame);
    }
    Ok(frame)
}

fn base_sky(
    input: SourceAtmosphereInput,
    light: LightTune,
    grade: GradeTune,
) -> Result<SourceSkyFrame> {
    ensure!(
        [input.rain, input.storm, input.snow, input.mist_haze]
            .into_iter()
            .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
        "invalid atmosphere weather/mist input"
    );
    ensure!(
        input.sky_height.is_finite()
            && input.sky_height > 0.
            && input.eye_reach.is_finite()
            && input.eye_reach > 0.,
        "atmosphere requires actual positive height/eyeReach"
    );
    let (lighting, sun_color) = source_light_parts(input.lighting, light, grade, input.rain.max(input.storm))?;
    let w = input.lighting.weather;
    let night = lighting.night;
    let day = 1. - night;
    let el = lighting.elevation;
    let az = lighting.azimuth;
    let deg = el * 180. / PI;
    let ex = lighting.exposure;
    ensure!(
        ex != 0.,
        "source atmosphere inverse curve needs nonzero exposure"
    );
    let amount = (0.08 * w.cloud)
        .max(0.11 * input.rain)
        .max(0.3 * input.snow)
        .max(input.mist_haze * w.mist);
    let murk = amount.max(0.55 * w.mist);
    let seen = mix(
        mix(color(0x1a1e25), color(0x2c2a2b), w.cloud),
        color(0xb4b9bf),
        day,
    );
    let haze = seen.map(srgb);
    let tint = scale(haze, 0.8 + 0.3 * day);
    let (mut near, mut far) = if amount < 0.01 {
        (100000., 100000.)
    } else {
        let share = amount * 0.88;
        let x = 0.5 - ((1. - 2. * share).asin() / 3.).sin();
        let near = 0.5 * input.sky_height;
        (near, near + (input.sky_height - near) / x)
    };
    let mut fog_color = before_curve(seen, ex);
    let low = (1. - step(deg, 2., 14.)) * (1. - w.cloud);
    let look = |day_color, grey, rain, night_color, night_grey, low_color| {
        let day = mix(
            mix(color(day_color), color(low_color), low * 0.8),
            mix(color(grey), color(rain), input.rain.max(input.storm)),
            w.cloud,
        );
        let night_color = mix(color(night_color), color(night_grey), w.cloud);
        before_curve(mix(day, night_color, night), ex)
    };
    let zenith = look(0x5783b9, 0xc8ccd1, 0x8f979f, 0x070b17, 0x232021, 0x4c6aa6);
    let horizon = look(0xc1d2df, 0xe0e3e6, 0xb4b9bf, 0x1b2132, 0x2c2a2b, 0xecc19a);
    let cloud_lit = look(0xe9edef, 0xe2e5e8, 0xc9ced3, 0x1c2029, 0x3b3533, 0xefcaab);
    let cloud_base = look(0x95a3b5, 0xb3b8be, 0x8d9399, 0x11141b, 0x2a2625, 0x8f8798);
    if input.lighting.street {
        // Actual source aliases its lerp target to the receiver after copy:
        // fog.color.copy(horizon).lerp(fog.color,t). It therefore stays horizon.
        fog_color = horizon;
    }
    let up = deg > -4.;
    let (disc_el, disc_az) = if up {
        (el, az)
    } else {
        (50. * PI / 180., PI + 0.5)
    };
    let clear = 1. - w.cloud;
    let sun_up = step(deg, -3., 2.);
    let sun = [
        disc_az.sin() * disc_el.cos(),
        disc_el.sin(),
        -disc_az.cos() * disc_el.cos(),
        if up { 0.99988 } else { 0.99975 },
    ];
    let (disc, glow) = if up {
        (
            scale(sun_color, 40. * sun_up * clear * clear),
            scale(
                sun_color,
                (0.1 + 0.25 * low) * sun_up * (0.25 + 0.75 * clear) / ex.abs().max(0.01) * 0.84,
            ),
        )
    } else {
        let disc = scale(before_curve(color(0xe3e9f4), ex), clear * clear);
        (disc, scale(disc, 0.02))
    };
    let fair = (1. - step(w.cloud, 0.15, 0.6)) * (1. - w.mist);
    let dusk = (1. - step(deg, 2., 14.)) * step(deg, -9., -2.) * clear * (1. - w.mist);
    let dome = DomeState {
        zenith,
        horizon,
        cloud_lit,
        cloud_base,
        disc,
        glow,
        dusk: before_curve(scale(color(0xffbd6e), 1. - 0.45 * night), ex),
        sun,
        shade: [
            lighting.sun_direction[0],
            lighting.sun_direction[1],
            lighting.sun_direction[2],
            0.,
        ],
        air: [
            fair,
            step(w.cloud, 0.1, 0.95),
            night * clear * (1. - w.mist),
            dusk,
        ],
    };
    // Actual main.ts clamp runs after Sky.update, even in clear street weather.
    if input.lighting.street {
        let haze = (input.rain * 0.60)
            .max(input.storm * 0.76)
            .max(input.snow * 0.85)
            .max(w.mist * 0.92);
        near = near.min(120. - 105. * haze).min(input.eye_reach * 0.3).min(120. - 116. * w.mist);
        far = far.min(input.eye_reach - (input.eye_reach - 35.).min(305.) * haze)
            .min(input.eye_reach - (input.eye_reach - 150.).max(0.) * w.mist);
    }
    let atmosphere = AtmosphereSnapshot {
        fog: FogState {
            color: fog_color,
            near,
            far,
            enabled: near != far,
        },
        dome,
        haze,
        tint,
        murk,
        plain_background: if input.lighting.street {
            haze
        } else {
            color(0x2a2622)
        },
        show_dome: input.show_dome,
    };
    ensure!(
        near.is_finite()
            && far.is_finite()
            && far >= near
            && [
                fog_color, zenith, horizon, cloud_lit, cloud_base, disc, glow, dome.dusk, haze,
                tint
            ]
            .into_iter()
            .flatten()
            .all(f64::is_finite),
        "source atmosphere output not finite/ordered"
    );
    Ok(SourceSkyFrame {
        lighting,
        atmosphere,
    })
}
