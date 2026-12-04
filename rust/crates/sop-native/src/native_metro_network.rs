//! Cold, graph-budgeted actual Metro network + Footfall owner. No ticket, clock,
//! actor, random draw, physical body or renderer is changed by preparation.
use crate::{assets::Assets, native_footfall};
use anyhow::{Context, Result, ensure};
use sop_core::{
    metro_trip::{Line, Network, Stop, Track},
    network::{GraphBudget, GraphMemory, WalkGraph},
};
use sop_world::{
    MapIndex, asset_hash::sha256, metro_markers::Catalogue, models::metro_ride::PreparedMetroRide,
    timetables,
};
use std::{
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub const JSON_LIMIT: usize = 1024 * 1024;
const PARSE_NODES: usize = 16_384;
const STAGING: usize = 8 * 1024 * 1024;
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
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Metro preparation cancelled"
        );
        ensure!(
            raw.len() <= JSON_LIMIT && sha256(raw) == self.catalogue.source_hash(),
            "Metro source owner/digest"
        );
        let doc = timetables::parse_metro(
            raw,
            timetables::Limits {
                bytes: JSON_LIMIT,
                depth: 32,
                nodes: PARSE_NODES,
                lines: sop_core::metro_trip::MAX_LINES,
            },
        )?;
        let mut lines = Vec::new();
        lines.try_reserve_exact(doc.lines().len())?;
        for (i, raw) in doc.lines().iter().enumerate() {
            let pts = raw
                .get("path")
                .and_then(serde_json::Value::as_array)
                .context("native paid Metro requires actual tracked line")?;
            ensure!(
                pts.len() <= sop_core::metro_trip::MAX_POINTS,
                "Metro track profile bound"
            );
            let mut points = Vec::new();
            points.try_reserve_exact(pts.len())?;
            for p in pts {
                let p = p
                    .as_array()
                    .filter(|p| p.len() == 2)
                    .context("Metro track point")?;
                points.push([
                    p[0].as_f64().context("Metro track x")?,
                    p[1].as_f64().context("Metro track y")?,
                ]);
            }
            let source = raw["stations"].as_array().unwrap();
            let mut stops = Vec::new();
            stops.try_reserve_exact(source.len())?;
            for s in source {
                let p = s["at"].as_array().unwrap();
                stops.push(Stop {
                    name: s["name"].as_str().unwrap().into(),
                    at: [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()],
                    time: s["t"].as_f64().unwrap(),
                    distance: s["d"]
                        .as_f64()
                        .context("native paid Metro requires real station track distances")?,
                });
            }
            let colour = raw["colour"].as_str().context("Metro line colour")?;
            ensure!(
                colour.len() == 7 && colour.starts_with('#'),
                "Metro colour profile"
            );
            lines.push(Line {
                reference: raw["ref"].as_str().unwrap().into(),
                colour: u32::from_str_radix(&colour[1..], 16)?,
                stops,
                track: Track::new(points)?,
                schedule: doc.timetable(i)?,
            });
        }
        let network = Arc::new(Network::prepare(&self.budget, lines)?);
        ensure!(
            network.stations().len() == self.catalogue.stations().len()
                && network
                    .stations()
                    .iter()
                    .zip(self.catalogue.stations())
                    .all(|(a, b)| a.name == b.name),
            "Metro canonical station order owner"
        );
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Metro preparation cancelled"
        );
        let geometry = Arc::new(PreparedMetroRide::prepare(network.clone())?);
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Metro preparation cancelled"
        );
        Ok((network, geometry))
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
