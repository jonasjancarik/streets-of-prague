//! Cold, graph-budgeted actual Metro network + Footfall owner. No ticket, clock,
//! actor, random draw, physical body or renderer is changed by preparation.
use crate::{assets::Assets, native_footfall};
use anyhow::{Context, Result, ensure};
use sop_core::{
    metro_trip::Network,
    network::{GraphBudget, GraphMemory, WalkGraph},
};
use sop_world::{
    MapIndex, metro_markers::Catalogue, models::metro_ride::PreparedMetroRide,
};
use std::{
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub const JSON_LIMIT: usize = sop_world::metro_network::JSON_LIMIT;
const STAGING: usize = sop_world::metro_network::STAGING_BYTES;
pub struct Work {
    epoch: u32,
    catalogue: Arc<Catalogue>,
    foot: Option<native_footfall::Work>,
    ready_footfall: Option<Arc<native_footfall::Prepared>>,
    budget: GraphBudget,
    cancel: Arc<AtomicBool>,
    _stage: GraphMemory,
}
pub struct Finished {
    work: Work,
    foot: Option<native_footfall::Finished>,
    network: Result<(Arc<Network>, Arc<PreparedMetroRide>)>,
}
pub struct Prepared {
    pub catalogue: Arc<Catalogue>,
    pub footfall: Arc<native_footfall::Prepared>,
    pub network: Arc<Network>,
    pub geometry: Arc<PreparedMetroRide>,
    _memory: GraphMemory,
}
impl Work {
    pub fn reserve(catalogue: Arc<Catalogue>, graph: &WalkGraph, epoch: u32) -> Result<Self> {
        Self::reserve_with_footfall(catalogue, graph, epoch, None)
    }
    pub(crate) fn reserve_with_footfall(catalogue: Arc<Catalogue>, graph: &WalkGraph, epoch: u32,
        ready_footfall: Option<Arc<native_footfall::Prepared>>) -> Result<Self> {
        ensure!(ready_footfall.as_ref().is_none_or(|f| f.owns(catalogue.index(), graph)), "Metro shared Footfall owner");
        let stage = graph.budget().reserve_memory(
            STAGING
                .checked_add(catalogue.retained_bytes())
                .context("Metro staging overflow")?,
        )?;
        let foot = if ready_footfall.is_none() {
            Some(native_footfall::Work::reserve(catalogue.index().clone(), graph, epoch)?)
        } else { None };
        let cancel = foot.as_ref().map_or_else(|| Arc::new(AtomicBool::new(false)), native_footfall::Work::cancel_flag);
        Ok(Self {
            epoch,
            catalogue,
            foot, ready_footfall,
            budget: graph.budget().clone(),
            cancel,
            _stage: stage,
        })
    }
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub async fn fetch(mut self, assets: &Assets) -> Result<(Self, Vec<u8>, Vec<u8>, Vec<u8>)> {
        let (meta, png) = if let Some(foot) = self.foot.take() {
            let (foot, meta, png) = foot.fetch(assets).await?;
            self.foot = Some(foot); (meta, png)
        } else { (Vec::new(), Vec::new()) };
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Metro preparation cancelled"
        );
        let raw = assets.read_bounded("metro.json", JSON_LIMIT).await?;
        ensure!(
            raw.len() <= JSON_LIMIT && raw.capacity() <= 2 * JSON_LIMIT + 1024,
            "Metro encoded capacity"
        );
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Metro preparation cancelled"
        );
        Ok((self, meta, png, raw))
    }
    pub fn run(mut self, meta: Vec<u8>, png: Vec<u8>, raw: Vec<u8>) -> Finished {
        let empty_shared_input = self.ready_footfall.is_none() || meta.capacity() == 0 && png.capacity() == 0;
        let foot = self.foot.take().map(|foot| foot.run(meta, png));
        let network = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ensure!(
                raw.capacity() <= 2 * JSON_LIMIT + 1024,
                "Metro encoded capacity"
            );
            ensure!(empty_shared_input, "Metro shared Footfall encoded overlap");
            self.decode(&raw)
        }))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("Metro network worker panicked")));
        Finished {
            work: self,
            foot,
            network,
        }
    }
    fn decode(&self, raw: &[u8]) -> Result<(Arc<Network>, Arc<PreparedMetroRide>)> {
        sop_world::metro_network::decode(&self.catalogue,raw,&self.budget,&||self.cancel.load(Ordering::Acquire))
    }
}
impl Finished {
    pub fn publish(
        self,
        epoch: u32,
        index: &Arc<MapIndex>,
        graph: &WalkGraph,
        catalogue: &Arc<Catalogue>,
    ) -> Result<Arc<Prepared>> {
        ensure!(
            epoch == self.work.epoch
                && Arc::ptr_eq(catalogue, &self.work.catalogue)
                && Arc::ptr_eq(index, catalogue.index())
                && !self.work.cancel.load(Ordering::Acquire),
            "foreign/stale Metro network completion"
        );
        let (network, geometry) = self.network?;
        let footfall = if let Some(field) = self.work.ready_footfall {
            ensure!(field.owns(index, graph), "Metro shared Footfall publication owner"); field
        } else { self.foot.context("Metro Footfall completion absent")?.publish(epoch, index, graph)? };
        let memory = graph.budget().reserve_memory(
            size_of::<Prepared>() + 6 * size_of::<usize>() + catalogue.retained_bytes(),
        )?;
        Ok(Arc::new(Prepared {
            catalogue: catalogue.clone(),
            footfall,
            network,
            geometry,
            _memory: memory,
        }))
    }
}
impl Prepared {
    pub fn owns(
        &self,
        index: &Arc<MapIndex>,
        graph: &WalkGraph,
        catalogue: &Arc<Catalogue>,
    ) -> bool {
        Arc::ptr_eq(catalogue, &self.catalogue) && self.footfall.owns(index, graph)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 6 * size_of::<usize>()
            + self.catalogue.retained_bytes()
            + self.footfall.retained_bytes()
            + self.network.retained_bytes()
            + self.geometry.retained_bytes()
    }
}
