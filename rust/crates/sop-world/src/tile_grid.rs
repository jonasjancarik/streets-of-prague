//! Source tileGrid's post-paint threshold, step stamping and street-seed flood.
//! Geometry painting and effective input ownership must be qualified separately.
use crate::{raster::Geo, steps::Edge};
use anyhow::{Result, ensure};
mod paint;
pub(crate) mod reach;
pub use paint::{Input as PaintInput, paint, prepare};
pub(crate) use paint::sheds as shed_mask;
pub(crate) use paint::paint_walls;
pub const MAX_CELLS: usize = 16 * 1024 * 1024;
pub const MAX_SEEDS: usize = 1_000_000;
pub const MAX_WORK: usize = 100_000_000;
pub const MAX_BYTES: usize = 128 * 1024 * 1024;
pub struct Grid {
    geo: Geo,
    width: usize,
    height: usize,
    cells: Vec<u8>,
}
impl Grid {
    pub fn dimensions(&self) -> [usize; 2] {
        [self.width, self.height]
    }
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }
    pub fn into_cells(self) -> Vec<u8> {
        self.cells
    }
    pub fn index_at(&self, x: f64, y: f64) -> Option<usize> {
        self.geo.index(self.width, self.height, x, y)
    }
    pub fn at(&self, x: f64, y: f64) -> u8 {
        self.index_at(x, y).map_or(255, |i| self.cells[i])
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.cells.capacity()
    }
}
fn charge(work: &mut usize, n: usize) -> Result<()> {
    *work = work
        .checked_add(n)
        .filter(|n| *n <= MAX_WORK)
        .ok_or_else(|| anyhow::anyhow!("tile grid work budget"))?;
    Ok(())
}
/// Owns a fresh source opaque Canvas red buffer. Any error discards unpublished
/// work; callers retain their previous ready world. This is not proof that the
/// provided paint/steps/seeds represent every required source object.
pub fn finish(geo: Geo, mut red: Vec<u8>, edges: &[Edge], seeds: &[[f64; 2]]) -> Result<Grid> {
    ensure!(geo.valid(), "invalid tile grid geo");
    let [width, height] = geo.dimensions();
    let cells = width
        .checked_mul(height)
        .ok_or_else(|| anyhow::anyhow!("tile grid dimensions overflow"))?;
    ensure!(
        cells == red.len()
            && cells <= MAX_CELLS
            && seeds.len() <= MAX_SEEDS
            && edges.len() <= 131072,
        "tile grid input budget"
    );
    let bytes = cells
        .checked_mul(5)
        .and_then(|n| n.checked_add(red.capacity()))
        .ok_or_else(|| anyhow::anyhow!("tile grid byte overflow"))?;
    ensure!(bytes <= MAX_BYTES, "tile grid scratch budget");
    let mut work = 0;
    charge(
        &mut work,
        cells
            .checked_mul(3)
            .ok_or_else(|| anyhow::anyhow!("tile grid work overflow"))?,
    )?;
    charge(&mut work, seeds.len())?;
    for e in edges {
        charge(&mut work, 1)?;
        ensure!(
            e.a.into_iter()
                .chain(e.b)
                .chain([e.nx, e.ny])
                .all(|v| v.is_finite() && v.abs() <= 1e6),
            "invalid tile grid step"
        );
        let dx = e.b[0] - e.a[0];
        let dy = e.b[1] - e.a[1];
        let len = dx.hypot(dy).max(sop_core::interaction::distance(dx, dy));
        ensure!(len <= 100000., "tile grid step length budget");
        charge(&mut work, ((len / 0.25).ceil().max(1.) as usize + 1) * 4)?;
    }
    // Reuse fixed, bounded scratch. u32 indices cover every admitted cell.
    let mut seen = Vec::new();
    seen.try_reserve_exact(cells)?;
    seen.resize(cells, 0u8);
    let mut stack = Vec::<u32>::new();
    stack.try_reserve_exact(cells)?;
    ensure!(
        red.capacity() + seen.capacity() + stack.capacity() * 4 <= MAX_BYTES,
        "tile grid actual scratch capacity budget"
    );
    for v in &mut red {
        *v = if *v > 100 { 255 } else { 0 };
    }
    crate::steps::stamp(edges, &mut red, width, height, |x, y| geo.px(x, y))?;
    for &[x, y] in seeds {
        // Source's zero-length seed interpolation can produce NaN. Its invalid
        // typed-array index reaches no cell; preserve that no-op, not a guess.
        if let Some(k) = geo.index(width, height, x, y)
            && red[k] == 0
            && seen[k] == 0
        {
            seen[k] = 1;
            stack.push(k as u32);
        }
    }
    while let Some(k) = stack.pop() {
        charge(&mut work, 6)?;
        let k = k as usize;
        let x = k % width;
        let mut visit = |n: usize| {
            if red[n] == 0 && seen[n] == 0 {
                seen[n] = 1;
                stack.push(n as u32);
            }
        };
        // Actual source DFS neighbor order; cells are marked when pushed.
        if x > 0 {
            visit(k - 1);
        }
        if x < width - 1 {
            visit(k + 1);
        }
        if k >= width {
            visit(k - width);
        }
        if k + width < cells {
            visit(k + width);
        }
    }
    for (v, s) in red.iter_mut().zip(seen) {
        if *v == 0 && s == 0 {
            *v = 254;
        }
    }
    Ok(Grid {
        geo,
        width,
        height,
        cells: red,
    })
}
