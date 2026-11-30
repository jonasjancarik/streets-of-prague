// Derived Three.js r187 scalar matrix/vector arithmetic, MIT copyright 2010-2026
// Three.js Authors. Complete notice: rust/third_party/three/LICENSE.
pub(super) type Matrix = [f64; 16];
pub(super) fn rounded(p: [f64; 3]) -> [f64; 3] {
    p.map(|n| n as f32 as f64)
}
pub(super) fn length(p: [f64; 3]) -> f64 {
    (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
}
pub(super) fn normalize(p: [f64; 3]) -> [f64; 3] {
    let l = length(p);
    let s = 1.0 / if l == 0.0 || l.is_nan() { 1.0 } else { l };
    p.map(|n| n * s)
}
pub(super) fn translation(x: f64, y: f64, z: f64) -> Matrix {
    [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.]
}
pub(super) fn placed(x: f64, y: f64, z: f64, angle: f64) -> Matrix {
    let c = angle.cos();
    let s = angle.sin();
    [
        c,
        0.,
        -s,
        0.,
        0.,
        1.,
        0.,
        0.,
        s,
        0.,
        c,
        0.,
        x,
        z - 0.02,
        -y,
        1.,
    ]
}
pub(super) fn point(p: [f64; 3], e: &Matrix) -> [f64; 3] {
    let [x, y, z] = p;
    let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
    [
        (e[0] * x + e[4] * y + e[8] * z + e[12]) * w,
        (e[1] * x + e[5] * y + e[9] * z + e[13]) * w,
        (e[2] * x + e[6] * y + e[10] * z + e[14]) * w,
    ]
}
pub(super) fn normal_matrix(m: &Matrix) -> [f64; 9] {
    let (n11, n21, n31, n12, n22, n32, n13, n23, n33) =
        (m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]);
    let t11 = n33 * n22 - n32 * n23;
    let t12 = n32 * n13 - n33 * n12;
    let t13 = n23 * n12 - n22 * n13;
    let det = n11 * t11 + n21 * t12 + n31 * t13;
    if det == 0.0 {
        return [0.; 9];
    }
    let d = 1.0 / det;
    [
        t11 * d,
        t12 * d,
        t13 * d,
        (n31 * n23 - n33 * n21) * d,
        (n33 * n11 - n31 * n13) * d,
        (n21 * n13 - n23 * n11) * d,
        (n32 * n21 - n31 * n22) * d,
        (n31 * n12 - n32 * n11) * d,
        (n22 * n11 - n21 * n12) * d,
    ]
}
pub(super) fn normal(p: [f64; 3], m: &[f64; 9]) -> [f64; 3] {
    let [x, y, z] = p;
    normalize([
        m[0] * x + m[3] * y + m[6] * z,
        m[1] * x + m[4] * y + m[7] * z,
        m[2] * x + m[5] * y + m[8] * z,
    ])
}
pub(super) fn rotation_to(delta: [f64; 3]) -> Matrix {
    let t = normalize(delta);
    let mut r = 0.0 * t[0] + t[1] + 0.0 * t[2] + 1.0;
    let mut q = if r < 1e-8 {
        r = 0.0;
        [0., -0., 1., r]
    } else {
        [
            1.0 * t[2] - 0.0 * t[1],
            0.0 * t[0] - 0.0 * t[2],
            0.0 * t[1] - 1.0 * t[0],
            r,
        ]
    };
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l == 0.0 {
        q = [0., 0., 0., 1.]
    } else {
        let inv = 1.0 / l;
        q = q.map(|n| n * inv)
    }
    let [x, y, z, w] = q;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz, yy, yz, zz, wx, wy, wz) = (
        x * x2,
        x * y2,
        x * z2,
        y * y2,
        y * z2,
        z * z2,
        w * x2,
        w * y2,
        w * z2,
    );
    [
        1.0 - (yy + zz),
        xy + wz,
        xz - wy,
        0.,
        xy - wz,
        1.0 - (xx + zz),
        yz + wx,
        0.,
        xz + wy,
        yz - wx,
        1.0 - (xx + yy),
        0.,
        0.,
        0.,
        0.,
        1.,
    ]
}
pub(super) fn linear(hex: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| {
        let c = ((hex >> shift) & 255) as f64 / 255.0;
        if c < 0.04045 {
            c * 0.0773993808
        } else {
            (c * 0.9478672986 + 0.0521327014).powf(2.4)
        }
    })
}
