//! ground.ts raisedKerbs. A cap, its street face and its pavement-facing
//! return share the same two arris samples, even at a grade change.
use super::*;

pub(in super::super) struct Face {
    pub t: [[f64; 3]; 3],
    pub uv: [[f64; 2]; 3],
    pub normal: [f32; 3],
    pub feature: u32,
    pub cap: bool,
}

/// Retain the same samples through subtraction and publication. A strip
/// contributes two cap triangles and at most four wall triangles. Charge
/// growing storage alongside the live subdivision kernel and its old buffer.
pub(in super::super) fn prepare_stones(
    world: &World,
    k: &kerbs::Prepared,
    picture: GroundPicture,
    cache: &mut Option<Vec<[f64; 4]>>,
    cancel: Option<&dyn Fn() -> bool>,
    work: &mut u64,
    limit: u64,
) -> Result<Vec<Face>> {
    const MAX: usize = 3 * 8192;
    let mut faces = Vec::new();
    let free = std::cell::Cell::new(picture.bytes());
    stones(world, k, picture, cache, cancel, || free.get(), work, limit, |face, held| {
        if faces.len() == faces.capacity() {
            let next = (faces.capacity().max(64) * 2).min(MAX);
            ensure!(next > faces.len(), "raised kerb face limit");
            let _ = picture.remaining(held + (faces.capacity() + next) * size_of::<Face>())?;
            faces.try_reserve_exact(next - faces.len())?;
            ensure!(faces.capacity() <= MAX, "raised kerb capacity");
            free.set(picture.remaining(faces.capacity() * size_of::<Face>())?.bytes());
        }
        ensure!(held <= free.get(), "raised kerb sample overlap");
        faces.push(face);
        Ok(())
    })?;
    Ok(faces)
}

#[allow(clippy::too_many_arguments)]
fn stones(
    world: &World,
    k: &kerbs::Prepared,
    picture: GroundPicture,
    cache: &mut Option<Vec<[f64; 4]>>,
    cancel: Option<&dyn Fn() -> bool>,
    mut available: impl FnMut() -> usize,
    work: &mut u64,
    limit: u64,
    mut emit: impl FnMut(Face, usize) -> Result<()>,
) -> Result<()> {
    let raster = k.raster.as_ref().context("raised kerb raster")?;
    let spacing = match picture {
        GroundPicture::Quality { spacing, .. } => spacing,
        _ => Spacing::default(),
    };
    if cache.is_none() {
        let (boxes, cost) = grade_boxes(world, available())?;
        *cache = Some(boxes);
        *work += cost;
    }
    let boxes = cache.as_deref().unwrap_or_default();
    let tile = &world.tiles[0].metadata;
    let mut source = Source {
        world,
        gaps: None,
        sides: crate::steps::Sides::new(
            world
                .water_has_labels()
                .then(|| tile.terraces.as_deref().unwrap_or(&[])),
            tile.areas.get("water").map_or(&[], Vec::as_slice),
        ),
        cancel,
    };
    let bend = g::BendSettings {
        fine: spacing.fine_for_tin(world.relief_has_tin()),
        flat: spacing.flat,
        road_boxes: (!boxes.is_empty()).then_some(boxes),
        has_sides: source.sides.is_some(),
    };
    let mut base = 1usize;
    for line in &k.lines {
        if line.points.len() < 2 {
            continue;
        }
        let limits = g::Limits {
            vertices: 262144,
            bytes: available()
                .checked_sub(std::mem::size_of_val(boxes))
                .context("kerb sample overlap")?
                .min(g::Limits::default().bytes),
            work: limit.checked_sub(*work).context("kerb sample work")?,
            ..Default::default()
        };
        let samples = kernel(g::kerb_samples(&line.points, bend, &mut source, limits))?;
        let held = samples.points.capacity() * 16
            + samples.parents.capacity() * size_of::<usize>()
            + std::mem::size_of_val(boxes);
        let pts = &samples.points;
        *work += samples.work + samples.parents.len() as u64 * 24;
        ensure!(*work <= limit, "kerb joint work");
        let width = if line.right { 0.3 } else { -0.3 };
        let dx = pts[1][0] - pts[0][0];
        let dy = pts[1][1] - pts[0][1];
        let len = dx.hypot(dy);
        let mut along = (pts[0][0] * dx + pts[0][1] * dy) / if len == 0. { 1. } else { len };
        for (j, pair) in pts.windows(2).enumerate() {
            ensure!(!cancel.is_some_and(|f| f()), "kerb cancelled");
            let (p, q) = (pair[0], pair[1]);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let len = dx.hypot(dy);
            if len < 1e-6 {
                continue;
            }
            let feature = u32::try_from(base + samples.parents[j])?;
            let sp = along;
            along += len;
            let sq = along;
            let depth = |[x, y]: [f64; 2]| {
                raster
                    .street_depth(x, y)
                    .map(|d| d * crate::kerb_height::KERB_HEIGHT)
                    .map_err(|_| anyhow::anyhow!("kerb depth"))
            };
            let (dp, dq) = (depth(p)?, depth(q)?);
            let lp = raster.lower_at(p[0],p[1]).map_err(|_|anyhow::anyhow!("kerb ramp"))?;
            let lq = raster.lower_at(q[0],q[1]).map_err(|_|anyhow::anyhow!("kerb ramp"))?;
            let (dp,dq) = ((dp-lp).max(0.),(dq-lq).max(0.));
            let hp = world.capture_base_on(p[0], p[1], None) - lp;
            let hq = world.capture_base_on(q[0], q[1], None) - lq;
            ensure!(hp.is_finite() && hq.is_finite(), "kerb surface height");
            let rear = |i, h| {
                let [x, y] = sop_core::network::offset_point(pts, i, width);
                [x, y, h]
            };
            let a = [p[0], p[1], hp];
            let b = [q[0], q[1], hq];
            let top = [a, rear(j, hp), b, rear(j + 1, hq)];
            let coords = [[sp, 0.], [sp, 0.3], [sq, 0.], [sq, 0.3]];
            for ids in if line.right {
                [[0, 1, 2], [1, 3, 2]]
            } else {
                [[0, 2, 1], [1, 2, 3]]
            } {
                emit(
                    Face {
                        t: ids.map(|i| top[i]),
                        uv: ids.map(|i| coords[i]),
                        normal: [0., 1., 0.],
                        feature,
                        cap: true,
                    },
                    held,
                )?;
            }
            if dp < 0.005 && dq < 0.005 {
                continue;
            }
            let wall = [[p[0], p[1], hp - dp], [q[0], q[1], hq - dq], b, a];
            let out = if line.right { -1. } else { 1. };
            for front in [true, false] {
                let sign = if front { -1. } else { 1. };
                let normal = if front {
                    [(dy / len * out) as f32, 0., (dx / len * out) as f32]
                } else {
                    [0., 1., 0.]
                };
                let uv = [[sp, sign * dp], [sq, sign * dq], [sq, 0.], [sp, 0.]];
                for ids in if front != line.right {
                    [[0, 1, 2], [0, 2, 3]]
                } else {
                    [[0, 2, 1], [0, 3, 2]]
                } {
                    emit(
                        Face {
                            t: ids.map(|i| wall[i]),
                            uv: ids.map(|i| uv[i]),
                            normal,
                            feature,
                            cap: false,
                        },
                        held,
                    )?;
                }
            }
        }
        base += line.points.len() - 1;
    }
    Ok(())
}
