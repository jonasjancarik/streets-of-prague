//! Source localmist.ts default beta volume recipe. Cosmetic, world anchored;
//! callbacks must supply real Source terrain/water, never missing-world zero.
use anyhow::{Result, ensure};
use std::mem::size_of;
#[path = "local_mist/cube.rs"]
mod cube;
pub const CAPACITY: usize = 169;
pub const VERTICES: usize = CAPACITY * 24;
pub const INDICES: usize = CAPACITY * 36;
pub const NOISE_BYTES: usize = 32 * 32 * 32;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub centre: [f32; 3],
    pub half: [f32; 3],
    pub slope: [f32; 3],
    pub water: f32,
}
const _: () = assert!(size_of::<Vertex>() == 52);
pub const MESH_BYTES: usize = VERTICES * 52 + INDICES * 2;
/// Geometry inputs participate in the cache identity even while the eye
/// stays in the same cell. Density and drift are per-frame shader inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Banks {
    pub spacing: f64,
    pub width: f64,
    pub length: f64,
    pub low: f64,
    pub high: f64,
    pub river: f64,
}
impl Banks {
    pub const SOURCE: Self = Self { spacing:64., width:40., length:28., low:0.15, high:2.2, river:1. };
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub x: i32,
    pub z: i32,
    pub rings: i32,
}
impl Key {
    pub fn from_source(point: [f64; 2], radius: f64) -> Result<Self> {
        Self::for_banks(point, radius, Banks::SOURCE)
    }
    pub fn for_banks(point: [f64;2], radius:f64, banks:Banks)->Result<Self>{
        let spacing=banks.spacing;
        ensure!((24. ..=160.).contains(&spacing), "local mist spacing");
        ensure!(
            point.into_iter().chain([radius]).all(f64::is_finite) && radius > 0.,
            "local mist actual Source view"
        );
        let cell = point.map(|v| (v / spacing + 0.5).floor());
        ensure!(
            cell.into_iter().all(|v| v.abs() < f64::from(i32::MAX - 32)),
            "local mist finite cell range"
        );
        Ok(Self {
            x: cell[0] as i32,
            z: cell[1] as i32,
            rings: ((radius / spacing).ceil() + 1.).clamp(1., 6.) as i32,
        })
    }
    /// Includes every actual bank/slope/water-neighbour query. Native planning is
    /// optional and remains behind actual gameplay/support Source demand.
    pub fn query_bounds(self) -> [[f64; 2]; 2] {
        self.bounds_for(Banks::SOURCE)
    }
    pub fn bounds_for(self, banks:Banks) -> [[f64;2];2] {
        let spacing=banks.spacing;
        let reach = f64::from(self.rings) * spacing + spacing * 0.06 + spacing * 0.56;
        let p = [f64::from(self.x) * spacing, -f64::from(self.z) * spacing];
        [[p[0] - reach, p[1] - reach], [p[0] + reach, p[1] + reach]]
    }
    pub fn count(self) -> usize {
        ((2 * self.rings + 1).pow(2)) as usize
    }
}
pub trait Environment {
    fn terrain(&mut self, point: [f64; 2]) -> Result<f64>;
    fn water(&mut self, point: [f64; 2]) -> Result<Option<f64>>;
}
/// Exact retained CPU-bank diagnostic for paused GPU reconstruction; never RNG.
pub fn vertex_hash(vertices:&[Vertex])->u64{bytemuck::cast_slice::<Vertex,u8>(vertices).iter().fold(0xcbf29ce484222325,|h,b|(h^u64::from(*b)).wrapping_mul(0x100000001b3))}
pub fn seed(x: i32, z: i32) -> f64 {
    let n = (x as u32).wrapping_mul(374761393) ^ (z as u32).wrapping_mul(668265263);
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    f64::from(n ^ (n >> 16)) / 4294967296.
}
pub fn noise() -> Result<Vec<u8>> {
    let mut state = 0x6d697374u32;
    let mut data = Vec::new();
    data.try_reserve_exact(NOISE_BYTES)?;
    ensure!(
        data.capacity() == NOISE_BYTES,
        "local mist exact noise allocation"
    );
    data.resize(NOISE_BYTES, 0);
    for v in &mut data {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        *v = (state >> 24) as u8;
    }
    Ok(data)
}
pub fn indices() -> Result<Vec<u16>> {
    let mut out = Vec::new();
    out.try_reserve_exact(INDICES)?;
    ensure!(out.capacity() == INDICES, "local mist exact indices");
    for k in 0..CAPACITY {
        for i in cube::FACE_INDICES {
            out.push(i + k as u16 * 24);
        }
    }
    Ok(out)
}
pub fn vertices() -> Result<Vec<Vertex>> {
    let mut out = Vec::new();
    out.try_reserve_exact(VERTICES)?;
    ensure!(out.capacity() == VERTICES, "local mist exact bank capacity");
    Ok(out)
}
/// Writes only the candidate; caller retains the prior complete bank on any
/// unavailable terrain, nonfinite sample or ownership failure.
pub fn prepare(key: Key, env: &mut impl Environment, out: &mut Vec<Vertex>) -> Result<()> {
    prepare_banks(key, Banks::SOURCE, env, out)
}
pub fn prepare_banks(key: Key, banks:Banks, env: &mut impl Environment, out: &mut Vec<Vertex>) -> Result<()> {
    let Banks{spacing,width,length,low,high,river}=banks;
    ensure!((24. ..=160.).contains(&spacing) && (8. ..=100.).contains(&width) && (8. ..=100.).contains(&length)
        && (0. ..=3.).contains(&low) && (0.5 ..=8.).contains(&high) && (0. ..=1.).contains(&river),"mist volume dimensions");
    let reach = spacing * 0.4;
    ensure!(
        out.capacity() == VERTICES && key.rings >= 1 && key.rings <= 6,
        "local mist prepaid candidate"
    );
    out.clear();
    for dz in -key.rings..=key.rings {
        for dx in -key.rings..=key.rings {
            let gx = key.x + dx;
            let gz = key.z + dz;
            let s = seed(gx, gz);
            let cx = f64::from(gx) * spacing + (s - 0.5) * spacing * 0.12;
            let cz = f64::from(gz) * spacing + (seed(gz, gx + 13) - 0.5) * spacing * 0.12;
            let level = if river > 0. {env.water([cx, -cz])?} else {None};
            let wet = if river == 0. { 0. } else if level.is_some() {
                river
            } else {
                let mut wet = 0.;
                for [x, z] in [[-reach, 0.], [reach, 0.], [0., -reach], [0., reach]] {
                    wet += f64::from(env.water([cx + x, -(cz + z)])?.is_some());
                }
                wet * (river * 0.15)
            };
            let hx = (reach.min(2f64.max(width * (0.45 + s * 0.1)))) * (1. - wet) + (spacing * 0.56) * wet;
            let hz = (reach.min(2f64.max(length * (0.55 - s * 0.1)))) * (1. - wet) + (spacing * 0.56) * wet;
            let hy = (high-low).max(0.1) * 0.5;
            let (g, sx, sz) = if let Some(g) = level {
                (g, 0., 0.)
            } else {
                let g = env.terrain([cx, -cz])?;
                let sx = ((env.terrain([cx + hx, -cz])? - env.terrain([cx - hx, -cz])?)
                    / (2. * hx))
                    .clamp(-0.5, 0.5);
                let sz = ((env.terrain([cx, -(cz + hz)])? - env.terrain([cx, -(cz - hz)])?)
                    / (2. * hz))
                    .clamp(-0.5, 0.5);
                (g, sx, sz)
            };
            ensure!(
                [g, sx, sz].into_iter().all(f64::is_finite),
                "local mist authentic finite support"
            );
            let cy = g + low + hy;
            let half = hy + sx.abs() * hx + sz.abs() * hz;
            for c in cube::CORNERS {
                let v = Vertex {
                    position: [
                        (cx + c[0] * hx) as f32,
                        (cy + c[1] * half) as f32,
                        (cz + c[2] * hz) as f32,
                    ],
                    centre: [cx as f32, cy as f32, cz as f32],
                    half: [hx as f32, half as f32, hz as f32],
                    slope: [sx as f32, sz as f32, hy as f32],
                    water: wet as f32,
                };
                ensure!(
                    bytemuck::cast_slice::<Vertex, f32>(std::slice::from_ref(&v))
                        .iter()
                        .all(|v| v.is_finite()),
                    "local mist f32 representability"
                );
                out.push(v);
            }
        }
    }
    ensure!(
        out.len() == key.count() * 24,
        "complete Source local mist bank"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Ground {
        bounds: [[f64; 2]; 2],
        queries: usize,
        fail: bool,
    }
    impl Environment for Ground {
        fn terrain(&mut self, p: [f64; 2]) -> Result<f64> {
            self.check(p)?;
            Ok(17. + p[0] * 0.1 + p[1] * 0.2)
        }
        fn water(&mut self, p: [f64; 2]) -> Result<Option<f64>> {
            self.check(p)?;
            Ok((p[0] < -3800.).then_some(13.))
        }
    }
    impl Ground {
        fn check(&mut self, p: [f64; 2]) -> Result<()> {
            self.queries += 1;
            ensure!(!self.fail, "unavailable actual terrain");
            ensure!(
                (0..2).all(|a| p[a] >= self.bounds[0][a] && p[a] <= self.bounds[1][a]),
                "Source query escaped admitted bounds"
            );
            Ok(())
        }
    }
    #[test]
    fn ordinary_theatre_bank_water_slope_and_missing_candidate_are_bounded() {
        let key = Key::from_source([-3752.37, -2405.26], 118.84655965406878).unwrap();
        assert_eq!((key.x, key.z, key.rings, key.count()), (-59, -38, 3, 49));
        let mut env = Ground {
            bounds: key.query_bounds(),
            queries: 0,
            fail: false,
        };
        let mut current = vertices().unwrap();
        prepare(key, &mut env, &mut current).unwrap();
        let before = bytemuck::cast_slice::<Vertex, u8>(&current).to_vec();
        assert_eq!(current.len(), 49 * 24);
        assert!(env.queries <= 49 * 10);
        let water = current
            .as_chunks::<24>().0.iter()
            .filter(|b| b[0].water == 1.)
            .count();
        assert!(water > 0 && water < 49);
        for b in current.as_chunks::<24>().0.iter() {
            let v = b[0];
            if v.water == 1. {
                assert_eq!(v.slope, [0., 0., 1.025]);
                assert_eq!(v.centre[1], 14.175);
            } else {
                assert!((v.slope[0] - 0.1).abs() < 0.00001 && (v.slope[1] + 0.2).abs() < 0.00001);
            }
        }
        let mut candidate = vertices().unwrap();
        env.fail = true;
        assert!(prepare(key, &mut env, &mut candidate).is_err());
        assert_eq!(before, bytemuck::cast_slice::<Vertex, u8>(&current));
    }
    #[test]
    fn maximum_banks_exact_indices_noise_and_source_rounding() {
        assert_eq!(
            Key::from_source([-32., 32.], 1.).unwrap(),
            Key {
                x: 0,
                z: 1,
                rings: 2
            }
        );
        let key = Key::from_source([0., 0.], 1e9).unwrap();
        assert_eq!(key.count(), 169);
        let mut env = Ground {
            bounds: key.query_bounds(),
            queries: 0,
            fail: false,
        };
        let mut v = vertices().unwrap();
        prepare(key, &mut env, &mut v).unwrap();
        assert_eq!(v.len(), VERTICES);
        assert_eq!(v.capacity(), VERTICES);
        let i = indices().unwrap();
        assert_eq!(i.len(), INDICES);
        assert_eq!(i.iter().copied().max(), Some(4055));
        assert!(i.iter().all(|i| usize::from(*i) < v.len()));
        let n = noise().unwrap();
        assert_eq!((n.len(), n.capacity()), (32768, 32768));
        assert_eq!(&n[..8], &[35, 221, 30, 127, 219, 225, 61, 38]);
    }
}
