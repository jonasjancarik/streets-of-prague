//! Pure source skyAt planning/composition. No resources, view policy or admission.
use crate::atmosphere::SourceSkyFrame;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FairCloudBranch {
    Skipped,
    ReadyBank,
    LoadingFallback,
}
#[derive(Clone, Copy, Debug)]
pub struct SkySamplePlan {
    pub direction: [f64; 3],
    pub deck_noise_uv: [[f64; 2]; 4],
    /// Left/lo, right/lo, left/hi, right/hi. Read only for ReadyBank.
    pub bank_uv: [[f64; 2]; 4],
    pub bank_weights: [f64; 4],
    /// ReadyBank reads0,1; LoadingFallback reads2; Skipped reads none.
    pub cloud_uv: [[f64; 2]; 3],
    pub branch: FairCloudBranch,
    pub star_hash_input: [f64; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct SkySamples {
    /// Four explicit NOISE texture samples; fbm2 pairs are [0,1] and [2,3].
    pub deck_noise: [f64; 4],
    pub bank: [[f64; 4]; 4],
    /// Two cloud-detail samples, then source loading-fallback rank.
    pub cloud: [f64; 3],
    pub bank_ready: bool,
}
impl SkySamplePlan {
    pub fn new(frame: &SourceSkyFrame, ray: SkyRay, bank_ready: bool) -> Result<Self> {
        validate(frame, ray)?;
        let d = normalize(ray.direction)?;
        // Source normalize(d.xz) is undefined at exact zenith/nadir. No guard is invented.
        ensure!(
            d[0] != 0. || d[2] != 0.,
            "source skyAt horizontal direction is degenerate"
        );
        let dome = frame.atmosphere.dome;
        let elevation = d[1].max(0.04);
        let along = [d[0] / elevation / 2400., d[2] / elevation / 2400.];
        let cloud = frame.lighting.cloud;
        let origin = std::array::from_fn::<_, 2, _>(|i| {
            (ray.over[i] - dome.shade[i * 2] * 1100. / dome.shade[1].max(0.20)) / 2400. + cloud[i]
        });
        let deck_at: [f64; 2] = std::array::from_fn(|i| {
            ray.over[i] + d[i * 2] * (1800. / elevation) + cloud[i] * (2400. * 0.6)
        });
        let p = deck_at.map(|x| x / 1900.);
        let q = deck_at.map(|x| x / 580.);
        let deck_noise_uv = [
            noise_uv(p),
            noise_uv(p.map(|x| x * 2.03 + 11.7)),
            noise_uv(q),
            noise_uv(q.map(|x| x * 2.03 + 11.7)),
        ];
        let branch = if dome.air[0] > 0.005 && d[1] > 0.02 {
            if bank_ready {
                FairCloudBranch::ReadyBank
            } else {
                FairCloudBranch::LoadingFallback
            }
        } else {
            FairCloudBranch::Skipped
        };
        let at_cloud: [f64; 2] = std::array::from_fn(|i| origin[i] + along[i] * 1100.);
        let mut bank_uv = [[0.; 2]; 4];
        let mut bank_weights = [0.; 4];
        let mut cloud_uv = [[0.; 2]; 3];
        if branch == FairCloudBranch::ReadyBank {
            let point = at_cloud.map(|x| fract(x) * (224. / 230.) + 3. / 230.);
            let az = fract(d[2].atan2(d[0]) / (2. * std::f64::consts::PI)) * 12.;
            let el = ((d[1] - 0.10) / 0.15).clamp(0., 6.);
            let left = az.floor();
            let right = (left + 1.).rem_euclid(12.);
            let lo = el.floor();
            let hi = (lo + 1.).min(6.);
            bank_uv = [[left, lo], [right, lo], [left, hi], [right, hi]]
                .map(|v| [(point[0] + v[0]) / 12., (point[1] + v[1]) / 7.]);
            let a = fract(az);
            let e = fract(el);
            bank_weights = [(1. - a) * (1. - e), a * (1. - e), (1. - a) * e, a * e];
            cloud_uv[0] = [at_cloud[0] * 4.7 + 0.17, at_cloud[1] * 4.7 + 0.29];
            cloud_uv[1] = at_cloud.map(|x| x * 13.2);
        } else if branch == FairCloudBranch::LoadingFallback {
            cloud_uv[2] = at_cloud;
        }
        let id = d.map(|x| (x * 190.).floor());
        let result = Self {
            direction: d,
            deck_noise_uv,
            bank_uv,
            bank_weights,
            cloud_uv,
            branch,
            star_hash_input: [id[0] + id[2] * 57.3, id[1] + id[2] * 13.7],
        };
        ensure!(
            result
                .deck_noise_uv
                .into_iter()
                .chain(result.bank_uv)
                .chain(result.cloud_uv)
                .flatten()
                .all(f64::is_finite),
            "source sky sample coordinates overflowed"
        );
        Ok(result)
    }
}
/// Full source mathematical hash in f64, matching numeric TSL reference only.
/// GPU f32/contraction can change discrete cells; this is not GPU star identity.
pub fn source_hash12(p: [f64; 2]) -> f64 {
    let mut q = [p[0], p[1], p[0]].map(|x| fract(x * 0.1031));
    let a = dot(q, [q[1] + 33.33, q[2] + 33.33, q[0] + 33.33]);
    q = q.map(|x| x + a);
    fract((q[0] + q[1]) * q[2])
}
pub fn compose_sky(frame: &SourceSkyFrame, ray: SkyRay, samples: SkySamples) -> Result<[f64; 4]> {
    let plan = SkySamplePlan::new(frame, ray, samples.bank_ready)?;
    compose_planned(frame, plan, samples, source_hash12(plan.star_hash_input))
}
/// Explicit seed isolates full color composition from discrete GPU hash precision.
/// It is not a replacement star RNG or an engine-independent star catalogue.
pub fn compose_sky_with_star_seed(
    frame: &SourceSkyFrame,
    ray: SkyRay,
    samples: SkySamples,
    seed: f64,
) -> Result<[f64; 4]> {
    let plan = SkySamplePlan::new(frame, ray, samples.bank_ready)?;
    compose_planned(frame, plan, samples, seed)
}
fn compose_planned(
    frame: &SourceSkyFrame,
    plan: SkySamplePlan,
    samples: SkySamples,
    seed: f64,
) -> Result<[f64; 4]> {
    ensure!(
        samples
            .deck_noise
            .into_iter()
            .chain(samples.bank.into_iter().flatten())
            .chain(samples.cloud)
            .all(|x| x.is_finite() && (0. ..=1.).contains(&x))
            && seed.is_finite()
            && (0. ..1.).contains(&seed),
        "invalid explicit sky sample/seed"
    );
    let d = plan.direction;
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
    let n = samples.deck_noise;
    let deck_noise = (n[0] * 2. + n[1]) / 3. * 0.67 + (n[2] * 2. + n[3]) / 3. * 0.23 + 0.08;
    let from = mix(1.06, -0.19, u.air[1]);
    let deck = step(from, from + 0.39, deck_noise);
    let deck_shade = step(from + 0.13, from + 0.77, deck_noise);
    let deck_color = mix3(u.cloud_lit, u.cloud_base, deck_shade * 0.72 + 0.13);
    let haze = step(0.025, 0.32, d[1]);
    sky = mix3(
        sky,
        mix3(u.horizon, deck_color, haze * 0.60 + 0.40),
        deck * haze,
    );
    let (cover_fair, lit) = match plan.branch {
        FairCloudBranch::Skipped => (0., 0.48),
        FairCloudBranch::LoadingFallback => (step(0.62, 0.84, samples.cloud[2]), 0.45),
        FairCloudBranch::ReadyBank => {
            // Preserve nested source mix order rather than a weighted dot.
            let d = plan.direction;
            let az = fract(d[2].atan2(d[0]) / (2. * std::f64::consts::PI)) * 12.;
            let el = ((d[1] - 0.10) / 0.15).clamp(0., 6.);
            let a = samples.bank;
            let sample = std::array::from_fn::<_, 4, _>(|i| {
                mix(
                    mix(a[0][i], a[1][i], fract(az)),
                    mix(a[2][i], a[3][i], fract(az)),
                    fract(el),
                )
            });
            let details = (samples.cloud[0] - 0.5 + (samples.cloud[1] - 0.5) * 0.32) * haze;
            let cover = (sample[0] + details * sample[0] * (1. - sample[0]) * 1.5).clamp(0., 1.);
            let facing =
                (sample[2] - 0.5) / 0.74 * u.shade[0] + (sample[3] - 0.5) / 0.74 * u.shade[2];
            (
                cover,
                ((sample[1] + facing) / sample[0].max(0.012) + details * 0.09).clamp(0., 1.),
            )
        }
    };
    let fair = cover_fair * u.air[0];
    let dusk_lit = mix3(u.cloud_lit, scale(u.dusk, 1.1), sunward * u.air[3] * 0.36);
    let dusk_base = mix3(
        u.cloud_base,
        mul(u.cloud_base, [0.8, 0.76, 0.86]),
        u.air[3] * 0.6,
    );
    let cloud = add(
        mix3(dusk_base, dusk_lit, lit * 0.86 + 0.07),
        scale(u.glow, mu.powi(12) * 0.21),
    );
    sky = mix3(sky, mix3(u.horizon, cloud, haze * 0.70 + 0.30), fair * haze);
    let cover = fair.max(deck);
    sky = add(
        sky,
        scale(
            u.disc,
            step(u.sun[3], u.sun[3] + (1. - u.sun[3]) * 0.25, dot(d, sun)) * (1. - cover),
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
    let rgb = mix3(u.horizon, sky, step(-0.02, 0.01, d[1]));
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
