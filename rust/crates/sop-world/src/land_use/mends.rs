//! Where the road was dug up and closed again: long utility trenches, crossings
//! for a house connection, relaid lanes and pothole squares. Setts get the odd
//! strip of asphalt. Each mend is a flat sheet in the street wear layer; its one
//! value holds a tone and the distance to the sawn edge, which the shader seals.
use super::Meter;
use crate::ground_subdivision as g;
use crate::roads::Street;
use anyhow::{Result, ensure};
type Point = [f64; 2];

/// Width of the band along each edge in which the distance is known.
const RIM: f64 = 0.12;
/// Wear below this is plain shade; a mend starts at `STEP`.
pub const STEP: f64 = 8.;

fn rnd(x: f64, y: f64, k: usize) -> f64 {
    let v = (x * 127.1 + y * 311.7 + k as f64 * 74.7).sin() * 43758.5453;
    v - v.floor()
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mend {
    from: f64,
    long: f64,
    /// Offset of the middle from the street's line, left positive.
    side: f64,
    wide: f64,
    /// 1..=63; the shader reads age, tone and seal from it.
    tone: f64,
}
/// The mends of one street stretch, in the order they lie along it.
pub(super) fn choose(r: &Street, start: Point, total: f64, width: f64, lanes: &[f64], cobbled: bool) -> Vec<Mend> {
    let key = start.map(|v| (v * 2.).round());
    let random = |k: usize| rnd(key[0], key[1], k);
    // Whole quarters were dug up more than others.
    let quarter = rnd((start[0] / 420.).floor(), (start[1] / 420.).floor(), 9);
    let gap = match r.hw.as_str() {
        _ if cobbled => 95.,
        "motorway" | "trunk" => 70.,
        "primary" | "secondary" | "tertiary" => 42.,
        _ => 64.,
    } * (1.6 - 1.1 * quarter);
    // Resurfaced since the last dig.
    if !cobbled && random(1) < 0.24 {
        return Vec::new();
    }
    let lane = width / lanes.len().max(1) as f64;
    let mut out = Vec::new();
    let mut s = 7. + random(2) * gap;
    let mut k = 0;
    while s < total - 8. && k < 64 {
        let at = |n: usize| random(200 + k * 11 + n);
        let kind = at(0);
        let centre = lanes.get((at(1) * lanes.len() as f64) as usize).copied().unwrap_or(0.);
        let room = |wide: f64| (at(2) - 0.5) * (width - wide - 0.5).max(0.);
        let (long, wide, side) = if cobbled {
            // A strip across, or a hollow filled in haste.
            if kind < 0.55 { (0.7 + at(3) * 0.4, width - 0.3, 0.) } else { (0.8 + at(3) * 1.6, 0.7 + at(4) * 0.8, room(1.5)) }
        } else if kind < 0.26 {
            (12. + at(3) * 26., 0.65 + at(4) * 0.35, room(1.))
        } else if kind < 0.5 {
            (0.75 + at(3) * 0.5, width - 0.2, 0.)
        } else if kind < 0.64 && lane > 2.4 {
            (12. + at(3) * 22., lane - 0.3, centre)
        } else if kind < 0.86 {
            let wide = (1. + at(4) * 1.6).min(lane - 0.4);
            (2. + at(3) * 6., wide, centre + (at(2) - 0.5) * (lane - wide - 0.3).max(0.))
        } else {
            (0.6 + at(3) * 0.9, 0.6 + at(4) * 0.7, centre + (at(2) - 0.5) * lane * 0.7)
        };
        let long = long.min(total - 7. - s);
        if long >= 0.6 && wide >= 0.5 {
            out.push(Mend { from: s, long, side, wide, tone: 1. + (at(5) * 63.).floor() });
        }
        // One dig brings on others: mends come in groups with long quiet stretches.
        s += long + if at(6) < 0.45 { 0.8 + at(7) * 5. } else { gap * (0.6 + at(7) * 1.8) };
        k += 1;
    }
    out
}
/// Tones from here up are a surveyor's spray: orange, blue, yellow, white.
pub const SPRAY: f64 = 64.;
/// Where a cable or pipe runs, sprayed on before somebody digs: dashes along
/// it, an arrow head at each end. Few streets have one.
pub(super) fn spray(mesh: &mut g::Geometry, pts: &[Point], total: f64, width: f64, m: &mut Meter<'_>, prior: usize) -> Result<()> {
    let key = pts[0].map(|v| (v * 2.).round());
    let random = |k: usize| rnd(key[0], key[1], 900 + k);
    if random(0) > 0.16 || total < 40. {
        return Ok(());
    }
    let tone = SPRAY + (random(1) * 4.).floor();
    let side = (if random(2) < 0.5 { 1. } else { -1. }) * (width / 2. - 0.5 - random(3) * 0.5);
    let from = 8. + random(4) * (total - 32.);
    let dashes = 5 + (random(5) * 7.) as usize;
    m.phase(prior + 2 * mesh.retained_bytes() + (dashes + 4) * (4 * 32 + 6 * 8))?;
    m.work((dashes as u64 + 4) * (12 + pts.len() as u64))?;
    let extra = mesh.extra.get_or_insert_default();
    let mut dash = |s: f64, o: f64, along: f64, across: f64| {
        let mut left = s;
        let mut i = 0;
        let mut length = (pts[1][0] - pts[0][0]).hypot(pts[1][1] - pts[0][1]);
        while i + 2 < pts.len() && left > length {
            left -= length;
            i += 1;
            length = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][1] - pts[i][1]);
        }
        let l = length.max(1e-6);
        let (dx, dy) = ((pts[i + 1][0] - pts[i][0]) / l, (pts[i + 1][1] - pts[i][1]) / l);
        let at = |u: f64, v: f64| [pts[i][0] + dx * u - dy * v, 0., -(pts[i][1] + dy * u + dx * v)];
        // A stroke from one end to the other, 4 cm wide.
        let n = along.hypot(across);
        let (nu, nv) = (-across / n * 0.02, along / n * 0.02);
        let base = mesh.positions.len();
        mesh.positions.extend([
            at(left + nu, o + nv),
            at(left - nu, o - nv),
            at(left + along - nu, o + across - nv),
            at(left + along + nu, o + across + nv),
        ]);
        extra.extend([tone * STEP + RIM; 4]);
        mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    for k in 0..dashes {
        let wander = (random(20 + k) - 0.5) * 0.08;
        dash(from + k as f64 * 1.1, side + wander, 0.16 + 0.1 * random(40 + k), (random(60 + k) - 0.5) * 0.04);
    }
    let end = from + dashes as f64 * 1.1;
    for (s, back) in [(from - 0.1, 0.16), (end, -0.16)] {
        for v in [0.11, -0.11] {
            dash(s, side, back, v);
        }
    }
    Ok(())
}
/// A place on the street's line, found by walking on from the last one.
#[derive(Clone, Copy, Default)]
struct Walk {
    segment: usize,
    passed: f64,
}
impl Walk {
    fn to(&mut self, pts: &[Point], s: f64) -> Point {
        loop {
            let [a, b] = [pts[self.segment], pts[self.segment + 1]];
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if self.segment + 2 < pts.len() && self.passed + l < s {
                self.passed += l;
                self.segment += 1;
                continue;
            }
            let f = (s - self.passed) / l.max(1e-6);
            return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        }
    }
}
/// Four lines of points along the street: both edges and the rim inside them.
pub(super) fn lay(mesh: &mut g::Geometry, pts: &[Point], mend: Mend, m: &mut Meter<'_>, prior: usize) -> Result<()> {
    let pieces = (mend.long / 4.).ceil().max(1.) as usize;
    ensure!(pieces <= 64 && mend.wide > 2. * RIM && mend.long > 2. * RIM, "road mend size");
    let rows = pieces + 3;
    m.phase(prior + 2 * mesh.retained_bytes() + rows * (4 * 32 + 18 * 8))?;
    m.work(rows as u64 * 32 + 3 * pts.len() as u64)?;
    mesh.positions.try_reserve(rows * 4)?;
    mesh.indices.try_reserve(rows * 18)?;
    let extra = mesh.extra.get_or_insert_default();
    extra.try_reserve(rows * 4)?;
    let base = mesh.positions.len();
    // The way it faces is taken over 4 m, so a sheet bends with the street.
    let mut walks = [Walk::default(); 3];
    let mut facing = None::<Point>;
    for j in 0..rows {
        let (along, deep) = match j {
            0 => (0., 0.),
            _ if j == rows - 1 => (mend.long, 0.),
            _ => (RIM + (mend.long - 2. * RIM) * (j - 1) as f64 / pieces as f64, RIM),
        };
        let s = mend.from + along;
        let [a, c, b] = [(0, s - 2.), (1, s), (2, s + 2.)].map(|(i, s)| walks[i].to(pts, s));
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
        let (dx, dy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
        let half = mend.wide / 2.;
        for (o, edge) in [(half, 0.), (half - RIM, RIM), (RIM - half, RIM), (-half, 0.)] {
            let o = mend.side + o;
            mesh.positions.push([c[0] - dy * o, 0., -(c[1] + dx * o)]);
            extra.push(mend.tone * STEP + deep.min(edge));
        }
        // Too sharp a bend for its width would fold it over: leave the road whole.
        let n = mesh.positions.len();
        let turned = facing.replace([dx, dy]).is_some_and(|[x, y]| x * dx + y * dy < 0.5);
        if turned || j > 0 && [n - 4, n - 1].into_iter().any(|i| {
            let (p, q) = (mesh.positions[i - 4], mesh.positions[i]);
            (q[0] - p[0]) * dx - (q[2] - p[2]) * dy <= 0.
        }) {
            mesh.positions.truncate(base);
            extra.truncate(base);
            return Ok(());
        }
    }
    for j in 0..rows - 1 {
        for i in 0..3 {
            let a = base + j * 4 + i;
            // The diagonal leaves from the sheet's own corner; across it a
            // triangle would lie on the edge entirely.
            mesh.indices.extend(if (j == 0 && i == 2) || (j == rows - 2 && i == 0) {
                [a, a + 1, a + 4, a + 1, a + 5, a + 4]
            } else {
                [a, a + 1, a + 5, a, a + 5, a + 4]
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn street(hw: &str) -> Street {
        serde_json::from_value(serde_json::json!({"u":"1","v":"2","hw":hw,"width":7,"lanes":2,"oneway":false,"pts":[[0,0],[300,0]]})).unwrap()
    }
    #[test]
    fn mends_stay_on_their_street_and_repeat() {
        let r = street("residential");
        let lanes = [1.75, -1.75];
        let mut seen = 0;
        for x in 0..40 {
            let start = [f64::from(x) * 97., 12.];
            let found = choose(&r, start, 300., 7., &lanes, false);
            assert_eq!(found, choose(&r, start, 300., 7., &lanes, false));
            for mend in &found {
                assert!(mend.from >= 7. && mend.from + mend.long <= 293.01);
                assert!(mend.side.abs() + mend.wide / 2. <= 3.5, "{mend:?}");
                assert!((1. ..=63.).contains(&mend.tone));
            }
            seen += found.len();
        }
        assert!((40 * 2..40 * 14).contains(&seen), "{seen}");
        let setts: usize = (0..40).map(|x| choose(&r, [f64::from(x) * 97., 12.], 300., 7., &lanes, true).len()).sum();
        assert!(setts > 0 && setts < seen, "{setts} against {seen}");
    }
    #[test]
    fn spray_is_rare_thin_and_faces_up() -> Result<()> {
        let mut streets = 0;
        for x in 0..200 {
            let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
            let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1 << 20, retained: 0, stats: Default::default(), cancel: &|| false };
            let x0 = f64::from(x) * 31.;
            spray(&mut mesh, &[[x0, 0.], [x0 + 60., 0.], [x0 + 60., 50.]], 110., 7., &mut m, 0)?;
            streets += usize::from(!mesh.indices.is_empty());
            for t in mesh.indices.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i]);
                assert!((b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) > 0.);
            }
            assert!(mesh.extra.unwrap().iter().all(|v| (SPRAY..SPRAY + 4.).contains(&(v / STEP))));
        }
        assert!((12..60).contains(&streets), "{streets}");
        Ok(())
    }
    #[test]
    fn a_mend_turns_the_corner_and_knows_its_edges() -> Result<()> {
        let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
        let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1 << 20, retained: 0, stats: Default::default(), cancel: &|| false };
        let mend = Mend { from: 6., long: 8., side: 1., wide: 1.2, tone: 5. };
        lay(&mut mesh, &[[0., 0.], [10., 0.], [18., 6.]], mend, &mut m, 0)?;
        let extra = mesh.extra.unwrap();
        assert_eq!((mesh.positions.len(), extra.len(), mesh.indices.len()), (20, 20, 4 * 18));
        assert!(extra.iter().all(|v| (v / STEP).floor() == 5. && v % STEP <= RIM + 1e-9));
        assert_eq!(extra.iter().filter(|v| **v % STEP > 0.).count(), 6);
        // Left of a street running east is north, which is -z.
        assert_eq!(mesh.positions[0], [6., 0., -1.6]);
        let end = mesh.positions[16];
        assert!((end[0] - 12.24).abs() < 1e-9 && (end[2] + 3.68).abs() < 1e-9, "{end:?}");
        // Wound to face up, like the rest of the layer.
        for t in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i]);
            let up = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
            assert!(up > 0., "{up}");
            assert!(t.iter().any(|i| extra[*i] % STEP > 0.), "a triangle without depth");
        }
        // Round a hairpin it would fold, so there is none.
        let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
        let wide = Mend { side: 0., wide: 6.8, ..mend };
        lay(&mut mesh, &[[0., 0.], [10., 0.], [10., 1.], [0., 1.]], wide, &mut m, 0)?;
        assert!(mesh.positions.is_empty() && mesh.indices.is_empty() && mesh.extra.unwrap().is_empty());
        Ok(())
    }
}
