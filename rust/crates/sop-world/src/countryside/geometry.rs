//! Source country clipping, deterministic grid choices and road geometry.
use super::vector::Point;
pub type Bounds = [f64; 4];
pub type Polygon = Vec<Vec<Point>>;
pub fn r2(v: f64) -> f64 {
    (v * 100. + 0.5).floor() / 100.
}
pub fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}
pub fn within(p: Point, b: Bounds) -> bool {
    p[0] >= b[0] && p[0] < b[2] && p[1] >= b[1] && p[1] < b[3]
}
pub fn meet(a: Bounds, b: Bounds, pad: f64) -> bool {
    a[0] <= b[2] + pad && a[2] >= b[0] - pad && a[1] <= b[3] + pad && a[3] >= b[1] - pad
}
pub fn box_of(p: &[Point]) -> Bounds {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in p {
        for a in 0..2 {
            b[a] = b[a].min(p[a]);
            b[a + 2] = b[a + 2].max(p[a]);
        }
    }
    b
}
pub fn area(r: &[Point]) -> f64 {
    if r.is_empty() {
        return 0.;
    }
    let mut a = 0.;
    let mut last = r[r.len() - 1];
    for p in r {
        a += last[0] * p[1] - p[0] * last[1];
        last = *p;
    }
    a / 2.
}
pub fn in_rings(p: Point, rings: &[Vec<Point>]) -> bool {
    let mut inside = false;
    for r in rings {
        if r.is_empty() {
            continue;
        }
        let mut j = r[r.len() - 1];
        for i in r {
            if (i[1] > p[1]) != (j[1] > p[1])
                && p[0] < (j[0] - i[0]) * (p[1] - i[1]) / (j[1] - i[1]) + i[0]
            {
                inside = !inside;
            }
            j = *i;
        }
    }
    inside
}
pub fn chance(a: i32, b: i32, salt: i32) -> f64 {
    let mut h = a.wrapping_mul(0x9e3779b1u32 as i32)
        ^ b.wrapping_mul(0x85ebca6bu32 as i32)
        ^ salt.wrapping_add(1).wrapping_mul(0xc2b2ae35u32 as i32);
    h = (h ^ ((h as u32 >> 15) as i32)).wrapping_mul(0x2c1b3c6d);
    h = (h ^ ((h as u32 >> 12) as i32)).wrapping_mul(0x297a2d39);
    f64::from((h as u32) ^ (h as u32 >> 15)) / 4294967296.
}
pub fn along(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
pub fn inside(a: Point, b: Point, box_: Bounds) -> Option<[f64; 2]> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let (mut t0, mut t1) = (0f64, 1f64);
    for (p, q) in [
        (-dx, a[0] - box_[0]),
        (dx, box_[2] - a[0]),
        (-dy, a[1] - box_[1]),
        (dy, box_[3] - a[1]),
    ] {
        if p == 0. {
            if q < 0. {
                return None;
            }
            continue;
        }
        let t = q / p;
        if p < 0. {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
    }
    (t0 < t1).then_some([t0, t1])
}
fn cross(a: Point, b: Point, t: f64, box_: Bounds) -> Point {
    let mut p = along(a, b, t);
    for k in 0..4 {
        if (p[k % 2] - box_[k]).abs() < 1e-6 {
            p[k % 2] = box_[k];
        }
    }
    p
}
#[derive(Clone, Debug)]
pub struct Piece {
    pub pts: Vec<Point>,
    pub cut_start: bool,
    pub cut_end: bool,
}
pub fn cut_line(pts: &[Point], box_: Bounds, keep: bool) -> Vec<Piece> {
    fn close(out: &mut Vec<Piece>, cur: &mut Vec<Point>, start: bool, end: bool) {
        if cur.len() > 1 {
            out.push(Piece {
                pts: std::mem::take(cur),
                cut_start: start,
                cut_end: end,
            });
        }
        cur.clear();
    }
    let mut out = Vec::new();
    let mut cur = Vec::new();
    let mut cut_start = false;
    for pair in pts.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let hit = inside(a, b, box_);
        let spans = match (keep, hit) {
            (true, Some(t)) => vec![t],
            (true, None) => vec![],
            (false, None) => vec![[0., 1.]],
            (false, Some(t)) => vec![[0., t[0]], [t[1], 1.]],
        };
        for &[s, e] in &spans {
            if e - s <= 1e-9 {
                continue;
            }
            if s > 0. || cur.is_empty() {
                close(&mut out, &mut cur, cut_start, true);
                cur.push(if s > 0. { cross(a, b, s, box_) } else { a });
                cut_start = s > 0.;
            }
            cur.push(if e < 1. { cross(a, b, e, box_) } else { b });
            if e < 1. {
                close(&mut out, &mut cur, cut_start, true);
            }
        }
        if !spans.iter().any(|[s, e]| e - s > 1e-9 && *e == 1.) {
            close(&mut out, &mut cur, cut_start, true);
        }
    }
    close(&mut out, &mut cur, cut_start, false);
    out
}
pub fn clip_ring(ring: &[Point], b: Bounds) -> Vec<Point> {
    let mut pts = ring.to_vec();
    for (k, v, sign) in [(0, b[0], 1.), (0, b[2], -1.), (1, b[1], 1.), (1, b[3], -1.)] {
        if pts.len() < 3 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for i in 0..pts.len() {
            let a = pts[i];
            let q = pts[(i + 1) % pts.len()];
            let ain = (a[k] - v) * sign >= 0.;
            let bin = (q[k] - v) * sign >= 0.;
            if ain {
                out.push(a);
            }
            if ain != bin {
                let mut p = along(a, q, (v - a[k]) / (q[k] - a[k]));
                p[k] = v;
                out.push(p);
            }
        }
        pts = out;
    }
    if pts.len() >= 3 && area(&pts).abs() > 0.05 {
        pts
    } else {
        Vec::new()
    }
}
pub fn clip_rings(rings: &[Vec<Point>], b: Bounds) -> Option<Polygon> {
    let outer = clip_ring(rings.first()?, b);
    if outer.is_empty() {
        return None;
    }
    let mut out = vec![outer];
    out.extend(
        rings[1..]
            .iter()
            .map(|r| clip_ring(r, b))
            .filter(|r| !r.is_empty()),
    );
    Some(out)
}
pub fn length(pts: &[Point]) -> f64 {
    pts.windows(2)
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .sum()
}
pub fn lengths(pts: &[Point]) -> Vec<f64> {
    let mut s = vec![0.];
    for p in pts.windows(2) {
        s.push(s.last().unwrap() + (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]));
    }
    s
}
pub fn nearest(p: Point, pts: &[Point]) -> (f64, usize, f64) {
    let mut best = (f64::INFINITY, 0, 0.);
    for (i, q) in pts.windows(2).enumerate() {
        let dx = q[1][0] - q[0][0];
        let dy = q[1][1] - q[0][1];
        let divisor = dx * dx + dy * dy;
        let t = (((p[0] - q[0][0]) * dx + (p[1] - q[0][1]) * dy)
            / if divisor == 0. { 1. } else { divisor })
        .clamp(0., 1.);
        let d = (q[0][0] + dx * t - p[0]).hypot(q[0][1] + dy * t - p[1]);
        if d < best.0 {
            best = (d, i, t);
        }
    }
    best
}
