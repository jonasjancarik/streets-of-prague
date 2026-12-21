//! Source zizkovTower.ts. Local GLB coordinates are shared by all maps.
//! Only the placement and illumination change across frames and handoffs.
use super::Input;
use anyhow::{Context, Result, ensure};
use sop_world::MapIndex;
use std::f64::consts::{PI, TAU};

pub const BYTES: usize = 475132;
pub const COUNT: u32 = 33051;
pub const SIZES: [[u32; 2]; 6] = [
    [512, 512],
    [8, 1024],
    [64, 256],
    [256, 256],
    [256, 256],
    [64, 64],
];
const VERTICES: usize = 20802;
pub const GEOMETRY: usize = VERTICES * 16 + 66104;
pub const PIXELS: usize = 4 * (512 * 512 + 8 * 1024 + 64 * 256 + 2 * 256 * 256 + 64 * 64);
pub const GPU: usize = GEOMETRY + PIXELS * 4 / 3 + 8192;
pub const ROWS: usize = 39;
pub type Matrix = [[f32; 4]; 4];
pub fn placement(index: &MapIndex) -> Result<Option<Matrix>> {
    let Some([w, s, e, n]) = index.bbox_wgs84 else {
        return Ok(None);
    };
    let [lon, lat] = [14.451140167, 50.081034661];
    if e < lon - 0.05 || w > lon + 0.05 || n < lat - 0.03 || s > lat + 0.03 {
        return Ok(None);
    }
    let (_, m) = sop_world::landmark_roofs::custom_placement(
        "zizkov",
        &index.projection()?,
        index.reference(),
    )?
    .context("Žižkov placement")?;
    Ok(Some(std::array::from_fn(|i| {
        std::array::from_fn(|j| m[i * 4 + j] as f32)
    })))
}
pub struct Asset {
    pub vertices: Vec<u8>,
    pub indices: Vec<u8>,
    pub lights: [[f32; 4]; 18],
    pub images: [Vec<u8>; 6],
}
fn step(x: f64, a: f64, b: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn band(y: f64, a: f64, b: f64, s: f64) -> f64 {
    step(y, a - s, a + s) * (1. - step(y, b - s, b + s))
}
fn gray(x: f64) -> [u8; 4] {
    let v = (255. * x.clamp(0., 1.)).round() as u8;
    [v, v, v, 255]
}
fn flood(col: u32, row: u32) -> [u8; 4] {
    let y = (1023 - row) as f64 / 1023. * 222.;
    let rib = [148.3, 157.3, 167.3, 177.3, 188.3]
        .into_iter()
        .any(|r| (y - r).abs() < 0.45);
    let fine = if rib {
        0.4
    } else {
        0.82 + 0.18 * ((y - 141.) / 1.55 * TAU).cos()
    };
    let blue = 0.42 * band(y, -1., 66.9, 0.4) * (1. - 0.25 * y / 66.9);
    let edge = 0.9 * band(y, 66.6, 67.6, 0.15);
    let red = 0.5 * band(y, 75.2, 97.4, 0.4) * (1. - 0.2 * (y - 75.2) / 22.)
        + 0.85 * band(y, 97.2, 98.1, 0.15);
    let white = 0.5 * band(y, 141., 195., 0.4) * (1. - 0.3 * (y - 141.) / 54.) * fine;
    let mut out = [255; 4];
    for (i, c) in out[..3].iter_mut().enumerate() {
        let linear = |x: u8| {
            let v = f64::from(x) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let x = ((blue + edge * 0.65) * linear([29, 59, 255][i])
            + red * linear([255, 42, 22][i])
            + (white + edge * 0.35) * linear([232, 236, 255][i]))
            * (1. - col as f64 / 7.);
        *c = gray(if x <= 0.0031308 {
            x * 12.92
        } else {
            1.055 * x.powf(1. / 2.4) - 0.055
        })[0];
    }
    out
}
fn cloud(x: u32, y: u32, seed: f64) -> [u8; 4] {
    let (u, v) = (x as f64 / 256., y as f64 / 256.);
    let mut n = 0.;
    for octave in 0..5 {
        let f = f64::from(4 << octave);
        let (x, y) = (u * f, v * f);
        let hash = |a: f64, b: f64| {
            let s = ((x.floor() + a) % f * 127.1 + (y.floor() + b) % f * 311.7 + seed * 74.7).sin()
                * 43758.5453;
            s - s.floor()
        };
        let lerp = |a: f64, b: f64, t: f64| a + (b - a) * step(t.fract(), 0., 1.);
        n += 2. / f
            * lerp(
                lerp(hash(0., 0.), hash(1., 0.), x),
                lerp(hash(0., 1.), hash(1., 1.), x),
                y,
            );
    }
    let r = (u - 0.5).hypot(v - 0.5) * 2.;
    gray(
        (1. - r).max(0.).powf(1.6) * (0.25 + 1.5 * (n - 0.32).max(0.)) + 0.9 * (-r * r * 90.).exp(),
    )
}
fn procedural(i: usize, x: u32, y: u32) -> [u8; 4] {
    match i {
        1 => flood(x, y),
        2 => {
            let u = (x as f64 + 0.5) / 32. - 1.;
            let a = y as f64 / 255.;
            gray(
                ((-u * u * 10.).exp() * 0.75 + (-u * u * 2.5).exp() * 0.3)
                    * (a * 25.).min(1.)
                    * (0.3 + 0.7 * a.powf(0.8)),
            )
        }
        3 | 4 => cloud(x, y, (i - 2) as f64),
        _ => {
            let r = (x as f64 - 31.5).hypot(y as f64 - 31.5) / 32.;
            let mut alpha = 0.;
            for p in [(0., 1.), (0.12, 0.85), (0.3, 0.35), (0.6, 0.08), (1., 0.)].windows(2) {
                let [(a, l), (b, h)] = [p[0], p[1]];
                if r <= b {
                    alpha = l + (h - l) * (r - a) / (b - a);
                    break;
                }
            }
            [255, 255, 255, gray(alpha)[0]]
        }
    }
}

impl Asset {
    pub fn decode(glb: &[u8]) -> Result<Self> {
        ensure!(
            glb.len() == BYTES
                && crate::canonical_hash::sha256(glb)
                    == crate::canonical_hash::digest(
                        b"9698a7a6f7038f04ee9648038177656223a90027d4a9ea5bb85f4a46c817f6ff"
                    ),
            "authentic Žižkov GLB"
        );
        // SHA pins the accessor offsets and quantization. Preserve packed values
        // and triangle order for the normalized GPU vertex formats.
        let b = &glb[1512..];
        let mut vertices = Vec::with_capacity(VERTICES * 16);
        let mut lights = [[0.; 4]; 18];
        let mut radius = [9.; 12];
        for i in 0..VERTICES {
            let p = &b[i * 8..][..8];
            vertices.extend_from_slice(p);
            vertices.extend_from_slice(&b[166416 + 4 * i..][..4]);
            vertices.extend_from_slice(&b[249624 + 4 * i..][..4]);
            let [x, y, z] =
                [0, 2, 4].map(|j| f64::from(i16::from_le_bytes([p[j], p[j + 1]])) * 240. / 32767.);
            let group = if (74.6..=75.4).contains(&y) {
                0
            } else if (115.2..=116.2).contains(&y) {
                6
            } else {
                continue;
            };
            let k = group + ((z.atan2(x) + PI) / TAU * 6.).floor() as usize % 6;
            let r = x.hypot(z);
            if r > radius[k] {
                radius[k] = r;
                lights[k] = [x as f32, (y + 0.6) as f32, z as f32, 3.2];
            }
        }
        ensure!(radius.iter().all(|r| *r > 9.), "tower pod corner lamps");
        lights[12..].copy_from_slice(&[
            [-5.6, 141.5, 5.6, 3.2],
            [-1.9, 176., 1.9, 3.2],
            [-9.3, 176., 1.9, 3.2],
            [-5.6, 196., 5.4, 3.2],
            [-5.6, 210., 3.2, 3.2],
            [-5.6, 222.3, 1.9, 3.6],
        ]);
        let indices = b[332832..398934].to_vec();
        let jpeg =
            image::load_from_memory_with_format(&b[398936..452813], image::ImageFormat::Jpeg)?;
        ensure!(
            [jpeg.width(), jpeg.height()] == SIZES[0],
            "tower texture dimensions"
        );
        let mut images = std::array::from_fn(|_| Vec::new());
        images[0] = jpeg.into_rgba8().into_raw();
        for (i, pixels) in images.iter_mut().enumerate().skip(1) {
            let [w, h] = SIZES[i];
            pixels.try_reserve_exact((w * h * 4) as usize)?;
            for y in 0..h {
                for x in 0..w {
                    pixels.extend_from_slice(&procedural(i, x, y))
                }
            }
        }
        Ok(Self {
            vertices,
            indices,
            lights,
            images,
        })
    }
    pub fn heap(&self) -> usize {
        self.vertices.capacity()
            + self.indices.capacity()
            + self.images.iter().map(Vec::capacity).sum::<usize>()
    }
}

pub fn stage(
    rows: &mut [[f32; 4]; ROWS],
    input: &Input<'_>,
    model: Matrix,
    lights: &[[f32; 4]; 18],
) {
    rows[9..13].copy_from_slice(&model);
    let [x, _, z] = input.camera.eye;
    let distance = |x0: f64, z0: f64| (x - x0).hypot(z - z0);
    let far = distance(model[3][0] as f64, model[3][2] as f64);
    let sky = input.sky.atmosphere;
    let l = input.sky.lighting;
    let night = l.dark
        * if l.hour >= 12. {
            1.
        } else {
            (1. - 6. * l.hour).clamp(0., 1.)
        };
    let k = (far / 9000. + sky.murk * 1.4 * step(far, 300., 2500.)).min(0.92);
    let row = |c: [f64; 3], w: f64| [c[0] as f32, c[1] as f32, c[2] as f32, w as f32];
    rows[13] = row(sky.haze, k);
    rows[14] = row(l.sun_direction, night);
    rows[15] = row(l.sun_radiance, 1.);
    rows[16] = row(l.hemi_sky, 0.);
    rows[17] = row(l.ground_light(), 0.);
    let murk = |d| step(sky.murk, 0.05, 0.5) * step(d, 600., 3000.);
    let power = night * (1. - murk(far) * 0.8) * if input.street { 1. } else { 0.04 };
    let laser = std::array::from_fn(|i| {
        f64::from(model[3][i])
            + 5.1 * f64::from(model[0][i])
            + 138. * f64::from(model[1][i])
            + 5.2 * f64::from(model[2][i])
    });
    let bfar = distance(laser[0], laser[2]);
    let w = input.weather;
    let cloud = step(w.cloud, 0.2, 0.9);
    let low = w.rain.max(w.snow).max(w.mist * 0.8);
    let reach = 2600. + (900. - 420. * low - 2600.) * step(w.cloud, 0.2, 0.55);
    let beam = night * (1. - murk(bfar) * 0.85);
    rows[18] = row(laser, reach);
    rows[19] = [
        power as f32,
        (bfar * 0.005).max(9.) as f32,
        (beam * (1.4 + 0.4 * low)) as f32,
        (240. + 520. * cloud) as f32,
    ];
    rows[20] = [
        (beam * cloud * (0.5 + 0.4 * cloud)) as f32,
        ((input.elapsed * 0.012) % TAU) as f32,
        0.,
        0.,
    ];
    rows[21..39].copy_from_slice(lights);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tower_source_and_light_maps() -> Result<()> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/city-landmarks/zizkov.glb");
        let bytes = std::fs::read(path)?;
        let tower = Asset::decode(&bytes)?;
        assert_eq!(tower.images.iter().map(Vec::len).sum::<usize>(), PIXELS);
        assert_ne!(tower.images[3], tower.images[4]);
        assert_eq!(tower.lights[17][1], 222.3);
        assert_eq!(tower.indices.len(), 2 * COUNT as usize);
        assert!(Asset::decode(&bytes[1..]).is_err());
        let module = wgpu::naga::front::wgsl::parse_str(super::super::WGSL)
            .map_err(|e| anyhow::anyhow!("{}", e.emit_to_string(super::super::WGSL)))?;
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)?;
        Ok(())
    }
}
