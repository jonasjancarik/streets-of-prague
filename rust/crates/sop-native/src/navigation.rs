//! Graph receipts follow CPU tile generations, independently of surface resets.
//! Installation is ordered by accepted worker completion, at most one tile/frame.
use sop_core::network::{DriveBatch, DriveGraph, GraphBudget, GraphLimits, WalkBatch, WalkGraph};
use sop_world::{
    streaming::{Cache, Coverage, NearbyTiles, Ticket, TileId},
    tile_job::PreparedTile,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub struct Navigation {
    pub drive: DriveGraph,
    pub walk: WalkGraph,
    budget: GraphBudget,
    receipts: BTreeMap<Ticket, (DriveBatch, WalkBatch)>,
    errors: BTreeMap<Ticket, String>,
    pending: VecDeque<Ticket>,
    queued: BTreeSet<Ticket>,
    nearby: NearbyTiles,
    revision: u64,
}
/// A minimap intentionally shows only streets already learnt. Missing receipts
/// are counted, rather than asserted to contain no road or requested by the map.
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct KnownRoads {
    pub known_tiles: usize,
    pub missing_tiles: usize,
}
impl Default for Navigation {
    fn default() -> Self {
        let budget = GraphBudget::new(GraphLimits {
            bytes: 128 * 1024 * 1024,
            ..Default::default()
        });
        Self {
            drive: DriveGraph::with_budget(budget.clone()),
            walk: WalkGraph::with_budget(budget.clone()),
            budget,
            receipts: BTreeMap::new(),
            errors: BTreeMap::new(),
            pending: VecDeque::new(),
            queued: BTreeSet::new(),
            nearby: NearbyTiles::new(4096).expect("bounded native query storage"),
            revision: 0,
        }
    }
}
impl Navigation {
    /// Read-only loaded subset in the source TileWorld.around/receipt order.
    /// Borrowed edges only: no retained Arc, graph mutation, I/O or allocation.
    #[allow(dead_code, reason = "Native minimap host wiring lands separately")]
    pub fn minimap_edges(
        &self,
        coverage: &Coverage,
        centre: [f64; 2],
        radius: f64,
        nearby: &mut NearbyTiles,
        mut add: impl FnMut(&sop_core::network::DriveEdge) -> anyhow::Result<()>,
    ) -> anyhow::Result<KnownRoads> {
        coverage.around(centre, radius, nearby)?;
        let mut result = KnownRoads::default();
        for &(_, tile) in nearby.entries() {
            if let Some((drive, _)) = self.receipt(tile) {
                result.known_tiles += 1;
                for edge in drive.edges() {
                    add(edge)?;
                }
            } else {
                result.missing_tiles += 1;
            }
        }
        Ok(result)
    }
    /// Source tile order and duplicates, queried only when population needs a
    /// fresh sampler. Validate every receipt before cloning any edge references.
    pub fn traffic_edges(
        &self,
        coverage: &Coverage,
        at: [f64; 2],
        nearby: &mut NearbyTiles,
    ) -> Result<Vec<std::sync::Arc<sop_core::network::DriveEdge>>, sop_core::network::NetworkError>
    {
        use sop_core::network::NetworkError;
        coverage
            .around(at, 330., nearby)
            .map_err(|_| NetworkError::Limit("traffic nearby tiles"))?;
        self.near(nearby)
            .map_err(|_| NetworkError::Invalid("traffic graph receipts unavailable"))?;
        let mut count = 0usize;
        for &(_, tile) in nearby.entries() {
            count = count
                .checked_add(self.receipt(tile).unwrap().0.edges().len())
                .filter(|&n| n <= self.drive.budget().limits().candidates)
                .ok_or(NetworkError::Limit("traffic candidate references"))?;
        }
        let mut edges = Vec::new();
        edges
            .try_reserve_exact(count)
            .map_err(|_| NetworkError::Limit("traffic candidate allocation"))?;
        for &(_, tile) in nearby.entries() {
            edges.extend(self.receipt(tile).unwrap().0.edges().iter().cloned());
        }
        Ok(edges)
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    fn changed(&mut self) {
        self.revision = self
            .revision
            .checked_add(1)
            .expect("navigation revision exhausted");
    }
    fn receipt(&self, tile: TileId) -> Option<&(DriveBatch, WalkBatch)> {
        self.receipts
            .range(
                Ticket {
                    tile,
                    generation: 0,
                }..=Ticket {
                    tile,
                    generation: u64::MAX,
                },
            )
            .next_back()
            .map(|(_, batch)| batch)
    }
    /// Validate the entire candidate set before exposing an iterator. An absent
    /// graph receipt is not an empty street. Flattening retains duplicates and
    /// each tile's source receipt order, independently of worker completion.
    pub fn near<'a>(&'a self, tiles: &'a NearbyTiles) -> Result<Near<'a>, TileId> {
        for &(_, tile) in tiles.entries() {
            if self.receipt(tile).is_none() {
                return Err(tile);
            }
        }
        Ok(Near {
            navigation: self,
            tiles,
        })
    }
    pub fn tyre_surface(
        &mut self,
        coverage: &Coverage,
        x: f64,
        y: f64,
    ) -> Result<sop_world::sound_surface::TyreSurface, sop_world::sound_surface::Error> {
        use sop_world::sound_surface::{self, Error, Missing};
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Invalid);
        }
        if coverage.at([x, y]).is_none() {
            return Err(Error::Missing(Missing::GraphCoverage));
        }
        coverage
            .around([x, y], 20., &mut self.nearby)
            .map_err(|_| Error::Limit)?;
        let near = self
            .near(&self.nearby)
            .map_err(|_| Error::Missing(Missing::GraphCoverage))?;
        sound_surface::tyre_surface(x, y, true, near.drive())
    }
    pub fn next_ticket(&self) -> Option<Ticket> {
        self.pending.front().copied()
    }
    pub fn retained_graph_bytes(&self) -> usize {
        self.budget.usage().bytes + self.nearby.retained_bytes()
    }
    pub fn queue(&mut self, ticket: Ticket) {
        if !self.receipts.contains_key(&ticket)
            && !self.errors.contains_key(&ticket)
            && self.queued.insert(ticket)
        {
            self.pending.push_back(ticket);
        }
    }
    pub fn retire(&mut self, ticket: Ticket) {
        self.errors.remove(&ticket);
        if self.queued.remove(&ticket) {
            self.pending.retain(|t| *t != ticket);
        }
        if let Some((drive, walk)) = self.receipts.remove(&ticket) {
            self.changed();
            // Receipts never cross graph owners. Routes/actors may retain Arc
            // geometry after this removal, and its budget lease stays charged.
            self.drive
                .release(drive)
                .expect("owning drive graph receipt");
            self.walk.release(walk).expect("owning walk graph receipt");
        }
    }
    pub fn install_next(&mut self, cache: &Cache<PreparedTile>) {
        let Some(ticket) = self.pending.pop_front() else {
            return;
        };
        self.queued.remove(&ticket);
        let Some(tile) = cache
            .resident(ticket.tile)
            .filter(|r| r.ticket == ticket)
            .and_then(|r| r.payload.as_ref())
        else {
            return;
        };
        let result = (|| -> anyhow::Result<(DriveBatch, WalkBatch)> {
            let input = tile
                .navigation
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            let drive = self.drive.add_batch(input.drive.clone())?;
            match self.walk.add_batch(input.walk.clone()) {
                Ok(walk) => Ok((drive, walk)),
                Err(error) => {
                    self.drive.release(drive).expect("owning rollback receipt");
                    Err(error.into())
                }
            }
        })();
        match result {
            Ok(receipt) => {
                self.receipts.insert(ticket, receipt);
                self.changed();
            }
            Err(error) => {
                self.errors.insert(ticket, format!("{error:#}"));
            }
        }
    }
    pub fn retry(&mut self) {
        let tickets: Vec<_> = self.errors.keys().copied().collect();
        self.errors.clear();
        for ticket in tickets {
            self.queue(ticket);
        }
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"revision":self.revision,"ready_tiles":self.receipts.len(),"tiles":self.receipts.keys().copied().collect::<Vec<_>>(),"pending_tiles":self.pending.len(),"failed_tiles":self.errors.len(),"drive_edges":self.drive.edges().len(),"walk_edges":self.walk.edges().len(),"budget":self.budget.usage(),"byte_limit":self.budget.limits().bytes,"query_storage_bytes":self.nearby.retained_bytes(),"errors":self.errors.iter().map(|(ticket,error)|serde_json::json!({"ticket":ticket,"error":error})).collect::<Vec<_>>()})
    }
}

pub struct Near<'a> {
    navigation: &'a Navigation,
    tiles: &'a NearbyTiles,
}
impl Near<'_> {
    /// Validated source receipt order, retaining the actual shared edge owner.
    pub fn drive_shared(
        &self,
    ) -> impl Iterator<Item = &std::sync::Arc<sop_core::network::DriveEdge>> {
        self.tiles.entries().iter().flat_map(|(_, tile)| {
            self.navigation
                .receipt(*tile)
                .expect("validated immutable receipt")
                .0
                .edges()
                .iter()
        })
    }
    pub fn drive(&self) -> impl Iterator<Item = &sop_core::network::DriveEdge> {
        self.tiles.entries().iter().flat_map(|(_, tile)| {
            self.navigation
                .receipt(*tile)
                .expect("validated immutable receipt")
                .0
                .edges()
                .iter()
                .map(AsRef::as_ref)
        })
    }
    pub fn walk(&self) -> impl Iterator<Item = &sop_core::network::WalkEdge> {
        self.tiles.entries().iter().flat_map(|(_, tile)| {
            self.navigation
                .receipt(*tile)
                .expect("validated immutable receipt")
                .1
                .edges()
                .iter()
                .map(AsRef::as_ref)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::{
        HeightGrid, MapIndex, Mesh, TileMetadata,
        bounded::{Tile, World},
        navigation::Input,
        streaming::{Budget, Demand, TileId},
    };
    use std::sync::Arc;
    fn payload(id: TileId, bad_walk: bool) -> PreparedTile {
        let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[20,10],"origin":[0,0],"tile":10,"cols":2,"rows":1,"tiles":[[0,0,0],[1,0,0]],"terrain":{"n":2,"step":10}}"#).unwrap());
        let x = id.0 as f64 * 10.;
        let metadata = TileMetadata::decode(
            serde_json::json!({"i":id.0,"j":id.1,"box":[x,0.,x+10.,10.]})
                .to_string()
                .as_bytes(),
            &index,
            id.0,
            id.1,
        )
        .unwrap();
        let world = World::streamed_tile(
            index,
            Tile {
                metadata,
                grid: HeightGrid {
                    n: 2,
                    step: 10.,
                    heights: vec![0.; 4],
                    labels: None,
                },
            },
            Mesh::default(),
            0,
            0,
        )
        .unwrap();
        let edge: sop_core::network::RawStreetEdge=serde_json::from_value(serde_json::json!({"id":"shared","u":"a","v":"b","hw":"residential","pts":[[0,0],[9,0]],"width":4})).unwrap();
        let mut walk = edge.clone();
        if bad_walk {
            walk.pts.clear();
        }
        PreparedTile {
            bins: Ok(None),
            bin_catalogue: None,
            world: Arc::new(world),
            source_digest: [0; 32],
            chunks: Vec::new(),
            facades: None,
            facade_chunks: Vec::new(),
            facade_error: None,
            navigation: Ok(Input {
                drive: vec![edge],
                walk: vec![walk],
            }),
            parking: Err("parking inputs absent from navigation fixture".into()),
            sound: Err("fixture has no effective source context".into()),
            wires: Err(sop_world::native_wires::Error::UnreadySolids),
            source_context: None,
            cpu_budget_bytes: 1,
            encoded_bytes: 1,
        }
    }
    fn cache() -> Cache<PreparedTile> {
        Cache::new(Budget {
            tiles: 2,
            jobs: 2,
            cpu_bytes: 1024,
            gpu_bytes: 1024,
        })
        .unwrap()
    }
    fn demand(i: u32) -> Demand {
        Demand {
            tile: TileId(i, 0),
            priority: i as u64,
            required: true,
        }
    }
    #[test]
    fn cpu_tile_generations_keep_receipts_across_device_reset_and_charge_retired_edges() {
        let mut cache = cache();
        cache.reconcile([demand(0), demand(1)]).unwrap();
        let tickets = cache.requests();
        let mut nav = Navigation::default();
        // Deliberately reverse completion order, then install once per call.
        for &t in tickets.iter().rev() {
            assert!(cache.finish(t, Ok((payload(t.tile, false), 1))));
            nav.queue(t);
        }
        nav.install_next(&cache);
        assert_eq!(nav.receipts.len(), 1);
        assert_eq!(nav.receipts.keys().next(), tickets.last());
        nav.install_next(&cache);
        assert_eq!(nav.receipts.len(), 2);
        let held = nav.drive.edges()[0].clone();
        assert_eq!(held.refs(), 2);
        cache.reset_render();
        nav.queue(tickets[0]);
        nav.install_next(&cache);
        assert_eq!(
            held.refs(),
            2,
            "surface reset duplicated graph registration"
        );
        for t in cache.reconcile([demand(0)]).unwrap() {
            nav.retire(t);
        }
        assert_eq!(held.refs(), 1);
        assert_eq!(nav.receipts.len(), 1);
        for t in cache.reconcile([]).unwrap() {
            nav.retire(t);
        }
        assert!(nav.drive.edges().is_empty() && nav.walk.edges().is_empty());
        assert!(
            nav.budget.usage().edges > 0,
            "retired actor edge escaped accounting"
        );
        drop(held);
        assert_eq!(nav.budget.usage().bytes, 0);
        cache.reconcile([demand(0)]).unwrap();
        let fresh = cache.requests()[0];
        assert_ne!(fresh, tickets[0]);
        assert!(cache.finish(fresh, Ok((payload(fresh.tile, false), 1))));
        nav.queue(tickets[0]);
        nav.queue(fresh);
        nav.install_next(&cache);
        assert!(nav.receipts.is_empty());
        nav.install_next(&cache);
        assert_eq!(nav.receipts.len(), 1);
    }
    #[test]
    fn minimap_reads_only_known_receipts_without_retaining_edges() {
        let index = payload(TileId(0, 0), false).world.index.clone();
        let coverage = Coverage::new(&index);
        let mut nearby = NearbyTiles::new(4096).unwrap();
        let mut cache = cache();
        cache.reconcile([demand(0)]).unwrap();
        let ticket = cache.requests()[0];
        cache.finish(ticket, Ok((payload(ticket.tile, false), 1)));
        let mut nav = Navigation::default();
        nav.queue(ticket);
        nav.install_next(&cache);
        let refs = std::sync::Arc::strong_count(&nav.drive.edges()[0]);
        let mut received = Vec::new();
        let result = nav
            .minimap_edges(&coverage, [5., 5.], 100., &mut nearby, |edge| {
                received.push(edge.serial());
                Ok(())
            })
            .unwrap();
        assert_eq!((result.known_tiles, result.missing_tiles), (1, 1));
        assert_eq!(
            received,
            nav.drive
                .edges()
                .iter()
                .map(|e| e.serial())
                .collect::<Vec<_>>()
        );
        assert_eq!(std::sync::Arc::strong_count(&nav.drive.edges()[0]), refs);
        nav.retire(ticket);
        let result = nav
            .minimap_edges(&coverage, [5., 5.], 100., &mut nearby, |_| {
                panic!("retired receipt exposed")
            })
            .unwrap();
        assert_eq!((result.known_tiles, result.missing_tiles), (0, 2));
    }
    #[test]
    fn bad_walk_rolls_back_drive_without_hiding_ready_collision() {
        let mut cache = cache();
        cache.reconcile([demand(0)]).unwrap();
        let t = cache.requests()[0];
        assert!(cache.finish(t, Ok((payload(t.tile, true), 1))));
        let mut nav = Navigation::default();
        nav.queue(t);
        nav.install_next(&cache);
        assert!(nav.errors.contains_key(&t));
        assert!(nav.drive.edges().is_empty() && nav.walk.edges().is_empty());
        assert_eq!(nav.budget.usage().bytes, 0);
        assert!(cache.resident(t.tile).unwrap().payload.is_some());
        nav.retry();
        assert!(nav.errors.is_empty());
        nav.install_next(&cache);
        assert!(nav.errors.contains_key(&t));
        nav.retire(t);
        assert!(nav.errors.is_empty());
    }
}
