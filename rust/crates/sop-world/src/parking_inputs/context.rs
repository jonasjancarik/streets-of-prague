//! Borrowed actual tile owners for Native parking preparation. There is no
//! raster copy, ready-floor fallback, escaping Arc or actor allocation here.
use super::{Building, Receipt};
use crate::{
    MapIndex,
    streaming::{Ticket, TileId},
    tile_job::PreparedTile,
};
use anyhow::{Context, Result, ensure};
use sop_core::{network::RawStreetEdge, tree_escape::Shape};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Page<'a> {
    prepared: &'a PreparedTile,
    receipt: &'a Receipt,
    ticket: Ticket,
    tree_revision: u64,
}
impl<'a> Page<'a> {
    /// The host must supply its CURRENT cache ticket, not an earlier generation.
    /// Any requested physics source must authenticate the same World/map/
    /// digest, independently of render visibility or GPU upload. Unrequested
    /// far-tile IR is not required merely to create logical parking offers;
    /// actual local body admission still requires the current Scene source.
    pub fn from_prepared(
        index: &Arc<MapIndex>,
        ticket: Ticket,
        prepared: &'a PreparedTile,
    ) -> Result<Self> {
        let receipt = prepared
            .parking
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking input: {e}"))?;
        let world = &prepared.world;
        ensure!(
            ticket.generation > 0
                && ticket.tile == receipt.tile()
                && receipt.owns_index(index)
                && Arc::ptr_eq(index, &world.index)
                && prepared.source_digest != [0; 32]
                && receipt.bounds() == world.bounds
                && world.tiles.len() == 1
                && world.source_ground,
            "parking actual map/ticket/World source"
        );
        if let Some(physics) = prepared
            .physics
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking physics: {e}"))?
        {
            physics.check_world(index, world, ticket.tile, prepared.source_digest)?;
        }
        ensure!(
            world.standing_request == crate::standing_trees::Request::Requested,
            "parking actual standing recipe not requested"
        );
        let standing = world
            .standing
            .as_ref()
            .context("parking actual standing recipe preparing")?;
        prepared
            .navigation
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking actual graph: {e}"))?;
        Ok(Self {
            prepared,
            receipt,
            ticket,
            tree_revision: standing.revision(),
        })
    }
    pub fn ticket(self) -> Ticket {
        self.ticket
    }
    pub fn source_digest(self) -> [u8; 32] {
        self.prepared.source_digest
    }
    pub fn receipt(self) -> &'a Receipt {
        self.receipt
    }
    pub fn prepared(self) -> &'a PreparedTile {
        self.prepared
    }
    pub fn current(self) -> bool {
        self.prepared
            .world
            .standing
            .as_ref()
            .is_some_and(|s| s.revision() == self.tree_revision)
    }
    pub fn contains(self, point: [f64; 2]) -> bool {
        let b = self.receipt.bounds();
        point.into_iter().all(f64::is_finite)
            && point[0] >= b[0]
            && point[0] < b[2]
            && point[1] >= b[1]
            && point[1] < b[3]
    }
    /// Source parking receives shade.sample AFTER its kerb/road/grade wrappers.
    /// Use the same accepted Native terrain, never the pre-kerb lamp sampler.
    pub fn height(self, point: [f64; 2]) -> Result<f64> {
        ensure!(
            self.current() && self.contains(point),
            "parking current terrain owner"
        );
        let height = self.prepared.world.ground(point[0], point[1]);
        ensure!(height.is_finite(), "parking actual terrain preparing");
        Ok(height)
    }
    /// The Native environment retains its actual accepted geometry raster and
    /// overlays. This is intentionally not called an exact TS tileGrid receipt.
    pub fn native_solid(self, point: [f64; 2]) -> Result<bool> {
        ensure!(
            self.current() && point.into_iter().all(f64::is_finite),
            "parking current solid owner"
        );
        Ok(self.contains(point) && self.prepared.world.blocked(point[0], point[1]))
    }
    pub fn drive(self) -> &'a [RawStreetEdge] {
        &self
            .prepared
            .navigation
            .as_ref()
            .expect("authenticated parking graph")
            .drive
    }
    pub fn walk(self) -> &'a [RawStreetEdge] {
        &self
            .prepared
            .navigation
            .as_ref()
            .expect("authenticated parking graph")
            .walk
    }
    /// Source stampTrunks' actual snapped obstacle circles, and only trees with
    /// an exclusively owned empty-base cell. Aliased trunkCells values are
    /// visited once per actual tree. Existing contribution counters avoid a
    /// second raster or pairwise scan of all trees.
    pub fn visit_trunks(self, mut each: impl FnMut(Shape) -> Result<()>) -> Result<()> {
        ensure!(self.current(), "parking trunk revision changed");
        let world = &self.prepared.world;
        let standing = world
            .standing
            .as_ref()
            .expect("authenticated parking standing");
        let b = self.receipt.bounds();
        let mut work = 0usize;
        for (i, matrix) in standing.instances.matrices.iter().enumerate() {
            if standing.down(i) {
                continue;
            }
            let x = f64::from(matrix[12]);
            let y = -f64::from(matrix[14]);
            let radius = 0.35
                + 0.06
                    * crate::source_math::hypot3([
                        f64::from(matrix[0]),
                        f64::from(matrix[1]),
                        f64::from(matrix[2]),
                    ]);
            let col = ((x - b[0]) * 2.).floor();
            let row = ((b[3] - y) * 2.).floor();
            let shape = Shape {
                x: (col + 0.5) / 2. + b[0],
                y: b[3] - (row + 0.5) / 2.,
                radius: radius + std::f64::consts::FRAC_1_SQRT_2 / 2.,
            };
            let extent = (radius * 2.).ceil() as i32;
            ensure!((0..=64).contains(&extent), "parking actual trunk radius");
            let mut exposed = false;
            'cells: for j in -extent..=extent {
                for k in -extent..=extent {
                    work = work.checked_add(1).context("parking trunk work overflow")?;
                    ensure!(work <= 2_000_000, "parking actual trunk work bound");
                    if crate::source_math::hypot2(f64::from(j), f64::from(k)) > radius * 2. {
                        continue;
                    }
                    let p = [shape.x + f64::from(k) / 2., shape.y - f64::from(j) / 2.];
                    if self.contains(p)
                        && !world.parking_base_blocked(p[0], p[1])
                        && standing.occupancy.contributions(p[0], p[1]) == 1
                    {
                        exposed = true;
                        break 'cells;
                    }
                }
            }
            if exposed {
                each(shape)?;
            }
        }
        ensure!(self.current(), "parking trunk revision changed");
        Ok(())
    }
}

/// Fixed borrowed Source di-then-dj 3x3 context. Its owner is still the cache;
/// callers retain paid actual tickets if a placement cursor survives this call.
pub struct Neighborhood<'a> {
    home: TileId,
    pages: [Option<Page<'a>>; 9],
}
impl<'a> Neighborhood<'a> {
    pub fn new(home: TileId) -> Self {
        Self {
            home,
            pages: [None; 9],
        }
    }
    pub fn insert(&mut self, page: Page<'a>) -> Result<()> {
        let tile = page.ticket.tile;
        let di = i64::from(tile.0) - i64::from(self.home.0);
        let dj = i64::from(tile.1) - i64::from(self.home.1);
        ensure!(
            (-1..=1).contains(&di) && (-1..=1).contains(&dj),
            "parking neighbor outside Source3x3"
        );
        let slot = ((di + 1) * 3 + dj + 1) as usize;
        ensure!(self.pages[slot].is_none(), "duplicate parking neighbor");
        if let Some(other) = self.pages.iter().flatten().next() {
            ensure!(
                Arc::ptr_eq(&page.prepared.world.index, &other.prepared.world.index),
                "parking neighbor map owner"
            );
        }
        self.pages[slot] = Some(page);
        Ok(())
    }
    pub fn complete(&self, index: &Arc<MapIndex>) -> bool {
        let mut slot = 0;
        for di in -1..=1 {
            for dj in -1..=1 {
                let Some(i) = self.home.0.checked_add(di) else {
                    return false;
                };
                let Some(j) = self.home.1.checked_add(dj) else {
                    return false;
                };
                let expected = index.contains_tile(TileId(i, j));
                if expected != self.pages[slot].is_some() {
                    return false;
                }
                if let Some(p) = self.pages[slot]
                    && (!Arc::ptr_eq(index, &p.prepared.world.index) || !p.current())
                {
                    return false;
                }
                slot += 1;
            }
        }
        self.pages[4].is_some()
    }
    pub fn pages(&self) -> impl Iterator<Item = Page<'a>> + Clone + '_ {
        self.pages.iter().flatten().copied()
    }
    /// Tile order is the Source fetch order. The clearance graph consumer then
    /// performs the Source stable ID sort before graph insertion.
    pub fn drive_inputs(&self) -> impl Iterator<Item = &'a RawStreetEdge> + '_ {
        self.pages().flat_map(|p| p.drive())
    }
    pub fn demand_buildings(&self) -> impl Iterator<Item = &'a Building> + Clone + '_ {
        self.pages()
            .flat_map(|p| p.receipt.inputs().demand_buildings())
    }
}
