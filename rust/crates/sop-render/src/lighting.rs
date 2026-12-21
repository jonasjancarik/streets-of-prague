//! Pure source `Sky.update` light/grade state. No clock, RNG, renderer or GPU reads.
//!
//! This does not admit scene lighting: cloud sampling, material closures, HDR output,
//! shadows, fog/dome and local lamps still need their own consumers/readiness.
use anyhow::{Result, ensure};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct LightingWeather {
    pub cloud: f64,
    pub mist: f64,
    pub cover: f64,
    pub flash: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct SourceLightingInput {
    /// Raw `Sky.update` seconds since midnight; the host owns modulo/reset policy.
    pub sec_of_day: f64,
    /// Raw source day parameter, deliberately not rounded or remapped here.
    pub day_of_year: f64,
    pub weather: LightingWeather,
    pub street: bool,
    /// Source `performance.now()/1000`, independently owned by the host.
    pub real_seconds: f64,
    pub curve: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct LightTune {
    pub fill: f64,
    pub bounce: f64,
    pub sun: f64,
    pub sky: f64,
}
impl LightTune {
    pub const SOURCE: Self = Self {
        fill: 0.3,
        bounce: 1.,
        sun: 1.,
        sky: 1.,
    };
}
#[derive(Clone, Copy, Debug)]
pub struct GradeTune {
    pub exposure: f64,
    pub look: f64,
    pub sat: f64,
    pub contrast: f64,
}
impl GradeTune {
    pub const SOURCE: Self = Self {
        exposure: 1.,
        look: 1.,
        sat: 1.,
        contrast: 0.,
    };
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceLook {
    pub shadow: [f64; 3],
    pub light: [f64; 3],
    pub sat: f64,
    pub contrast: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceLightingSnapshot {
    pub hour:f64,
    pub elevation: f64,
    pub azimuth: f64,
    /// Target-to-light offset used by the source directional light, metres.
    pub offset: [f64; 3],
    pub sun_direction: [f64; 3],
    /// Linear color times intensity, not exposure and not cloud/shadow attenuation.
    pub sun_radiance: [f64; 3],
    /// Final HemisphereLight linear colors times final intensity; no extra PI.
    pub hemi_sky: [f64; 3],
    pub hemi_ground: [f64; 3],
    /// Captured BEFORE light tunes, wall bounce and street fill, as in the source.
    pub sky_ref: [f64; 3],
    pub street_ref: [f64; 3],
    /// UV drift x/z and patch strength; requires the actual source cloud map.
    pub cloud: [f64; 3],
    /// Default current filmic grade gain included; negative is source curve bypass.
    pub exposure: f64,
    pub look: SourceLook,
    pub night: f64,
    pub dark: f64,
    pub windows: f64,
}
/// Share of the sun reaching the street that pale paving sends back up: a quarter
/// is reflected, and about a quarter of what a wall or an eave looks down on is sunlit.
const PAVING: [f64; 3] = [0.064, 0.060, 0.054];
impl SourceLightingSnapshot {
    /// Light from below: the source's ground colour and the sunlit paving's bounce.
    pub fn ground_light(&self) -> [f64; 3] {
        let high = self.sun_direction[1].max(0.);
        std::array::from_fn(|i| self.hemi_ground[i] + self.sun_radiance[i] * high * PAVING[i])
    }
}
#[derive(Clone, Copy)]
struct Mood {
    deg: f64,
    sun: u32,
    sun_i: f64,
    sky: u32,
    sky_i: f64,
    ground: u32,
    exposure: f64,
    clear: Option<(u32, f64, u32, f64)>,
}
const MOODS: [Mood; 6] = [
    Mood {
        deg: -10.,
        sun: 0x8fa6d8,
        sun_i: 0.5,
        sky: 0x2c3a5c,
        sky_i: 1.,
        ground: 0x16151c,
        exposure: 2.03,
        clear: None,
    },
    Mood {
        deg: -4.,
        sun: 0x8fa6d8,
        sun_i: 0.,
        sky: 0x4a4e72,
        sky_i: 1.45,
        ground: 0x2a2230,
        exposure: 1.96,
        clear: None,
    },
    Mood {
        deg: 1.,
        sun: 0xffa060,
        sun_i: 1.8,
        sky: 0x8e8ca4,
        sky_i: 1.3,
        ground: 0x4c3a34,
        exposure: 1.93,
        clear: None,
    },
    Mood {
        deg: 8.,
        sun: 0xffaa66,
        sun_i: 3.,
        sky: 0xb0b4bf,
        sky_i: 1.1,
        ground: 0x6a5444,
        exposure: 1.9,
        clear: Some((0xffaa66, 3.15, 0xa2aecb, 1.)),
    },
    Mood {
        deg: 20.,
        sun: 0xffd1a0,
        sun_i: 3.4,
        sky: 0xbfc4cc,
        sky_i: 1.15,
        ground: 0x7a6a52,
        exposure: 1.8,
        clear: Some((0xffca90, 3.65, 0x93aedc, 1.)),
    },
    Mood {
        deg: 40.,
        sun: 0xfff0dc,
        sun_i: 3.6,
        sky: 0xc9cfd6,
        sky_i: 1.2,
        ground: 0x857a62,
        exposure: 1.62,
        clear: Some((0xffe3c0, 3.9, 0x96b4e6, 1.02)),
    },
];
const LIT: [f64; 24] = [
    0.12, 0.08, 0.06, 0.05, 0.06, 0.12, 0.25, 0.3, 0.15, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.15,
    0.25, 0.4, 0.45, 0.45, 0.4, 0.3, 0.2,
];
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    (1. - t) * a + t * b
}
pub(crate) fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
pub(crate) fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    a.map(|x| x * k)
}
pub(crate) fn step(x: f64, a: f64, b: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
// Exact installed Three187 constants/exponents, including the source's explicit
// conversions after Color.set(hex), which itself already converts to linear.
fn linear(c: f64) -> f64 {
    if c < 0.04045 {
        c * 0.0773993808
    } else {
        (c * 0.9478672986 + 0.0521327014).powf(2.4)
    }
}
pub(crate) fn srgb(c: f64) -> f64 {
    if c < 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(0.41666) - 0.055
    }
}
pub(crate) fn color(hex: u32) -> [f64; 3] {
    [hex >> 16, (hex >> 8) & 255, hex & 255].map(|x| linear(f64::from(x) / 255.))
}
fn mood_mix(a: u32, b: u32, t: f64) -> [f64; 3] {
    mix(color(a).map(linear), color(b).map(linear), t).map(srgb)
}
fn hex(c: [f64; 3]) -> u32 {
    let c = c.map(|x| (srgb(x) * 255.).clamp(0., 255.).round() as u32);
    c[0] * 65536 + c[1] * 256 + c[2]
}
fn clear_light(m: Mood, cloud: f64) -> (u32, f64, u32, f64) {
    if let Some((sun, si, sky, hi)) = m.clear {
        let t = 1. - cloud;
        (
            hex(mood_mix(m.sun, sun, t)),
            lerp(m.sun_i, si, t),
            hex(mood_mix(m.sky, sky, t)),
            lerp(m.sky_i, hi, t),
        )
    } else {
        (m.sun, m.sun_i, m.sky, m.sky_i)
    }
}
fn sun_at(sec: f64, day: f64) -> (f64, f64) {
    let lat = 50.08 * PI / 180.;
    let decl = -23.44 * PI / 180. * (2. * PI / 365. * (day + 10.)).cos();
    let noon = 12.04 + if (89. ..299.).contains(&day) { 1. } else { 0. };
    let h = (sec / 3600. - noon) * 15. * PI / 180.;
    let el = (lat.sin() * decl.sin() + lat.cos() * decl.cos() * h.cos()).asin();
    let az = h.sin().atan2(h.cos() * lat.sin() - decl.tan() * lat.cos()) + PI;
    (el, az)
}
fn look_at(deg: f64, dull: f64, tune: GradeTune) -> SourceLook {
    const LOOKS: [SourceLook; 5] = [
        SourceLook {
            shadow: [0.92, 0.98, 1.1],
            light: [1.06, 1., 0.9],
            sat: 1.02,
            contrast: 0.14,
        },
        SourceLook {
            shadow: [0.93, 0.98, 1.09],
            light: [1., 1., 1.02],
            sat: 0.96,
            contrast: 0.1,
        },
        SourceLook {
            shadow: [0.94, 0.99, 1.07],
            light: [1.06, 1.01, 0.93],
            sat: 1.08,
            contrast: 0.16,
        },
        SourceLook {
            shadow: [0.98, 1., 1.03],
            light: [1.02, 1., 0.98],
            sat: 1.04,
            contrast: 0.1,
        },
        SourceLook {
            shadow: [0.98, 1., 1.02],
            light: [0.98, 1., 1.02],
            sat: 0.84,
            contrast: 0.,
        },
    ];
    let weights = [
        1. - step(deg, -9., -4.),
        step(deg, -9., -4.) * (1. - step(deg, -2., 3.)),
        step(deg, -2., 3.) * (1. - step(deg, 10., 24.)),
        step(deg, 10., 24.),
    ];
    let flat = dull * (1. - 0.5 * weights[0]);
    let blend = |get: &dyn Fn(SourceLook) -> f64| {
        LOOKS[..4]
            .iter()
            .zip(weights)
            .fold(0., |sum, (&l, w)| sum + get(l) * w)
            * (1. - flat)
            + get(LOOKS[4]) * flat
    };
    SourceLook {
        shadow: std::array::from_fn(|i| 1. + (blend(&|l| l.shadow[i]) - 1.) * tune.look),
        light: std::array::from_fn(|i| 1. + (blend(&|l| l.light[i]) - 1.) * tune.look),
        sat: (1. + (blend(&|l| l.sat) - 1.) * tune.look) * tune.sat,
        contrast: (blend(&|l| l.contrast) * tune.look + tune.contrast).max(-0.5),
    }
}
fn filmic(x: f64) -> f64 {
    (x * (2.51 * x + 0.15) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0., 1.)
}

/// Current source default grade (`grade=old` is deliberately not admitted).
/// The host must supply actual producer values and choose the explicit source tunes.
pub fn source_lighting(
    input: SourceLightingInput,
    light: LightTune,
    grade: GradeTune,
) -> Result<SourceLightingSnapshot> {
    Ok(source_light_parts(input, light, grade)?.0)
}
pub(crate) fn source_light_parts(
    input: SourceLightingInput,
    light: LightTune,
    grade: GradeTune,
) -> Result<(SourceLightingSnapshot, [f64; 3])> {
    let w = input.weather;
    ensure!(
        input.sec_of_day.is_finite() && (0. ..86400.).contains(&input.sec_of_day),
        "lighting seconds must be in [0,86400)"
    );
    ensure!(
        input.day_of_year.is_finite() && (1. ..=365.).contains(&input.day_of_year),
        "lighting source day must be in [1,365]"
    );
    ensure!(
        input.real_seconds.is_finite() && input.real_seconds >= 0.,
        "lighting real seconds must be finite/nonnegative"
    );
    ensure!(
        [w.cloud, w.mist, w.cover]
            .into_iter()
            .all(|x| x.is_finite() && (0. ..=1.).contains(&x))
            && w.flash.is_finite()
            && w.flash >= 0.,
        "invalid lighting weather"
    );
    ensure!(
        [
            light.fill,
            light.bounce,
            light.sun,
            light.sky,
            grade.exposure,
            grade.look,
            grade.sat,
            grade.contrast
        ]
        .into_iter()
        .all(f64::is_finite)
            && light.sky > 0.,
        "invalid lighting tunes"
    );
    let (el, az) = sun_at(input.sec_of_day, input.day_of_year);
    let deg = el * 180. / PI;
    let mut i = 0;
    while i < MOODS.len() - 2 && deg > MOODS[i + 1].deg {
        i += 1;
    }
    let (a, b) = (MOODS[i], MOODS[i + 1]);
    let t = ((deg - a.deg) / (b.deg - a.deg)).clamp(0., 1.);
    let ac = clear_light(a, w.cloud);
    let bc = clear_light(b, w.cloud);
    let sun = mood_mix(ac.0, bc.0, t);
    let mut sky = mood_mix(ac.2, bc.2, t);
    let mut ground = mood_mix(a.ground, b.ground, t);
    let mut sun_i = lerp(ac.1, bc.1, t);
    let mut sky_i = lerp(ac.3, bc.3, t);
    let mut exposure = lerp(a.exposure, b.exposure, t);
    let night = ((2. - deg) / 8.).clamp(0., 1.);
    let closed = step(w.cloud, 0.6, 1.);
    sun_i *= 1. - 0.65 * w.cloud - 0.23 * closed;
    let patchy = 0.6 * (1. - step(w.cloud, 0.15, 0.6)) * (1. - w.mist) * step(deg, 4., 16.);
    sky = mix(
        sky,
        mix(color(0xb3b8bf), color(0x5a4d48), night),
        w.cloud * 0.35,
    );
    sky_i *= 1. + (0.15 * w.cloud + 0.5 * closed) * (1. - night);
    ground = mix(ground, color(0xb9bec6), w.cover * 0.5 * (1. - night * 0.6));
    exposure *= 1. + 0.12 * w.cloud;
    if w.flash > 0. {
        sky = mix(sky, color(0xdfe6ff), w.flash.min(1.));
        sky_i += w.flash * 5.;
    }
    let dark = ((3. + 3. * w.cloud - deg) / 7.).clamp(0., 1.);
    let hour = (input.sec_of_day / 3600.).floor() as usize;
    let windows = lerp(
        LIT[hour],
        LIT[(hour + 1) % 24],
        (input.sec_of_day % 3600.) / 3600.,
    ) * dark;
    let sky_ref = scale(sky, sky_i * 0.06 * (1. - night * 0.8));
    let street_ref = scale(
        mix(ground, sky, 0.25),
        sky_i * 0.06 * 0.55 * (1. - night * 0.8),
    );
    sun_i *= light.sun;
    sky_i *= light.sky;
    let bounce = 0.12 * light.bounce * sun_i * el.cos() * step(deg, -2., 4.);
    sky = std::array::from_fn(|i| (sky[i] * sky_i + sun[i] * bounce) * (1. / sky_i));
    if input.street {
        sky_i *= 1. + light.fill * (1. - night) * (1. - 0.4 * w.cloud);
    }
    exposure *= grade.exposure;
    exposure *= 0.52;
    if !input.curve {
        exposure = -filmic(0.18 * exposure) / 0.18;
    }
    let (light_el, light_az) = if deg > -4. {
        (el.max(15. * PI / 180.), az)
    } else {
        (50. * PI / 180., PI + 0.5)
    };
    let offset = [
        light_az.sin() * light_el.cos() * 300.,
        light_el.sin() * 300.,
        -light_az.cos() * light_el.cos() * 300.,
    ];
    let len = (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
    let out = SourceLightingSnapshot {
        hour:input.sec_of_day/3600.,
        elevation: el,
        azimuth: az,
        offset,
        sun_direction: scale(offset, 1. / len),
        sun_radiance: scale(sun, sun_i),
        hemi_sky: scale(sky, sky_i),
        hemi_ground: scale(ground, sky_i),
        sky_ref,
        street_ref,
        cloud: [
            ((4.5 * input.real_seconds) / 2400.) % 1.,
            ((3.2 * input.real_seconds) / 2400.) % 1.,
            patchy,
        ],
        exposure,
        look: look_at(deg, w.cloud.max(w.mist).max(w.cover * 0.6), grade),
        night,
        dark,
        windows,
    };
    ensure!(
        out.hemi_sky
            .into_iter()
            .chain(out.hemi_ground)
            .chain(out.sun_radiance)
            .chain(out.offset)
            .chain(out.sun_direction)
            .chain(out.sky_ref)
            .chain(out.street_ref)
            .chain(out.cloud)
            .chain(out.look.shadow)
            .chain(out.look.light)
            .chain([
                out.exposure,
                out.look.sat,
                out.look.contrast,
                out.elevation,
                out.azimuth,
                out.night,
                out.dark,
                out.windows
            ])
            .all(f64::is_finite),
        "lighting output is not finite"
    );
    Ok((out, sun))
}
