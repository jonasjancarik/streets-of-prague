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
    /// Metres along the street for each metre across: a dig is seldom square.
    skew: f64,
    /// A second rectangle grown out of the first one, for an L or for the pipe to
    /// a house: from and to along the sheet, from and to across the street.
    arm: Option<[f64; 4]>,
}
/// A straight piece of the outline, `[along, across]` at both ends.
type Side = [Point; 2];
impl Mend {
    fn body(&self) -> [f64; 4] {
        [0., self.long, self.side - self.wide / 2., self.side + self.wide / 2.]
    }
    /// The sawn outline: each rectangle's sides less what lies within the other.
    fn outline(&self) -> Vec<Side> {
        let body = self.body();
        let mut out = Vec::with_capacity(12);
        let mut add = |a: [f64; 4], other: Option<[f64; 4]>| {
            for (axis, fixed) in [(0, a[0]), (0, a[1]), (1, a[2]), (1, a[3])] {
                let (from, to) = if axis == 0 { (a[2], a[3]) } else { (a[0], a[1]) };
                let place = |v: f64| if axis == 0 { [fixed, v] } else { [v, fixed] };
                let hidden = other.and_then(|b| {
                    let (low, high, b0, b1) = if axis == 0 { (b[0], b[1], b[2], b[3]) } else { (b[2], b[3], b[0], b[1]) };
                    (fixed > low && fixed < high && b0 < to && b1 > from).then_some((b0, b1))
                });
                match hidden {
                    Some((b0, b1)) => {
                        if b0 > from { out.push([place(from), place(b0)]) }
                        if b1 < to { out.push([place(b1), place(to)]) }
                    }
                    None => out.push([place(from), place(to)]),
                }
            }
        };
        add(body, self.arm);
        if let Some(arm) = self.arm {
            add(arm, Some(body));
        }
        out
    }
    fn covers(&self, s: f64, o: f64) -> bool {
        [Some(self.body()), self.arm].into_iter().flatten().any(|[a, b, c, d]| s > a && s < b && o > c && o < d)
    }
}
fn from_side(sides: &[Side], [s, o]: Point) -> f64 {
    sides.iter().fold(RIM, |near, [a, b]| {
        // Every side runs along one of the axes.
        let (ds, d_o) = (s - s.clamp(a[0].min(b[0]), a[0].max(b[0])), o - o.clamp(a[1].min(b[1]), a[1].max(b[1])));
        near.min(ds.hypot(d_o))
    })
}
// Shares of the kinds of dig on asphalt, one above the other: along the street for a
// pipe, across it, a whole lane relaid, a patch; the rest are potholes.
const TRENCH: f64 = 0.34;
const ACROSS: f64 = 0.62;
const RELAID: f64 = 0.7;
const PATCH: f64 = 0.86;
/// The mends of one street stretch, in the order they lie along it.
pub(super) fn choose(r: &Street, start: Point, total: f64, width: f64, lanes: &[f64], cobbled: bool) -> Vec<Mend> {
    let key = start.map(|v| (v * 2.).round());
    let random = |k: usize| rnd(key[0], key[1], k);
    // Whole quarters were dug up more than others.
    let quarter = rnd((start[0] / 420.).floor(), (start[1] / 420.).floor(), 9);
    let gap = match r.hw.as_str() {
        _ if cobbled => 150.,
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
        let at = |n: usize| random(200 + k * 13 + n);
        let kind = at(0);
        let centre = lanes.get((at(1) * lanes.len() as f64) as usize).copied().unwrap_or(0.);
        let room = |wide: f64| (at(2) - 0.5) * (width - wide - 0.5).max(0.);
        let (long, wide, side) = if cobbled {
            // A strip across, or a hollow filled in haste.
            if kind < 0.55 { (0.7 + at(3) * 0.4, width - 0.3, 0.) } else { (0.8 + at(3) * 1.6, 0.7 + at(4) * 0.8, room(1.5)) }
        } else if kind < TRENCH {
            (12. + at(3) * 26., 0.65 + at(4) * 0.35, room(1.))
        } else if kind < ACROSS {
            (0.75 + at(3) * 0.5, width - 0.2, 0.)
        } else if kind < RELAID && lane > 2.4 {
            (12. + at(3) * 22., lane - 0.3, centre)
        } else if kind < PATCH {
            let wide = (1. + at(4) * 1.6).min(lane - 0.4);
            (2. + at(3) * 6., wide, centre + (at(2) - 0.5) * (lane - wide - 0.3).max(0.))
        } else {
            (0.6 + at(3) * 0.9, 0.6 + at(4) * 0.7, centre + (at(2) - 0.5) * lane * 0.7)
        };
        let long = long.min(total - 7. - s);
        if long >= 0.6 && wide >= 0.5 {
            let mut mend = Mend { from: s, long, side, wide, tone: 1. + (at(5) * 63.).floor(), skew: 0., arm: None };
            let trench = !cobbled && kind < TRENCH;
            let across = !cobbled && (TRENCH..ACROSS).contains(&kind);
            if trench && at(8) < 0.5 && long > 6. {
                // The pipe turns off to a house.
                let a = 1.5 + at(9) * (long - 4.);
                let b = a + 0.7 + at(4) * 0.3;
                mend.arm = Some(if at(10) < 0.5 { [a, b, side, width / 2. - 0.05] } else { [a, b, 0.05 - width / 2., side] });
            } else if across && at(8) < 0.3 {
                // Sawn square across, or nearly so.
                mend.skew = (at(9) - 0.5) * 0.2;
            } else if !cobbled && (RELAID..PATCH).contains(&kind) && long > 2.2 {
                if at(8) < 0.4 {
                    // Dug again beside it, so the two make an L.
                    let deep = (0.6 + at(9) * 0.9).min(width / 2. - 0.15 - side.abs() - wide / 2.);
                    if deep > 0.3 {
                        let short = long * (0.35 + 0.25 * at(10));
                        let toward = if side > 0. { -1. } else { 1. };
                        let [a, b] = if at(9) < 0.5 { [0., short] } else { [long - short, long] };
                        let end = side + toward * (wide / 2. + deep);
                        mend.arm = Some([a, b, side.min(end), side.max(end)]);
                    }
                } else if at(8) < 0.75 {
                    mend.skew = (at(9) - 0.5) * 0.12;
                }
            }
            out.push(mend);
        }
        // One dig brings on others: mends come in groups with long quiet stretches.
        s += long + if at(6) < 0.45 { 0.8 + at(7) * 5. } else { gap * (0.6 + at(7) * 1.8) };
        k += 1;
    }
    out
}
/// The square cut out when a manhole's frame was raised or reset. `cover` is the
/// real one from the city's utility map; none if it lies off this street.
pub(super) fn round_cover(cover: Point, pts: &[Point], total: f64, width: f64, cobbled: bool) -> Option<Mend> {
    let random = |k: usize| rnd((cover[0] * 10.).round(), (cover[1] * 10.).round(), 700 + k);
    if random(0) > if cobbled { 0.3 } else { 0.55 } {
        return None;
    }
    let (mut near, mut passed) = ((f64::INFINITY, 0., 0.), 0.);
    for p in pts.windows(2) {
        let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        let l = dx.hypot(dy).max(1e-6);
        let (x, y) = (cover[0] - p[0][0], cover[1] - p[0][1]);
        let t = ((x * dx + y * dy) / l).clamp(0., l);
        let away = (x - dx / l * t).hypot(y - dy / l * t);
        if away < near.0 {
            near = (away, passed + t, (dx * y - dy * x) / l);
        }
        passed += l;
    }
    let (away, s, o) = near;
    let (long, wide) = (1.1 + random(1) * 0.6, 1.1 + random(2) * 0.45);
    let (from, side) = (s - long / 2. + (random(3) - 0.5) * 0.12, o + (random(4) - 0.5) * 0.12);
    // Past the end of the line the offset no longer measures the distance.
    let on_street = away - o.abs() < 0.01 && side.abs() + wide / 2. < width / 2. - 0.05 && from > 0. && from + long < total;
    on_street.then(|| Mend { from, long, side, wide, tone: 1. + (random(5) * 63.).floor(), skew: (random(6) - 0.5) * 0.1, arm: None })
}
/// Tones from here up are a surveyor's spray: orange, blue, yellow, white.
pub const SPRAY: f64 = 64.;
/// What is left of a line somewhere else in the road: worn pale, or painted out black.
pub const GHOST: f64 = 68.;
/// One stroke of paint, `half` as wide as it is to either side of its middle.
fn stroke(mesh: &mut g::Geometry, pts: &[Point], [s, o]: Point, [along, across]: Point, half: f64, tone: f64) {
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
    let n = along.hypot(across);
    let (nu, nv) = (-across / n * half, along / n * half);
    let base = mesh.positions.len();
    mesh.positions.extend([
        at(left + nu, o + nv),
        at(left - nu, o - nv),
        at(left + along - nu, o + across - nv),
        at(left + along + nu, o + across + nv),
    ]);
    mesh.extra.get_or_insert_default().extend([tone * STEP + RIM; 4]);
    mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}
/// The middle line lay elsewhere before the street was marked anew. It still shows
/// on some of the busier streets.
pub(super) fn ghosts(mesh: &mut g::Geometry, pts: &[Point], total: f64, m: &mut Meter<'_>, prior: usize) -> Result<()> {
    let key = pts[0].map(|v| (v * 2.).round());
    let random = |k: usize| rnd(key[0], key[1], 1300 + k);
    if random(0) > 0.3 || total < 30. {
        return Ok(());
    }
    let tone = GHOST + f64::from(random(1) < 0.4);
    let side = (if random(2) < 0.5 { 1. } else { -1. }) * (0.28 + random(3) * 0.45);
    let from = 5. + random(4) * (total - 25.);
    // Three metres of line and three of road, as the marks are laid today.
    let dashes = (((total - 5. - from) / 6.) as usize).min(4 + (random(5) * 10.) as usize);
    m.phase(prior + 2 * mesh.retained_bytes() + dashes * (4 * 32 + 6 * 8))?;
    m.work(dashes as u64 * (12 + pts.len() as u64))?;
    for k in 0..dashes {
        stroke(mesh, pts, [from + k as f64 * 6., side], [3., 0.], 0.0625, tone);
    }
    Ok(())
}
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
    let mut dash = |s: f64, o: f64, along: f64, across: f64| stroke(mesh, pts, [s, o], [along, across], 0.02, tone);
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
/// Places to cut one direction at, each more than a millimetre on from the last.
fn cuts(mut at: Vec<f64>) -> Vec<f64> {
    at.sort_by(f64::total_cmp);
    at.dedup_by(|b, a| *b - *a < 1e-3);
    at
}
// A generated repair can reach into an intersection even if the street
// centreline is labelled asphalt. Keep the seal and the full header course
// visible. Check the bent sheet, including any branch, in each joint's frame.
fn covers_joint(points: &[[f64; 3]], [x, y, a, b]: [f64; 4]) -> bool {
    let (u, v) = (a - x, b - y);
    let length = u.hypot(v);
    let margin = 0.21 * length;
    let (mut before, mut after, mut left, mut right) = (true, true, true, true);
    for &[px, _, pz] in points {
        let (dx, dy) = (px - x, -pz - y);
        let along = u * dx + v * dy;
        let across = u * dy - v * dx;
        before &= along < -margin;
        after &= along > length * length + margin;
        left &= across > margin;
        right &= across < -margin;
    }
    !(before || after || left || right)
}

/// A net of points over the sheet, cut at every side and at the rim inside it.
pub(super) fn lay(mesh: &mut g::Geometry, pts: &[Point], mend: Mend, joints: &[[f64; 4]], m: &mut Meter<'_>, prior: usize) -> Result<()> {
    let pieces = (mend.long / 4.).ceil().max(1.) as usize;
    ensure!(pieces <= 64 && mend.wide > 2. * RIM && mend.long > 2. * RIM, "road mend size");
    // Room for the sheet with its arm: at most four cuts more each way.
    let (most_rows, most_columns) = (pieces + 7, 8);
    m.phase(prior + 2 * mesh.retained_bytes() + most_rows * most_columns * (32 + 6 * 8) + 4096)?;
    m.work((most_rows * most_columns) as u64 * 24 + 3 * pts.len() as u64)?;
    let mut rows = vec![0., mend.long];
    rows.extend((0..=pieces).map(|j| RIM + (mend.long - 2. * RIM) * j as f64 / pieces as f64));
    let [_, _, low, high] = mend.body();
    let mut columns = vec![low, low + RIM, high - RIM, high];
    if let Some([a, b, c, d]) = mend.arm {
        ensure!(b - a > 2. * RIM && d - c > 2. * RIM && a >= 0. && b <= mend.long, "road mend arm");
        rows.extend([a, a + RIM, b - RIM, b]);
        columns.extend([c, c + RIM, d - RIM, d]);
    }
    let (rows, mut columns) = (cuts(rows), cuts(columns));
    columns.reverse();
    let sides = mend.outline();
    mesh.positions.try_reserve(rows.len() * columns.len())?;
    mesh.indices.try_reserve(rows.len() * columns.len() * 6)?;
    let extra = mesh.extra.get_or_insert_default();
    extra.try_reserve(rows.len() * columns.len())?;
    let base = mesh.positions.len();
    // The way it faces is taken over 4 m, so a sheet bends with the street.
    let mut walks = [Walk::default(); 3];
    let mut facing = None::<Point>;
    for (j, along) in rows.iter().enumerate() {
        let s = mend.from + along;
        let [a, c, b] = [(0, s - 2.), (1, s), (2, s + 2.)].map(|(i, s)| walks[i].to(pts, s));
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
        let (dx, dy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
        for o in &columns {
            let on = mend.skew * (o - mend.side);
            mesh.positions.push([c[0] + dx * on - dy * o, 0., -(c[1] + dy * on + dx * o)]);
            extra.push(mend.tone * STEP + from_side(&sides, [*along, *o]));
        }
        // Too sharp a bend for its width would fold it over: leave the road whole.
        let (n, w) = (mesh.positions.len(), columns.len());
        let turned = facing.replace([dx, dy]).is_some_and(|[x, y]| x * dx + y * dy < 0.5);
        if turned || j > 0 && [n - w, n - 1].into_iter().any(|i| {
            let (p, q) = (mesh.positions[i - w], mesh.positions[i]);
            (q[0] - p[0]) * dx - (q[2] - p[2]) * dy <= 0.
        }) {
            mesh.positions.truncate(base);
            extra.truncate(base);
            return Ok(());
        }
    }
    let points = &mesh.positions[base..];
    m.work((joints.len() * points.len()) as u64)?;
    if joints.iter().any(|&joint| covers_joint(points, joint)) {
        mesh.positions.truncate(base);
        extra.truncate(base);
        return Ok(());
    }
    let w = columns.len();
    for j in 0..rows.len() - 1 {
        for i in 0..w - 1 {
            if !mend.covers((rows[j] + rows[j + 1]) / 2., (columns[i] + columns[i + 1]) / 2.) {
                continue;
            }
            let a = base + j * w + i;
            // The diagonal leaves from the deeper pair; the other way a corner
            // triangle would lie on the edge entirely.
            let deep = |i: usize, k: usize| extra[i].max(extra[k]);
            mesh.indices.extend(if deep(a, a + w + 1) + 1e-9 < deep(a + 1, a + w) {
                [a, a + 1, a + w, a + 1, a + w + 1, a + w]
            } else {
                [a, a + 1, a + w + 1, a, a + w + 1, a + w]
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
        let (mut seen, mut arms, mut skewed) = (0, 0, 0);
        for x in 0..40 {
            let start = [f64::from(x) * 97., 12.];
            let found = choose(&r, start, 300., 7., &lanes, false);
            assert_eq!(found, choose(&r, start, 300., 7., &lanes, false));
            for mend in &found {
                assert!(mend.from >= 7. && mend.from + mend.long <= 293.01);
                assert!(mend.side.abs() + mend.wide / 2. <= 3.5, "{mend:?}");
                assert!((1. ..=63.).contains(&mend.tone));
                if let Some([a, b, c, d]) = mend.arm {
                    assert!(a >= 0. && b <= mend.long && c >= -3.5 && d <= 3.5, "{mend:?}");
                    arms += 1;
                }
                skewed += usize::from(mend.skew != 0.);
            }
            seen += found.len();
        }
        assert!((40 * 2..40 * 14).contains(&seen), "{seen}");
        assert!(arms > 0 && skewed > 0 && arms + skewed < seen, "{arms} arms, {skewed} skewed of {seen}");
        let setts: usize = (0..40).map(|x| choose(&r, [f64::from(x) * 97., 12.], 300., 7., &lanes, true).len()).sum();
        assert!(setts > 0 && setts < seen, "{setts} against {seen}");
    }
    #[test]
    fn a_relaid_lane_cannot_bury_the_paving_under_a_zebra() -> Result<()> {
        // Nitranská approaching Slezská. The old 7 m setback from the
        // centreline node still leaves this lane resurfaced over the joint.
        let pts = [[-1095.785, 1930.67], [-1091.33, 1857.29], [-1090.93, 1851.1]];
        let mend = Mend { from: 69.87, long: 2.85, side: 0., wide: 7.7, tone: 1., skew: 0., arm: None };
        let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
        let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1 << 20, retained: 0, stats: Default::default(), cancel: &|| false };
        // The same line farther along the street must leave a repair intact.
        lay(&mut mesh, &pts, mend, &[[-1086., 1859.42, -1083., 1859.60]], &mut m, 0)?;
        let retained = (mesh.positions.len(), mesh.indices.len());
        assert!(retained.1 > 0);
        for joint in [
            [-1087.188, 1859.343, -1095.234, 1858.853],
            [-1095.234, 1858.853, -1087.188, 1859.343],
        ] {
            lay(&mut mesh, &pts, mend, &[joint], &mut m, 0)?;
            assert_eq!((mesh.positions.len(), mesh.indices.len()), retained);
            assert_eq!(mesh.extra.as_ref().unwrap().len(), retained.0);
        }
        Ok(())
    }
    #[test]
    fn a_reset_cover_sits_in_its_own_square() -> Result<()> {
        let pts = [[0., 0.], [60., 0.], [60., 60.]];
        let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1 << 20, retained: 0, stats: Default::default(), cancel: &|| false };
        let mut squares = 0;
        for k in 0..60 {
            let cover = [58., 5. + f64::from(k) * 0.8];
            assert!(round_cover([64., cover[1]], &pts, 120., 7., false).is_none(), "off the street");
            let Some(mend) = round_cover(cover, &pts, 120., 7., false) else { continue };
            let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
            lay(&mut mesh, &pts, mend, &[], &mut m, 0)?;
            if mesh.positions.is_empty() {
                continue; // It would fold round the corner.
            }
            for axis in [0, 2] {
                let at = if axis == 0 { cover[0] } else { -cover[1] };
                let (low, high) = mesh.positions.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[axis]), b.max(p[axis])));
                assert!(at - low > 0.4 && high - at > 0.4, "{cover:?} {mend:?}");
            }
            squares += 1;
        }
        assert!((15..50).contains(&squares), "{squares}");
        Ok(())
    }
    #[test]
    fn a_ghost_line_stays_beside_the_middle() -> Result<()> {
        let mut streets = 0;
        for x in 0..200 {
            let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
            let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1 << 20, retained: 0, stats: Default::default(), cancel: &|| false };
            let x0 = f64::from(x) * 31.;
            ghosts(&mut mesh, &[[x0, 0.], [x0 + 90., 0.]], 90., &mut m, 0)?;
            streets += usize::from(!mesh.indices.is_empty());
            assert!(mesh.positions.iter().all(|p| (0.2..0.8).contains(&p[2].abs()) && p[0] > x0 && p[0] < x0 + 90.));
            assert!(mesh.extra.unwrap().iter().all(|v| (GHOST..GHOST + 2.).contains(&(v / STEP))));
        }
        assert!((25..100).contains(&streets), "{streets}");
        Ok(())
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
    fn an_arm_joins_its_sheet_without_a_seam() -> Result<()> {
        let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1 << 20, retained: 0, stats: Default::default(), cancel: &|| false };
        for skew in [0., 0.2] {
            let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
            let mend = Mend { from: 10., long: 6., side: 0., wide: 1., tone: 1., skew, arm: Some([1., 2., 0., 2.]) };
            lay(&mut mesh, &[[0., 0.], [40., 0.]], mend, &[], &mut m, 0)?;
            let extra = mesh.extra.unwrap();
            let mut area = 0.;
            for t in mesh.indices.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i]);
                let up = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
                assert!(up > 0.);
                area += up / 2.;
                assert!(t.iter().any(|i| extra[*i] % STEP > 0.), "a triangle without depth");
            }
            // Six by one, and a metre wide for the metre and a half beyond it.
            assert!((area - 7.5).abs() < 1e-9, "{area}");
            // Where the arm leaves, the old side is no edge any more.
            let at = mesh.positions.iter().position(|p| (p[2] + 0.5).abs() < 1e-9 && (p[0] - 11.12 - skew * 0.5).abs() < 1e-9).unwrap();
            assert!((extra[at] % STEP - RIM).abs() < 1e-9);
        }
        Ok(())
    }
    #[test]
    fn a_mend_turns_the_corner_and_knows_its_edges() -> Result<()> {
        let mut mesh = g::Geometry { extra: Some(Vec::new()), ..Default::default() };
        let mut m = Meter { work_limit: crate::land_use::WORK, limit: 1 << 20, retained: 0, stats: Default::default(), cancel: &|| false };
        let mend = Mend { from: 6., long: 8., side: 1., wide: 1.2, tone: 5., skew: 0., arm: None };
        lay(&mut mesh, &[[0., 0.], [10., 0.], [18., 6.]], mend, &[], &mut m, 0)?;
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
        lay(&mut mesh, &[[0., 0.], [10., 0.], [10., 1.], [0., 1.]], wide, &[], &mut m, 0)?;
        assert!(mesh.positions.is_empty() && mesh.indices.is_empty() && mesh.extra.unwrap().is_empty());
        Ok(())
    }
}
