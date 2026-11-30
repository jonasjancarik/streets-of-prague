//! Source Three vector/quaternion conventions, including nonunit imported keys.
use glam::{DMat4, DQuat, DVec3};
pub(super) fn unit(v: DVec3) -> DVec3 {
    let length = v.length();
    v / if length == 0. { 1. } else { length }
}
pub(super) fn conjugate(q: DQuat) -> DQuat {
    DQuat::from_xyzw(-q.x, -q.y, -q.z, q.w)
}
pub(super) fn normalized(q: DQuat) -> DQuat {
    let length = q.length();
    if length == 0. {
        DQuat::IDENTITY
    } else {
        DQuat::from_array(q.to_array().map(|v| v / length))
    }
}
pub(super) fn rotate(q: DQuat, v: DVec3) -> DVec3 {
    let xyz = DVec3::new(q.x, q.y, q.z);
    let t = 2. * xyz.cross(v);
    v + q.w * t + xyz.cross(t)
}
pub(super) fn from_unit(from: DVec3, to: DVec3) -> DQuat {
    let r = from.dot(to) + 1.;
    let q = if r < 1e-8 {
        if from.x.abs() > from.z.abs() {
            DQuat::from_xyzw(-from.y, from.x, 0., 0.)
        } else {
            DQuat::from_xyzw(0., -from.z, from.y, 0.)
        }
    } else {
        let c = from.cross(to);
        DQuat::from_xyzw(c.x, c.y, c.z, r)
    };
    normalized(q)
}
/// Three Matrix4.decompose's column normalization and branch order. The
/// resulting rotation is intentionally not normalized again under shear.
pub(super) fn decompose(m: DMat4) -> (DVec3, DQuat, DVec3) {
    let position = m.w_axis.truncate();
    let determinant = m.determinant();
    if determinant == 0. {
        return (position, DQuat::IDENTITY, DVec3::ONE);
    }
    let mut sx = m.x_axis.truncate().length();
    let sy = m.y_axis.truncate().length();
    let sz = m.z_axis.truncate().length();
    if determinant < 0. {
        sx = -sx;
    }
    let x = m.x_axis.truncate() / sx;
    let y = m.y_axis.truncate() / sy;
    let z = m.z_axis.truncate() / sz;
    let (m11, m12, m13, m21, m22, m23, m31, m32, m33) =
        (x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z);
    let trace = m11 + m22 + m33;
    let q = if trace > 0. {
        let s = 0.5 / (trace + 1.).sqrt();
        DQuat::from_xyzw((m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s)
    } else if m11 > m22 && m11 > m33 {
        let s = 2. * (1. + m11 - m22 - m33).sqrt();
        DQuat::from_xyzw(0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s)
    } else if m22 > m33 {
        let s = 2. * (1. + m22 - m11 - m33).sqrt();
        DQuat::from_xyzw((m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s)
    } else {
        let s = 2. * (1. + m33 - m11 - m22).sqrt();
        DQuat::from_xyzw((m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s)
    };
    (position, q, DVec3::new(sx, sy, sz))
}
pub(super) fn smooth(value: f64, min: f64, max: f64) -> f64 {
    if value <= min {
        0.
    } else if value >= max {
        1.
    } else {
        let x = (value - min) / (max - min);
        x * x * (3. - 2. * x)
    }
}
