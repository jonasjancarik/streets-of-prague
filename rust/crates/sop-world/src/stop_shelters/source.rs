//! `src/map/stopShelters.ts`: genuine OSM outline inference and Source parts.
//! Map coordinates are f64 [east,north,height]; no render mesh drives collision.
use crate::bounded::Polygon;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Building {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    pub h: Option<f64>,
    pub rings: Polygon,
    #[serde(default)]
    pub shelter: Option<u8>,
    #[serde(default)]
    pub own: bool,
    #[serde(default, rename = "noIpr")]
    pub no_ipr: bool,
    #[serde(default)]
    pub minh: f64,
}
#[derive(Deserialize)]
pub(super) struct Rail {
    #[serde(default)]
    pub kind: String,
    pub pts: Vec<[f64; 2]>,
}
#[derive(Deserialize)]
pub(super) struct Drive {
    pub pts: Vec<[f64; 2]>,
    #[serde(default)]
    pub width: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Shape {
    pub x: f64,
    pub y: f64,
    pub c: f64,
    pub s: f64,
    pub length: f64,
    pub depth: f64,
    pub back: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub c: f64,
    pub s: f64,
    pub a: f64,
    pub b: f64,
    pub h: f64,
    pub lift: f64,
    pub rgb: [f64; 3],
    pub side: [f64; 3],
}
#[derive(Clone, Copy)]
pub(super) struct Line<'a> {
    pub pts: &'a [[f64; 2]],
    pub reach: f64,
    pub track: bool,
}
pub(super) fn lines<'a>(rails: &'a [Rail], drive: &'a [Drive]) -> Vec<Line<'a>> {
    rails
        .iter()
        .filter(|r| r.kind == "tram")
        .map(|r| Line {
            pts: &r.pts,
            reach: 9.,
            track: true,
        })
        .chain(drive.iter().map(|r| Line {
            pts: &r.pts,
            reach: r.width / 2. + 7.,
            track: false,
        }))
        .collect()
}
pub(super) fn shape(b: &Building, lines: &[Line<'_>], marked: bool) -> Option<Shape> {
    if if marked {
        b.shelter != Some(1)
    } else {
        !matches!(b.kind.as_str(), "yes" | "roof" | "shelter") || !b.h.is_some_and(|h| h <= 4.)
    } {
        return None;
    }
    if b.rings.len() != 1 {
        return None;
    }
    let pts = &b.rings[0];
    if pts.len() < 3 || (!marked && pts.len() > 8) {
        return None;
    }
    let (mut mx, mut my) = (0., 0.);
    for &[x, y] in pts {
        mx += x;
        my += y;
    }
    mx /= pts.len() as f64;
    my /= pts.len() as f64;
    let (mut sxx, mut syy, mut sxy) = (0., 0., 0.);
    for &[x, y] in pts {
        sxx += (x - mx).powi(2);
        syy += (y - my).powi(2);
        sxy += (x - mx) * (y - my);
    }
    let ang = 0.5 * (2. * sxy).atan2(sxx - syy);
    let (c, s) = (ang.cos(), ang.sin());
    let (mut a0, mut a1, mut b0, mut b1) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for &[x, y] in pts {
        let a = (x - mx) * c + (y - my) * s;
        let v = -(x - mx) * s + (y - my) * c;
        a0 = a0.min(a);
        a1 = a1.max(a);
        b0 = b0.min(v);
        b1 = b1.max(v);
    }
    let (length, depth) = (a1 - a0, b1 - b0);
    if !marked
        && (!(0.8..=2.8).contains(&depth) || !(2.5..=16.).contains(&length) || length < 1.6 * depth)
    {
        return None;
    }
    if marked && (depth > 5.6 || length > 32.) {
        return None;
    }
    let (x, y) = (
        mx + c * (a0 + a1) / 2. - s * (b0 + b1) / 2.,
        my + s * (a0 + a1) / 2. + c * (b0 + b1) / 2.,
    );
    let (mut near, mut best) = (None, f64::INFINITY);
    for line in lines {
        if !marked && !line.track {
            continue;
        }
        for pair in line.pts.windows(2) {
            let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let l2 = dx * dx + dy * dy;
            if l2 == 0. {
                continue;
            }
            let u = (((x - ax) * dx + (y - ay) * dy) / l2).clamp(0., 1.);
            let (px, py) = (ax + u * dx, ay + u * dy);
            let d = (x - px).hypot(y - py);
            if (!marked && d > line.reach)
                || d >= best
                || ((dx * c + dy * s) / l2.sqrt()).abs() < 0.85
            {
                continue;
            }
            near = Some([px, py]);
            best = d;
        }
    }
    if near.is_none() && !marked {
        return None;
    }
    let back = if near.is_some_and(|[px, py]| -(px - x) * s + (py - y) * c > 0.) {
        -1.
    } else {
        1.
    };
    Some(Shape {
        x,
        y,
        c,
        s,
        length,
        depth,
        back,
    })
}
pub(super) fn rgb(hex: u32) -> [f64; 3] {
    [16, 8, 0].map(|s| {
        let u = f64::from((hex >> s) & 255) / 255.;
        if u <= 0.04045 {
            u / 12.92
        } else {
            ((u + 0.055) / 1.055).powf(2.4)
        }
    })
}
impl Shape {
    pub fn parts(self) -> Vec<Part> {
        let Self {
            x,
            y,
            c,
            s,
            length,
            back,
            ..
        } = self;
        let depth = self.depth.clamp(1.5, 2.2);
        let steel = rgb(0x26292b);
        let poster = rgb(0x454d50);
        let bench = rgb(0x5b4a38);
        let box_at = |u: f64, v: f64, a: f64, b: f64, h: f64, lift: f64, rgb, side| Part {
            x: x + c * u - s * v,
            y: y + s * u + c * v,
            c,
            s,
            a,
            b,
            h,
            lift,
            rgb,
            side,
        };
        let back_v = back * (depth / 2. - 0.1);
        let mut out = vec![
            box_at(
                0.,
                -back * 0.4 / 2.,
                length,
                depth + 0.4,
                0.12,
                2.6,
                steel,
                steel,
            ),
            box_at(
                length / 2. - 0.15,
                back * 0.1,
                0.25,
                1.4_f64.min(depth - 0.3),
                2.6,
                0.,
                steel,
                poster,
            ),
            box_at(
                -0.2,
                back * (depth / 2. - 0.4),
                2.4_f64.min(length - 1.4),
                0.4,
                0.45,
                0.,
                bench,
                steel,
            ),
        ];
        let posts = ((length / 3. + 0.5).floor() as usize + 1).max(2);
        for i in 1..posts {
            let u = length / 2. - 0.15 - i as f64 * (length - 0.15 - 0.1) / (posts - 1) as f64;
            out.push(box_at(u, back_v, 0.1, 0.1, 2.6, 0., steel, steel));
        }
        out
    }
    /// Source SAT and nearest car-box normal; gameplay threshold witness only.
    /// It does not move a car or implement a second rigid-body response.
    pub fn touch(self, car: [f64; 5]) -> Option<[f64; 2]> {
        let [x, y, h, l, w] = car;
        let (c, s) = (h.cos(), h.sin());
        let (hx, hy) = (self.length / 2. + 0.45, self.depth / 2. + 0.45);
        let (dx, dy) = (self.x - x, self.y - y);
        for (i, [ax, ay, own]) in [
            [c, s, l],
            [-s, c, w],
            [self.c, self.s, hx],
            [-self.s, self.c, hy],
        ]
        .into_iter()
        .enumerate()
        {
            let other = if i < 2 {
                hx * (self.c * ax + self.s * ay).abs() + hy * (-self.s * ax + self.c * ay).abs()
            } else {
                l * (c * ax + s * ay).abs() + w * (-s * ax + c * ay).abs()
            };
            if (dx * ax + dy * ay).abs() > own + other {
                return None;
            }
        }
        let (lx, ly) = (dx * c + dy * s, -dx * s + dy * c);
        let (mut ex, mut ey) = (lx - lx.clamp(-l, l), ly - ly.clamp(-w, w));
        let d = ex.hypot(ey);
        if d > 1e-6 {
            ex /= d;
            ey /= d;
        } else if l - lx.abs() < w - ly.abs() {
            ex = if lx == 0. { 1. } else { lx.signum() };
            ey = 0.;
        } else {
            ex = 0.;
            ey = if ly == 0. { 1. } else { ly.signum() };
        }
        Some([ex * c - ey * s, ex * s + ey * c])
    }
}
