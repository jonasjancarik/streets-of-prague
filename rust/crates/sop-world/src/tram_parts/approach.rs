//! Ease a street-running tram onto a bridge. A coarse deck grid can dip
//! at the bank and then make up the whole climb in a single cell. Use
//! the measured street and deck slopes on either side of the join.
//! The ground, deck, rendered rails and bogie probes all use this curve.
use super::{Line, P, World};
use crate::source_math::hypot2;

const REACH: f64 = 16.;
const FALL: f64 = 4.;
const LANE: f64 = 3.25;

pub(super) struct Ramp {
    level: i32,
    cover: bool,
    outer: f64,
    end: P,
    into: P,
    street: f64,
    deck: f64,
    rise: f64,
    runout: f64,
}

impl Ramp {
    // An apron can extend by one traffic lane beyond the usual
    // track blending band. Bound extra TIN work to its neighbourhood.
    pub(super) fn overlaps(&self, points: &[P]) -> bool {
        let reach = REACH.hypot(FALL + LANE);
        (0..2).all(|axis| {
            points.iter().any(|p| p[axis] >= self.end[axis] - reach)
                && points.iter().any(|p| p[axis] <= self.end[axis] + reach)
        })
    }

    fn across(&self, u: f64, v: f64) -> f64 {
        let d = u * self.into[1] - v * self.into[0];
        if d * self.outer > 0. { (d.abs() - LANE).max(0.) } else { d.abs() }
    }

    // The usual deck finish stands a kerb above the slab. Ease that lift
    // in after the join so the street groove and the deck rail touch.
    pub(super) fn lift(&self, x: f64, y: f64, level: i32) -> f64 {
        if self.level != level {
            return 1.;
        }
        let (u, v) = (x - self.end[0], y - self.end[1]);
        let along = (u * self.into[0] + v * self.into[1]).abs();
        let across = self.across(u, v);
        let fade = if self.cover {
            ease((REACH - along) / 3.)
        } else {
            ease((9. - along) / 8.)
        };
        1. - 0.96 * fade * ease((FALL - across) / (FALL - 1.5))
    }

    // A short slab over an underpass (e.g. at Národní divadlo) is
    // mapped as a separate bridge in the middle of the street. Both
    // lips, and the complete deck between them, share the street grade.
    pub(super) fn cover(world: &World, level: usize, line: &[P], ground: &[Line]) -> Option<Self> {
        let (a, b) = (line[0], *line.last()?);
        let len = hypot2(b[0] - a[0], b[1] - a[1]);
        if !(2. ..=24.).contains(&len)
            || ![a, b].iter().all(|p| {
                ground
                    .iter()
                    .any(|l| l.first() == Some(p) || l.last() == Some(p))
            })
        {
            return None;
        }
        let into = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let end = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
        let [w, s, e, n] = world.tiles[0].metadata.r#box;
        for &[x, y] in line {
            let lip = world.declared_level_sample(level, x, y)?;
            let d = world.capture_height(x, y) - lip;
            if !d.is_finite()
                || d.abs() > 0.35
                || ((x - end[0]) * into[1] - (y - end[1]) * into[0]).abs() > 0.5
            {
                return None;
            }
        }
        let road = |t: f64| {
            let [x, y] = [end[0] + t * into[0], end[1] + t * into[1]];
            if x < w + FALL || x > e - FALL || y < s + FALL || y > n - FALL {
                return None;
            }
            let h = world.capture_height(x, y);
            h.is_finite().then_some(h)
        };
        let (street, deck) = (road(-REACH)?, road(REACH)?);
        if (deck - street).abs() > 2. * REACH * 0.075 {
            return None;
        }
        Some(Self {
            level: world.tiles[0].metadata.structures[level].level,
            cover: true,
            outer: 0.,
            end,
            into,
            street,
            deck,
            rise: ((road(-REACH + 4.)? - street) / 4.).clamp(-0.06, 0.06),
            runout: ((deck - road(REACH - 4.)?) / 4.).clamp(-0.06, 0.06),
        })
    }

    pub(super) fn fit(
        world: &World,
        level: usize,
        end: P,
        next: P,
        ground: &[Line],
    ) -> Option<Self> {
        let (x, y) = (next[0] - end[0], next[1] - end[1]);
        let len = hypot2(x, y);
        if len < 0.1
            || !ground
                .iter()
                .any(|l| l.first() == Some(&end) || l.last() == Some(&end))
        {
            return None;
        }
        let into = [x / len, y / len];
        let at = |s: f64| [end[0] + into[0] * s, end[1] + into[1] * s];
        let [w, s, e, n] = world.tiles[0].metadata.r#box;
        if [-REACH, 0., REACH]
            .into_iter()
            .map(at)
            .any(|[x, y]| x < w + FALL || x > e - FALL || y < s + FALL || y > n - FALL)
        {
            return None;
        }
        let number = world.tiles[0].metadata.structures[level].level;
        let road = |s| {
            let [x, y] = at(s);
            world.capture_height(x, y)
        };
        let bridge = |s| {
            let [x, y] = at(s);
            world.raw_level_height(x, y, number)
        };
        // Require an actual bank, a reachable landing and a continuous
        // surveyed deck beyond it. Do not bend flat crossings or tile cuts.
        let street = road(-REACH);
        let deck = bridge(REACH);
        let rise = (road(-REACH + 4.) - street) / 4.;
        let runout = (deck - bridge(REACH - 4.)) / 4.;
        let lip = world.declared_level_sample(level, end[0], end[1])?;
        if number <= 0
            || ![street, deck, rise, runout, lip]
                .into_iter()
                .all(f64::is_finite)
            || (deck - street).abs() > 2. * REACH * 0.075
            || (road(0.) - lip).abs() > 0.8
            || !(bridge(10.) - road(10.) > 1.)
        {
            return None;
        }
        // At a broad shared bridge mouth the outside traffic lane
        // also climbs from the street onto the slab. Only carry the
        // grade outwards from a pair of tracks with a full lane of
        // deck alongside it. Keep the two rail profiles independent.
        let tile = &world.tiles[0].metadata;
        let outer = tile.deck_rails.iter().flatten()
            .filter(|r| r.level == number)
            .flat_map(|r| [r.pts.first(), r.pts.last()]).flatten()
            .find_map(|p| {
                let (dx, dy) = (p[0] - end[0], p[1] - end[1]);
                let across = dx * into[1] - dy * into[0];
                if !(2.5..=4.5).contains(&across.abs()) || (dx * into[0] + dy * into[1]).abs() > 1. {
                    return None;
                }
                let side = -across.signum();
                let inside = [-REACH, REACH].into_iter().all(|d| {
                    let [x, y] = at(d);
                    let x = x + side * (FALL + LANE) * into[1];
                    let y = y - side * (FALL + LANE) * into[0];
                    x >= w && x <= e && y >= s && y <= n
                });
                let fits = inside && [2., 8., REACH].into_iter().all(|d| {
                    let [x, y] = at(d);
                    let x = x + side * (2. * LANE) * into[1];
                    let y = y - side * (2. * LANE) * into[0];
                    tile.structures[level].polys.iter().any(|poly| super::in_polygon(poly, x, y))
                });
                fits.then_some(side)
            }).unwrap_or(0.);
        Some(Self {
            level: number,
            cover: false,
            outer,
            end,
            into,
            street,
            deck,
            rise: rise.clamp(-0.06, 0.06),
            runout: runout.clamp(-0.06, 0.06),
        })
    }

    fn sample(&self, x: f64, y: f64, level: i32, original: f64) -> Option<(f64, f64)> {
        if level != 0 && level != self.level {
            return None;
        }
        let (u, v) = (x - self.end[0], y - self.end[1]);
        let along = u * self.into[0] + v * self.into[1];
        let across = self.across(u, v);
        if along.abs() >= REACH || across >= FALL || (!self.cover && level == 0 && along >= 3.) {
            return None;
        }
        let length = 2. * REACH;
        let t = (along + REACH) / length;
        let target = self.street
            + (self.deck - self.street) * ease(t)
            + length * t * (1. - t) * (self.rise * (1. - t) - self.runout * t);
        let mut weight = ease((FALL - across) / (FALL - 1.5));
        if self.cover {
            weight *= ease((REACH - along.abs()) / 3.);
        } else if level == 0 {
            // The quay, river and any underpass stay at their own height.
            weight *= ease((3. - along) / 2.) * ease((1. - (target - original).abs()) / 0.3);
        }
        Some((target, weight))
    }
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn height(ramps: &[Ramp], x: f64, y: f64, level: i32, h: f64) -> f64 {
    let (mut sum, mut total, mut strongest) = (0., 0., 0_f64);
    for ramp in ramps {
        if let Some((z, weight)) = ramp.sample(x, y, level, h) {
            sum += z * weight;
            total += weight;
            strongest = strongest.max(weight);
        }
    }
    if total > 0. {
        h + strongest * (sum / total - h)
    } else {
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn street_and_bridge_share_the_lip_but_not_the_quay_below() {
        let ramps = [Ramp {
            level: 1,
            cover: false,
            outer: 0.,
            end: [0., 0.],
            into: [1., 0.],
            street: 10.,
            deck: 10.8,
            rise: 0.015,
            runout: 0.025,
        }];
        let z = |x, y, level, h| height(&ramps, x, y, level, h);
        assert_eq!(z(0., 0., 0, 10.1), z(0., 0., 1, 10.6));
        assert_eq!(z(1., 0., 0, 5.), 5.);
        assert_eq!(z(0., 0., -1, 5.), 5.);
        assert_eq!(z(0., 5., 0, 10.1), 10.1);
        assert!((z(-15.99, 0., 0, 10.) - 10.00015).abs() < 1e-6);
        assert!((z(15.99, 0., 1, 10.8) - 10.79975).abs() < 1e-6);
        assert!((ramps[0].lift(0., 0., 1) * 0.12 - 0.0048).abs() < 1e-8);
        assert_eq!(ramps[0].lift(10., 0., 1), 1.);
    }
}
