//! Graph receipts follow CPU tile generations, independently of surface resets.
//! Installation is ordered by accepted worker completion, at most one tile/frame.
use sop_core::network::{DriveBatch, DriveGraph, GraphBudget, GraphLimits, WalkBatch, WalkGraph};
use sop_world::{
    streaming::{Cache, Ticket},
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
        }
    }
}
impl Navigation {
    pub fn next_ticket(&self) -> Option<Ticket> {
        self.pending.front().copied()
    }
    pub fn retained_graph_bytes(&self) -> usize {
        self.budget.usage().bytes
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
        serde_json::json!({"ready_tiles":self.receipts.len(),"tiles":self.receipts.keys().copied().collect::<Vec<_>>(),"pending_tiles":self.pending.len(),"failed_tiles":self.errors.len(),"drive_edges":self.drive.edges().len(),"walk_edges":self.walk.edges().len(),"budget":self.budget.usage(),"byte_limit":self.budget.limits().bytes,"errors":self.errors.iter().map(|(ticket,error)|serde_json::json!({"ticket":ticket,"error":error})).collect::<Vec<_>>()})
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
            world: Arc::new(world),
            chunks: Vec::new(),
            navigation: Ok(Input {
                drive: vec![edge],
                walk: vec![walk],
            }),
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
