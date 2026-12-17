//! stepEdges.separateWalls. The same clipped survey feeds standing queries,
//! the collision raster, rendered masonry and the physical wall collector.
use super::*;
use crate::steps::Edge;

type Point = [f64; 2];
fn cell(x: f64) -> i32 {
    (x / 8.).floor() as i32
}
fn midpoint(e: &Edge) -> Point {
    [(e.a[0] + e.b[0]) / 2., (e.a[1] + e.b[1]) / 2.]
}

impl World {
    pub(super) fn separated_walls(
        &self,
        available: usize,
        cancel: Option<&dyn Fn() -> bool>,
    ) -> Result<Option<(Vec<Barrier>, usize)>> {
        let tile = &self.tiles[0];
        let m = &tile.metadata;
        let low = |w: &Barrier| w.kind == "wall" && w.h.is_some_and(|h| h != 0. && h <= 2.5);
        if !m.walls.iter().any(low) {
            return Ok(None);
        }
        let edges = if let Some(sides) = crate::steps::Sides::new(
            m.terraces.as_deref(),
            m.areas.get("water").map_or(&[], Vec::as_slice),
        ) {
            crate::steps::landing_edges(
                &sides,
                |x, y, s| self.base_ground_on(x, y, Some(s)),
                m.r#box,
                &crate::roads::crossers(tile),
                &self.landings,
            )?
        } else {
            Vec::new()
        };
        let portals = || {
            self.deck_fit()
                .into_iter()
                .flat_map(|fit| fit.portal_axes())
        };
        let count = portals().count();
        let eligible = |e: &&Edge| !e.wet && e.parapet && !e.railing && e.drop >= 1.5;
        let n = edges.iter().filter(eligible).count();
        if n == 0 && count == 0 {
            return Ok(None);
        }
        let scratch = m
            .walls
            .iter()
            .map(|w| w.pts.len() * 16)
            .max()
            .unwrap_or_default();
        let mut left = available
            .checked_sub(
                scratch
                    + edges.capacity() * size_of::<Edge>()
                    + n * 4 * size_of::<((i32, i32), &Edge)>(),
            )
            .context("step wall index budget")?;
        let mut index = Vec::new();
        index.try_reserve_exact(n * 4)?;
        for e in edges.iter().filter(eligible) {
            let [x, y] = midpoint(e);
            for i in cell(x - 2.)..=cell(x + 2.) {
                for j in cell(y - 2.)..=cell(y + 2.) {
                    index.push(((i, j), e));
                }
            }
        }
        index.sort_unstable_by_key(|r| r.0);
        let mut work = 0usize;
        let mut covered = |[x, y]: Point, dx: f64, dy: f64| -> Result<bool> {
            let key = (cell(x), cell(y));
            let start = index.partition_point(|r| r.0 < key);
            let stop = index.partition_point(|r| r.0 <= key);
            work = work
                .checked_add(count + stop - start + 32)
                .context("wall coverage work")?;
            ensure!(
                work <= 134_217_728 && !cancel.is_some_and(|f| f()),
                "wall coverage work or cancellation"
            );
            Ok(portals().any(|[u, v, a, b, half, depth]| {
                (dx * a + dy * b).abs() < 0.25
                    && ((x - u) * b - (y - v) * a).abs() <= half + 2.
                    && ((x - u) * a + (y - v) * b - depth / 2.).abs() <= depth / 2. + 1.5
            }) || index[start..stop].iter().any(|(_, e)| {
                let [u, v] = midpoint(e);
                (dx * e.nx + dy * e.ny).abs() < 0.25
                    && (x - u).powi(2) + (y - v).powi(2) < 1.25 * 1.25
            }))
        };
        let mut rows = Vec::new();
        let mut changed = false;
        for w in &m.walls {
            let mut append = |pts: &[Point]| -> Result<()> {
                if pts.is_empty() {
                    return Ok(());
                }
                ensure!(rows.len() < 16384, "wall split count");
                if rows.len() == rows.capacity() {
                    let extra = rows.capacity().max(8);
                    ensure!(
                        left >= 2 * extra * size_of::<Barrier>(),
                        "wall table growth"
                    );
                    let old = rows.capacity();
                    rows.try_reserve_exact(extra)?;
                    ensure!(
                        rows.capacity() <= old + extra,
                        "wall table exact allocation"
                    );
                    left = left
                        .checked_sub(extra * size_of::<Barrier>())
                        .context("wall table bytes")?;
                }
                left = left
                    .checked_sub(pts.len() * 16 + w.kind.len())
                    .context("wall fragment bytes")?;
                rows.push(Barrier {
                    pts: pts.to_vec(),
                    kind: w.kind.clone(),
                    level: w.level,
                    h: w.h,
                    s: w.s,
                    look: w.look,
                });
                Ok(())
            };
            if !low(w) {
                append(&w.pts)?;
                continue;
            }
            let mut line = Vec::new();

            line.try_reserve_exact(w.pts.len())?;
            for pair in w.pts.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = dx.hypot(dy);
                ensure!(len.is_finite() && len <= 100_000., "wall span length");
                let n = len.ceil() as usize;
                let at = |t: f64| [a[0] + t * dx, a[1] + t * dy];
                let mut start = 0;
                for j in 0..n {
                    if !covered(at((j as f64 + 0.5) / n as f64), dx / len, dy / len)? {
                        continue;
                    }
                    changed = true;
                    if j > start {
                        if line.is_empty() {
                            line.push(at(start as f64 / n as f64));
                        }
                        line.push(at(j as f64 / n as f64));
                    }
                    append(&line)?;
                    line.clear();
                    start = j + 1;
                }
                if start < n {
                    if line.is_empty() {
                        line.push(at(start as f64 / n as f64));
                    }
                    line.push(b);
                }
            }
            append(&line)?;
        }
        let bytes = rows.capacity() * size_of::<Barrier>()
            + rows
                .iter()
                .map(|w| w.pts.capacity() * 16 + w.kind.capacity())
                .sum::<usize>();
        Ok(changed.then_some((rows, bytes)))
    }
}
