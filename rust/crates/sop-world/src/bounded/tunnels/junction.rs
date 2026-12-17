//! ground.ts sharedBore. Exclude side gallery walls from the through bore,
//! preserving the outer lining unless two surveyed road ends actually meet.
use super::*;

struct Other {
    index: usize,
    joins: bool,
    cost: usize,
}
pub(super) struct Junction<'a> {
    world: &'a World,
    own: usize,
    others: Vec<Other>,
    left: std::cell::Cell<usize>,
}
fn reach(s: &Structure) -> f64 {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in s.polys.iter().filter_map(|p| p.first()).flatten() {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    if lo[0].is_infinite() {
        0.
    } else {
        (hi[0] - lo[0]).hypot(hi[1] - lo[1])
    }
}
impl<'a> Junction<'a> {
    pub(super) fn new(
        world: &'a World,
        own: usize,
        lines: &[crate::roads::LevelLine],
    ) -> Result<Self> {
        let levels = &world.tiles[0].metadata.structures;
        let ends = |i: usize| {
            lines
                .iter()
                .filter(move |e| e.level == i && !e.pts.is_empty())
                .flat_map(|e| [e.pts[0], e.pts[e.pts.len() - 1]])
        };
        let mut own_ends = ends(own).collect::<Vec<_>>();
        let cmp =
            |a: &[f64; 2], b: &[f64; 2]| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal);
        own_ends.sort_unstable_by(cmp);
        let mut others = Vec::new();
        others.try_reserve_exact(levels.len())?;
        let extent = reach(&levels[own]);
        let mut left = 134_217_728usize;
        for (index, s) in levels.iter().enumerate() {
            if index == own || s.kind != crate::levels::Kind::Tunnel {
                continue;
            }
            let cost = s.polys.iter().flatten().map(Vec::len).sum::<usize>() + 1;
            left = left
                .checked_sub(cost + lines.len())
                .context("shared bore setup work")?;
            let joins = ends(index).any(|p| own_ends.binary_search_by(|q| cmp(q, &p)).is_ok());
            if joins || reach(s) > extent {
                others.push(Other { index, joins, cost });
            }
        }
        Ok(Self {
            world,
            own,
            others,
            left: std::cell::Cell::new(left),
        })
    }
    pub(super) fn bytes(&self) -> usize {
        self.others.capacity() * std::mem::size_of::<Other>()
    }
    pub(super) fn active(&self) -> bool {
        !self.others.is_empty()
    }
    pub(super) fn shared(&self, x: f64, y: f64) -> Result<bool> {
        let w = self.world;
        let levels = &w.tiles[0].metadata.structures;
        let h = |i: usize| w.level_floor(&w.levels[i], &levels[i], x, y);
        for o in &self.others {
            let probes = if o.joins { 1 } else { 5 };
            self.left.set(
                self.left
                    .get()
                    .checked_sub(o.cost * probes)
                    .context("shared bore polygon work")?,
            );
            if [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)]
                .into_iter()
                .take(probes)
                .any(|(dx, dy)| {
                    levels[o.index]
                        .polys
                        .iter()
                        .any(|p| in_polygon(p, x + dx, y + dy))
                })
            {
                let delta = (h(o.index) - h(self.own)).abs();
                ensure!(delta.is_finite(), "missing shared tunnel elevation");
                if delta < 1.5 {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
