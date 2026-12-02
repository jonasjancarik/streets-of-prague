//! Source map/railings.ts true six-sided tubes, eight-sided bollards and sagging links.
use super::{Geometry, Kind};
use anyhow::Result;
use glam::DVec3;
fn vert(
    out: &mut Geometry,
    kind: Kind,
    p: DVec3,
    n: DVec3,
    u: f64,
    v: f64,
    cancel: &dyn Fn() -> bool,
) -> Result<()> {
    out.emit(kind, [p.x, p.z, -p.y], [n.x, n.z, -n.y], [u, v], cancel)
}
#[allow(clippy::too_many_arguments)]
fn tube(
    out: &mut Geometry,
    kind: Kind,
    a: DVec3,
    b: DVec3,
    r: [f64; 2],
    sides: usize,
    u: [f64; 2],
    v: f64,
    cancel: &dyn Fn() -> bool,
) -> Result<()> {
    let d = b - a;
    let len = d.length();
    let d = d / if len == 0. { 1. } else { len };
    let axis = if d.z.abs() > 0.9 { DVec3::X } else { DVec3::Z };
    let e1 = d.cross(axis);
    let len = e1.length();
    let e1 = e1 / if len == 0. { 1. } else { len };
    let e2 = d.cross(e1);
    for k in 0..sides {
        let dir = |k: usize| {
            let t = k as f64 / sides as f64 * std::f64::consts::TAU;
            e1 * t.cos() + e2 * t.sin()
        };
        let n0 = dir(k);
        let n1 = dir(k + 1);
        let a0 = a + n0 * r[0];
        let a1 = a + n1 * r[0];
        let b0 = b + n0 * r[1];
        let b1 = b + n1 * r[1];
        for (p, n, u) in [
            (a0, n0, u[0]),
            (a1, n1, u[0]),
            (b1, n1, u[1]),
            (a0, n0, u[0]),
            (b1, n1, u[1]),
            (b0, n0, u[1]),
        ] {
            vert(out, kind, p, n, u, v, cancel)?;
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn cone(
    out: &mut Geometry,
    kind: Kind,
    a: DVec3,
    r: f64,
    apex: f64,
    sides: usize,
    v: f64,
    flat: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<()> {
    let h = apex - a.z;
    for k in 0..sides {
        let t0 = k as f64 / sides as f64 * std::f64::consts::TAU;
        let t1 = (k + 1) as f64 / sides as f64 * std::f64::consts::TAU;
        let n = |t: f64| {
            if flat {
                DVec3::Z
            } else {
                let l = h.hypot(r);
                DVec3::new(t.cos() * h / l, t.sin() * h / l, r / l)
            }
        };
        vert(
            out,
            kind,
            DVec3::new(a.x + t0.cos() * r, a.y + t0.sin() * r, a.z),
            n(t0),
            0.5,
            v,
            cancel,
        )?;
        vert(
            out,
            kind,
            DVec3::new(a.x + t1.cos() * r, a.y + t1.sin() * r, a.z),
            n(t1),
            0.5,
            v,
            cancel,
        )?;
        vert(
            out,
            kind,
            DVec3::new(a.x, a.y, apex),
            DVec3::Z,
            0.5,
            v,
            cancel,
        )?;
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    out: &mut Geometry,
    kind: Kind,
    a: [f64; 2],
    b: [f64; 2],
    za: f64,
    zb: f64,
    h: f64,
    look: f64,
    along: f64,
    cancel: &dyn Fn() -> bool,
) -> Result<()> {
    if kind == Kind::Railing {
        let v = (if look == 1. { 1. } else { 0. } + 0.5) / 4.;
        for (x, y, z) in [(a[0], a[1], za), (b[0], b[1], zb)] {
            tube(
                out,
                kind,
                DVec3::new(x, y, z - 0.05),
                DVec3::new(x, y, z + h + 0.02),
                [0.03; 2],
                6,
                [0.75; 2],
                v,
                cancel,
            )?;
            cone(
                out,
                kind,
                DVec3::new(x, y, z + h + 0.02),
                0.03,
                z + h + 0.025,
                6,
                v,
                true,
                cancel,
            )?;
        }
        tube(
            out,
            kind,
            DVec3::new(a[0], a[1], za + h - 0.01),
            DVec3::new(b[0], b[1], zb + h - 0.01),
            [0.03; 2],
            6,
            [0.75, 1.75],
            v,
            cancel,
        )?;
        tube(
            out,
            kind,
            DVec3::new(a[0], a[1], za + h * 0.45),
            DVec3::new(b[0], b[1], zb + h * 0.45),
            [0.024; 2],
            6,
            [0.75, 1.75],
            v,
            cancel,
        )?;
        return Ok(());
    }
    let iron = 2.5 / 4.;
    let links = 3.5 / 4.;
    for (x, y, z) in [(a[0], a[1], za), (b[0], b[1], zb)] {
        tube(
            out,
            kind,
            DVec3::new(x, y, z - 0.05),
            DVec3::new(x, y, z + 0.6),
            [0.075, 0.058],
            8,
            [0., 0.6],
            iron,
            cancel,
        )?;
        tube(
            out,
            kind,
            DVec3::new(x, y, z + 0.6),
            DVec3::new(x, y, z + 0.645),
            [0.072; 2],
            8,
            [0.6, 0.65],
            iron,
            cancel,
        )?;
        tube(
            out,
            kind,
            DVec3::new(x, y, z + 0.645),
            DVec3::new(x, y, z + 0.705),
            [0.064, 0.05],
            8,
            [0.65, 0.7],
            iron,
            cancel,
        )?;
        cone(
            out,
            kind,
            DVec3::new(x, y, z + 0.705),
            0.05,
            z + 0.76,
            8,
            iron,
            false,
            cancel,
        )?;
    }
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let denom = if len == 0. { 1. } else { len };
    let dx = (b[0] - a[0]) / denom;
    let dy = (b[1] - a[1]) / denom;
    let sag = 0.16f64.min(0.055 * len);
    let p = |t: f64| {
        DVec3::new(
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            za + (zb - za) * t + 0.56 - sag * 4. * t * (1. - t),
        )
    };
    for k in 0..8 {
        let t0 = k as f64 / 8.;
        let t1 = (k + 1) as f64 / 8.;
        let a = p(t0);
        let b = p(t1);
        let ua = (along + len * t0) / 0.12;
        let ub = (along + len * t1) / 0.12;
        for (off, n, shift) in [
            (DVec3::new(0., 0., 0.02), DVec3::new(dy, -dx, 0.), 0.),
            (DVec3::new(-dy * 0.02, dx * 0.02, 0.), DVec3::Z, 0.5),
        ] {
            let (a0, a1, b0, b1) = (a - off, a + off, b - off, b + off);
            let lo = links - 0.5 / 4. * 0.9;
            let hi = links + 0.5 / 4. * 0.9;
            for (p, u, v) in [
                (a0, ua + shift, lo),
                (b0, ub + shift, lo),
                (b1, ub + shift, hi),
                (a0, ua + shift, lo),
                (b1, ub + shift, hi),
                (a1, ua + shift, hi),
            ] {
                vert(out, kind, p, n, u, v, cancel)?;
            }
        }
    }
    Ok(())
}
