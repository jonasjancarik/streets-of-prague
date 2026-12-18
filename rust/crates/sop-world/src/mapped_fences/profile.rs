//! Both the physics capture and the standing mesh traverse this exact survey.
use super::{Kind, MAX_SECTIONS, boundary};
use crate::{
    bounded::{Barrier, World},
    source_math::hypot2,
};
use anyhow::{Result, ensure};
use std::borrow::Cow;
type Point = [f64; 2];
pub(crate) struct Profile<'a> {
    pub points: Cow<'a, [Point]>,
    deck: Option<usize>,
    kind: Kind,
    posts: Vec<(Point, f64)>,
}
fn verge(w: &World, pts: &[Point], i: usize) -> Point {
    let [x, y] = pts[i];
    // tileWorker uses the three surveyed street groups, before the
    // broader parking and tram carriageway mask is installed.
    let road = |x, y| {
        ["road", "sett", "dirt"]
            .iter()
            .filter_map(|k| w.tiles[0].metadata.roads.get(*k))
            .flatten()
            .any(|p| crate::bounded::in_polygon(p, x, y))
    };
    if !road(x, y) {
        return [x, y];
    }
    let mut normal = [0.; 2];
    let mut len = 0.;
    for p in [i.checked_sub(1).and_then(|j| pts.get(j)), pts.get(i + 1)]
        .into_iter()
        .flatten()
    {
        let d = hypot2(p[0] - x, p[1] - y);
        if d > len {
            len = d;
            normal = [(p[1] - y) / d, (x - p[0]) / d];
        }
    }
    if len >= 2. {
        for d in [0.2, 0.4, 0.6, 0.8] {
            for sign in [-1., 1.] {
                let [u, v] = normal.map(|n| n * sign);
                if road(x + u * d, y + v * d) {
                    continue;
                }
                let a = x + u * (d + 0.4);
                let b = y + v * (d + 0.4);
                let rise = w.mapped_fence_height(a, b) - w.mapped_fence_height(x, y);
                if rise > 0.2 && rise < 2. && !road(a, b) {
                    return [a, b];
                }
            }
        }
    }
    [x, y]
}
impl<'a> Profile<'a> {
    pub fn new(w: &World, row: &'a Barrier) -> Result<Self> {
        ensure!(row.pts.len() <= 32768, "mapped fence survey point budget");
        let kind = Kind::from_source(&row.kind);
        let level = row.level.unwrap_or(0);
        // tileWorker.levelAt uses the first matching height grid. A surveyed
        // rail may extend outside the deck's driveable collision mask.
        let deck = (level != 0)
            .then(|| w.tiles[0].metadata.structures.iter().position(|s| s.level == level))
            .flatten()
            .filter(|&i| w.declared_level(i).is_some());
        let points = if kind == Kind::Hedge && level == 0 {
            let mut pts = Vec::new();
            pts.try_reserve_exact(row.pts.len())?;
            pts.extend((0..row.pts.len()).map(|i| verge(w, &row.pts, i)));
            Cow::Owned(pts)
        } else {
            Cow::Borrowed(row.pts.as_slice())
        };
        let mut posts = Vec::new();
        if kind == Kind::GuardRail && deck.is_none() {
            let upper = level == 0 && w.deck_fit().is_some_and(|fit| fit.crosses_underpass(&points));
            let height = |x, y| {
                if upper {
                    w.capture_rail_height::<true>(x, y)
                } else {
                    w.mapped_fence_height(x, y)
                }
            };
            let count = |p: &[Point]| {
                kind.sections_for_length(hypot2(p[1][0] - p[0][0], p[1][1] - p[0][1]))
            };
            let n = points
                .windows(2)
                .fold(0usize, |sum, p| sum.saturating_add(count(p)));
            ensure!(n <= MAX_SECTIONS, "survey guard rail post budget");
            posts.try_reserve_exact(n + 1)?;
            for p in points.windows(2) {
                let n = count(p);
                if n == 0 {
                    continue;
                }
                for j in usize::from(!posts.is_empty())..=n {
                    let a = boundary(p[0], p[1], j, n);
                    posts.push((a, height(a[0], a[1])));
                }
            }
            for reverse in [false, true] {
                for j in 1..posts.len() {
                    let (i, k) = if reverse {
                        (posts.len() - 1 - j, posts.len() - j)
                    } else {
                        (j, j - 1)
                    };
                    let ([x, y], z) = posts[i];
                    let ([u, v], previous) = posts[k];
                    if (z - previous).abs() < 1.2 {
                        continue;
                    }
                    let len = hypot2(x - u, y - v);
                    if len < 0.05 {
                        continue;
                    }
                    for side in [-0.6, 0.6] {
                        let h = height(
                            x - side * (y - v) / len,
                            y + side * (x - u) / len,
                        );
                        if (h - previous).abs() < 0.15 + 0.2 * len {
                            posts[i].1 = h;
                            break;
                        }
                    }
                }
            }
        }
        Ok(Self {
            points,
            deck,
            kind,
            posts,
        })
    }
    pub fn height(&self, w: &World, [x, y]: Point) -> f64 {
        if let Some(h) = self.deck.and_then(|i| w.declared_level_sample(i, x, y))
            && h.is_finite()
        {
            return h;
        }
        w.mapped_fence_height(x, y)
    }
    pub fn span(&self, w: &World, a: Point, b: Point, cursor: &mut usize) -> Option<[f64; 2]> {
        if !self.posts.is_empty() {
            let i = *cursor;
            *cursor += 1;
            let h = [self.posts[i].1, self.posts[i + 1].1];
            return ((h[0] - h[1]).abs() < 1.2).then_some(h);
        }
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = hypot2(dx, dy);
        let heights = [a, b].map(|p| {
            let h = self.height(w, p);
            if self.kind != Kind::Railing {
                return h;
            }
            let x = -dy / len * 0.4;
            let y = dx / len * 0.4;
            h.max(self.height(w, [p[0] + x, p[1] + y]))
                .max(self.height(w, [p[0] - x, p[1] - y]))
        });
        if matches!(self.kind, Kind::Railing | Kind::Chain)
            && (heights[0] - heights[1]).abs() > 0.7 * len
        {
            return None;
        }
        Some(heights)
    }
}
