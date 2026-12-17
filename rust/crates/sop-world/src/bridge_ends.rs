//! Ground.ts openSides and deckMeet. The exposed riding height stays
//! separate from the recessed concrete underneath the finished asphalt.
use crate::{
    bounded::World,
    bridges::{self, Side},
    source_math::hypot2,
};
use anyhow::{Result, ensure};
type P = [f64; 2];
#[derive(Clone, Copy)]
pub(crate) enum Treatment {
    Ordinary,
    Steel,
    Track,
    Face([f64; 2]),
    Flush,
    Hidden,
}
#[derive(Default)]
pub(crate) struct Ends {
    pub(crate) sides: Vec<(Side, Treatment)>,
    flush: Vec<usize>,
}
fn gap(t: f64, h: f64) -> f64 {
    if t.is_finite() && (t - h).abs() < 0.3 {
        t - h
    } else {
        0.
    }
}
pub(crate) fn end_height(
    terrain: &dyn Fn(f64, f64) -> f64,
    x: f64,
    y: f64,
    n: P,
    h: f64,
    t: f64,
) -> f64 {
    if gap(t, h) == 0. {
        return 0.;
    }
    let [u, v] = outside([x, y], n, 0.03);
    let at = terrain(u, v);
    if (at - h).abs() < 0.3 {
        at - 0.015 - h
    } else {
        0.
    }
}
fn outside(p: P, n: P, d: f64) -> P {
    [p[0] + n[0] * d, p[1] + n[1] * d]
}
fn mid(a: P, b: P) -> P {
    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]
}
fn crossed(a: P, b: P, tracks: &[&[P]]) -> bool {
    let (sx, sy) = (b[0] - a[0], b[1] - a[1]);
    let sl = hypot2(sx, sy);
    if sl < 1e-6 {
        return false;
    }
    let g = 2.2 / sl;
    let (ax, ay) = (a[0] - sx * g, a[1] - sy * g);
    let (px, py) = (sx * (1. + 2. * g), sy * (1. + 2. * g));
    tracks.iter().any(|r| {
        r.windows(2).any(|s| {
            let (wx, wy) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
            let wl = hypot2(wx, wy);
            if wl < 1e-6 {
                return false;
            }
            let (cx, cy) = (s[0][0] - wx / wl, s[0][1] - wy / wl);
            let (wx, wy) = (wx * (1. + 2. / wl), wy * (1. + 2. / wl));
            let den = wx * py - wy * px;
            if den.abs() < 0.5 * (wl + 2.) * sl * (1. + 2. * g) {
                return false;
            }
            let t = ((ax - cx) * py - (ay - cy) * px) / den;
            let u = ((ax - cx) * wy - (ay - cy) * wx) / den;
            (0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)
        })
    })
}
struct Paths<'a> {
    streets: Vec<(&'a [P], f64)>,
    openings: Vec<([P; 2], f64)>,
    walks: Vec<&'a [P]>,
    tracks: Vec<&'a [P]>,
    survey: Option<&'a bridges::DeckSurface>,
    stone: bool,
}
impl Paths<'_> {
    fn treatment(&self, s: &Side, meets: bool, t: &dyn Fn(f64, f64) -> f64) -> Treatment {
        let Side {
            a,
            b,
            ha,
            hb,
            out: n,
        } = *s;
        let m = mid(a, b);
        let points = [(a, ha), (b, hb), (m, (ha + hb) / 2.)];
        let ground = |p, d| {
            let [x, y] = outside(p, n, d);
            t(x, y)
        };
        let street = !self.streets.is_empty() || !self.openings.is_empty();
        if meets && self.survey.is_none() {
            return if points.iter().all(|&(p, h)| {
                ground(p, 0.) >= h - 0.35 && ground(p, 0.4) >= h - 0.35 && ground(p, 1.) >= h - 0.45
            }) {
                Treatment::Hidden
            } else {
                Treatment::Face([ha - 0.6, hb - 0.6])
            };
        }
        if !meets && crossed(a, b, &self.tracks) {
            return Treatment::Track;
        }
        let across = |line: &[P], width: f64| {
            line.windows(2).any(|pair| {
                let (p, r) = (pair[0], pair[1]);
                let (dx, dy) = (r[0] - p[0], r[1] - p[1]);
                let len = hypot2(dx, dy);
                sop_core::network::seg_dist(m[0], m[1], p, r) < width / 2.
                    && ((n[0] * dy - n[1] * dx) / if len == 0. { 1. } else { len }).abs() < 0.95
            })
        };
        let level = || {
            points
                .iter()
                .all(|&(p, h)| (ground(p, 0.5) - h).abs() < 0.3)
        };
        if meets
            || self.streets.iter().any(|&(p, w)| across(p, w))
            || self.openings.iter().any(|(p, w)| across(p, *w))
            || ((self.survey.is_some() || street && !self.stone) && level())
        {
            let (ta, tb) = (ground(a, 0.5), ground(b, 0.5));
            if gap(ta, ha) != 0. || gap(tb, hb) != 0. || (ta == ha && tb == hb) {
                return Treatment::Flush;
            }
            let below = |t: f64, h: f64| {
                if t.is_finite() {
                    h.min((h - 0.6).max(t - 0.03))
                } else {
                    h - 0.6
                }
            };
            let (la, lb) = (below(ta, ha), below(tb, hb));
            return if ha - la > 0.005 || hb - lb > 0.005 {
                Treatment::Face([la, lb])
            } else {
                Treatment::Hidden
            };
        }
        let beside = self.walks.iter().any(|line| {
            line.windows(2).any(|pair| {
                let (p, r) = (pair[0], pair[1]);
                let (dx, dy) = (r[0] - p[0], r[1] - p[1]);
                sop_core::network::seg_dist(m[0], m[1], p, r) <= 3.6
                    && (dx * n[0] + dy * n[1]).abs() < 0.45 * hypot2(dx, dy)
            })
        });
        if !self.stone
            && (street
                || beside
                || [0.18, 1.5, 3.]
                    .iter()
                    .any(|d| bridges::fitted(self.survey, m[0] - d * n[0], m[1] - d * n[1])))
        {
            Treatment::Steel
        } else {
            Treatment::Ordinary
        }
    }
}
impl Ends {
    pub(crate) fn bytes(&self) -> usize {
        self.sides.capacity() * size_of::<(Side, Treatment)>()
            + self.flush.capacity() * size_of::<usize>()
    }
    pub(crate) fn flush_count(&self) -> usize {
        self.flush.len()
    }
    pub(crate) fn meet(
        &self,
        x: f64,
        y: f64,
        height: &dyn Fn(f64, f64) -> f64,
        terrain: &dyn Fn(f64, f64) -> f64,
    ) -> (f64, f64) {
        let mut best = 3.;
        let mut nearest = None;
        for &i in &self.flush {
            let s = &self.sides[i].0;
            let d = sop_core::network::seg_dist(x, y, s.a, s.b);
            if d < best {
                best = d;
                nearest = Some(s)
            }
        }
        let Some(s) = nearest else { return (1., 0.) };
        let (dx, dy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
        let u = (((x - s.a[0]) * dx + (y - s.a[1]) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        let p = [s.a[0] + dx * u, s.a[1] + dy * u];
        let h = height(p[0], p[1]);
        let [a, b] = outside(p, s.out, 0.5);
        let lift = best / 3.;
        let offset = end_height(terrain, p[0], p[1], s.out, h, terrain(a, b));
        (lift, offset * (1. - lift))
    }
}
pub(crate) fn prepare(w: &World) -> Result<Vec<Ends>> {
    let t = &w.tiles[0].metadata;
    if w.levels.is_empty() {
        return Ok(Vec::new());
    }
    let stone = bridges::stone_levels(t, &w.levels)?;
    let lines = crate::roads::level_lines(t, &w.levels)?;
    let railway = t
        .station
        .as_ref()
        .and_then(|s| s.bridge_tracks.as_ref())
        .or(t.bridge_tracks.as_ref());
    let mut result = Vec::new();
    for (i, (s, l)) in t.structures.iter().zip(&w.levels).enumerate() {
        let mut ends = Ends::default();
        if s.kind == crate::levels::Kind::Bridge {
            let mut paths = Paths {
                streets: lines
                    .iter()
                    .filter(|e| e.level == i)
                    .filter_map(|e| Some((e.pts.as_slice(), t.drive[e.source].width?)))
                    .collect(),
                openings: w
                    .landings
                    .iter()
                    .filter_map(|p| p.opening(s.level))
                    .collect(),
                walks: Vec::new(),
                tracks: t
                    .rails
                    .iter()
                    .flatten()
                    .filter(|r| r.kind == "rail")
                    .map(|r| r.pts.as_slice())
                    .chain(
                        railway
                            .into_iter()
                            .flatten()
                            .filter(|r| r.level >= 0)
                            .map(|r| r.pts.as_slice()),
                    )
                    .collect(),
                survey: s.deck_surface.as_ref(),
                stone: stone.contains(&s.level),
            };
            paths.streets.extend(
                w.tram_parts.decks[i]
                    .iter()
                    .map(|line| (line.as_slice(), 3.5)),
            );
            if paths.streets.is_empty()
                && paths.survey.is_none()
                && !paths.stone
                && !s.roads
                && !railway.into_iter().flatten().any(|r| r.level == s.level)
            {
                paths.walks.extend(
                    t.path_bridges
                        .iter()
                        .filter(|p| p.level == s.level)
                        .map(|p| p.pts.as_slice()),
                );
            }
            let terrain = |x, y| w.deck_terrain(x, y);
            let height = |x, y| {
                let h = w.declared_level_sample(i, x, y).unwrap_or(f64::NAN);
                if h.is_nan() { terrain(x, y) } else { h }
            };
            for p in &s.polys {
                if crate::rokytka::span(p) {
                    continue;
                }
                let pieces = bridges::all_sides(
                    std::slice::from_ref(p),
                    t.r#box,
                    &l.mask,
                    &height,
                    &terrain,
                    paths.survey,
                )?;
                ensure!(
                    ends.sides.len() + pieces.len() <= 1_048_576,
                    "bridge side limit"
                );
                for (side, meets) in pieces {
                    let kind = paths.treatment(&side, meets, &terrain);
                    if matches!(kind, Treatment::Flush) {
                        ends.flush.push(ends.sides.len())
                    }
                    ends.sides.push((side, kind))
                }
            }
        }
        result.push(ends)
    }
    Ok(result)
}
