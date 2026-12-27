//! Small Source wall attachments. Every offered sidecar is retained for admission.
use super::*;
pub(super) struct Face {
    pub points: Vec<P>,
    pub layer: i32,
    pub kind: i32,
    pub ao: f64,
    pub paint: Option<[f64; 3]>,
    pub finish: Option<f64>,
}
impl Face {
    pub fn spans(points: &[P], [l, b, r, t]: [f64; 4]) -> bool {
        points.iter().any(|p| p.x >= l)
            && points.iter().any(|p| p.x <= r)
            && points.iter().any(|p| p.y >= b)
            && points.iter().any(|p| p.y <= t)
    }
    pub fn reaches(&self, area: [f64; 4]) -> bool {
        Self::spans(&self.points, area)
    }
}
pub(super) struct WallKit {
    pub pipe:f64,
    pub faces: Vec<Face>,
    /// Stretches of the ground floor these things take up.
    pub busy: Vec<[f64; 2]>,
    pub plates: Vec<f32>,
    pub plaques: Vec<f32>,
    pub doors: Vec<f32>,
    /// One address per door. If only one pier is clear, both numbers share its mount.
    pub opposite_doors: Vec<[f32; 3]>,
}
/// Source's two outward-lettered slates and four narrow timber feet.
pub(super) fn chalkboard(x: f64, outward: f64, paint: [f64; 3], word: i32) -> Vec<Face> {
    let mut out = Vec::new();
    let (width, height, spread) = (0.56, 0.86, 0.26);
    let (left, right) = (x - width * 0.5, x + width * 0.5);
    for side in [-1., 1.] {
        let foot = outward + side * spread * 0.5;
        let at = |along: f64, y: f64, depth: f64| {
            let mut p = P::new(along, y, depth);
            p.light = if y == 0.02 { 0. } else { 1. };
            p.word = Some(if side > 0. {
                0.1 + 0.8 * (right - along) / width
            } else {
                0.1 + 0.8 * (along - left) / width
            });
            p
        };
        let (a, b, c, d) = (
            at(left, 0.02, foot),
            at(right, 0.02, foot),
            at(right, height, outward),
            at(left, height, outward),
        );
        quad(&mut out, [a, b, c, d], 13, 1.);
        let n = out.len();
        for face in &mut out[n - 4..] {
            face.paint = Some(color(0x262b28));
            face.finish = Some(f64::from(word));
        }
        for along in [left - 0.02, right + 0.02] {
            let a = P::new(along, 0., foot);
            let b = P::new(along, height + 0.03, outward);
            let c = P::new(along, height + 0.03, outward + 0.03 * side);
            face(&mut out, vec![a, b, c], 11, 0.9);
            face(&mut out, vec![a, c, b], 11, 0.9);
            let n = out.len();
            for f in &mut out[n - 2..] {
                f.paint = Some(paint);
            }
        }
    }
    out
}
fn face(out: &mut Vec<Face>, points: Vec<P>, kind: i32, ao: f64) {
    out.push(Face {
        points,
        layer: 0,
        kind,
        ao,
        paint: None,
        finish: None,
    });
}
fn quad(out: &mut Vec<Face>, p: [P; 4], kind: i32, ao: f64) {
    for ids in [[0, 1, 2], [0, 2, 3], [0, 2, 1], [0, 3, 2]] {
        face(out, ids.map(|i| p[i]).to_vec(), kind, ao);
    }
}
fn box_faces(out: &mut Vec<Face>, a: [f64; 3], b: [f64; 3], kind: i32) {
    let [x, y, z] = a;
    let [r, t, d] = b;
    for (p, ao) in [
        (
            [
                P::new(x, y, d),
                P::new(r, y, d),
                P::new(r, t, d),
                P::new(x, t, d),
            ],
            1.,
        ),
        (
            [
                P::new(x, t, z),
                P::new(r, t, z),
                P::new(r, t, d),
                P::new(x, t, d),
            ],
            0.97,
        ),
        (
            [
                P::new(x, y, z),
                P::new(r, y, z),
                P::new(r, y, d),
                P::new(x, y, d),
            ],
            0.7,
        ),
        (
            [
                P::new(x, y, z),
                P::new(x, t, z),
                P::new(x, t, d),
                P::new(x, y, d),
            ],
            0.85,
        ),
        (
            [
                P::new(r, y, z),
                P::new(r, t, z),
                P::new(r, t, d),
                P::new(r, y, d),
            ],
            0.85,
        ),
    ] {
        quad(out, p, kind, ao);
    }
}
/// The finished render can stand several centimetres ahead of the structural wall.
/// Keep the entire door, including the dark joint, in front of that surface.
fn utility(lo: f64, hi: f64, foot: f64, proud: f64, gas: bool) -> Vec<Face> {
    let mut out = Vec::new();
    let z = proud + 0.024;
    for (x, y, r, t, back, front, kind) in [
        (lo, 0.64, hi, 0.665, 0.001, z, 15),
        (lo, 1.095, hi, 1.12, 0.001, z, 15),
        (lo, 0.665, lo + 0.025, 1.095, 0.001, z, 15),
        (hi - 0.025, 0.665, hi, 1.095, 0.001, z, 15),
        (lo + 0.025, 0.665, hi - 0.025, 1.095, 0.001, z - 0.011, 8),
        (lo + 0.031, 0.671, hi - 0.031, 1.089, z - 0.011, z - 0.004, 11),
        (hi - 0.075, 0.86, hi - 0.055, 0.90, z - 0.004, z + 0.006, 8),
        (lo + 0.018, 0.72, lo + 0.036, 0.77, z - 0.004, z + 0.006, 8),
        (lo + 0.018, 0.99, lo + 0.036, 1.04, z - 0.004, z + 0.006, 8),
    ] {
        box_faces(&mut out, [x, foot + y, back], [r, foot + t, front], kind);
    }
    for f in &mut out {
        if f.kind == 11 {
            f.paint = Some(color(if gas { 0xd6ad2b } else { 0x8d918d }));
        }
    }
    out
}
#[test]
fn utility_door_clears_the_render_and_sits_behind_the_rim() {
    for proud in [0.03, 0.088] {
        let faces = utility(0., 0.4, -0.3, proud, false);
        let depth = |kind| faces.iter().filter(|f| f.kind == kind)
            .flat_map(|f| &f.points).map(|p| p.z).reduce(f64::max).unwrap();
        assert!(proud < depth(11) && depth(11) < depth(15));
        assert!(depth(15) < depth(8));
    }
}
fn tube(out: &mut Vec<Face>, u: f64, path: &[[f64; 3]], paint: [f64; 3], strap: bool, open: bool) {
    let mut rings = Vec::new();
    for (i, &[y, z, r]) in path.iter().enumerate() {
        let before = path[i.saturating_sub(1)];
        let after = path[(i + 1).min(path.len() - 1)];
        let dy = after[0] - before[0];
        let dz = after[1] - before[1];
        let length = dy.hypot(dz).max(f64::MIN_POSITIVE);
        rings.push(std::array::from_fn::<_, 8, _>(|j| {
            let a = j as f64 * std::f64::consts::PI / 4.;
            let radial = r * a.cos();
            P::new(
                u + r * a.sin(),
                y - radial * dz / length,
                z + radial * dy / length,
            )
        }));
    }
    for i in 1..rings.len() {
        for j in 0..8 {
            if strap && (j == 3 || j == 4) {
                continue;
            }
            face(
                out,
                vec![
                    rings[i - 1][j],
                    rings[i - 1][(j + 1) % 8],
                    rings[i][(j + 1) % 8],
                    rings[i][j],
                ],
                11,
                1.,
            );
            out.last_mut().unwrap().paint = Some(paint);
        }
    }
    if open {
        let rim = rings[0];
        let [y, z, _] = path[0];
        let inner = rim.map(|p| {
            P::new(
                u + (p.x - u) * 0.73,
                y + (p.y - y) * 0.73 + 0.008,
                z + (p.z - z) * 0.73 - 0.005,
            )
        });
        for j in 0..8 {
            face(
                out,
                vec![rim[j], inner[j], inner[(j + 1) % 8], rim[(j + 1) % 8]],
                11,
                1.,
            );
            out.last_mut().unwrap().paint = Some(paint);
        }
        face(out, inner.into_iter().rev().collect(), 11, 1.);
        out.last_mut().unwrap().paint = Some(color(0x222522));
    }
}
#[allow(
    clippy::too_many_arguments,
    reason = "Source authored wall-space contract and explicit ownership inputs"
)]
pub(super) fn wall(
    w: &Wall,
    width: f64,
    bay: f64,
    bays: usize,
    ground: f64,
    storey: f64,
    style: usize,
    seed: f64,
    module: &impl Fn(usize, usize) -> usize,
) -> Result<WallKit> {
    let mut out = WallKit {
        pipe:-1.,
        faces: Vec::new(),
        busy: Vec::new(),
        plates: Vec::new(),
        plaques: Vec::new(),
        doors: Vec::new(),
        opposite_doors: Vec::new(),
    };
    let mut pipe = -1.;
    if width >= 5.5 && style != 3 && pick(seed, 0., 37.) < 0.56 {
        let offset = 0.23 + 0.16 * pick(seed, 1., 37.);
        let choices = if pick(seed, 2., 37.) < 0.5 {
            [offset, width - offset]
        } else {
            [width - offset, offset]
        };
        for u in choices {
            let mut top = 0f64;
            for t in w.input.as_chunks::<3>().0 {
                for j in 0..3 {
                    let a = t[j].facade;
                    let b = t[(j + 1) % 3].facade;
                    let dx = f64::from(b[0] - a[0]);
                    if dx.abs() < 0.001 {
                        continue;
                    }
                    let k = (u - f64::from(a[0])) / dx;
                    if (0. ..=1.).contains(&k) {
                        top = top.max(f64::from(a[1]) + k * f64::from(b[1] - a[1]));
                    }
                }
            }
            let j = bays.min((u / bay).floor() as usize + 1) - 1;
            let mut bottom = 0.;
            let mut row = 0;
            let mut clear = true;
            while bottom < top - 0.4 {
                let h = if row > 0 { storey } else { ground };
                let layer = module(j, row);
                let mw = bay.min(tables().f_street_width[layer]);
                let left = j as f64 * bay + (bay - mw) * 0.5;
                if !on_wall(w, u, (top - 0.3).min(bottom + 0.38))
                    || tables().openings[layer].iter().any(|r| {
                        u + 0.16 > left + r[0] * mw / 256. && u - 0.16 < left + r[2] * mw / 256.
                    })
                {
                    clear = false;
                    break;
                }
                bottom += h;
                row += 1;
            }
            if !clear
                || top < ground + 2.
                || top > 32.
                || !on_wall(w, u - 0.09, top - 0.35)
                || !on_wall(w, u + 0.09, top - 0.35)
            {
                continue;
            }
            let foot = w.pavement(u, width);
            pipe = u;out.pipe=u;out.busy.push([u - 0.1, u + 0.1]);
            tube(
                &mut out.faces,
                u,
                &[
                    [foot + 0.12, 0.236, 0.061],
                    [foot + 0.21, 0.183, 0.061],
                    [foot + 0.33, 0.139, 0.058],
                    [foot + 0.92, 0.139, 0.058],
                    [foot + 0.94, 0.139, 0.069],
                    [foot + 1.015, 0.139, 0.069],
                    [foot + 1.027, 0.139, 0.060],
                ],
                color(0x474845),
                false,
                true,
            );
            tube(
                &mut out.faces,
                u,
                &[
                    [foot + 1.015, 0.139, 0.053],
                    [ground - 0.29, 0.139, 0.053],
                    [ground - 0.10, 0.205, 0.053],
                    [ground + 0.18, 0.205, 0.053],
                    [ground + 0.36, 0.139, 0.053],
                    [top - 0.48, 0.139, 0.053],
                    [top - 0.25, 0.255, 0.053],
                    [top - 0.065, 0.255, 0.053],
                ],
                color(
                    [0x78817f, 0x828685, 0x647673, 0x716d64]
                        [(pick(seed, 3., 37.) * 4.).floor() as usize],
                ),
                false,
                false,
            );
            let mut y = foot + 1.65;
            while y < top - 0.65 {
                tube(
                    &mut out.faces,
                    u,
                    &[
                        [y - 0.023, 0.139, 0.061],
                        [y + 0.023, 0.139, 0.062],
                        [y + 0.030, 0.139, 0.054],
                    ],
                    color(0x595d59),
                    true,
                    false,
                );
                face(
                    &mut out.faces,
                    vec![
                        P::new(u - 0.087, y - 0.018, 0.039),
                        P::new(u + 0.087, y - 0.018, 0.039),
                        P::new(u + 0.087, y + 0.025, 0.039),
                        P::new(u - 0.087, y + 0.025, 0.039),
                    ],
                    11,
                    1.,
                );
                out.faces.last_mut().unwrap().paint = Some(color(0x595d59));
                y += 2.9;
            }
            break;
        }
    }
    let [wide, low, high] = tables().door_plates;
    let half = (high - low) * 0.5;
    let mut plated = Vec::<[f64; 3]>::new();
    for j in 0..bays {
        let layer = module(j, 0);
        if !cell::house_door(layer) || !fits(w, layer, j, 0., ground, bay) {
            continue;
        }
        let mw = bay.min(tables().f_street_width[layer]);
        let start = j as f64 * bay + (bay - mw) * 0.5;
        let Some(portal) = tables().openings[layer].iter().find(|r| {
            let b = (1. - r[3] / 512.) * ground;
            let t = (1. - r[1] / 512.) * ground;
            t - b > ground * 0.49 && b < ground * 0.22
        }) else {
            continue;
        };
        let l = start + portal[0] / 256. * mw;
        let r = start + portal[2] / 256. * mw;
        let reach = if portal[4] > 0. && style <= 1 {
            0.19
        } else if style <= 1 {
            0.086
        } else {
            0.052
        };
        let clear = |lo: f64, hi: f64, b: f64, t: f64| {
            lo >= 0.
                && hi <= width
                && (pipe < 0. || pipe < lo - 0.08 || pipe > hi + 0.08)
                && !plated.iter().any(|[a, c, _]| hi > *a - 0.05 && lo < *c + 0.05)
                && [lo, hi]
                    .into_iter()
                    .all(|x| on_wall(w, x, b) && on_wall(w, x, t))
                && [(lo / bay).floor() as i32, (hi / bay).floor() as i32]
                    .into_iter()
                    .all(|k| {
                        k == j as i32 || k < 0 || k as usize >= bays || {
                            let layer = module(k as usize, 0);
                            let kw = bay.min(tables().f_street_width[layer]);
                            let ks = f64::from(k) * bay + (bay - kw) * 0.5;
                            !tables().openings[layer].iter().any(|r| {
                                hi > ks + r[0] / 256. * kw - 0.12
                                    && lo < ks + r[2] / 256. * kw + 0.12
                                    && t > (1. - r[3] / 512.) * ground - 0.1
                                    && b < (1. - r[1] / 512.) * ground + 0.1
                            })
                        }
                    })
        };
        // Bořivojova 35 and 101 have a level pair high on the entrance piers.
        // Follow the lintel, with clearance below the first horizontal moulding.
        let foot = w.pavement((l + r) * 0.5, width);
        let head = (1. - portal[1] / 512.) * ground;
        let h = head.clamp(foot + 2.65, foot + 3.20).min(ground - 0.30 - half);
        if h < foot + 2.1 {
            continue;
        }
        let pier = |edge: f64, side: f64| {
            [0.14, 0.05].into_iter().find_map(|gap| {
                let u = edge + side * (reach + gap + wide * 0.5);
                if !clear(u - wide * 0.5, u + wide * 0.5, h - half, h + half) {
                    return None;
                }
                world_at(w, u, h).map(|p| (u, p.to_array().map(|v| v as f32)))
            })
        };
        let pair = [pier(l, -1.), pier(r, 1.)];
        let Some((_, at)) = pair[0].or(pair[1]) else { continue };
        out.doors.extend(at);
        out.opposite_doors.push(pair[1].map_or(at, |(_, p)| p));
        if let Some((u, _)) = pair[0] {
            let base = w.pavement(u, width);
            if clear(u - 0.2, u + 0.2, base + 0.64, base + 1.12) {
                let set = blocks::set_for(f64::from(w.input[0].facade[3]));
                out.busy.push([u - 0.2, u + 0.2]);
                out.faces.extend(utility(u - 0.2, u + 0.2, base, set.map_or(0.03, blocks::Set::proud), layer % 2 == 1));
            }
        }
        for (u, _) in pair.into_iter().flatten() {
            let span = [u - wide * 0.5, u + wide * 0.5];
            plated.push([span[0], span[1], h + half]);
            out.busy.push(span);
        }
    }
    let mut taken = Vec::<[f64; 4]>::new();
    let busy = &mut out.busy;
    let mut mount = |u: f64, h: f64, hw: f64, hh: f64, into: &mut Vec<f32>| {
        let l = u - hw;
        let r = u + hw;
        let b = h - hh;
        let t = h + hh;
        if (pipe >= 0. && (u - pipe).abs() < hw + 0.08)
            || taken.iter().any(|[lo, hi, low, high]| {
                r > *lo - 0.1 && l < *hi + 0.1 && t > *low - 0.1 && b < *high + 0.1
            })
            || l < 0.
            || r > width
            || t > ground - 0.30
            || plated.iter().any(|[lo, hi, top]| {
                b < *top + 0.05 && r > *lo - 0.05 && l < *hi + 0.05
            })
        {
            return false;
        }
        for j in (l / bay).floor() as usize..=bays.saturating_sub(1).min((r / bay).floor() as usize)
        {
            let layer = module(j, 0);
            let mw = bay.min(tables().f_street_width[layer]);
            let start = j as f64 * bay + (bay - mw) * 0.5;
            if tables().openings[layer].iter().any(|a| {
                r > start + a[0] / 256. * mw - 0.23
                    && l < start + a[2] / 256. * mw + 0.23
                    && t > (1. - a[3] / 512.) * ground - 0.15
                    && b < (1. - a[1] / 512.) * ground
                        + if tables().shopfronts.contains(&layer) {
                            0.36
                        } else {
                            0.24
                        }
            }) {
                return false;
            }
        }
        if ![l, r]
            .into_iter()
            .all(|x| on_wall(w, x, b) && on_wall(w, x, t))
        {
            return false;
        }
        if let Some(at) = world_at(w, u, h) {
            into.extend(at.to_array().map(|n| n as f32));
            taken.push([l, r, b, t]);
            busy.push([l, r]);
            return true;
        }
        false
    };
    if width >= 4. {
        for end in [false, true] {
            for inset in [0.58, 0.95, 1.45, 2.05, 4.5f64.min(bay)] {
                if inset >= width * 0.5 {
                    break;
                }
                if [2.75, 3.1, 2.4, 3.55].into_iter().any(|h| {
                    mount(
                        if end { width - inset } else { inset },
                        h,
                        0.44,
                        0.24,
                        &mut out.plates,
                    )
                }) {
                    break;
                }
            }
        }
    }
    for &u in &w.plaques {
        let [hw, hh] = tables().plaque;
        [0., 0.5, -0.5, 1., -1., 1.6, -1.6, 2.3, -2.3]
            .into_iter()
            .any(|du| {
                [2.7, 3., 2.4]
                    .into_iter()
                    .any(|h| mount(f64::from(u) + du, h, hw, hh, &mut out.plaques))
            });
    }
    Ok(out)
}
#[allow(
    clippy::too_many_arguments,
    reason = "Source authored wall-space contract and explicit ownership inputs"
)]
pub(super) fn bay(
    layer: usize,
    j: usize,
    row: usize,
    bay: f64,
    h: f64,
    style: usize,
    seed: f64,
    shop: bool,
    sign: bool,
    mapped: Option<(i32, i32)>,
    trade: i32,
    finish: &[[f64; 3]; 2],
) -> Result<Vec<Face>> {
    let mut out = Vec::new();
    let opening = tables().openings[layer].first();
    let mw = bay.min(tables().f_street_width[layer]);
    let start = j as f64 * bay + (bay - mw) * 0.5;
    if let Some(r) = opening.filter(|_| !cell::is_loggia(layer)) {
        let sill = (1. - r[3] / 512.) * h;
        if row == 1 && style <= 1 && layer != 113 && pick(seed, (j + 7) as f64, 33.) < 0.22 {
            let lo = start + r[0] / 256. * mw + 0.04;
            let hi = start + r[2] / 256. * mw - 0.04;
            if hi - lo > 0.5 && sill > 0.4 {
                let y = sill - 0.005;
                box_faces(&mut out, [lo, y, 0.03], [hi, y + 0.17, 0.22], -14);
                let n = (((hi - lo) / 0.12 + 0.5).floor() as usize).max(3);
                let s = seed + j as f64;
                for i in 0..n {
                    let x = lo + (i as f64 + 0.5) * (hi - lo) / n as f64;
                    let high = 0.1 + 0.07 * ((s * 7. + i as f64 * 13.) % 5.) / 4.;
                    let z = 0.09 + 0.06 * ((i as f64 * 5. + s) % 3.) / 2.;
                    box_faces(
                        &mut out,
                        [x - 0.07, y + 0.14, z - 0.06],
                        [x + 0.07, y + 0.14 + high, z + 0.06],
                        -15,
                    );
                    if (i as f64 + s) % 3. != 2. {
                        box_faces(
                            &mut out,
                            [x - 0.035, y + 0.14 + high, z - 0.035],
                            [x + 0.035, y + 0.2 + high, z + 0.035],
                            if (s + i as f64) % 4. != 0. { -16 } else { -17 },
                        );
                    }
                }
            }
        }
        if row > 0
            && layer != 113
            && pick(seed, (j + row * 41) as f64, 31.) > if style >= 2 { 0.96 } else { 0.995 }
        {
            let side = start + r[2] / 256. * mw + 0.45;
            if side + 0.35 < (j + 1) as f64 * bay {
                let y = sill + 0.9;
                for i in 0..10 {
                    let at = |i: usize| {
                        let a = i as f64 * std::f64::consts::PI / 5.;
                        P::new(
                            side + a.cos() * 0.3,
                            y + a.sin() * 0.27,
                            0.42 + a.sin() * 0.1,
                        )
                    };
                    face(
                        &mut out,
                        vec![P::new(side, y, 0.47), at(i), at(i + 1)],
                        -12,
                        1.,
                    );
                    face(
                        &mut out,
                        vec![P::new(side, y, 0.47), at(i + 1), at(i)],
                        -12,
                        0.85,
                    );
                }
                box_faces(
                    &mut out,
                    [side - 0.02, y - 0.02, 0.002],
                    [side + 0.02, y + 0.02, 0.42],
                    8,
                );
                box_faces(
                    &mut out,
                    [side - 0.012, y - 0.012, 0.47],
                    [side + 0.012, y + 0.012, 0.72],
                    8,
                );
            }
        }
    }
    if row == 0 && shop && sign && pick(seed, j as f64, 27.) < 0.3 && h > 3.3 {
        let x = j as f64 * bay + bay - 0.35;
        let y = h - 0.45;
        box_faces(
            &mut out,
            [x - 0.13, y - 0.17, 0.004],
            [x + 0.13, y + 0.17, 0.09],
            -13,
        );
        box_faces(
            &mut out,
            [x - 0.09, y + 0.06, 0.09],
            [x + 0.09, y + 0.13, 0.1],
            -12,
        );
    }
    if sign
        && mapped.is_some_and(|m| m.1 >= 0)
        && ([
            "LÉKÁRNA",
            "PIVNICE",
            "BANKA",
            "SMĚNÁRNA",
            "RESTAURACE",
            "KAVÁRNA",
        ]
        .iter()
        .any(|s| tables().words.get(trade as usize).is_some_and(|w| w == s))
            || pick(seed, j as f64, 23.) < 0.5)
    {
        let low = h - 0.5;
        if low > 2.5 {
            let x = j as f64 * bay + 0.14;
            let top = low + 0.25;
            let near = 0.22;
            let far = 1.27;
            for side in [1., -1.] {
                let sx = x + side * 0.022;
                let at = |y: f64, z: f64| {
                    let mut p = P::new(sx, y, z);
                    p.light = if y == low { 0. } else { 1. };
                    p.word = Some(if side > 0. {
                        0.08 + 0.84 * (z - near) / 1.05
                    } else {
                        0.92 - 0.84 * (z - near) / 1.05
                    });
                    p
                };
                quad(
                    &mut out,
                    [at(low, near), at(low, far), at(top, far), at(top, near)],
                    13,
                    1.,
                );
            }
            for (p, ao) in [
                (
                    [
                        P::new(x - 0.022, top, near),
                        P::new(x + 0.022, top, near),
                        P::new(x + 0.022, top, far),
                        P::new(x - 0.022, top, far),
                    ],
                    1.,
                ),
                (
                    [
                        P::new(x - 0.022, low, near),
                        P::new(x + 0.022, low, near),
                        P::new(x + 0.022, low, far),
                        P::new(x - 0.022, low, far),
                    ],
                    0.7,
                ),
                (
                    [
                        P::new(x - 0.022, low, far),
                        P::new(x + 0.022, low, far),
                        P::new(x + 0.022, top, far),
                        P::new(x - 0.022, top, far),
                    ],
                    0.9,
                ),
                (
                    [
                        P::new(x - 0.022, low, near),
                        P::new(x + 0.022, low, near),
                        P::new(x + 0.022, top, near),
                        P::new(x - 0.022, top, near),
                    ],
                    0.9,
                ),
            ] {
                quad(&mut out, p, 11, ao);
            }
            let mut bar = |y: f64, z: f64, t: f64, d: f64, r: f64| {
                let len = (t - y).hypot(d - z);
                let ny = -(d - z) / len * r;
                let nz = (t - y) / len * r;
                let corner = |end: bool, i: usize| {
                    let [sx, sn] = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]][i];
                    P::new(
                        x + sx * r,
                        if end { t } else { y } + sn * ny,
                        if end { d } else { z } + sn * nz,
                    )
                };
                for i in 0..4 {
                    quad(
                        &mut out,
                        [
                            corner(false, i),
                            corner(false, (i + 1) % 4),
                            corner(true, (i + 1) % 4),
                            corner(true, i),
                        ],
                        8,
                        0.9,
                    );
                }
            };
            bar(top + 0.06, 0.002, top + 0.06, far + 0.04, 0.014);
            for z in [near + 0.1, far - 0.1] {
                bar(top + 0.06, z, top, z, 0.006);
            }
            bar(low - 0.02, 0.002, top + 0.05, near + 1.05 * 0.55, 0.009);
            quad(
                &mut out,
                [
                    P::new(x - 0.07, low - 0.08, 0.004),
                    P::new(x + 0.07, low - 0.08, 0.004),
                    P::new(x + 0.07, top + 0.12, 0.004),
                    P::new(x - 0.07, top + 0.12, 0.004),
                ],
                8,
                0.9,
            );
        }
    }
    for f in &mut out {
        if f.kind <= -10 {
            let k = (-10 - f.kind) as usize;
            f.paint = Some(color(WALL_PAINT[k]));
            if f.kind <= -15 {
                f.finish = Some(tables().flowers);
            }
            f.kind = 11;
        } else if f.kind == 11 || f.kind == 13 {
            f.paint = Some(finish[0]);
            if f.kind == 13 {
                f.finish = Some(f64::from(trade));
            }
        }
    }
    Ok(out)
}
#[allow(
    clippy::too_many_arguments,
    reason = "Source authored wall-space contract and explicit ownership inputs"
)]
pub(super) fn foot(
    out: &mut Output,
    w: &Wall,
    src: &[InputVertex; 3],
    width: f64,
    bay: f64,
    bays: usize,
    ground: f64,
    style: usize,
    module: &impl Fn(usize, usize) -> usize,
    fronts: &super::shopfront::Fronts,
    slope: &super::slope::Slope,
) -> Result<()> {
    let p = src.map(|v| [f64::from(v.facade[0]), f64::from(v.facade[1])]);
    let low = p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let level = if low > 0. && low < 0.08 { low } else { 0. };
    let mut ends = Vec::<f64>::new();
    for j in 0..3 {
        let a = p[j];
        let b = p[(j + 1) % 3];
        if (a[1] - level).abs() < 1e-4 {
            if !ends.iter().any(|x| (*x - a[0]).abs() < 1e-4) {
                ends.push(a[0]);
            }
        } else if (a[1] - level) * (b[1] - level) < 0. && (b[1] - level).abs() >= 1e-4 {
            let t = (level - a[1]) / (b[1] - a[1]);
            ends.push(a[0] + (b[0] - a[0]) * t);
        }
    }
    if ends.len() != 2 || (ends[0] - ends[1]).abs() <= 0.02 {
        return Ok(());
    }
    let a = DVec3::from_array(src[0].vertex.position.map(f64::from));
    let u = DVec3::from_array(src[1].vertex.position.map(f64::from)) - a;
    let v = DVec3::from_array(src[2].vertex.position.map(f64::from)) - a;
    let n = u.cross(v).normalize();
    if n.y.abs() >= 0.2 {
        return Ok(());
    }
    let outward = DVec3::new(n.x, 0., n.z).normalize();
    let det = cell::cross(
        [p[1][0] - p[0][0], p[1][1] - p[0][1]],
        [p[2][0] - p[0][0], p[2][1] - p[0][1]],
    );
    ensure!(det.abs() >= 1e-6, "foot source determinant");
    let on = |x: f64, y: f64| {
        let d = [x - p[0][0], y - p[0][1]];
        a + u * (cell::cross(d, [p[2][0] - p[0][0], p[2][1] - p[0][1]]) / det)
            + v * (cell::cross([p[1][0] - p[0][0], p[1][1] - p[0][1]], d) / det)
    };
    // The pavement along the wall, which may fall.
    let at = |x: f64| on(x, if w.foot.is_empty() { level } else { w.pavement(x, width) });
    let o = outward * 0.7;
    let foot = |x: f64| if w.foot.is_empty() { level } else { w.pavement(x, width) };
    for x in super::slope::even(ends[0].min(ends[1]), ends[0].max(ends[1]), foot) {
        let [p0, p1] = if ends[0] < ends[1] { x } else { [x[1], x[0]] }.map(at);
        for (p, alpha) in [
            (p0, 0.5),
            (p1, 0.5),
            (p1 + o, 0.),
            (p0, 0.5),
            (p1 + o, 0.),
            (p0 + o, 0.),
        ] {
            out.sidecar(6, &[p.x as f32, (p.y + 0.03) as f32, p.z as f32, alpha])?;
        }
    }
    let lo = ends[0].min(ends[1]);
    let hi = ends[0].max(ends[1]);
    // Window light on the pavement shares this stream above one half: three
    // bands for how late the shop stays lit, read by native_foot_shade.wgsl.
    for &(span, late) in &fronts.lights {
        let dark = 0.52 + 0.16 * f32::from(late);
        let spill = if crate::building_close::window_falloff() {
            window_spill(span, [lo, hi], outward, at, foot)
        } else {
            classic_pool(span, [lo, hi], outward, at, foot)
        };
        for (p, glow) in spill {
            out.sidecar(6, &[p.x as f32, (p.y + 0.03) as f32, p.z as f32, dark + glow])?;
        }
    }
    for j in ((lo / bay).floor().max(0.) as usize)..bays.min((hi / bay).ceil().max(0.) as usize) {
        let layer = module(j, 0);
        if fronts.covers(j) || slope.level.contains(&j) || !fits(w, layer, j, 0., ground, bay) {
            continue;
        }
        let mw = bay.min(tables().f_street_width[layer]);
        for (opening, r) in tables().openings[layer].iter().enumerate() {
            let l = (bay - mw) * 0.5 + mw * r[0] / 256.;
            let right = (bay - mw) * 0.5 + mw * r[2] / 256.;
            let b = (1. - r[3] / 512.) * ground;
            let t = (1. - r[1] / 512.) * ground;
            if t - b <= ground * 0.49 || b >= ground * 0.22 || b <= 0.045 || b >= 0.66 {
                continue;
            }
            let pad = if style <= 1 { 0.086f64 } else { 0.052 }
                .min(l * 0.75)
                .min((bay - right) * 0.75)
                .min(b * 0.72)
                .min((ground - t) * 0.72);
            if pad < 0.002 {
                continue;
            }
            let l = lo.max(j as f64 * bay + l - pad);
            let r = hi.min(j as f64 * bay + right + pad);
            if r <= l {
                continue;
            }
            let front = 0.15 + ((b / 0.182).ceil() - 1.) * 0.215;
            let drop = slope.doors.get(&j).map_or(0., |b| b.drop()) + if w.foot.is_empty() { level } else { 0. };
            let a = on(l, drop);
            let z = on(r, drop);
            let authored = [
                a.x,
                a.z,
                z.x,
                z.z,
                outward.x * front,
                outward.z * front,
                a.y,
                a.y + b,
            ];
            out.flight_feet
                .push((((j as u32) << 16) | opening as u32, authored));
            out.sidecar(
                7,
                &[
                    a.x as f32,
                    a.z as f32,
                    z.x as f32,
                    z.z as f32,
                    (outward.x * front) as f32,
                    (outward.z * front) as f32,
                    a.y as f32,
                    (a.y + b) as f32,
                ],
            )?;
            let a = a + outward * (front - 0.012);
            let z = z + outward * (front - 0.012);
            let c = z + outward * 0.16;
            let d = a + outward * 0.16;
            for (p, alpha) in [(a, 0.34), (z, 0.34), (c, 0.), (a, 0.34), (c, 0.), (d, 0.)] {
                out.sidecar(6, &[p.x as f32, (p.y + 0.03) as f32, p.z as f32, alpha])?;
            }
        }
    }
    Ok(())
}

fn classic_pool(
    [left, right]: [f64; 2],
    [lo, hi]: [f64; 2],
    outward: DVec3,
    at: impl Fn(f64) -> DVec3,
    foot: impl Fn(f64) -> f64,
) -> Vec<(DVec3, f32)> {
    let (l, r) = (left.max(lo), right.min(hi));
    if r - l < 0.4 { return Vec::new(); }
    let (a, z) = (at(l), at(r));
    let along = (z - a).normalize() * 0.7;
    let (c, d) = (z + outward * 2.4, a + outward * 2.4);
    let mut lit = vec![(a, 0.14), (d, 0.), (d - along, 0.), (z, 0.14), (c + along, 0.), (c, 0.)];
    for [l, r] in super::slope::even(l, r, foot) {
        let (a, z) = (at(l), at(r));
        let (c, d) = (z + outward * 2.4, a + outward * 2.4);
        lit.extend([(a, 0.14), (z, 0.14), (c, 0.), (a, 0.14), (c, 0.), (d, 0.)]);
    }
    lit
}

// The bright edge follows the glass. A dimmer strip widens out from each jamb.
// At a cut through the middle of one window, leave both sides at full strength.
fn window_spill(
    [left, right]: [f64; 2],
    [lo, hi]: [f64; 2],
    outward: DVec3,
    at: impl Fn(f64) -> DVec3,
    foot: impl Fn(f64) -> f64,
) -> Vec<(DVec3, f32)> {
    let (a, b) = (left.max(lo), right.min(hi));
    if right - left < 0.4 || b - a <= 0.001 {
        return Vec::new();
    }
    let pad = 0.32_f64.min(0.22 * (b - a));
    let l = if a == left { a + pad } else { a };
    let r = if b == right { b - pad } else { b };
    let along = (at(b) - at(a)).normalize();
    let across = outward * 2.4;
    let mut lit = Vec::new();
    if l > a {
        let inner = at(l);
        let edge = at(a) + across - along * 0.7;
        lit.extend([
            (inner, 0.14), (inner + across, 0.), (edge, 0.),
            (inner, 0.14), (edge, 0.), (at(a), 0.),
        ]);
    }
    if r < b {
        let inner = at(r);
        let edge = at(b) + across + along * 0.7;
        lit.extend([
            (inner, 0.14), (edge, 0.), (inner + across, 0.),
            (inner, 0.14), (at(b), 0.), (edge, 0.),
        ]);
    }
    for [l, r] in super::slope::even(l, r, foot) {
        let (p, q) = (at(l), at(r));
        lit.extend([
            (p, 0.14), (q, 0.14), (q + across, 0.),
            (p, 0.14), (q + across, 0.), (p + across, 0.),
        ]);
    }
    lit
}

#[test]
fn window_spill_fades_at_the_jambs_but_not_across_a_split_wall() {
    let at = |x| DVec3::new(x, x * 0.05, 0.);
    let wet = |clip| window_spill([0., 4.], clip, DVec3::Z, at, |x| at(x).y);
    for clip in [[0., 4.], [0., 2.], [2., 4.]] {
        let points = wet(clip);
        assert!(points.len() >= 12);
        for &(p, glow) in &points {
            if p.z > 0. || p.x <= 0. || p.x >= 4. {
                assert_eq!(glow, 0.);
            } else {
                assert_eq!(glow, 0.14);
            }
            assert!((p.y - p.x * 0.05).abs() < 1e-8);
        }
        if clip != [0., 4.] {
            assert!(points.contains(&(at(2.), 0.14)));
        }
        for t in points.chunks_exact(3) {
            assert!((t[1].0 - t[0].0).cross(t[2].0 - t[0].0).y < 0.);
        }
    }
    assert!(wet([5., 8.]).is_empty());
}
