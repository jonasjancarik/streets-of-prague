//! The original Source solid stamp, with compact cell ownership after its cold
//! scratch is dropped. A knock clears only that real post group's owners.
use crate::{
    bounded::World,
    raster::Geo,
    sign_placement::{POST_OWNER, PreparedWorker},
    solid_stamp,
};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};
struct Cell {
    index: u32,
    start: u32,
    end: u32,
    fixed: bool,
}
pub struct Occupancy {
    geo: Geo,
    width: usize,
    height: usize,
    cells: Vec<Cell>,
    owners: Vec<u32>,
    down: Vec<AtomicBool>,
    revision: AtomicU64,
}
impl Occupancy {
    pub(crate) fn preparation_bytes(world: &World, worker: &PreparedWorker) -> Result<usize> {
        let (base, _, _) = world.sign_base_grid();
        base.len()
            .checked_mul(4)
            .and_then(|n| n.checked_add(worker.solids.len().checked_mul(9 * 1152)?))
            .and_then(|n| {
                n.checked_add(size_of::<Self>() + worker.groups.len() * size_of::<AtomicBool>())
            })
            .context("sign stamp bound overflow")
    }
    pub(crate) fn prepare(
        world: &World,
        worker: &PreparedWorker,
        available: usize,
    ) -> Result<Self> {
        let (base, width, height) = world.sign_base_grid();
        ensure!(
            world.tiles.len() == 1 && width.checked_mul(height) == Some(base.len()),
            "sign actual complete tile base"
        );
        let geo = Geo {
            size: [
                world.bounds[2] - world.bounds[0],
                world.bounds[3] - world.bounds[1],
            ],
            origin: [-world.bounds[0], -world.bounds[1]],
        };
        ensure!(
            geo.dimensions() == [width, height],
            "sign original grid dimensions"
        );
        // Every actual sign solid has .06m half extents: at most nine candidate
        // cells. Charge the real stamp's conservative map nodes before it allocates.
        let phase = Self::preparation_bytes(world, worker)?;
        ensure!(phase <= available, "sign actual solid stamp prepayment");
        let mut north = Vec::new();
        north.try_reserve_exact(base.len())?;
        for row in (0..height).rev() {
            north.extend_from_slice(&base[row * width..(row + 1) * width]);
        }
        let stamped = solid_stamp::stamp(
            geo,
            &north,
            &worker.solids,
            solid_stamp::Limits {
                bytes: available - north.capacity(),
                ..Default::default()
            },
        )?;
        let mut count = 0usize;
        let mut owner_count = 0usize;
        for (i, (&was, &now)) in north.iter().zip(&stamped.cells).enumerate() {
            if was != 255 && now == 255 {
                count += 1;
                owner_count += stamped
                    .loose
                    .get(&i)
                    .map_or(0, |v| v.iter().filter(|o| **o >= POST_OWNER).count());
            }
        }
        let bytes = size_of::<Self>()
            + count * size_of::<Cell>()
            + owner_count * 4
            + worker.groups.len() * size_of::<AtomicBool>();
        ensure!(
            north.capacity() + stamped.retained_bytes() + bytes <= available,
            "sign stamp/output overlap before allocation"
        );
        let mut cells = Vec::new();
        cells.try_reserve_exact(count)?;
        let mut owners = Vec::new();
        owners.try_reserve_exact(owner_count)?;
        let mut down = Vec::new();
        down.try_reserve_exact(worker.groups.len())?;
        down.resize_with(worker.groups.len(), || AtomicBool::new(false));
        for (i, (&was, &now)) in north.iter().zip(&stamped.cells).enumerate() {
            if was == 255 || now != 255 {
                continue;
            }
            let start = u32::try_from(owners.len())?;
            let fixed = !stamped.loose.contains_key(&i);
            if let Some(rows) = stamped.loose.get(&i) {
                for owner in rows.iter().filter(|o| **o >= POST_OWNER) {
                    let g = worker
                        .groups
                        .iter()
                        .position(|g| g.owners.contains(owner))
                        .context("actual post cell owner has no Source group")?;
                    owners.push(u32::try_from(g)?);
                }
            }
            cells.push(Cell {
                index: u32::try_from(i)?,
                start,
                end: u32::try_from(owners.len())?,
                fixed,
            });
        }
        Ok(Self {
            geo,
            width,
            height,
            cells,
            owners,
            down,
            revision: AtomicU64::new(0),
        })
    }
    pub fn pristine_blocked(&self, x: f64, y: f64) -> bool {
        self.geo
            .index(self.width, self.height, x, y)
            .and_then(|i| u32::try_from(i).ok())
            .is_some_and(|i| self.cells.binary_search_by_key(&i, |c| c.index).is_ok())
    }
    /// A new Source scene rebuilds the standing publication. GPU recovery never calls this.
    pub fn reset_scene(&self) {
        let mut changed = false;
        for bit in &self.down {
            changed |= bit.swap(false, Ordering::AcqRel);
        }
        if changed {
            self.revision.fetch_add(1, Ordering::AcqRel);
        }
    }
    pub fn blocked(&self, x: f64, y: f64) -> bool {
        let Some(index) = self
            .geo
            .index(self.width, self.height, x, y)
            .and_then(|i| u32::try_from(i).ok())
        else {
            return false;
        };
        let Ok(i) = self.cells.binary_search_by_key(&index, |c| c.index) else {
            return false;
        };
        let c = &self.cells[i];
        c.fixed
            || self.owners[c.start as usize..c.end as usize]
                .iter()
                .any(|g| !self.down[*g as usize].load(Ordering::Acquire))
    }
    pub fn group_down(&self, group: usize) -> bool {
        self.down
            .get(group)
            .is_some_and(|v| v.load(Ordering::Acquire))
    }
    /// Call only after the actual same-body Scene handoff has committed.
    pub fn detach(&self, group: usize) -> Result<bool> {
        let bit = self.down.get(group).context("Source post group absent")?;
        let changed = !bit.swap(true, Ordering::AcqRel);
        if changed {
            self.revision.fetch_add(1, Ordering::AcqRel);
        }
        Ok(changed)
    }
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.cells.capacity() * size_of::<Cell>()
            + self.owners.capacity() * 4
            + self.down.capacity() * size_of::<AtomicBool>()
    }
}
