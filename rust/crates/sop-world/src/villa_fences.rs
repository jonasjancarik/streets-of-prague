//! The street fences of the villa quarters built between the wars. The survey has next to none
//! of them, but the map has every family house's plot, its edge along the pavement and the
//! place of its gate. In the quarters below, that edge gets a wall of knee height with posts,
//! laths, bars or wire on it (assets/street-props/fence.py), a gate where the map has one, and
//! the garden's hedge moves back behind it. The kind of fence and its paint are made up; they
//! follow what stands in Ořechovka, Hanspaulka, Baba and Bubeneč. Family houses elsewhere have
//! what later suburbs put up, panels welded from steel and walls of split blocks among them, or
//! keep the hedge or fence that the map gives them.
//!
//! The bays stand level and climb a slope in steps. What is built of stone is drawn plainly
//! with the tile and is solid; the mesh bank's models enclose it.
use crate::{
    MapIndex, Mesh, TileMetadata,
    bounded::{Barrier, Polygon, in_polygon},
    tree_instances::{Random, lattice_seed},
};
use anyhow::{Result, ensure};

type Point = [f64; 2];
pub const KIND: &str = "villa_fence";
const BAY: f64 = 2.6;
const GATE: f64 = 3.2;
const WICKET: f64 = 1.35;
/// Room that a car needs between the gate and the house (pipeline/plots.py, DRIVE_ROOM).
const DRIVE_ROOM: f64 = 6.2;
/// Of one tile; a terraced quarter has about 1,100 bays.
pub const MAX_PIECES: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Style {
    Brick,
    Clinker,
    Slim,
    Bars,
    Iron,
    Stone,
    Mesh,
    /// Welded steel panels, from the sixties to the eighties.
    Frame,
    /// Split concrete blocks and level planks, since the nineties.
    Block,
}
const STYLES: [Style; 9] =
    [Style::Brick, Style::Clinker, Style::Slim, Style::Bars, Style::Iron, Style::Stone, Style::Mesh, Style::Frame, Style::Block];
/// Half the thickness and the top of the wall, half the post and its top, the panel's top, and
/// the colours of the two, a little within the models.
struct Built {
    wall: [f64; 2],
    post: [f64; 2],
    top: f64,
    colours: [[f32; 3]; 2],
}
impl Style {
    /// The panel's top.
    pub fn top(self) -> f64 {
        self.built().top
    }
    fn built(self) -> Built {
        const CEMENT: [f32; 3] = [0.36, 0.34, 0.29];
        let (wall, post, top, colours) = match self {
            Style::Brick => ([0.12, 0.36], [0.16, 1.30], 1.2, [[0.30, 0.17, 0.13], [0.52, 0.48, 0.39]]),
            Style::Clinker => ([0.13, 0.36], [0.17, 1.33], 1.28, [[0.20, 0.14, 0.12]; 2]),
            Style::Slim => ([0.04, 0.22], [0.055, 1.34], 1.3, [CEMENT; 2]),
            Style::Bars => ([0.14, 0.60], [0.17, 1.48], 1.42, [[0.52, 0.48, 0.38]; 2]),
            Style::Iron => ([0.15, 0.48], [0.21, 1.74], 1.6, [[0.50, 0.46, 0.37]; 2]),
            Style::Stone => ([0.15, 0.48], [0.20, 1.30], 1.2, [[0.42, 0.38, 0.30]; 2]),
            Style::Mesh => ([0.045, 0.26], [0.02, 1.38], 1.34, [CEMENT, [0.12, 0.13, 0.13]]),
            Style::Frame => ([0.09, 0.44], [0.025, 1.46], 1.42, [[0.31, 0.28, 0.22], [0.10, 0.12, 0.11]]),
            Style::Block => ([0.075, 0.38], [0.17, 1.56], 1.45, [[0.42, 0.35, 0.24]; 2]),
        };
        Built { wall, post, top, colours }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Bay,
    End,
    Gate,
    Wicket,
}
/// From a to b with the street on the right.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub part: Part,
    pub style: Style,
    /// Paint, and in steps of six its age.
    pub design: u16,
    /// Gates of iron rather than of laths.
    pub iron: bool,
    pub a: Point,
    pub b: Point,
    /// Which of the tile's plots it belongs to.
    pub plot: u32,
}
impl Piece {
    /// The level that a bay stands on: the ground at its higher end.
    pub fn level(&self, mut ground: impl FnMut(f64, f64) -> f64) -> f64 {
        let ends = if self.part == Part::End { [self.a, self.a] } else { [self.a, self.b] };
        ends.into_iter().map(|p| ground(p[0], p[1])).fold(f64::NEG_INFINITY, f64::max)
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Plot {
    #[serde(default)]
    pub ring: Vec<Point>,
    #[serde(default)]
    pub gate: Option<[f64; 3]>,
    #[serde(default)]
    pub strip: Option<serde_json::Value>,
}
impl Plot {
    /// Whether anything paved leads in from the gate: a drive, or a path where the house is near.
    fn paved(&self) -> bool {
        self.strip.as_ref().is_some_and(|v| !matches!(v, serde_json::Value::Null | serde_json::Value::Bool(false)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Quarter {
    /// Colonies and garden cities: laths on low walls.
    Garden,
    /// Rendered posts and wrought iron.
    Grand,
    /// The Baba estate and its like.
    Modern,
    /// Family houses anywhere else.
    Suburb,
}
/// Longitude, latitude and radius (m).
const QUARTERS: [(f64, f64, f64, Quarter); 18] = [
    (14.3880, 50.1168, 520., Quarter::Modern), // Baba
    (14.3765, 50.0945, 800., Quarter::Garden), // Ořechovka, Střešovice
    (14.3765, 50.1060, 900., Quarter::Garden), // Hanspaulka
    (14.4060, 50.1050, 700., Quarter::Grand),  // Bubeneč
    (14.3560, 50.0850, 800., Quarter::Garden), // Břevnov
    (14.4830, 50.0475, 750., Quarter::Garden), // Spořilov
    (14.4660, 50.0735, 550., Quarter::Grand),  // Vinohrady, round Hradešínská
    (14.4930, 50.0740, 900., Quarter::Garden), // Strašnice
    (14.5060, 50.0570, 850., Quarter::Garden), // Zahradní Město
    (14.3870, 50.0750, 650., Quarter::Grand),  // Hřebenka
    (14.3880, 50.0635, 650., Quarter::Garden), // Malvazinky
    (14.3890, 50.0335, 650., Quarter::Modern), // Barrandov's villas
    (14.4230, 50.0400, 900., Quarter::Garden), // Podolí and Braník
    (14.4430, 50.0370, 750., Quarter::Garden), // Krč
    (14.4170, 50.0230, 650., Quarter::Garden), // Hodkovičky
    (14.4200, 50.1190, 900., Quarter::Grand),  // Troja
    (14.4500, 50.1250, 800., Quarter::Garden), // Kobylisy
    (14.6690, 50.0880, 1500., Quarter::Garden), // Klánovice
];

fn unit([x, y]: Point, salt: u32) -> f64 {
    Random::new(lattice_seed((x * 10.).round() as i32, (y * 10.).round() as i32, 0x51a7) ^ salt).next_unit()
}
fn choose(quarter: Quarter, u: f64) -> Style {
    let shares: [f64; 9] = match quarter {
        Quarter::Garden => [0.33, 0.20, 0.20, 0.07, 0.0, 0.13, 0.07, 0.0, 0.0],
        Quarter::Grand => [0.10, 0.12, 0.04, 0.12, 0.42, 0.20, 0.0, 0.0, 0.0],
        Quarter::Modern => [0.10, 0.04, 0.18, 0.24, 0.0, 0.08, 0.36, 0.0, 0.0],
        Quarter::Suburb => [0.07, 0.02, 0.11, 0.04, 0.0, 0.02, 0.22, 0.29, 0.23],
    };
    let mut left = u;
    for (style, share) in STYLES.into_iter().zip(shares) {
        if left < share {
            return style;
        }
        left -= share;
    }
    Style::Brick
}
/// White, green, brown, near black, cream and grey-green, and an age from 0 to 4.
fn paint(style: Style, u: f64, age: f64) -> u16 {
    if style == Style::Frame {
        // Steel takes other paints: the remainder by five is green, grey or now and then blue.
        return [3, 8, 13, 3, 4, 9, 14, 2][(u * 8.) as usize];
    }
    let kind = match style {
        Style::Brick | Style::Stone => [0, 0, 0, 0, 0, 4, 1, 2][(u * 8.) as usize],
        Style::Slim => [3, 3, 2, 2, 1, 5, 3, 0][(u * 8.) as usize],
        Style::Block => [2, 2, 4, 4, 2, 3, 5, 2][(u * 8.) as usize],
        _ => [1, 1, 2, 2, 0, 0, 5, 3][(u * 8.) as usize],
    };
    kind + 6 * [0, 0, 1, 1, 1, 2, 2, 2, 3, 4][(age * 10.) as usize]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn len(a: Point) -> f64 {
    a[0].hypot(a[1])
}
fn lerp(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
/// The nearest place on a segment, how far off, and the segment's direction.
fn nearest(p: Point, a: Point, b: Point) -> (Point, f64, Point) {
    let d = sub(b, a);
    let l2 = d[0] * d[0] + d[1] * d[1];
    let q = sub(p, a);
    let at = lerp(a, b, if l2 > 0. { ((q[0] * d[0] + q[1] * d[1]) / l2).clamp(0., 1.) } else { 0. });
    let l = l2.sqrt().max(1e-9);
    (at, len(sub(p, at)), [d[0] / l, d[1] / l])
}
struct Box2([f64; 4]);
impl Box2 {
    fn round(points: &[Point], pad: f64) -> Self {
        let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in points {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
        Self([b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad])
    }
    fn meets(&self, points: &[Point]) -> bool {
        let o = Self::round(points, 0.).0;
        o[0] <= self.0[2] && o[2] >= self.0[0] && o[1] <= self.0[3] && o[3] >= self.0[1]
    }
}
fn indoors(houses: &[&Polygon], p: Point, pad: f64) -> bool {
    houses.iter().any(|h| {
        in_polygon(h, p[0], p[1])
            || pad > 0.
                && h.first().is_some_and(|r| (0..r.len()).any(|i| nearest(p, r[i], r[(i + 1) % r.len()]).1 < pad))
    })
}

/// A stretch of one plot's edge, along the pavement on its right.
struct Run {
    points: Vec<Point>,
    along: Vec<f64>,
}
impl Run {
    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.)
    }
    fn at(&self, s: f64) -> Point {
        let i = self.along.partition_point(|v| *v <= s).clamp(1, self.points.len() - 1);
        let (a, b) = (self.along[i - 1], self.along[i]);
        lerp(self.points[i - 1], self.points[i], ((s - a) / (b - a).max(1e-9)).clamp(0., 1.))
    }
    fn push(&mut self, p: Point) {
        let s = self.points.last().map_or(0., |q| self.length() + len(sub(p, *q)));
        self.points.push(p);
        self.along.push(s);
    }
    /// Where along it the point lies, and how far off.
    fn project(&self, p: Point) -> (f64, f64) {
        self.points.windows(2).zip(&self.along).fold((0., f64::INFINITY), |best, (w, s)| {
            let (q, d, _) = nearest(p, w[0], w[1]);
            if d < best.1 { (s + len(sub(q, w[0])), d) } else { best }
        })
    }
}

struct Survey<'a> {
    streets: Vec<([Point; 2], f64)>,
    /// Drives and paths that lead in.
    ways: Vec<[Point; 2]>,
    houses: Vec<&'a Polygon>,
    carriageways: Vec<&'a Polygon>,
    /// Garden walls that the survey has already.
    walls: Vec<[Point; 2]>,
    /// The tile's: it knows no ground beyond.
    within: [f64; 4],
    plots: &'a [Plot],
}
impl<'a> Survey<'a> {
    fn new(t: &'a TileMetadata, plots: &'a [Plot]) -> Self {
        let pairs = |s: &crate::roads::Street| s.pts.windows(2).map(|w| [w[0], w[1]]).collect::<Vec<_>>();
        let street = |s: &&crate::roads::Street| {
            matches!(s.hw.as_str(), "residential" | "living_street" | "unclassified" | "tertiary" | "secondary" | "primary" | "tertiary_link")
        };
        Self {
            streets: t.drive.iter().filter(street).filter(|s| !s.tunnel && !s.bridge)
                .flat_map(|s| pairs(s).into_iter().map(move |p| (p, s.width.unwrap_or(6.)))).collect(),
            ways: t.drive.iter().filter(|s| !street(s)).chain(&t.walk).flat_map(pairs).collect(),
            houses: t.buildings.iter().map(|b| &b.rings).chain(&t.solid).collect(),
            carriageways: ["road", "sett", "dirt"].iter().filter_map(|k| t.roads.get(*k)).chain(t.areas.get("parking")).flatten().collect(),
            walls: t.walls.iter().flat_map(|w| w.pts.windows(2)).map(|w| [w[0], w[1]]).collect(),
            within: t.r#box,
            plots,
        }
    }
    /// Whether a car has room between plot `n`'s gate and the first house behind it.
    fn drive(&self, n: usize) -> bool {
        let plot = &self.plots[n];
        let Some([x, y, heading]) = plot.gate.filter(|_| plot.paved()) else { return false };
        let reach = [[x, y], [x + heading.cos() * DRIVE_ROOM, y + heading.sin() * DRIVE_ROOM]];
        let near = Box2::round(&reach, 1.);
        let houses: Vec<_> = self.houses.iter().copied().filter(|h| h.first().is_some_and(|r| near.meets(r))).collect();
        !(1..=24).any(|k| indoors(&houses, lerp(reach[0], reach[1], f64::from(k) / 24. * 0.98), 0.))
    }
    /// Runs of plot `n`'s edge that face a street with nothing in between.
    fn runs(&self, n: usize) -> Vec<Run> {
        let ring = &self.plots[n].ring;
        let around = Box2::round(ring, 14.);
        let streets: Vec<_> = self.streets.iter().filter(|s| around.meets(&s.0)).collect();
        if streets.is_empty() || ring.len() < 3 {
            return Vec::new();
        }
        let ways: Vec<_> = self.ways.iter().filter(|w| around.meets(&w[..])).collect();
        let houses: Vec<_> = self.houses.iter().copied().filter(|h| h.first().is_some_and(|r| around.meets(r))).collect();
        let roads: Vec<_> = self.carriageways.iter().copied().filter(|h| h.first().is_some_and(|r| around.meets(r))).collect();
        let walls: Vec<_> = self.walls.iter().filter(|w| around.meets(&w[..])).collect();
        let [x0, y0, x1, y1] = self.within;
        let others: Vec<_> = self.plots.iter().enumerate().filter(|(i, p)| *i != n && around.meets(&p.ring)).map(|(_, p)| vec![p.ring.clone()]).collect();
        // Walk round with the garden on the left, so that the street is on the right.
        let area: f64 = (0..ring.len()).map(|i| ring[i][0] * ring[(i + 1) % ring.len()][1] - ring[(i + 1) % ring.len()][0] * ring[i][1]).sum();
        let mut ring = ring.clone();
        if area < 0. {
            ring.reverse();
        }
        if ring.first() == ring.last() {
            ring.pop();
        }
        let faces = |m: Point, way: Point| -> bool {
            if m[0] < x0 - 1. || m[0] > x1 + 1. || m[1] < y0 - 1. || m[1] > y1 + 1. {
                return false;
            }
            let mut best = (f64::INFINITY, m);
            for (s, width) in &streets {
                let (at, d, dir) = nearest(m, s[0], s[1]);
                if d < width / 2. + 6.5 && d < best.0 && (way[0] * dir[0] + way[1] * dir[1]).abs() > 0.8 {
                    best = (d, at);
                }
            }
            let (d, at) = best;
            if !d.is_finite() || d < 0.5 {
                return false;
            }
            let out = [(at[0] - m[0]) / d, (at[1] - m[1]) / d];
            let step = |s: f64| [m[0] + out[0] * s, m[1] + out[1] * s];
            // The street is on the right.
            out[0] * way[1] - out[1] * way[0] > 0.3
                && !indoors(&houses, m, 0.45)
                && !indoors(&houses, step(1.2), 0.)
                && !indoors(&houses, step(2.6), 0.)
                // Where a road runs on this side as well, the plot's edge is out of date.
                && !indoors(&roads, m, 0.)
                && !indoors(&roads, step(-0.5), 0.)
                && !others.iter().any(|r| in_polygon(r, step(0.5)[0], step(0.5)[1]))
                && !ways.iter().any(|w| {
                    let (_, d, dir) = nearest(m, w[0], w[1]);
                    d < 1.2 && (way[0] * dir[0] + way[1] * dir[1]).abs() < 0.7
                })
                && !walls.iter().any(|w| {
                    let (_, d, dir) = nearest(m, w[0], w[1]);
                    d < 0.8 && (way[0] * dir[0] + way[1] * dir[1]).abs() > 0.8
                })
        };
        let mut runs: Vec<Run> = Vec::new();
        let mut last: Option<Point> = None; // the direction, while the run goes on
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let l = len(sub(b, a));
            if l < 0.05 {
                continue;
            }
            let way = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let steps = (l / 0.8).ceil().max(1.) as usize;
            for k in 0..steps {
                let (p, q) = (lerp(a, b, k as f64 / steps as f64), lerp(a, b, (k + 1) as f64 / steps as f64));
                if !faces(lerp(p, q, 0.5), way) {
                    last = None;
                    continue;
                }
                // A corner ends a run; a bend does not.
                if last.is_none_or(|d| d[0] * way[0] + d[1] * way[1] < 0.93) {
                    runs.push(Run { points: vec![p], along: vec![0.] });
                }
                last = Some(way);
                runs.last_mut().unwrap().push(q);
            }
        }
        // One that goes on over the ring's first corner.
        if runs.len() > 1 && last.is_some() && runs[0].points[0] == ring[0] && {
            let r = &runs[0].points;
            let (d, l) = (sub(r[1], r[0]), len(sub(r[1], r[0])));
            last.is_some_and(|w| (d[0] * w[0] + d[1] * w[1]) / l > 0.93)
        } {
            let first = runs.remove(0);
            let end = runs.last_mut().unwrap();
            first.points[1..].iter().for_each(|p| end.push(*p));
        }
        runs.retain(|r| r.length() > 0.9);
        runs
    }
}

struct Plan {
    pieces: Vec<Piece>,
    rows: Vec<Barrier>,
    /// Openings where the map has none, for the hedges behind.
    openings: Vec<[Point; 2]>,
    fronts: Vec<[Point; 2]>,
}
impl Plan {
    fn plot(&mut self, survey: &Survey, n: usize, quarter: Quarter) {
        let plot = &survey.plots[n];
        let drive = survey.drive(n);
        let runs = survey.runs(n);
        let own = plot.gate.map_or(plot.ring[0], |g| [g[0], g[1]]);
        // Builders fenced a whole street at once, and some owners have done it over since.
        let cell = [(own[0] / 110.).floor() * 110., (own[1] / 110.).floor() * 110.];
        let same = unit(own, 0xf1) < 0.62;
        // In the suburbs some streets, and some owners, have only what the map gives them.
        if quarter == Quarter::Suburb && unit(if same { cell } else { own }, 0xf9) < 0.28 {
            return;
        }
        let style = match unit(own, 0xf8) {
            // A few old villas have lost their fence to a later one.
            u if quarter != Quarter::Suburb && !same && u < 0.11 => Style::Frame,
            u if quarter != Quarter::Suburb && !same && u < 0.2 => Style::Block,
            _ => choose(quarter, unit(if same { cell } else { own }, 0xf2)),
        };
        let colour = if same && unit(cell, 0xf3) < 0.6 { cell } else { own };
        let design = paint(style, unit(colour, 0xf4), unit(own, 0xf5));
        let iron = match style {
            Style::Iron | Style::Bars => true,
            Style::Mesh => true,
            _ => unit(own, 0xf6) < 0.3,
        };
        let gate = plot.gate.and_then(|g| {
            runs.iter().enumerate().map(|(i, r)| (i, r.project([g[0], g[1]]))).filter(|(_, (_, d))| *d < 1.6)
                .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
        });
        for (i, run) in runs.iter().enumerate() {
            let full = run.length();
            for w in run.points.windows(2) {
                self.fronts.push([w[0], w[1]]);
            }
            // Neighbours' posts stand side by side.
            let (lo, hi) = (0.24, full - 0.24);
            let mut spans = vec![(lo, hi)];
            if let Some((k, (s, _))) = gate
                && k == i
            {
                let mut cut = |a: f64, b: f64, part: Part| {
                    self.pieces.push(Piece { part, style, design, iron, a: run.at(a), b: run.at(b), plot: n as u32 });
                    let (before, after) = (spans[0], *spans.last().unwrap());
                    if part == Part::Gate {
                        spans = vec![(before.0, a), (b, after.1)];
                    } else if b <= after.0 + 1e-6 || spans.len() == 1 || a < after.0 {
                        let s = &mut spans[0];
                        let rest = (b, s.1);
                        s.1 = a;
                        // Even with nothing left of the run a post stands there.
                        spans.insert(1, rest);
                    } else {
                        let s = spans.last_mut().unwrap();
                        let rest = (b, s.1);
                        s.1 = a;
                        spans.push(rest);
                    }
                };
                if drive && hi - lo >= GATE {
                    let a = (s - GATE / 2.).clamp(lo, hi - GATE);
                    cut(a, a + GATE, Part::Gate);
                    if (a + GATE / 2. - s).abs() > 0.3 {
                        self.openings.push([run.at(a), run.at(a + GATE)]);
                    }
                    // Most have a gate for people beside the one for the car.
                    let (left, right) = (a - lo, hi - a - GATE);
                    if left.max(right) > WICKET + BAY && unit(own, 0xf7) < 0.7 {
                        let w = if right >= left { a + GATE } else { a - WICKET };
                        cut(w, w + WICKET, Part::Wicket);
                        self.openings.push([run.at(w), run.at(w + WICKET)]);
                    }
                } else if hi - lo >= WICKET {
                    let a = (s - WICKET / 2.).clamp(lo, hi - WICKET);
                    cut(a, a + WICKET, Part::Wicket);
                    if (a + WICKET / 2. - s).abs() > 0.3 {
                        self.openings.push([run.at(a), run.at(a + WICKET)]);
                    }
                }
            }
            for (from, to) in spans {
                let l = to - from;
                if l < -0.01 {
                    continue;
                }
                let end = |s: f64| Piece { part: Part::End, style, design, iron, a: run.at(s), b: run.at((s + 0.5).min(full + 0.5)), plot: n as u32 };
                if l < 0.6 {
                    // No room for a panel: only the gate's post, or the two.
                    self.pieces.push(Piece { b: run.at(from + 0.3), ..end(from) });
                    if l > 0.42 {
                        self.pieces.push(Piece { a: run.at(to), b: run.at(to + 0.3), ..end(to) });
                    }
                    continue;
                }
                let bays = (l / BAY).round().max(1.) as usize;
                let mut pts = vec![run.at(from)];
                for k in 0..bays {
                    let q = run.at(from + l * (k + 1) as f64 / bays as f64);
                    self.pieces.push(Piece { part: Part::Bay, style, design, iron, a: pts[k], b: q, plot: n as u32 });
                    pts.push(q);
                }
                // The first post keeps its breadth where a short bay is squeezed.
                let (p, q) = (pts[bays - 1], pts[bays]);
                if l / (bays as f64) < 0.75 * BAY {
                    self.pieces.push(Piece { a: pts[0], b: pts[1], ..end(from) });
                }
                self.pieces.push(Piece { a: q, b: [2. * q[0] - p[0], 2. * q[1] - p[1]], ..end(to) });
                self.rows.push(Barrier { level: None, s: None, pts, kind: KIND.into(), h: Some(style.built().top), look: Some(f64::from(style as u8)) });
            }
        }
    }
    /// The map's own fences and hedges along these fronts: a fence goes, a hedge moves in.
    fn clear(&self, rows: Vec<Barrier>) -> Vec<Barrier> {
        let mut out = Vec::with_capacity(rows.len());
        let along = |p: Point, d: Point| {
            self.fronts.iter().filter_map(|f| {
                let (at, off, dir) = nearest(p, f[0], f[1]);
                (off < 0.8 && (d[0] * dir[0] + d[1] * dir[1]).abs() > 0.93).then_some((off, at, dir))
            }).min_by(|a, b| a.0.total_cmp(&b.0))
        };
        for row in rows {
            let hedge = row.kind == "hedge";
            if !hedge && row.kind != "fence" || row.pts.len() < 2 {
                out.push(row);
                continue;
            }
            let all: Vec<_> = row.pts.windows(2).map(|w| {
                let l = len(sub(w[1], w[0])).max(1e-9);
                along(lerp(w[0], w[1], 0.5), [(w[1][0] - w[0][0]) / l, (w[1][1] - w[0][1]) / l])
            }).collect();
            if all.iter().all(Option::is_none) {
                out.push(row);
                continue;
            }
            let mut part: Vec<Point> = Vec::new();
            let mut turned: Option<Point> = None; // the last front's direction
            let mut flush = |part: &mut Vec<Point>| {
                let pts = std::mem::take(part);
                if pts.len() > 1 {
                    out.push(Barrier { pts, kind: row.kind.clone(), ..row });
                }
            };
            for (w, front) in row.pts.windows(2).zip(&all) {
                let before = turned.take();
                let Some((_, _, dir)) = front else {
                    if part.is_empty() {
                        part.push(w[0]);
                    }
                    part.push(w[1]);
                    continue;
                };
                if !hedge {
                    flush(&mut part);
                    continue;
                }
                // The garden is on the left of the front's direction.
                let inward = [-dir[1] * 0.62, dir[0] * 0.62];
                let mut line = w.iter().map(|p| [p[0] + inward[0], p[1] + inward[1]]).collect::<Vec<Point>>();
                turned = Some(*dir);
                if let Some(d) = before.filter(|_| !part.is_empty()) {
                    // Round a corner both rows end where their new lines cross.
                    let turn = d[0] * dir[0] + d[1] * dir[1];
                    if turn > -0.5 {
                        let k = 1. / (1. + turn);
                        line[0] = [w[0][0] + (inward[0] - d[1] * 0.62) * k, w[0][1] + (inward[1] + d[0] * 0.62) * k];
                    }
                }
                let l = len(sub(line[1], line[0]));
                let mut cuts: Vec<(f64, f64)> = self.openings.iter().filter_map(|c| {
                    let (m, half) = (lerp(c[0], c[1], 0.5), len(sub(c[1], c[0])) / 2. + 0.17);
                    let (at, off, _) = nearest(m, line[0], line[1]);
                    (off < 1.2).then(|| len(sub(at, line[0]))).map(|s| (s - half, s + half))
                }).collect();
                cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut from = 0.;
                if part.is_empty() {
                    part.push(line[0]);
                } else {
                    *part.last_mut().unwrap() = line[0];
                }
                for (a, b) in cuts {
                    if a > from + 0.3 {
                        part.push(lerp(line[0], line[1], (a / l).min(1.)));
                    } else if part.len() == 1 {
                        part.pop();
                    }
                    flush(&mut part);
                    from = b.min(l);
                    part.push(lerp(line[0], line[1], from / l));
                }
                if l > from + 0.05 {
                    part.push(line[1]);
                }
            }
            flush(&mut part);
        }
        out
    }
}

/// Plans the tile's fences, and changes its walls and fences to match.
pub(crate) fn plan(index: &MapIndex, t: &mut TileMetadata, cancel: &dyn Fn() -> bool) -> Result<Vec<Piece>> {
    let plots = std::mem::take(&mut t.plots);
    if plots.is_empty() {
        return Ok(Vec::new());
    }
    let projection = index.projection()?;
    let mut quarters = Vec::new();
    for (lon, lat, r, q) in QUARTERS {
        let c = projection.to_local(lon, lat)?;
        let [x0, y0, x1, y1] = t.r#box;
        if (c[0] - c[0].clamp(x0 - 40., x1 + 40.)).hypot(c[1] - c[1].clamp(y0 - 40., y1 + 40.)) < r {
            quarters.push((c, r, q));
        }
    }
    let mut plan = Plan { pieces: Vec::new(), rows: Vec::new(), openings: Vec::new(), fronts: Vec::new() };
    let survey = Survey::new(t, &plots);
    for (n, plot) in plots.iter().enumerate() {
        ensure!(!cancel(), "villa fences cancelled");
        ensure!(plot.ring.iter().flatten().all(|v| v.is_finite()), "villa plot coordinates");
        let Some(p) = plot.ring.first() else { continue };
        if plan.pieces.len() + 64 >= MAX_PIECES {
            break;
        }
        plan.plot(&survey, n, quarters.iter().find(|(c, r, _)| len(sub(*p, *c)) < *r).map_or(Quarter::Suburb, |q| q.2));
    }
    plan.pieces.truncate(MAX_PIECES);
    if plan.pieces.is_empty() {
        return Ok(Vec::new());
    }
    t.fences = plan.clear(std::mem::take(&mut t.fences));
    t.walls.append(&mut plan.rows);
    plan.pieces.shrink_to_fit();
    Ok(plan.pieces)
}

/// Half the thickness of a row's wall.
pub(crate) fn half(row: &Barrier) -> f64 {
    STYLES[(row.look.unwrap_or(0.) as usize).min(STYLES.len() - 1)].built().wall[0]
}
/// The row's line without the bays' joints, for masks that keep things off it.
pub(crate) fn outline(row: &Barrier) -> Vec<Point> {
    if row.kind != KIND {
        return row.pts.clone();
    }
    let mut out: Vec<Point> = Vec::new();
    for (i, p) in row.pts.iter().enumerate() {
        let straight = out.last().zip(row.pts.get(i + 1)).is_some_and(|(a, b)| nearest(*p, *a, *b).1 < 0.02);
        if !straight {
            out.push(*p);
        }
    }
    out
}

/// The walls and posts of one row, and with `solid` the panels over them, as triangles in
/// (east, north, up) for the collider.
pub(crate) fn masonry(mesh: &mut Mesh, row: &Barrier, height: &dyn Fn(f64, f64) -> f64, solid: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>) -> Result<()> {
    let style = STYLES[(row.look.unwrap_or(0.) as usize).min(STYLES.len() - 1)];
    let b = style.built();
    let mut block = |mesh: &mut Mesh, a: Point, c: Point, half: f64, low: [f64; 2], top: f64, colour: [f32; 3], ends: bool| -> Result<()> {
        let l = len(sub(c, a)).max(1e-9);
        let n = [(c[1] - a[1]) / l * half, -(c[0] - a[0]) / l * half];
        let corners = [[a[0] + n[0], a[1] + n[1]], [c[0] + n[0], c[1] + n[1]], [c[0] - n[0], c[1] - n[1]], [a[0] - n[0], a[1] - n[1]]];
        let at = |k: usize, z: f64| [corners[k % 4][0], corners[k % 4][1], z];
        let mut face = |q: [[f64; 3]; 4], normal: [f64; 3]| -> Result<()> {
            for ids in [[0, 1, 2], [0, 2, 3]] {
                let t = ids.map(|i| q[i]);
                solid(t)?;
                for p in t {
                    mesh.vertices.push(crate::Vertex {
                        position: [p[0] as f32, p[2] as f32, -p[1] as f32],
                        normal: [normal[0] as f32, normal[2] as f32, -normal[1] as f32],
                        color: colour,
                        uv: [0.; 2],
                    });
                }
            }
            Ok(())
        };
        let (u, v) = ([(c[0] - a[0]) / l, (c[1] - a[1]) / l], [n[0] / half, n[1] / half]);
        let foot = |k: usize| at(k, low[usize::from(k == 1 || k == 2)]);
        face([foot(0), foot(1), at(1, top), at(0, top)], [v[0], v[1], 0.])?;
        face([foot(2), foot(3), at(3, top), at(2, top)], [-v[0], -v[1], 0.])?;
        if ends {
            face([foot(1), foot(2), at(2, top), at(1, top)], [u[0], u[1], 0.])?;
            face([foot(3), foot(0), at(0, top), at(3, top)], [-u[0], -u[1], 0.])?;
        }
        face([at(0, top), at(1, top), at(2, top), at(3, top)], [0., 0., 1.])
    };
    let mut panels = Vec::new();
    for (k, w) in row.pts.windows(2).enumerate() {
        let z = [height(w[0][0], w[0][1]), height(w[1][0], w[1][1])];
        ensure!(z.iter().all(|z| z.is_finite()), "villa fence ground");
        let level = z[0].max(z[1]);
        // Only just into the ground: its depth lies 0.3 m low, so what is buried would show in front of it.
        let low = z.map(|z| z - 0.02);
        block(mesh, w[0], w[1], b.wall[0], low, level + b.wall[1], b.colours[0], false)?;
        let l = len(sub(w[1], w[0])).max(1e-9);
        let d = [(w[1][0] - w[0][0]) / l * b.post[0], (w[1][1] - w[0][1]) / l * b.post[0]];
        let mut post = |mesh: &mut Mesh, p: Point, ground: f64| {
            block(mesh, [p[0] - d[0], p[1] - d[1]], [p[0] + d[0], p[1] + d[1]], b.post[0], [ground - 0.02; 2], level + b.post[1], b.colours[1], true)
        };
        post(mesh, w[0], z[0])?;
        if k + 2 == row.pts.len() {
            post(mesh, w[1], z[1])?;
        }
        let at = |p: Point, z: f64| [p[0], p[1], z];
        panels.push([at(w[0], level), at(w[1], level), at(w[1], level + b.top), at(w[0], level + b.top)]);
    }
    for q in panels {
        for ids in [[0, 1, 2], [0, 2, 3], [2, 1, 0], [3, 2, 0]] {
            solid(ids.map(|i| q[i]))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tile() -> TileMetadata {
        serde_json::from_value(serde_json::json!({
            "i": 0, "j": 0, "box": [0., 0., 100., 100.],
            "drive": [{"hw": "residential", "pts": [[0., 10.], [100., 10.]], "width": 6.}],
            "buildings": [{"rings": [[[20., 24.], [30., 24.], [30., 34.], [20., 34.]]]}],
            "fences": [
                {"kind": "hedge", "h": 1.5, "pts": [[10., 16.], [23.4, 16.]]},
                {"kind": "hedge", "h": 1.5, "pts": [[26.6, 16.], [40., 16.], [40., 40.]]},
                {"kind": "fence", "h": 1.5, "pts": [[10., 16.], [10., 40.]]},
                {"kind": "fence", "h": 1.5, "pts": [[41., 16.05], [60., 16.05]]}],
        })).unwrap()
    }
    fn made(style: Quarter) -> (Plan, TileMetadata) {
        let plots: Vec<Plot> = serde_json::from_value(serde_json::json!([
            {"ring": [[10., 16.], [10., 40.], [40., 40.], [40., 16.]], "gate": [25., 16., 1.57], "strip": 1},
            {"ring": [[40., 16.], [40., 40.], [60., 40.], [60., 16.]], "gate": [50., 16., 1.57]}])).unwrap();
        let mut t = tile();
        let mut plan = Plan { pieces: vec![], rows: vec![], openings: vec![], fronts: vec![] };
        let survey = Survey::new(&t, &plots);
        for n in 0..2 {
            plan.plot(&survey, n, style);
        }
        t.fences = plan.clear(std::mem::take(&mut t.fences));
        (plan, t)
    }
    #[test]
    fn a_front_is_closed_from_corner_to_corner_but_for_its_gates() {
        for quarter in [Quarter::Garden, Quarter::Grand, Quarter::Modern] {
            let (plan, t) = made(quarter);
            let count = |part| plan.pieces.iter().filter(|p| p.part == part).count();
            assert_eq!(count(Part::Gate), 1);
            assert!((1..=2).contains(&count(Part::Wicket)));
            let mut covered = 0.;
            for p in plan.pieces.iter().filter(|p| p.part != Part::End) {
                assert!((p.a[1] - 16.).abs() < 1e-9 && (p.b[1] - 16.).abs() < 1e-9);
                assert!(p.b[0] < p.a[0] || p.b[0] > p.a[0]);
                // The street, to the south, is on the right.
                assert!(p.b[0] > p.a[0], "{p:?}");
                if p.part == Part::Bay {
                    assert!((0.5..=3.9).contains(&(p.b[0] - p.a[0])));
                }
                covered += p.b[0] - p.a[0];
            }
            assert!((covered - (50. - 4. * 0.24)).abs() < 1.3, "{covered}");
            // The gate for the car is where the map has it.
            let g = plan.pieces.iter().find(|p| p.part == Part::Gate).unwrap();
            assert!(((g.a[0] + g.b[0]) / 2. - 25.).abs() < 1e-6 && (g.b[0] - g.a[0] - GATE).abs() < 1e-6);
            // Hedges stand behind, the fence between the gardens stays, the one in front goes.
            let hedges: Vec<_> = t.fences.iter().filter(|r| r.kind == "hedge").collect();
            assert!(hedges.iter().flat_map(|r| &r.pts).all(|p| p[1] > 16.5));
            let fences: Vec<_> = t.fences.iter().filter(|r| r.kind == "fence").collect();
            assert_eq!(fences.len(), 1);
            assert_eq!(fences[0].pts, [[10., 16.], [10., 40.]]);
            // A wicket opens the hedge too.
            for w in &plan.openings {
                let m = lerp(w[0], w[1], 0.5);
                assert!(hedges.iter().flat_map(|r| r.pts.windows(2)).all(|s| nearest(m, s[0], s[1]).1 > 0.8 ));
            }
        }
    }
    #[test]
    fn masonry_climbs_in_steps_and_reaches_the_ground() {
        let (plan, _) = made(Quarter::Garden);
        let ground = |x: f64, _: f64| x * 0.1;
        for row in &plan.rows {
            let mut mesh = Mesh::default();
            let mut solid = Vec::new();
            masonry(&mut mesh, row, &ground, &mut |t| { solid.push(t); Ok(()) }).unwrap();
            assert!(solid.len() * 3 > mesh.vertices.len());
            for t in &solid {
                for p in t {
                    let up = p[2] - ground(p[0], p[1]);
                    assert!((-0.06..2.3).contains(&up), "{up}");
                }
            }
        }
    }
}
