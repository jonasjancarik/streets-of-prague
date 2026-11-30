//! Source land worker furniture/sign-post solid stamping, before stampTrunks.
//! Complete placement and effective base-grid readiness are caller contracts.
use crate::{raster::Geo, source_math::hypot2, tree_trunks::LooseCells};
use serde::Deserialize;
const RES: f64 = 2.;
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Solid {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    /// Actual source half extents, not already expanded collision radii.
    pub size: [f64; 2],
    /// -1 fixed, otherwise the tile-local furniture or POST_OWNER+post index.
    pub spot: i32,
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub cells: usize,
    pub solids: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cells: 16 * 1024 * 1024,
            solids: 65536,
            bytes: 128 * 1024 * 1024,
            work: 50_000_000,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid source solid-stamp input",
            Self::Limit => "solid-stamp resource limit",
            Self::Allocation => "solid-stamp allocation failed",
        })
    }
}
impl std::error::Error for Error {}
pub struct Stamped {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<u8>,
    pub loose: LooseCells,
    /// Actual source Map insertion order after deletions, separate from lookup.
    pub loose_order: Vec<u32>,
    pub work: u64,
}
// Conservative native BTreeMap node/slot allowance per live entry, in addition
// to every Vec's actual capacity. Allocator/RSS bookkeeping is a separate cost.
const MAP_ENTRY_BYTES: usize = 1024;
impl Stamped {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.cells.capacity()
            + self.loose_order.capacity() * 4
            // BTreeMap can retain an empty root after the last owner is removed.
            + self.loose.len().max(usize::from(self.loose_order.capacity()>0)) * MAP_ENTRY_BYTES
            + self.loose.values().map(|v| v.capacity() * 4).sum::<usize>()
    }
}
fn charge(work: &mut u64, n: u64, max: u64) -> Result<(), Error> {
    *work = work
        .checked_add(n)
        .filter(|v| *v <= max)
        .ok_or(Error::Limit)?;
    Ok(())
}
/// The source starts with an empty loose-owner Map and fixed Set. Own a fresh
/// copy of the complete base cells; failure never modifies a published grid.
pub fn stamp(geo: Geo, cells: &[u8], solids: &[Solid], limits: Limits) -> Result<Stamped, Error> {
    let hard = Limits::default();
    if limits.cells > hard.cells
        || limits.solids > hard.solids
        || limits.bytes > hard.bytes
        || limits.work > hard.work
        || solids.len() > limits.solids
    {
        return Err(Error::Limit);
    }
    if !geo.valid() {
        return Err(Error::Invalid);
    }
    let [width, height] = geo.dimensions();
    let n = width.checked_mul(height).ok_or(Error::Limit)?;
    if n != cells.len() {
        return Err(Error::Invalid);
    }
    if n > limits.cells || n * 2 + std::mem::size_of::<Stamped>() > limits.bytes {
        return Err(Error::Limit);
    }
    let mut work = 0;
    // Fresh output copy plus fixed-cell initialization are bounded work too.
    charge(&mut work, n as u64 * 2, limits.work)?;
    for p in solids {
        if [p.x, p.y, p.angle]
            .into_iter()
            .any(|v| !v.is_finite() || v.abs() > 1e6)
            || p.size
                .into_iter()
                .any(|v| !v.is_finite() || v < 0. || v > 2.)
            || p.spot < -1
            || p.spot >= crate::tree_trunks::TREE_OWNER as i32
        {
            return Err(Error::Invalid);
        }
        let radius = (hypot2(p.size[0], p.size[1]) + 0.35) * RES;
        let side = (radius.ceil() as u64) * 2 + 1;
        charge(&mut work, 1 + side * side, limits.work)?;
    }
    let mut output = Vec::new();
    output.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
    output.extend_from_slice(cells);
    let mut fixed = Vec::new();
    fixed.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
    fixed.resize(n, 0u8);
    let mut stamped = Stamped {
        width,
        height,
        cells: output,
        loose: LooseCells::new(),
        loose_order: Vec::new(),
        work,
    };
    let fixed_bytes = fixed.capacity();
    if stamped.retained_bytes() + fixed_bytes > limits.bytes {
        return Err(Error::Limit);
    }
    let mut vector_bytes = 0usize;
    for p in solids {
        let [hx, hy] = p.size;
        let c = p.angle.cos();
        let s = p.angle.sin();
        let [u, v] = geo.px(p.x, p.y);
        let rad = hypot2(hx, hy) + 0.35;
        let r = (rad * RES).ceil() as i64;
        for j in -r..=r {
            for i in -r..=r {
                let col = u.floor() as i64 + i;
                let row = v.floor() as i64 + j;
                // Preserve source coordinate and rotation operation order exactly.
                let x = (col as f64 + 0.5) / RES - geo.origin[0] - p.x;
                let y = geo.size[1] - (row as f64 + 0.5) / RES - geo.origin[1] - p.y;
                if (c * x + s * y).abs() > hx + 0.15
                    || (-s * x + c * y).abs() > hy + 0.15
                    || col < 0
                    || row < 0
                    || col >= width as i64
                    || row >= height as i64
                {
                    continue;
                }
                let cell = row as usize * width + col as usize;
                let was = stamped.cells[cell];
                let owners = stamped.loose.get(&cell);
                if p.spot < 0 || (was == 255 && owners.is_none()) || fixed[cell] != 0 {
                    if let Some(v) = stamped.loose.remove(&cell) {
                        vector_bytes -= v.capacity() * 4;
                    }
                    fixed[cell] = 1;
                } else if let Some(owners) = owners {
                    charge(&mut stamped.work, owners.len() as u64, limits.work)?;
                    if !owners.contains(&(p.spot as u32)) {
                        let old = owners.capacity();
                        let need = owners.len() + 1;
                        let peak = if need > old { need * 4 } else { 0 };
                        if std::mem::size_of::<Stamped>()
                            + stamped.cells.capacity()
                            + fixed_bytes
                            + stamped.loose_order.capacity() * 4
                            + stamped
                                .loose
                                .len()
                                .max(usize::from(stamped.loose_order.capacity() > 0))
                                * MAP_ENTRY_BYTES
                            + vector_bytes
                            + peak
                            > limits.bytes
                        {
                            return Err(Error::Limit);
                        }
                        let owners = stamped.loose.get_mut(&cell).expect("same immutable key");
                        owners.try_reserve_exact(1).map_err(|_| Error::Allocation)?;
                        owners.push(p.spot as u32);
                        vector_bytes += (owners.capacity() - old) * 4;
                    }
                } else {
                    let next_order = if stamped.loose_order.len() == stamped.loose_order.capacity()
                    {
                        stamped
                            .loose_order
                            .capacity()
                            .max(2)
                            .saturating_mul(2)
                            .min(n)
                    } else {
                        0
                    };
                    if std::mem::size_of::<Stamped>()
                        + stamped.cells.capacity()
                        + fixed_bytes
                        + stamped.loose_order.capacity() * 4
                        + next_order * 4
                        + (stamped.loose.len() + 1) * MAP_ENTRY_BYTES
                        + vector_bytes
                        + 8
                        > limits.bytes
                    {
                        return Err(Error::Limit);
                    }
                    let mut owners = Vec::new();
                    owners.try_reserve_exact(2).map_err(|_| Error::Allocation)?;
                    owners.extend([was as u32, p.spot as u32]);
                    vector_bytes += owners.capacity() * 4;
                    if next_order > 0 {
                        stamped
                            .loose_order
                            .try_reserve_exact(next_order - stamped.loose_order.len())
                            .map_err(|_| Error::Allocation)?;
                    }
                    stamped.loose_order.push(cell as u32);
                    stamped.loose.insert(cell, owners);
                }
                stamped.cells[cell] = 255;
                if std::mem::size_of::<Stamped>()
                    + stamped.cells.capacity()
                    + fixed_bytes
                    + stamped.loose_order.capacity() * 4
                    + stamped
                        .loose
                        .len()
                        .max(usize::from(stamped.loose_order.capacity() > 0))
                        * MAP_ENTRY_BYTES
                    + vector_bytes
                    > limits.bytes
                {
                    return Err(Error::Limit);
                }
            }
        }
    }
    charge(
        &mut stamped.work,
        stamped.loose_order.len() as u64 * 64,
        limits.work,
    )?;
    stamped
        .loose_order
        .retain(|i| stamped.loose.contains_key(&(*i as usize)));
    Ok(stamped)
}
