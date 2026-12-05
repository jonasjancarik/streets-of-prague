//! The pure Source arithmetic of the relief bake (std only, so the lane's CPU
//! carrier includes this very file): shading.ts LATTICE/vnoise/fbm/broad,
//! tiles.ts's hill-shade light and rounding, three.js toHalfFloat.

/// shading.ts LATTICE: 256 x 256 Park-Miller bytes from seed 7.
pub fn lattice() -> Vec<u8> {
    let mut cells = Vec::with_capacity(256 * 256);
    let mut s: u64 = 7;
    for _ in 0..256 * 256 {
        s = s * 16807 % 2147483647;
        cells.push(((s >> 7) & 255) as u8);
    }
    cells
}
/// shading.ts vnoise/fbm/broad, in double as the JavaScript runs them.
pub struct Broad(pub Vec<u8>);
impl Broad {
    pub fn vnoise(&self, x: f64, y: f64) -> f64 {
        let i = x.floor();
        let j = y.floor();
        let fx = x - i;
        let fy = y - j;
        let ux = fx * fx * (3. - 2. * fx);
        let uy = fy * fy * (3. - 2. * fy);
        let i0 = i.rem_euclid(256.) as usize;
        let j0 = j.rem_euclid(256.) as usize;
        let i1 = (i0 + 1) % 256;
        let j1 = (j0 + 1) % 256;
        let v = |a: usize, b: usize| f64::from(self.0[b * 256 + a]) / 255.;
        (v(i0, j0) * (1. - ux) + v(i1, j0) * ux) * (1. - uy)
            + (v(i0, j1) * (1. - ux) + v(i1, j1) * ux) * uy
    }
    pub fn fbm(&self, mut x: f64, mut y: f64) -> f64 {
        let mut s = 0.;
        let mut a = 0.5;
        for _ in 0..4 {
            s += a * self.vnoise(x, y);
            x = x * 2.03 + 11.7;
            y = y * 2.03 + 11.7;
            a *= 0.5;
        }
        s
    }
    /// The ground's broadest variation: 0.93 + 0.14 fbm(0.004 p).
    pub fn at(&self, x: f64, y: f64) -> f64 {
        0.93 + 0.14 * self.fbm(x * 0.004, y * 0.004)
    }
}
/// three.js DataUtils.toHalfFloat: clamp, Float32 store, then the base/shift
/// tables (mantissa truncated, not rounded).
pub fn three_half(val: f64) -> u16 {
    let f = (val.clamp(-65504., 65504.) as f32).to_bits();
    let i = (f >> 23) & 0x1ff;
    let e = (i & 0xff) as i32 - 127;
    let sign = if i & 0x100 != 0 { 0x8000 } else { 0 };
    let (base, shift) = if e < -27 {
        (0, 24)
    } else if e < -14 {
        (0x0400 >> (-e - 14), (-e - 1) as u32)
    } else if e <= 15 {
        (((e + 15) << 10) as u32, 13)
    } else if e < 128 {
        (0x7c00, 24)
    } else {
        (0x7c00, 13)
    };
    ((base | sign) + ((f & 0x007f_ffff) >> shift)) as u16
}
/// Nearest f16 of an exact unorm byte (what an R8 texture reads), for the sky
/// layer kept in the same R16F array as the relief.
pub fn unorm_half(t: u8) -> u16 {
    if t == 0 {
        return 0;
    }
    let bits = ((f64::from(t) / 255.) as f32).to_bits();
    let e = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x007f_ffff;
    let mut half = ((e as u32) << 10) | (mantissa >> 13);
    let rest = mantissa & 0x1fff;
    if rest > 0x1000 || (rest == 0x1000 && half & 1 == 1) {
        half += 1;
    }
    half as u16
}
/// f16 bits to f32 (normal and subnormal).
pub fn half_value(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1. } else { 1. };
    let e = i32::from((h >> 10) & 0x1f);
    let m = f32::from(h & 0x3ff);
    sign * match e {
        0 => m * 2f32.powi(-24),
        31 => {
            if m == 0. {
                f32::INFINITY
            } else {
                f32::NAN
            }
        }
        _ => (1. + m / 1024.) * 2f32.powi(e - 15),
    }
}
/// tiles.ts: the light the hill shading takes, [-110, 80, 190] normalised.
pub fn light() -> [f64; 3] {
    let l = [-110f64, 80., 190.];
    let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
    [l[0] / n, l[1] / n, l[2] / n]
}
/// One texel's shade from its slope, rounded as Source to 1/127.5 steps:
/// Math.round(128 * clamp(1 + 1.1 (lit - 1), .55, 1.35)) / 127.5.
pub fn shade(dx: f64, dy: f64, l: [f64; 3]) -> f64 {
    let nl = hypot(&[dx, dy, 1.]);
    let lit = (-dx * l[0] - dy * l[1] + l[2]) / nl / l[2];
    (128. * (1. + 1.1 * (lit - 1.)).clamp(0.55, 1.35) + 0.5).floor() / 127.5
}
/// V8's Math.hypot (builtins math.tq): scaled by the largest magnitude, the
/// squares summed with Kahan compensation.
pub fn hypot(v: &[f64]) -> f64 {
    let mut max = 0f64;
    for &x in v {
        if x.is_infinite() {
            return f64::INFINITY;
        }
        if x.is_nan() {
            return f64::NAN;
        }
        max = max.max(x.abs());
    }
    if max == 0. {
        return 0.;
    }
    let (mut sum, mut compensation) = (0f64, 0f64);
    for &x in v {
        let n = x.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}
/// tiles.ts relief's `slope`: centred, one-sided where a side is missing (NaN).
pub fn slope(a: f64, c: f64, b: f64, step: f64) -> f64 {
    if a.is_nan() {
        if b.is_nan() { 0. } else { (b - c) / step }
    } else if b.is_nan() {
        (c - a) / step
    } else {
        (b - a) / (2. * step)
    }
}
