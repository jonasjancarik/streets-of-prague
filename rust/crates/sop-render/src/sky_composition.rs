//! The sky in numbers: camera rays, what a ray meets among the clouds, and the colours.
//! The CPU copy of sky_samples.wgsl, source_sky_sampling.wgsl and sky_composition.wgsl,
//! for checks; the game draws with those.
use crate::atmosphere::SourceSkyFrame;
use crate::{
    shared_lighting::CLOUD_R8,
    sky_textures::{BANK_HEIGHT, BANK_WIDTH, NOISE_R8, sample_linear},
};
use anyhow::{Result, ensure};
pub const WGSL: &str = include_str!("../../../shaders/sky_composition.wgsl");
#[derive(Clone, Copy, Debug)]
pub struct SkyRay {
    pub direction: [f64; 3],
    /// Actual camera.position.xz, in the source render coordinate system.
    pub over: [f64; 2],
}
impl SkyRay {
    /// Explicit perspective matrices and physical target/sample coordinates.
    /// Column-major matrices, top-left physical sample, no inferred pixel-center,
    /// viewport/DPI, FOV, near/far, camera roll or source showDome policy.
    pub fn perspective(
        inverse_projection: [[f64; 4]; 4],
        camera_world: [[f64; 4]; 4],
        sample: [f64; 2],
        extent: [u32; 2],
    ) -> Result<Self> {
        ensure!(
            inverse_projection
                .into_iter()
                .chain(camera_world)
                .flatten()
                .all(f64::is_finite),
            "sky camera matrix must be finite"
        );
        ensure!(
            extent.into_iter().all(|n| n > 0)
                && sample
                    .into_iter()
                    .enumerate()
                    .all(|(i, x)| x.is_finite() && (0. ..=f64::from(extent[i])).contains(&x)),
            "invalid physical sky sample/extent"
        );
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-12;
        ensure!(
            near(inverse_projection[2][0], 0.)
                && near(inverse_projection[2][1], 0.)
                && near(inverse_projection[2][2], 0.)
                && near(inverse_projection[3][2], -1.),
            "sky reconstruction requires actual perspective projection"
        );
        ensure!(
            camera_world[..3].iter().all(|c| near(c[3], 0.)) && near(camera_world[3][3], 1.),
            "sky camera world matrix must be affine"
        );
        let basis: [[_; 3]; 3] = std::array::from_fn(|i| camera_world[i][..3].try_into().unwrap());
        for i in 0..3 {
            for j in 0..3 {
                ensure!(
                    (dot(basis[i], basis[j]) - if i == j { 1. } else { 0. }).abs() <= 1e-10,
                    "sky camera rotation must be orthonormal"
                );
            }
        }
        ensure!(
            dot(cross(basis[0], basis[1]), basis[2]) > 0.,
            "reflected sky camera is unsupported"
        );
        let clip = [
            sample[0] / f64::from(extent[0]) * 2. - 1.,
            1. - sample[1] / f64::from(extent[1]) * 2.,
            0.5,
            1.,
        ];
        let view: [f64; 4] =
            std::array::from_fn(|r| (0..4).map(|c| inverse_projection[c][r] * clip[c]).sum());
        ensure!(
            view.into_iter().all(f64::is_finite) && view[2] < 0. && view[3] > 0.,
            "invalid source perspective ray"
        );
        let direction = normalize(std::array::from_fn(|r| {
            (0..3).map(|c| basis[c][r] * view[c]).sum()
        }))?;
        Ok(Self {
            direction,
            over: [camera_world[3][0], camera_world[3][2]],
        })
    }
}
/// What a ray saw, as SkySeen in sky_composition.wgsl. fair: cover of the fair-weather
/// clouds, how sunlit they are, how much of them the air lets through; deck: the same of the
/// closed layer; veil: cover of ice cloud.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkySeen {
    pub fair: [f64; 3],
    pub deck: [f64; 3],
    pub veil: f64,
}
const SPAN: f64 = 2400.;
const BOTTOM: f64 = 930.;
const DEPTH: f64 = 360.;
const SHADOW: f64 = 1100.;
const STEPS: usize = 10;
fn noise(p: [f64; 2]) -> Result<f64> {
    Ok(sample_linear::<1>(NOISE_R8, [256, 256], noise_uv(p), true)?[0])
}
fn clouds(p: [f64; 2]) -> Result<f64> {
    Ok(sample_linear::<1>(CLOUD_R8, [256, 256], p, true)?[0])
}
/// Metres from a point to the nearest cloud in the bank, negative inside. `at` is in repeats
/// of the 2400 m square, `up` goes 0..1 through the layer.
pub fn cloud_distance(bank: &[u8], at: [f64; 2], up: f64) -> Result<f64> {
    let level = up.clamp(0., 1.) * 24.;
    let tile = (level / 3.).floor().min(7.);
    let uv = [
        ((tile % 4.) * 690. + fract(at[0]) * 684. + 3.) / f64::from(BANK_WIDTH),
        ((tile / 4.).floor() * 805. + fract(at[1]) * 799. + 3.) / f64::from(BANK_HEIGHT),
    ];
    let v = sample_linear::<4>(bank, [BANK_WIDTH, BANK_HEIGHT], uv, false)?;
    let within = level - tile * 3.;
    let mut packed = v[0];
    for (i, next) in v[1..].iter().enumerate() {
        packed = mix(packed, *next, (within - i as f64).clamp(0., 1.));
    }
    let e = ((packed * 2. - 1.) * 2.4543).exp();
    Ok(22.5 * (e - 1. / e))
}
fn see_fair(
    bank: &[u8],
    d: [f64; 3],
    over: [f64; 2],
    shade: [f64; 3],
    cloud: [f64; 2],
) -> Result<[f64; 3]> {
    let rise = d[1].max(0.02);
    let reach = [BOTTOM / rise, (BOTTOM + DEPTH) / rise];
    let run = reach[1] - reach[0];
    let flat = [d[0], d[2]];
    let sun = [shade[0], shade[2]];
    let distant = step(3000., 8000., reach[0]);
    let mut origin: [f64; 2] =
        std::array::from_fn(|i| (over[i] - sun[i] * SHADOW / shade[1].max(0.2)) / SPAN + cloud[i]);
    let mut fewer = 0.;
    if distant > 0. {
        let middle: [f64; 2] = std::array::from_fn(|i| over[i] + flat[i] * (reach[0] + run * 0.4));
        let bend = [
            (noise(middle.map(|x| x / 3100.))? - 0.5) * distant,
            (noise(middle.map(|x| x / 2700. + 37.3))? - 0.5) * distant,
        ];
        origin = std::array::from_fn(|i| origin[i] + bend[i] * 0.14);
        fewer = (bend[0] + bend[1]) * 120. + distant * 20.;
    }
    let point = |s: f64| -> [f64; 2] { std::array::from_fn(|i| origin[i] + flat[i] * s / SPAN) };
    let height = |s: f64| (s * d[1] - BOTTOM) / DEPTH;
    let soft = 8. + reach[0] * 0.00035 / rise;
    let least = (run / STEPS as f64 * 0.45).max(12.);
    let (mut s, mut through, mut mean, mut was, mut stride, mut before) =
        (reach[0], 1., 0., 0., 0., 1000.);
    for _ in 0..STEPS {
        let up = height(s);
        if up >= 1. || through < 0.1 {
            break;
        }
        let at = point(s);
        let mut away = cloud_distance(bank, at, up)? + fewer;
        if s < 4500. && away.abs() < 26. {
            away += (clouds([at[0] * 9. + up * 1.7, at[1] * 9. + up * 1.1])? - 0.5)
                * 20.
                * (1. - s / 4500.);
        }
        let now = 1. - step(-soft, soft, away);
        let low = f64::min(before, away);
        let inside = ((soft - low) / (f64::max(before, away) - low).max(1.)).clamp(0., 1.);
        let part = through * ((was + now) * stride * inside * 0.045).min(1.);
        mean += part
            * (s - stride
                * if away < before {
                    inside * 0.5
                } else {
                    1. - inside * 0.5
                });
        through -= part;
        was = now;
        before = away;
        stride = (away.abs() * if away > 45. { 1.2 } else { 0.9 }).max(least);
        s += stride;
    }
    let cover = ((1. - through) * 1.111).min(1.) * step(0.02, 0.055, d[1]);
    if cover < 0.004 {
        return Ok([0.; 3]);
    }
    mean /= 1. - through;
    let (at, up) = (point(mean), height(mean));
    let toward = |m: f64| {
        cloud_distance(
            bank,
            std::array::from_fn(|i| at[i] + sun[i] * m / SPAN),
            up + shade[1] * m / DEPTH,
        )
        .map(|x| x + fewer)
    };
    let reached = 26. + soft * 0.9;
    let (a, b, c) = (toward(0.)?, toward(reached)?, toward(120.)?);
    let facing = ((b - a) / reached).clamp(-1., 1.);
    let deep = 2.75 - step(-reached * 1.6, reached * 0.6, b) * 1.25 - step(-60., 30., c) * 1.5;
    let lit = ((-deep).exp() * (0.98 + 0.32 * facing) + 0.30 * up - 0.05).clamp(0., 1.3);
    Ok([cover, lit, (-mean / 8500.).exp()])
}
fn drift(cloud: [f64; 2]) -> [f64; 2] {
    cloud.map(|x| (x * 2. * std::f64::consts::PI).sin() * 230.)
}
pub fn deck_cover(field: f64, amount: f64) -> f64 {
    let from = mix(1.06, -0.19, amount);
    step(from, from + 0.39, field)
}
pub fn deck_shade(field: f64, amount: f64) -> f64 {
    ((field - mix(1.06, -0.19, amount) - 0.13) / 0.64).clamp(0., 1.3)
}
fn see_deck(d: [f64; 3], over: [f64; 2], cloud: [f64; 2], amount: f64) -> Result<[f64; 3]> {
    let away = 1800. / d[1].max(0.03);
    let moved = drift(cloud);
    let at = [
        over[0] + d[0] * away + moved[0],
        over[1] + d[2] * away + moved[1],
    ];
    let broad = [
        noise(at.map(|x| x / 4300.))? - 0.5,
        noise(at.map(|x| x / 2900. + 11.7))? - 0.5,
    ];
    let rolls = clouds([
        (at[0] * 0.82 + at[1] * 0.57) / 5600. + broad[0] * 0.16,
        (at[1] * 0.82 - at[0] * 0.57) / 3900. + broad[1] * 0.16,
    ])? - 0.5;
    let lumps = clouds([
        at[0] / 1500. + broad[1] * 0.30 + 0.37,
        at[1] / 1500. + broad[0] * 0.30 + 0.37,
    ])? - 0.5;
    let field = 0.53
        + broad[0] * 0.26
        + broad[1] * 0.16
        + rolls * 0.30 * (1. - step(14000., 34000., away))
        + lumps * 0.17 * (1. - step(4500., 14000., away));
    Ok([
        deck_cover(field, amount),
        deck_shade(field, amount),
        (-away / 16000.).exp(),
    ])
}
fn see_veil(d: [f64; 3], over: [f64; 2], cloud: [f64; 2]) -> Result<f64> {
    let moved = drift(cloud);
    let away = 8500. / d[1].max(0.05);
    let at = [
        (over[0] + d[0] * away + moved[0] * 3.) / 1000.,
        (over[1] + d[2] * away + moved[1] * 3.) / 1000.,
    ];
    let bend = [
        noise(at.map(|x| x / 16.))? - 0.5,
        noise(at.map(|x| x / 11. + 23.1))? - 0.5,
    ];
    let sheet = clouds([
        at[0] / 74. + bend[0] * 0.07 + 0.13,
        at[1] / 74. + bend[1] * 0.07 + 0.41,
    ])?;
    let hair = clouds([
        (at[0] * 0.77 + at[1] * 0.64 + bend[0] * 3.) / 19.,
        (at[1] * 0.77 - at[0] * 0.64 + bend[1] * 6.) / 6.1,
    ])?;
    let thick = step(0.42, 1., sheet);
    Ok(thick * thick * (0.55 + 0.45 * hair) * 0.20 * step(0.08, 0.40, d[1]))
}
/// Follows a ray through the clouds, as source_sky_sampling.wgsl does. `bank` is the decoded
/// cloud volume.
pub fn see_sky(frame: &SourceSkyFrame, ray: SkyRay, bank: &[u8]) -> Result<SkySeen> {
    validate(frame, ray)?;
    let d = normalize(ray.direction)?;
    let dome = frame.atmosphere.dome;
    let cloud = [frame.lighting.cloud[0], frame.lighting.cloud[1]];
    let mut seen = SkySeen::default();
    if d[1] > 0.02 {
        if dome.air[1] > 0.005 {
            seen.deck = see_deck(d, ray.over, cloud, dome.air[1])?;
        }
        if dome.air[0] > 0.005 {
            let shade = [dome.shade[0], dome.shade[1], dome.shade[2]];
            let fair = see_fair(bank, d, ray.over, shade, cloud)?;
            seen.fair = [fair[0] * dome.air[0], fair[1], fair[2]];
            if fair[0] < 0.98 {
                seen.veil = see_veil(d, ray.over, cloud)? * dome.air[0];
            }
        }
    }
    Ok(seen)
}
/// Full source mathematical hash in f64, matching numeric TSL reference only.
/// GPU f32/contraction can change discrete cells; this is not GPU star identity.
pub fn source_hash12(p: [f64; 2]) -> f64 {
    let mut q = [p[0], p[1], p[0]].map(|x| fract(x * 0.1031));
    let a = dot(q, [q[1] + 33.33, q[2] + 33.33, q[0] + 33.33]);
    q = q.map(|x| x + a);
    fract((q[0] + q[1]) * q[2])
}
/// The colour in a direction, linear and before exposure.
pub fn compose_sky(frame: &SourceSkyFrame, ray: SkyRay, seen: SkySeen) -> Result<[f64; 4]> {
    let d = normalize(ray.direction)?;
    let id = d.map(|x| (x * 190.).floor());
    let seed = source_hash12([id[0] + id[2] * 57.3, id[1] + id[2] * 13.7]);
    compose_sky_with_star_seed(
        frame,
        ray,
        seen,
        if frame.atmosphere.dome.air[2] > 0. {
            seed
        } else {
            0.
        },
    )
}
/// Explicit seed isolates the colours from the discrete GPU hash precision.
pub fn compose_sky_with_star_seed(
    frame: &SourceSkyFrame,
    ray: SkyRay,
    seen: SkySeen,
    seed: f64,
) -> Result<[f64; 4]> {
    validate(frame, ray)?;
    let d = normalize(ray.direction)?;
    // normalize(d.xz) is undefined straight up and down.
    ensure!(
        d[0] != 0. || d[2] != 0.,
        "sky horizontal direction is degenerate"
    );
    ensure!(
        [
            seen.fair[0],
            seen.fair[2],
            seen.deck[0],
            seen.deck[2],
            seen.veil
        ]
        .into_iter()
        .all(|x| (0. ..=1.).contains(&x))
            && [seen.fair[1], seen.deck[1]]
                .into_iter()
                .all(|x| (0. ..=1.3).contains(&x))
            && (0. ..1.).contains(&seed),
        "invalid clouds or star seed"
    );
    let u = frame.atmosphere.dome;
    let up = d[1].max(0.);
    let low = 1. - up;
    let mut sky = mix3(u.zenith, u.horizon, low.powi(4));
    let sun: [f64; 3] = u.sun[..3].try_into().unwrap();
    let mu = dot(d, sun).max(0.);
    let horizontal = (d[0] * d[0] + d[2] * d[2]).sqrt();
    let sun_horizontal = (sun[0] * sun[0] + sun[2] * sun[2]).sqrt();
    let sunward = (((d[0] / horizontal) * (sun[0] / sun_horizontal)
        + (d[2] / horizontal) * (sun[2] / sun_horizontal))
        * 0.5
        + 0.5)
        .powi(2);
    let band = low.powi(7) * mix(0.12, 1., sunward) + low.powf(2.5) * sunward * sunward * 0.09;
    sky = mix3(sky, u.dusk, (band * u.air[3]).clamp(0., 1.));
    sky = add(
        sky,
        scale(
            u.glow,
            (mu.powi(6) * 0.5 + mu.powi(48) * 1.2) * (1. - up * 0.5),
        ),
    );
    let ice = add(
        mix3(u.cloud_lit, scale(u.dusk, 1.1), sunward * u.air[3] * 0.5),
        scale(u.glow, mu.powi(8) * 0.25),
    );
    let empty = sky;
    sky = mix3(sky, ice, seen.veil);
    let deck_color = mix3(u.cloud_lit, u.cloud_base, seen.deck[1] * 0.72 + 0.13);
    sky = mix3(sky, mix3(empty, deck_color, seen.deck[2]), seen.deck[0]);
    let dusk_lit = mix3(u.cloud_lit, scale(u.dusk, 1.1), sunward * u.air[3] * 0.36);
    let dusk_base = mix3(
        u.cloud_base,
        mul(u.cloud_base, [0.8, 0.76, 0.86]),
        u.air[3] * 0.6,
    );
    let cloud = add(
        mix3(dusk_base, dusk_lit, seen.fair[1] * 0.86 + 0.07),
        scale(u.glow, mu.powi(12) * 0.21),
    );
    sky = mix3(sky, mix3(empty, cloud, seen.fair[2]), seen.fair[0]);
    let cover = seen.fair[0].max(seen.deck[0]);
    sky = add(
        sky,
        scale(
            u.disc,
            step(u.sun[3], u.sun[3] + (1. - u.sun[3]) * 0.25, dot(d, sun))
                * (1. - cover.max(seen.veil * 0.5)),
        ),
    );
    let in_cell = d.map(|x| fract(x * 190.) - 0.5);
    let distance = dot(in_cell, in_cell).sqrt();
    let star = if seed >= 0.972 { 1. } else { 0. }
        * step(0.26, 0.04, distance)
        * (fract(seed * 531.) * 0.8 + 0.2);
    sky = add(
        sky,
        scale(
            [0.9, 0.93, 1.],
            star * u.air[2] * (1. - cover) * step(0.01, 0.3, d[1]),
        ),
    );
    let rgb = mix3(u.horizon, sky, step(-0.03, 0.05, d[1]));
    ensure!(
        rgb.into_iter().all(f64::is_finite),
        "nonfinite source sky output"
    );
    Ok([rgb[0], rgb[1], rgb[2], 1.])
}
fn validate(frame: &SourceSkyFrame, ray: SkyRay) -> Result<()> {
    let d = frame.atmosphere.dome;
    ensure!(
        ray.direction
            .into_iter()
            .chain(ray.over)
            .chain(frame.lighting.cloud)
            .chain(d.zenith)
            .chain(d.horizon)
            .chain(d.cloud_lit)
            .chain(d.cloud_base)
            .chain(d.disc)
            .chain(d.glow)
            .chain(d.dusk)
            .chain(d.sun)
            .chain(d.shade)
            .chain(d.air)
            .all(f64::is_finite),
        "nonfinite source sky input"
    );
    ensure!(
        d.air.into_iter().all(|x| (0. ..=1.).contains(&x))
            && d.sun[3] < 1.
            && d.sun[3] > -1.
            && (d.sun[0] != 0. || d.sun[2] != 0.),
        "invalid/degenerate source dome state"
    );
    Ok(())
}
fn normalize(v: [f64; 3]) -> Result<[f64; 3]> {
    let n = dot(v, v).sqrt();
    ensure!(
        n.is_finite() && n > 0.,
        "source sky direction is zero/nonfinite"
    );
    Ok(v.map(|x| x / n))
}
fn noise_uv(p: [f64; 2]) -> [f64; 2] {
    p.map(|p| {
        let i = p.floor();
        let f = p - i;
        (i.rem_euclid(256.) + f * f * (f * -2. + 3.) + 0.5) / 256.
    })
}
fn fract(x: f64) -> f64 {
    x - x.floor()
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a * (1. - t) + b * t
}
fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    std::array::from_fn(|i| mix(a[i], b[i], t))
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}
fn mul(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] * b[i])
}
fn scale(a: [f64; 3], t: f64) -> [f64; 3] {
    a.map(|x| x * t)
}
fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
