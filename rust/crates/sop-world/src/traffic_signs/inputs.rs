//! Same Source3x3 metadata and graph producer as parked-car preparation.
//! No nine Worlds, learned-history substitute or second movement owner.
use crate::{
    AssetSource, MapIndex,
    parking_inputs::neighbors::{Metadata, Neighbor, Neighborhood},
    streaming::TileId,
};
use anyhow::{Context, Result, ensure};
use sop_core::network::{DriveBatch, DriveGraph, GraphBudget, GraphLimits};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const FETCH_BYTES: usize = 128 * 1024 * 1024;
pub struct Inputs {
    owner: Weak<MapIndex>,
    home: TileId,
    pages: Vec<Metadata>,
    unused: bool,
    bytes: usize,
}
pub struct Topology {
    pub graph: DriveGraph,
    pub batch: Arc<DriveBatch>,
}
impl Inputs {
    pub async fn fetch(
        source: &impl AssetSource,
        index: &Arc<MapIndex>,
        home: TileId,
        home_raw: &[u8],
        parking_used: bool,
        available: usize,
        cancel: &impl Fn() -> bool,
    ) -> Result<Self> {
        ensure!(
            available <= FETCH_BYTES && !cancel(),
            "sign same paid Source input scope/cancel"
        );
        if !parking_used {
            return Ok(Self {
                owner: Arc::downgrade(index),
                home,
                pages: Vec::new(),
                unused: true,
                bytes: size_of::<Self>(),
            });
        }
        let mut pages = Vec::new();
        ensure!(
            9 * size_of::<Metadata>() + size_of::<Self>() <= available,
            "sign9 metadata headers before allocation"
        );
        pages.try_reserve_exact(9)?;
        for di in -1..=1 {
            for dj in -1..=1 {
                let tile = TileId(
                    home.0.checked_add(di).context("sign adjacent i")?,
                    home.1.checked_add(dj).context("sign adjacent j")?,
                );
                if !index.contains_tile(tile) {
                    continue;
                }
                ensure!(!cancel(), "sign neighbor read cancelled");
                let held = size_of::<Self>()
                    + pages.capacity() * size_of::<Metadata>()
                    + pages.iter().map(Metadata::retained_bytes).sum::<usize>();
                // Native full-file transport is bounded by MAX_ASSET_BYTES. Reject before
                // reading another file; charge the actual allocation through serde/graph prep.
                ensure!(
                    held + crate::MAX_ASSET_BYTES <= available,
                    "sign full JSON transport prepayment"
                );
                let own;
                let (raw, storage) = if tile == home {
                    (home_raw, home_raw.len())
                } else {
                    own = source
                        .read(&format!("tiles/{}_{}.json", tile.0, tile.1))
                        .await?;
                    (own.as_slice(), own.capacity())
                };
                ensure!(
                    raw.len() <= crate::tile_job::physics_budget::METADATA && storage <= available - held,
                    "sign actual adjacent Source metadata bound"
                );
                let metadata = Metadata::prepare_checked(
                    index,
                    tile,
                    raw,
                    available - held - storage,
                    cancel,
                )?;
                pages.push(metadata);
            }
        }
        let bytes = size_of::<Self>()
            + pages.capacity() * size_of::<Metadata>()
            + pages.iter().map(Metadata::retained_bytes).sum::<usize>();
        ensure!(
            bytes <= available && !cancel(),
            "sign complete adjacent owned inputs/cancel"
        );
        let out = Self {
            owner: Arc::downgrade(index),
            home,
            pages,
            unused: false,
            bytes,
        };
        ensure!(
            out.neighborhood().complete(index),
            "sign full Source neighbor membership"
        );
        Ok(out)
    }
    fn neighborhood(&self) -> Neighborhood<'_> {
        let mut n = Neighborhood::new(self.home);
        for p in &self.pages {
            n.insert(Neighbor::metadata(p))
                .expect("unique validated source neighbor slots");
        }
        n
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn topology(
        &self,
        index: &Arc<MapIndex>,
        available: usize,
        parking_used: bool,
    ) -> Result<Topology> {
        ensure!(
            self.owner.strong_count() > 0
                && self.owner.ptr_eq(&Arc::downgrade(index))
                && self.unused == !parking_used,
            "sign same-map/current source parking branch"
        );
        ensure!(
            self.bytes + 4096 <= available,
            "sign actual graph owner prepayment"
        );
        let budget = GraphBudget::new(GraphLimits {
            bytes: available - self.bytes,
            ..Default::default()
        });
        let mut graph = DriveGraph::with_budget(budget);
        let batch = if self.unused {
            graph.add_batch(Vec::new())?
        } else {
            self.neighborhood()
                .add_drive(index, &mut graph, available - self.bytes)?
        };
        Ok(Topology {
            graph,
            batch: Arc::new(batch),
        })
    }
}
