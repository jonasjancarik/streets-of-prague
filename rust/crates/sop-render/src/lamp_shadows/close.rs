//! Source CLOSE: three stable, fading actual lamp rows and their fitted cameras.
//! This is fixed presentation state, never an actor or a simulation clock.
use crate::street_lamps::Pool;
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3};
pub const COUNT: usize = 3;
pub const SIZE: u32 = 2048;
pub const ATLAS_BYTES: u64 = COUNT as u64 * SIZE as u64 * SIZE as u64 * 4;
/// The shader binds one D2 depth atlas, not a three-layer array.
pub const DISABLED_BYTES:u64=4;
pub const fn extent(full:bool)->wgpu::Extent3d{wgpu::Extent3d{width:if full{SIZE*COUNT as u32}else{1},height:if full{SIZE}else{1},depth_or_array_layers:1}}
pub const fn texture_bytes(full:bool)->u64{if full{ATLAS_BYTES}else{DISABLED_BYTES}}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Slot {
    pub matrix: [[f32; 4]; 4],
    pub pool: [f32; 4],
    pub dir: [f32; 4],
    pub colour: [f32; 4],
    pub head: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<Slot>() == 128);
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub row: u32,
    pub ordinal: u32,
    pub point: [f64; 2],
    pub radius: f64,
    pub intensity: f64,
    pub pool: Pool,
}
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    row: Option<u32>,
    weight: f64,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Close {
    held: [Held; COUNT],
    previous_ms: Option<f64>,
}
impl Close {
    pub fn slots(&self) -> [(Option<u32>, f64); 3] {
        self.held.map(|h| (h.row, h.weight))
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    /// Strict brightness insertion and stable slot retention match chooseClose.
    pub fn select(
        &mut self,
        now_ms: f64,
        roi: Option<[f64; 2]>,
        candidates: impl Iterator<Item = Candidate>,
    ) -> Result<[Option<(Candidate, f64)>; COUNT]> {
        ensure!(now_ms.is_finite(), "Source CLOSE existing wall time");
        let dt = self
            .previous_ms
            .map_or(0., |old| ((now_ms - old) / 1000.).clamp(0., 0.1));
        self.previous_ms = Some(now_ms);
        let mut want: [Option<(Candidate, f64)>; COUNT] = [None; COUNT];
        let mut current: [Option<Candidate>; COUNT] = [None; COUNT];
        for c in candidates {
            ensure!(
                c.point
                    .into_iter()
                    .chain([c.radius, c.intensity])
                    .all(f64::is_finite)
                    && c.radius > 0.
                    && c.intensity >= 0.,
                "Source CLOSE actual row inputs"
            );
            for (i, h) in self.held.iter().enumerate() {
                if h.row == Some(c.row) {
                    current[i] = Some(c);
                }
            }
            let Some(roi) = roi else {
                continue;
            };
            let d = (c.point[0] - roi[0]).hypot(c.point[1] - roi[1]);
            let radius = c.radius; // caller supplies genuine KINDS.r * POOL.along
            if d > 30. || d > radius {
                continue;
            }
            let lit = -c.intensity * (1. - (d / radius).powi(2)).powi(2);
            let at = want
                .iter()
                .position(|v| v.is_none_or(|v| v.1 > lit))
                .unwrap_or(COUNT);
            if at < COUNT {
                for j in (at + 1..COUNT).rev() {
                    want[j] = want[j - 1];
                }
                want[at] = Some((c, lit));
            }
        }
        for (i, h) in self.held.iter_mut().enumerate() {
            if let Some(row) = h.row {
                h.weight = if want.iter().flatten().any(|(c, _)| c.row == row) {
                    (h.weight + dt / 0.5).min(1.)
                } else {
                    h.weight - dt / 0.5
                };
                if h.weight <= 0. || current[i].is_none() {
                    *h = Held::default();
                    current[i] = None;
                }
            }
        }
        for (c, _) in want.into_iter().flatten() {
            if self.held.iter().any(|h| h.row == Some(c.row)) {
                continue;
            }
            if let Some(i) = self.held.iter().position(|h| h.row.is_none()) {
                self.held[i] = Held {
                    row: Some(c.row),
                    weight: 0.,
                };
                current[i] = Some(c);
            }
        }
        Ok(std::array::from_fn(|i| {
            current[i].map(|c| (c, self.held[i].weight))
        }))
    }
}
/// Same eight-point, two-height Source circle, Source near/far/up policy;
/// WGPU projection uses its genuine [0,1] depth range.
pub fn aim(c: Candidate, weight: f64, roi: [f64; 2], ground: f64) -> Result<Slot> {
    let p = c.pool;
    ensure!(
        roi.into_iter().chain([ground, weight]).all(f64::is_finite)
            && (0. ..=1.).contains(&weight)
            && p.colour[3] >= 3.
            && p.shape[2] > 0.
            && p.shape[3] > 0.,
        "Source CLOSE complete authored pool/ground"
    );
    let eye = DVec3::new(
        f64::from(p.at[0]),
        f64::from(p.at[2]) + f64::from(p.colour[3]),
        f64::from(p.at[1]),
    );
    let target = DVec3::new(roi[0], ground, -roi[1]);
    let look = (target - eye).normalize();
    let mut widest: f64 = 0.;
    for k in 0..8 {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
        for up in [0., 2.2] {
            let point = DVec3::new(roi[0] + a.cos() * 8., ground + up, -(roi[1] + a.sin() * 8.));
            widest = widest.max((point - eye).normalize().dot(look).min(1.).acos());
        }
    }
    let fov = (2. * widest * 1.04).min(150f64.to_radians());
    let far = eye.distance(target) + 12.;
    let up = if look.y.abs() > 0.7 {
        -DVec3::Z
    } else {
        DVec3::Y
    };
    let matrix = (DMat4::perspective_rh(fov, 1., 0.2, far) * DMat4::look_at_rh(eye, target, up))
        .as_mat4()
        .to_cols_array_2d();
    let out = Slot {
        matrix,
        pool: [p.at[0], p.at[1], p.shape[2], p.shape[3]],
        dir: [
            p.shape[0],
            p.shape[1],
            (p.shape[2] * p.shape[3]).sqrt() / (p.colour[3] * 0.6),
            weight as f32,
        ],
        colour: [p.colour[0], p.colour[1], p.colour[2], 0.],
        head: [
            eye.x as f32,
            eye.y as f32,
            eye.z as f32,
            (2. * (fov * 0.5).tan() / f64::from(SIZE)) as f32,
        ],
    };
    ensure!(
        bytemuck::cast_slice::<Slot, f32>(std::slice::from_ref(&out))
            .iter()
            .all(|v| v.is_finite()),
        "Source CLOSE fitted finite camera"
    );
    Ok(out)
}
