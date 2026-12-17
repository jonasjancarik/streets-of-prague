//! Cold occupancy for the existing half-metre, level-zero movement grid.
//! Full authored triangles remain the independent Rapier input. These queries
//! never move a body, add a floor or turn a mesh bound into collision geometry.
use super::*;
impl Outcome {
    pub(crate) fn raster_preparation_bound(&self, world: &crate::bounded::World) -> Result<usize> {
        if self.is_empty() {
            return Ok(0);
        }
        let b = world.bounds;
        let width = ((b[2] - b[0]) * 2.).ceil() as usize;
        let height = ((b[3] - b[1]) * 2.).ceil() as usize;
        width
            .checked_mul(height)
            .filter(|n| *n <= 1024 * 1024)
            .and_then(|n| n.checked_mul(17))
            .and_then(|n| n.checked_add(64 * 1024))
            .context("landmark complete raster allocation envelope")
    }
    pub(crate) fn raster_cells(&self, world: &crate::bounded::World) -> Result<Vec<usize>> {
        if self.is_empty() {
            return Ok(Vec::new());
        }
        let b = world.bounds;
        let width = ((b[2] - b[0]) * 2.).ceil() as usize;
        let height = ((b[3] - b[1]) * 2.).ceil() as usize;
        let count = width
            .checked_mul(height)
            .context("landmark raster dimensions overflow")?;
        ensure!(count <= 1024 * 1024, "landmark native raster envelope");
        let south = crate::raster::Geo::from_bounds(b).south_edge(height);
        let mut ground = Vec::new();
        ground.try_reserve_exact(count)?;
        for row in 0..height {
            for col in 0..width {
                ground.push(world.ground(
                    b[0] + (col as f64 + 0.5) * 0.5,
                    south + (row as f64 + 0.5) * 0.5,
                ));
            }
        }
        ensure!(
            ground.iter().all(|h| h.is_finite()),
            "landmark actual terrain samples"
        );
        let mut mask = vec![false; count];
        let mut work = 0usize;
        for source in self.sites() {
            let model = &source.model;
            if model.floor.is_some(){continue;}
            for ids in &model.triangles {
                let p = ids.map(|i| model.positions[i as usize]);
                let lo = std::array::from_fn::<_, 3, _>(|k| {
                    p.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min)
                });
                let hi = std::array::from_fn::<_, 3, _>(|k| {
                    p.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max)
                });
                let left = (((lo[0] - b[0]) * 2.).floor() as isize).max(0) as usize;
                let right = (((hi[0] - b[0]) * 2.).floor() as isize).min(width as isize - 1);
                let bottom = (((-hi[2] - south) * 2.).floor() as isize).max(0) as usize;
                let top = (((-lo[2] - south) * 2.).floor() as isize).min(height as isize - 1);
                if right < left as isize || top < bottom as isize {
                    continue;
                }
                for row in bottom..=top as usize {
                    for col in left..=right as usize {
                        work = work
                            .checked_add(1)
                            .context("landmark raster work overflow")?;
                        ensure!(work <= 16_777_216, "landmark raster work bound");
                        let cell = row * width + col;
                        let floor = ground[cell];
                        // Same1.5m standing/level clearance used by World::cell_at.
                        // Strictly-above-floor avoids marking a supporting tread as
                        // an impassable wall; no terrain/support value is changed.
                        if mask[cell] || hi[1] <= floor + 0.05 || lo[1] >= floor + 1.5 {
                            continue;
                        }
                        let x = b[0] + col as f64 * 0.5;
                        let y = south + row as f64 * 0.5;
                        if triangle_box(p, [x, floor + 0.05, -y - 0.5], [x + 0.5, floor + 1.5, -y])
                        {
                            mask[cell] = true;
                        }
                    }
                }
            }
        }
        let mut cells = Vec::new();
        cells.try_reserve_exact(mask.iter().filter(|v| **v).count())?;
        cells.extend(
            mask.into_iter()
                .enumerate()
                .filter_map(|(i, blocked)| blocked.then_some(i)),
        );
        Ok(cells)
    }
}
fn triangle_box(triangle: [[f64; 3]; 3], lo: [f64; 3], hi: [f64; 3]) -> bool {
    let mut a = [[0.; 3]; 16];
    let mut c = [[0.; 3]; 16];
    a[..3].copy_from_slice(&triangle);
    let mut len = 3;
    for axis in 0..3 {
        for upper in [false, true] {
            let edge = if upper { hi[axis] } else { lo[axis] };
            let side = |p: [f64; 3]| {
                if upper {
                    edge - p[axis]
                } else {
                    p[axis] - edge
                }
            };
            let mut next = 0;
            for i in 0..len {
                let p = a[i];
                let q = a[(i + 1) % len];
                let d = side(p);
                let e = side(q);
                if d >= 0. {
                    c[next] = p;
                    next += 1;
                }
                if (d < 0. && e > 0.) || (d > 0. && e < 0.) {
                    let t = d / (d - e);
                    c[next] = std::array::from_fn(|k| p[k] + (q[k] - p[k]) * t);
                    next += 1;
                }
            }
            if next == 0 {
                return false;
            }
            debug_assert!(next <= 9);
            len = next;
            std::mem::swap(&mut a, &mut c);
        }
    }
    len != 0
}
