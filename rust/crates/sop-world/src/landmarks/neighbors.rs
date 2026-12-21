//! Each admitted authored profile retains one home mesh/collider. Its alias has no
//! replaced IPR faces; this cold sidecar changes only authenticated base cells.
//! Runtime trees, shelters, levels and detached furniture stay separate.
use super::*;
use crate::{bounded::World, streaming::Ticket, tile_job::TileBytes};
use std::sync::Weak;
#[repr(C)]
struct Cell {
    index: u32,
    blocked: u8,
}
pub struct NeighborGrid {
    pub ticket: Ticket,
    pub source_digest: [u8; 32],
    pub base_grid_digest: [u8; 32],
    world: Weak<World>,
    map: Weak<MapIndex>,
    bounds: [f64; 4],
    width: usize,
    cells: Vec<Cell>,
}
impl NeighborGrid {
    pub fn prepared_owner(&self, world: &Arc<World>) -> bool {
        self.world.ptr_eq(&Arc::downgrade(world)) && self.map.ptr_eq(&Arc::downgrade(&world.index))
    }
    /// A later visual/IR ticket may retarget the SAME immutable Source inputs.
    /// Its actual map, full current ticket and Source-ground profile are checked
    /// by the host; a changed digest never receives the old cell patch.
    pub fn current_source(&self, ticket: Ticket, digest: [u8; 32], world: &Arc<World>) -> bool {
        ticket.tile == self.ticket.tile
            && digest == self.source_digest
            && world.source_ground
            && self.map.ptr_eq(&Arc::downgrade(&world.index))
            && world.bounds == self.bounds
            && world.landmark_base_grid_digest() == self.base_grid_digest
            && world.tiles.len() == 1
            && TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j) == ticket.tile
    }
    pub fn base_at(&self, x: f64, y: f64) -> Option<bool> {
        if !x.is_finite()
            || !y.is_finite()
            || x < self.bounds[0]
            || y < self.bounds[1]
            || x >= self.bounds[2]
            || y >= self.bounds[3]
        {
            return None;
        }
        let geo = crate::raster::Geo::from_bounds(self.bounds);
        let at = u32::try_from(geo.south_index(self.width,geo.dimensions()[1],x,y)?).ok()?;
        self.cells
            .binary_search_by_key(&at, |c| c.index)
            .ok()
            .map(|i| self.cells[i].blocked != 0)
    }
    pub fn changed_cells(&self) -> usize {
        self.cells.len()
    }
    pub(super) fn heap_bytes(&self) -> usize {
        self.cells.capacity() * size_of::<Cell>()
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "explicit actual donor owner, source bytes, shared model and remaining worker loan"
    )]
    pub(super) fn prepare(
        input: TileBytes,
        ticket: Ticket,
        digest: [u8; 32],
        prior: Weak<World>,
        index: &Arc<MapIndex>,
        context: &Arc<crate::tile_sources::TileSources>,
        model: Arc<Prepared>,
        coverage: &[crate::native_wires::Coverage],
        available: usize,
    ) -> Result<Self> {
        let old = prior
            .upgrade()
            .context("multi-tile landmark Source donor retired")?;
        ensure!(
            Arc::ptr_eq(&old.index, index)
                && old.source_ground
                && old.tiles.len() == 1
                && TileId(old.tiles[0].metadata.i, old.tiles[0].metadata.j) == ticket.tile,
            "multi-tile landmark actual donor owner/profile"
        );
        ensure!(
            input.source_digest() == digest,
            "multi-tile landmark donor Source bytes changed"
        );
        // The donor itself is not a neighboring height provider to its own
        // duplicate. Preserve other authentic passage/ground donors.
        ensure!(
            coverage.len() <= 8
                && coverage
                    .iter()
                    .any(|d| d.provenance().ticket == ticket && d.owns_world(&old)),
            "authored donor requires its authenticated actual coverage pin"
        );
        let count = coverage
            .iter()
            .filter(|d| d.provenance().ticket.tile != ticket.tile)
            .count();
        let mut extra = Vec::new();
        extra.try_reserve_exact(count)?;
        let available = available
            .checked_sub(extra.capacity() * size_of::<crate::native_wires::Coverage>())
            .context("authored donor coverage vector budget")?;
        extra.extend(
            coverage
                .iter()
                .filter(|d| d.provenance().ticket.tile != ticket.tile)
                .map(crate::native_wires::Coverage::duplicate_pin),
        );
        let candidate = input
            .with_landmark_alias(model.clone())
            .build_landmark_neighbor(index.clone(), context.clone(), &extra, available)?;
        ensure!(
            candidate.source_digest == digest && candidate.world.bounds == old.bounds,
            "multi-tile landmark complete donor Source identity"
        );
        let alias = candidate
            .world
            .landmarks
            .replacements
            .first()
            .context("multi-tile landmark alias refused")?;
        ensure!(
            candidate.world.landmarks.replacements.len() == 1
                && alias.home != alias.tile
                && alias.tile == ticket.tile
                && Arc::ptr_eq(&alias.model, &model)
                && alias.parents.is_empty(),
            "multi-tile landmark alias unexpectedly owns IPR faces"
        );
        let base = old.landmark_base_grid();
        let next = candidate.world.landmark_base_grid();
        ensure!(
            base.len() == next.len() && base.len() <= 1024 * 1024,
            "multi-tile landmark grid dimensions"
        );
        let count = base.iter().zip(next).filter(|(a, b)| a != b).count();
        let bytes = count
            .checked_mul(size_of::<Cell>())
            .context("landmark neighbor cells overflow")?;
        ensure!(
            candidate
                .cpu_budget_bytes
                .checked_add(bytes + 64 * 1024)
                .is_some_and(|n| n <= available),
            "multi-tile landmark donor/cell overlap exceeds same worker"
        );
        let mut cells = Vec::new();
        cells.try_reserve_exact(count)?;
        let width = ((old.bounds[2] - old.bounds[0]) * 2.).ceil() as usize;
        let south = crate::raster::Geo::from_bounds(old.bounds).south_edge(base.len()/width);
        for (index, (&before, &blocked)) in base.iter().zip(next).enumerate() {
            if before != blocked {
                let p = [
                    old.bounds[0] + (index % width) as f64 * 0.5 + 0.25,
                    south + (index / width) as f64 * 0.5 + 0.25,
                ];
                let authored = p[0] + 0.25 >= model.bounds[0][0]
                    && p[0] - 0.25 <= model.bounds[1][0]
                    && p[1] + 0.25 >= -model.bounds[1][2]
                    && p[1] - 0.25 <= -model.bounds[0][2];
                // A partially owned survey polygon is scan-converted using
                // cell centres instead of Canvas coverage. At distant edges
                // the two can disagree. Only the authenticated footprint
                // and model envelope belong to this patch. Keep the donor's
                // original cells everywhere else.
                if !authored && !alias.footprints.iter().any(|r| in_polygon(r, p[0], p[1])) {
                    ensure!(
                        !alias.partial_solids.is_empty(),
                        "multi-tile landmark changed unrelated Source cell"
                    );
                    continue;
                }
                cells.push(Cell {
                    index: index as u32,
                    blocked,
                });
            }
        }
        Ok(Self {
            ticket,
            source_digest: digest,
            base_grid_digest: old.landmark_base_grid_digest(),
            world: prior,
            map: Arc::downgrade(index),
            bounds: old.bounds,
            width,
            cells,
        })
    }
}
