//! Source loading CSS expressed as an affine sRGB transform. Interpolate
//! the displayed transform itself on retarget, including interrupted fades.
//! A fixed number of coefficients covers arbitrarily many button presses.
use super::ease;
use glam::Vec3;
#[derive(Clone, Copy, Debug, PartialEq, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub(crate) struct Look {
    pub matrix: [[f32; 4]; 3],
    pub disc: [f32; 4],
    // cloudy, rain, storm, mist, snow, normal sun blend, flash, reserved
    pub effects: [f32; 8],
}
fn grey(c: Vec3) -> Vec3 {
    Vec3::splat(c.dot(Vec3::new(0.213, 0.715, 0.072)))
}
fn sat(c: Vec3, s: f32) -> Vec3 {
    grey(c).lerp(c, s)
}
fn hue(c: Vec3, deg: f32) -> Vec3 {
    let (sin, cos) = deg.to_radians().sin_cos();
    let y = grey(c);
    y + (c - y) * cos
        + Vec3::new(
            c.dot(Vec3::new(-0.213, -0.715, 0.928)),
            c.dot(Vec3::new(0.143, 0.14, -0.283)),
            c.dot(Vec3::new(-0.787, 0.715, 0.072)),
        ) * sin
}
fn sepia(c: Vec3, t: f32) -> Vec3 {
    c.lerp(
        Vec3::new(
            c.dot(Vec3::new(0.393, 0.769, 0.189)),
            c.dot(Vec3::new(0.349, 0.686, 0.168)),
            c.dot(Vec3::new(0.272, 0.534, 0.131)),
        ),
        t,
    )
}
impl Look {
    pub fn new(mode: u32) -> Self {
        let light = mode % 4;
        let kind = mode / 16 - 1;
        let season = mode / 4 % 4;
        let filter = |c: Vec3| {
            let c = match light {
                0 => sat(hue(c, 16.), 0.85) * 1.3,
                1 => sat(sepia(c, 0.45), 0.7) * 1.55,
                3 => hue(c * 0.45, -10.),
                _ => c,
            };
            let c = match kind {
                1 => sat(c, 0.45) * 0.85,
                2 => sat(c, 0.5) * 0.75,
                3 => sat(c, 0.45) * 0.6,
                4 => (sat(c, 0.4) * 0.7 + Vec3::splat(0.15)) * 1.15,
                5 => (sat(c, 0.3) * 0.85 + Vec3::splat(0.075)) * 1.2,
                _ => c,
            };
            match season {
                0 => sat(hue(c, 12.), 0.85) * 1.08,
                2 => sat(sepia(c, 0.3), 0.85),
                3 => sat(c, 0.3) * 0.85,
                _ => c,
            }
        };
        let bias = filter(Vec3::ZERO);
        let [r, g, b] = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| filter(v) - bias);
        let matrix = std::array::from_fn(|i| [r[i], g[i], b[i], bias[i]]);
        let [x, y, size] = [
            [0.30, 0.07, 0.15],
            [0.16, 0.03, 0.12],
            [0.09, 0.05, 0.19],
            [0.12, 0.06, 0.09],
        ][light as usize];
        let normal = matches!(light, 0 | 3);
        let alpha = match kind {
            0 if normal => 0.92,
            0 => 1.,
            4 => 0.45,
            _ => 0.,
        };
        let mut effects = [0.; 8];
        if kind != 0 {
            effects[kind as usize - 1] = 1.;
        }
        effects[5] = if normal { 1. } else { 0. };
        Self {
            matrix,
            disc: [x, y, size, alpha],
            effects,
        }
    }
    pub fn blend(self, to: Self, t: f32) -> Self {
        if t >= 1. {
            return to;
        }
        if t <= 0. {
            return self;
        }
        let mut out = self;
        let a: &mut [f32; 24] = bytemuck::cast_mut(&mut out);
        let b: &[f32; 24] = bytemuck::cast_ref(&to);
        for (x, y) in a.iter_mut().zip(b) {
            *x += (*y - *x) * t;
        }
        out
    }
}
pub(super) fn flash(age: f32) -> f32 {
    if age < 1. {
        return 0.;
    }
    let phase = (age - 1.).rem_euclid(5.) * 20. - 90.;
    if !(0.0..4.).contains(&phase) {
        return 0.;
    }
    let levels = [0., 0.5, 0.1, 0.35, 0.];
    let i = phase as usize;
    levels[i] + (levels[i + 1] - levels[i]) * ease(phase.fract(), [0.25, 0.1, 0.25, 1.])
}
