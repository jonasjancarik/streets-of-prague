//! Keep coverage between paint operations, then apply tileWorker.ts's single
//! red > 100 threshold. In particular a passage is BLACK source-over, not a
//! thresholded inverse white stroke. Steps, street seeds and furniture follow.
use super::*;
use crate::{bounded::Barrier, passages::Path};

#[derive(Default)]
pub(crate) struct ShedStats {
    pub added: usize,
    pub work: u64,
    pub peak: usize,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_detail(
    geo: Geo,
    cells: &mut [u8],
    outlines: Option<&Outlines<'_>>,
    walls: &[Barrier],
    sheds: &[Vec<f64>],
    passages: &[Path],
    available: usize,
    cancelled: &dyn Fn() -> bool,
) -> Result<ShedStats> {
    let [width, height] = geo.dimensions();
    ensure!(
        geo.valid() && width * height == cells.len(),
        "detail raster dimensions"
    );
    ensure!(
        walls.len() <= 16384 && sheds.len() <= 4096 && passages.len() <= 4096,
        "detail raster source counts"
    );
    let limits = Limits::default();
    let scratch = available.min(limits.scratch_bytes);
    ensure!(
        cells.len() * 2 + (width + 1) * 2 <= scratch,
        "detail raster worker credit"
    );
    ensure!(!cancelled(), "detail raster cancelled");
    let mut red = Vec::new();
    red.try_reserve_exact(cells.len())?;
    ensure!(
        red.capacity() == cells.len(),
        "detail raster actual capacity"
    );
    for row in cells.rchunks_exact(width) {
        red.extend(row.iter().map(|&v| if v == 0 { 0 } else { 255 }));
    }
    let mut stats = ShedStats::default();
    if let Some(o) = outlines {
        red = outlines::fill(
            geo,
            red,
            Paint::White,
            o.tile.areas.get("water").into_iter().flatten(),
            scratch,
            cancelled,
        )?;
    }
    if !walls.is_empty() {
        let mut count = Counts::default();
        for wall in walls {
            ensure!(!cancelled(), "wall preflight cancelled");
            count.points(&wall.pts, geo)?;
        }
        let bytes = count.contours * size_of::<canvas_lines::Ring>()
            + count.vertices * size_of::<canvas_lines::Point>();
        let scratch_bytes = scratch
            .checked_sub(bytes)
            .context("wall grid input credit")?;
        ensure!(scratch_bytes >= cells.len(), "wall destination credit");
        let mut lines = Vec::new();
        lines.try_reserve_exact(walls.len())?;
        ensure!(lines.capacity() == walls.len(), "wall table credit");
        for wall in walls {
            let line = points(&wall.pts, geo);
            ensure!(line.capacity() == line.len(), "wall path credit");
            lines.push(line);
        }
        red = canvas_lines::render_opaque_over(
            width,
            height,
            &[Draw::Stroke {
                lines: &lines,
                width: 1.8,
                cap: Cap::Butt,
                paint: Paint::White,
            }],
            Limits {
                scratch_bytes,
                work: limits
                    .work
                    .checked_sub((cells.len() + count.vertices * 2) as u64)
                    .context("wall grid work")?,
                ..limits
            },
            Some(red),
        )?
        .red;
    }
    if let Some(o) = outlines {
        // tiles.ts tests the index profile, including a present empty
        // structures array. A tile with no local decks may still be levelled.
        if !o.levels {
            let bridges = o.tile.areas.get("bridge").into_iter().flatten()
                .chain(o.tile.roads.get("bridge").into_iter().flatten());
            red = outlines::fill(geo, red, Paint::Black, bridges, scratch, cancelled)?;
        }
        red = outlines::fill(geo, red, Paint::White, o.buildings()?, scratch, cancelled)?;
    }
    if !sheds.is_empty() {
        ensure!(!cancelled(), "shed mask cancelled");
        let bytes = sheds.len() * 80 + 512;
        let scratch_bytes = cells.len() * 2 + 64 * 1024;
        ensure!(
            bytes + scratch_bytes <= scratch,
            "shed raster worker credit"
        );
        let mut polys = Vec::new();
        polys.try_reserve_exact(sheds.len())?;
        ensure!(polys.capacity() == sheds.len(), "shed mask actual capacity");
        for row in sheds {
            polys.push(polygon(&shed(row)?, geo));
        }
        let before = red.iter().filter(|&&v| v > 100).count();
        let folds = 2 * cells.len() as u64;
        let image = canvas_lines::render_opaque_over(
            width,
            height,
            &[Draw::Fill {
                polygons: &polys,
                paint: Paint::White,
            }],
            Limits {
                scratch_bytes,
                work: 20_000_000u64.checked_sub(folds).context("shed grid work")?,
                ..limits
            },
            Some(red),
        )?;
        red = image.red;
        stats.added = red
            .iter()
            .filter(|&&v| v > 100)
            .count()
            .checked_sub(before)
            .context("shed white coverage regressed")?;
        stats.work = image.work + folds;
        stats.peak = bytes + scratch_bytes;
    }
    if !passages.is_empty() {
        let mut count = Counts::default();
        for p in passages {
            ensure!(!cancelled(), "passage preflight cancelled");
            count.points(&p.pts, geo)?;
        }
        // Each square-capped stroke has its own width. Keep borrowed slices
        // into one line table rather than allocating nested tables per path.
        let bytes = count.contours * (size_of::<canvas_lines::Ring>() + size_of::<Draw<'_>>())
            + count.vertices * size_of::<canvas_lines::Point>();
        let scratch_bytes = scratch
            .checked_sub(bytes)
            .context("passage grid input credit")?;
        let mut lines = Vec::new();
        ensure!(scratch_bytes >= cells.len(), "passage destination credit");
        let mut draws = Vec::new();
        lines.try_reserve_exact(passages.len())?;
        draws.try_reserve_exact(passages.len())?;
        ensure!(
            lines.capacity() == passages.len() && draws.capacity() == passages.len(),
            "passage table credit"
        );
        for p in passages {
            let line = points(&p.pts, geo);
            ensure!(line.capacity() == line.len(), "passage path credit");
            lines.push(line);
        }
        for (p, line) in passages.iter().zip(&lines) {
            draws.push(Draw::Stroke {
                lines: std::slice::from_ref(line),
                width: (p.w * 2.) as f32,
                cap: Cap::Square,
                paint: Paint::Black,
            });
        }
        red = canvas_lines::render_opaque_over(
            width,
            height,
            &draws,
            Limits {
                scratch_bytes,
                ..limits
            },
            Some(red),
        )?
        .red;
    }
    if let Some(o)=outlines {
        let floors=o.landmarks.sites().filter_map(|s|s.model.floor.as_deref());
        red=outlines::fill(geo,red,Paint::Black,floors.clone().flat_map(|f|&f.pavement),scratch,cancelled)?;
        red=outlines::fill(geo,red,Paint::White,floors.flat_map(|f|&f.walls),scratch,cancelled)?;
    }
    for (row, pixels) in cells.chunks_exact_mut(width).zip(red.rchunks_exact(width)) {
        ensure!(!cancelled(), "detail grid fold cancelled");
        for (cell, &value) in row.iter_mut().zip(pixels) {
            *cell = u8::from(value > 100);
        }
    }
    if let Some(o) = outlines {
        crate::fuel_canopies::clear(o.tile, geo, cells);
    }
    Ok(stats)
}

#[test]
fn streamed_detail_matches_ordered_canvas() -> Result<()> {
    let geo = Geo {
        size: [8., 8.],
        origin: [0., 0.],
    };
    let pts = vec![[1., 3.12], [7., 3.48]];
    let gate = vec![[4., 2.], [4., 6.]];
    let sheds = vec![vec![4.13, 3.98, 0., 4.18, 2.4]];
    let mut cells = [0u8; 256];
    paint_detail(
        geo,
        &mut cells,
        None,
        &[Barrier {
            level: None,
            pts: pts.clone(),
            s: None, kind: String::new(),
            h: None,
            look: None,
        }],
        &sheds,
        &[Path {
            pts: gate.clone(),
            w: 1.2,
        }],
        1 << 20,
        &|| false,
    )?;
    let image = paint(&Input {
        size: geo.size,
        origin: geo.origin,
        areas: Areas {
            water: vec![],
            bridge: vec![],
        },
        roads: Roads { bridge: vec![] },
        levels: true,
        walls: vec![Wall { pts }],
        buildings: vec![],
        sheds,
        passages: vec![Passage { pts: gate, w: 1.2 }],
    })?;
    for (cell, red) in cells.iter().zip(image.red.rchunks_exact(16).flatten()) {
        assert_eq!(*cell, u8::from(*red > 100));
    }
    Ok(())
}
