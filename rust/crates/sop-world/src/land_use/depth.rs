//! tiles.ts depthOnlyGround / lowerUnder. Scatter each fine sample to its
//! adjacent coarse points instead of retaining a second, finer height map.
use super::*;

const SIDE: usize = 64;
/// The lattice points whose squares touch a tunnel or lie within two metres of one.
fn over_tunnels(world: &World, meter: &mut Meter<'_>) -> Result<Vec<bool>> {
    let t = &world.tiles[0];
    let grid = &t.grid;
    let (n, [x0, y0, x1, y1]) = (grid.n, t.metadata.r#box);
    let mut kept = Vec::new();
    kept.try_reserve_exact(n * n)?;
    kept.resize(n * n, false);
    let [w, h] = [x1 - x0, y1 - y0].map(|v| (v * 2.).ceil().max(0.) as usize);
    ensure!(w.max(h) <= 4096, "tunnel mask samples");
    for (level, _) in world.levels.iter().zip(&t.metadata.structures).filter(|(_, s)| s.level < 0) {
        ensure!(!(meter.cancel)(), "depth cancelled");
        meter.work((w * h) as u64)?;
        for k in 0..w * h {
            let [x, y] = [(k % w) as f64 * 0.5 + 0.25, (k / w) as f64 * 0.5 + 0.25];
            if !level.mask.at(x0 + x, y0 + y) {
                continue;
            }
            let square = |v: f64| ((v / grid.step).floor().max(0.) as usize).min(n - 2);
            for j in square(y - 2.)..=square(y + 2.) + 1 {
                kept[j * n + square(x - 2.)..=j * n + square(x + 2.) + 1].fill(true);
            }
        }
    }
    Ok(kept)
}

fn lower(
    grid: &crate::HeightGrid,
    origin: [f64; 2],
    boxes: &[[f64; 4]],
    sample: impl Fn(f64, f64) -> f64,
    meter: &mut Meter<'_>,
) -> Result<Vec<f32>> {
    let n = grid.n;
    ensure!(
        (2..=1024).contains(&n)
            && grid.heights.len() == n * n
            && grid.step.is_finite()
            && grid.step > 0.,
        "depth lattice"
    );
    let mut low = Vec::new();
    low.try_reserve_exact(n * n)?;
    low.extend(grid.heights.iter().map(|&z| z as f32));
    meter.work((n * n) as u64)?;
    if boxes.is_empty() {
        return Ok(low);
    }
    let [x0, y0] = origin;
    let step = grid.step;
    let m = (step / 2.).round().max(1.) as usize;
    let w = (n - 1)
        .checked_mul(m)
        .and_then(|v| v.checked_add(1))
        .context("depth sample width")?;
    ensure!(w <= 16384, "depth sample width");
    let h = step / m as f64;
    let near = |x: f64, y: f64| {
        boxes
            .iter()
            .any(|&[a, b, c, d]| x > a - step && x < c + step && y > b - step && y < d + step)
    };
    let mut active = Vec::new();
    active.try_reserve_exact(n * n)?;
    for j in 0..n {
        ensure!(!(meter.cancel)(), "depth cancelled");
        meter.work((n * boxes.len()) as u64)?;
        for i in 0..n {
            active.push(near(x0 + i as f64 * step, y0 + j as f64 * step));
        }
    }
    let adjacent = |a: usize| a.saturating_sub(m).div_ceil(m)..=((a + m) / m).min(n - 1);
    for b in 0..w {
        ensure!(!(meter.cancel)(), "depth cancelled");
        meter.work((w * boxes.len()) as u64)?;
        let y = y0 + b as f64 * h;
        for a in 0..w {
            let x = x0 + a as f64 * h;
            if !near(x, y) {
                continue;
            }
            meter.work(10)?;
            let z = sample(x, y) as f32;
            ensure!(z.is_finite(), "non-finite depth sample");
            for j in adjacent(b) {
                for i in adjacent(a) {
                    let k = j * n + i;
                    if active[k] {
                        low[k] = low[k].min(z);
                    }
                }
            }
        }
    }
    Ok(low)
}

/// The lattice under the sheet as it was before surveyed ground lowered it: only at graded roads.
#[cfg(test)]
pub(crate) fn graded_only(world: &World) -> Result<Vec<f32>> {
    let mut meter = Meter {
        work_limit: WORK,
        limit: 64 * 1024 * 1024,
        retained: 64 * 1024 * 1024,
        stats: Stats::default(),
        cancel: &|| false,
    };
    let t = &world.tiles[0];
    let (boxes, _) = crate::bounded::physics::depth_boxes(world, 64 * 1024 * 1024)?;
    let [x, y, _, _] = t.metadata.r#box;
    lower(&t.grid, [x, y], &boxes, |x, y| world.ground(x, y), &mut meter)
}

pub(super) fn prepare(world: &World, out: &mut Prepared, meter: &mut Meter<'_>) -> Result<()> {
    let t = &world.tiles[0];
    if world.declared_level(0).is_none() || !t.metadata.structures.iter().any(|s| s.level < 0) {
        return Ok(());
    }
    let grid = &t.grid;
    let n = grid.n;
    let [x, y, _, _] = t.metadata.r#box;
    let live = out.heap_bytes();
    let (boxes, work) =
        crate::bounded::physics::depth_boxes(world, meter.limit.saturating_sub(live))?;
    meter.work(work)?;
    meter.phase(live + boxes.capacity() * 32 + n * n * 10)?;
    let mut low = lower(grid, [x, y], &boxes, |x, y| world.ground(x, y), meter)?;
    if world.tin.is_some() {
        // The surveyed ground leaves the lattice anywhere, not only at the graded roads.
        // Where it dips further than the sheet's 0.3 m, the sheet hid the paving drawn after
        // it and the picture's background showed. Over a tunnel the sheet keeps its height,
        // or the tube would show through the ground above it.
        let kept = over_tunnels(world, meter)?;
        let all = lower(grid, [x, y], &[t.metadata.r#box], |x, y| world.ground(x, y), meter)?;
        for ((low, all), kept) in low.iter_mut().zip(all).zip(kept) {
            if !kept {
                *low = low.min(all);
            }
        }
    }
    drop(boxes);
    let count = (n - 1).div_ceil(SIDE).pow(2);
    ensure!(out.parts.len() + count <= MAX_PARTS, "land depth parts");
    let scratch = low.capacity() * 4;
    meter.phase(live + scratch + (out.parts.len() + count) * size_of::<Part>())?;
    out.parts.try_reserve_exact(count)?;
    for j in (0..n - 1).step_by(SIDE) {
        for i in (0..n - 1).step_by(SIDE) {
            let w = SIDE.min(n - 1 - i);
            let h = SIDE.min(n - 1 - j);
            let bytes = (w + 1) * (h + 1) * 16 + w * h * 24;
            meter.phase(out.heap_bytes() + scratch + bytes)?;
            ensure!(
                out.heap_bytes() + bytes <= meter.retained,
                "land depth retention"
            );
            meter.work(((w + 1) * (h + 1) + w * h * 6) as u64)?;
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            vertices.try_reserve_exact((w + 1) * (h + 1))?;
            indices.try_reserve_exact(w * h * 6)?;
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for b in j..=j + h {
                for a in i..=i + w {
                    let position = [
                        (x + a as f64 * grid.step) as f32,
                        (f64::from(low[b * n + a]) - 0.3) as f32,
                        -(y + b as f64 * grid.step) as f32,
                    ];
                    for (k, v) in position.into_iter().enumerate() {
                        ensure!(v.is_finite(), "depth position");
                        bounds[0][k] = bounds[0][k].min(v);
                        bounds[1][k] = bounds[1][k].max(v);
                    }
                    vertices.push(Vertex { position, lay: 0. });
                }
            }
            for b in 0..h {
                for a in 0..w {
                    let p = (b * (w + 1) + a) as u32;
                    let q = p + w as u32 + 1;
                    indices.extend_from_slice(&[p, p + 1, q + 1, p, q + 1, q]);
                }
            }
            meter.stats.triangles += indices.len() / 3;
            out.parts.push(Part {
                vertices,
                indices,
                bounds,
                layer: TUNNEL_DEPTH,
                visibility: crate::Visibility {
                    above_only: true,
                    ..Default::default()
                },
            });
        }
    }
    Ok(())
}

#[test]
fn fine_samples_lower_only_adjacent_points_strictly_inside_box_padding() {
    let grid = crate::HeightGrid {
        n: 5,
        step: 4.,
        heights: vec![10.; 25],
        labels: None,
    };
    let mut meter = Meter {
        work_limit: crate::land_use::WORK,
        limit: 4096,
        retained: 4096,
        stats: Stats::default(),
        cancel: &|| false,
    };
    let low = lower(
        &grid,
        [0., 0.],
        &[[4., 4., 9., 9.]],
        |x, y| if x == 8. && y == 6. { -1. } else { 12. },
        &mut meter,
    )
    .unwrap();
    for (i, z) in low.into_iter().enumerate() {
        assert_eq!(
            z,
            if (1..=3).contains(&(i % 5)) && (1..=2).contains(&(i / 5)) {
                -1.
            } else {
                10.
            }
        );
    }
}
