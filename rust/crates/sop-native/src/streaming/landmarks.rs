//! Actual authored GLBs are fetched only while the existing Source-worker
//! permit is alive. Bound encoded IO before allocation, including HTTP bodies.
use crate::profiling::TrackedAssets;
use anyhow::{Context, Result, ensure};
use sop_world::AssetSource;
use sop_world::streaming::Demand;
pub(super) struct Capped<'a>(pub &'a TrackedAssets);
impl AssetSource for Capped<'_> {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        let began = std::time::Instant::now();
        let result = self.0.inner.read_bounded(path, 16 * 1024 * 1024).await;
        self.0.trace.span(
            format!("landmark:{path}"),
            began,
            result.as_ref().ok().map(Vec::len),
        );
        result
    }
}

// Same immutable manifest owner as the pending Source job. All encoded bytes
// still live inside that job's existing worker permit and input accounting.
pub(super) struct DataCapped<'a>{source:&'a TrackedAssets,context:&'a sop_world::tile_sources::TileSources,country:Option<&'a crate::assets::dynamic_country::Scoped<'a>>}
impl<'a> DataCapped<'a>{pub(super) fn new(source:&'a TrackedAssets,context:&'a sop_world::tile_sources::TileSources)->Self{Self{source,context,country:None}}pub(super) fn with_country(mut self,country:Option<&'a crate::assets::dynamic_country::Scoped<'a>>)->Self{self.country=country;self}}
impl AssetSource for DataCapped<'_>{
    async fn read(&self,path:&str)->Result<Vec<u8>>{
        if !sop_world::landmarks::authenticated_data_asset(self.context,path)?{
            if let Some(scope)=self.country{return crate::native_physics_io::CountryCapped{scope,trace:&self.source.trace}.read(path).await;}
            return crate::native_physics_io::Capped(self.source).read(path).await;
        }
        let began=std::time::Instant::now();let result=self.source.inner.read_bounded(path,16*1024*1024).await;
        self.source.trace.span(format!("landmark-data:{path}"),began,result.as_ref().ok().map(Vec::len));result
    }
}

use super::*;
pub(super) enum BaseCell {
    Unchanged,
    Authored(bool),
    Unready,
}
impl Streaming {
    pub(super) fn landmark_tile_ready(&self, id: TileId) -> bool {
        let x = (f64::from(id.0) + 0.5) * self.index.tile - self.index.origin[0];
        let y = (f64::from(id.1) + 0.5) * self.index.tile - self.index.origin[1];
        !matches!(self.landmark_base_cell(x, y), BaseCell::Unready)
    }
    pub(super) fn landmark_neighbor_status(
        &self,
        n: &sop_world::landmarks::NeighborGrid,
    ) -> serde_json::Value {
        let current = self
            .cache
            .resident(n.ticket.tile)
            .filter(|r| matches!(r.readiness, Readiness::Coarse | Readiness::Fine))
            .and_then(|r| r.payload.as_ref().map(|p| (r, p)))
            .filter(|(r, p)| n.current_source(r.ticket, p.source_digest, &p.world));
        serde_json::json!({"prepared_ticket":n.ticket,"current_ticket":current.map(|(r,_)|r.ticket),"source_digest":n.source_digest,"base_grid_digest":n.base_grid_digest,"changed_cells":n.changed_cells(),"current_owner":current.is_some()})
    }
    pub(super) fn landmark_ground_required(&self, id: TileId) -> bool {
        self.landmark_assets.is_some()
            && self.sources.as_ref().is_some_and(|s| {
                s.landmark_entries(id).is_ok_and(|mut rows| {
                    rows.any(|e| {
                        sop_world::landmarks::coupled_neighbor(e).is_some() && e.home != Some(id)
                    })
                })
            })
    }
    pub(super) fn landmark_neighbors_current(&self, home: &PreparedTile) -> bool {
        home.world
            .landmarks
            .replacements
            .iter()
            .flat_map(|m| &m.neighbors)
            .all(|n| {
                self.cache
                    .resident(n.ticket.tile)
                    .filter(|r| matches!(r.readiness, Readiness::Coarse | Readiness::Fine))
                    .and_then(|r| r.payload.as_ref().map(|p| (r, p)))
                    .is_some_and(|(r, p)| n.current_source(r.ticket, p.source_digest, &p.world))
            })
    }
    pub(super) fn landmark_base_cell(&self, x: f64, y: f64) -> BaseCell {
        let Some(id) = self.coverage.at([x, y]) else {
            return BaseCell::Unchanged;
        };
        let Some(sources) = self.sources.as_ref() else {
            return BaseCell::Unchanged;
        };
        let Ok(entries) = sources.landmark_entries(id) else {
            return BaseCell::Unready;
        };
        for entry in entries
            .filter(|e| sop_world::landmarks::coupled_neighbor(e).is_some() && e.home != Some(id))
        {
            let Some(home) = entry.home.and_then(|home| self.cache.resident(home)) else {
                continue;
            };
            let Some(payload) = home.payload.as_ref() else {
                continue;
            };
            let Some(model) = payload
                .world
                .landmarks
                .replacements
                .iter()
                .find(|r| r.model.name.as_ref() == entry.name)
            else {
                continue;
            };
            let Some(patch) = model.neighbors.iter().find(|n| n.ticket.tile == id) else {
                return BaseCell::Unready;
            };
            let Some(donor) = self
                .cache
                .resident(id)
                .filter(|r| r.payload.is_some())
            else {
                return BaseCell::Unready;
            };
            let Some(donor_payload) = donor.payload.as_ref() else {
                return BaseCell::Unready;
            };
            if !patch.current_source(
                donor.ticket,
                donor_payload.source_digest,
                &donor_payload.world,
            ) {
                return BaseCell::Unready;
            }
            if let Some(blocked) = patch.base_at(x, y) {
                return BaseCell::Authored(blocked);
            }
        }
        BaseCell::Unchanged
    }
    fn landmark_supports(
        &self,
        entry: &sop_world::tile_sources::LandmarkEntry,
        physics: Option<&crate::native_physics_main::State>,
        walker: Option<[f64; 2]>,
    ) -> Result<bool> {
        let home = entry.home.context("actual landmark Source home")?;
        let model = self
            .cache
            .resident(home)
            .and_then(|r| r.payload.as_ref())
            .and_then(|p| {
                p.world
                    .landmarks
                    .replacements
                    .iter()
                    .find(|m| m.model.name.as_ref() == entry.name)
            });
        let bounds = model.map_or_else(
            || {
                let mut b = [
                    [f64::INFINITY, -1000., f64::INFINITY],
                    [f64::NEG_INFINITY, 1000., f64::NEG_INFINITY],
                ];
                for p in entry.polygons.iter().flatten().flatten() {
                    b[0][0] = b[0][0].min(p[0]);
                    b[1][0] = b[1][0].max(p[0]);
                    b[0][2] = b[0][2].min(-p[1]);
                    b[1][2] = b[1][2].max(-p[1]);
                }
                b
            },
            |m| m.model.bounds,
        );
        let walker_support = walker.is_some_and(|p| {
            p[0] >= bounds[0][0] - 0.5
                && p[0] <= bounds[1][0] + 0.5
                && -p[1] >= bounds[0][2] - 0.5
                && -p[1] <= bounds[1][2] + 0.5
        });
        Ok(walker_support
            || physics.map_or(Ok(false), |p| {
                p.landmark_supported(&self.index, bounds, walker)
            })?)
    }
    pub(super) fn refresh_landmark_physics(
        &self,
        physics: &mut crate::native_physics_main::State,
        walker: Option<[f64; 2]>,
    ) -> Result<()> {
        let mut homes = [TileId(0, 0); sop_world::landmarks::COUPLED_HOMES];
        let mut count = 0;
        if let Some(sources) = self.sources.as_ref() {
            for entry in sources
                .all_landmark_entries()?
                .filter(|e| sop_world::landmarks::coupled_neighbor(e).is_some())
            {
                if self.landmark_supports(entry, Some(physics), walker)? {
                    let home = entry.home.context("authored actual home")?;
                    ensure!(count < homes.len(), "all admitted authored source homes");
                    homes[count] = home;
                    count += 1;
                }
            }
        }
        physics.plan_landmark_sources(&self.index, &homes[..count])
    }
    pub(super) fn add_landmark_source_demands(
        &self,
        demand: &mut Vec<Demand>,
        physics: Option<&crate::native_physics_main::State>,
        walker: Option<[f64; 2]>,
    ) -> Result<()> {
        let Some(sources) = self.sources.as_ref() else {
            return Ok(());
        };
        // Snapshot only the original view/body interests; newly added source
        // donors must not recursively keep one another resident forever.
        let base = demand
            .iter()
            .map(|d| d.tile)
            .collect::<std::collections::BTreeSet<_>>();
        for entry in sources
            .all_landmark_entries()?
            .filter(|e| sop_world::landmarks::coupled_neighbor(e).is_some())
        {
            let supported = self.landmark_supports(entry, physics, walker)?;
            let viewed = demand.iter().any(|d| base.contains(&d.tile) && entry.tiles.contains(&d.tile) && (d.gpu_requested || d.required));
            let cpu = demand.iter().any(|d| base.contains(&d.tile) && entry.tiles.contains(&d.tile) && (d.cpu_required || d.required));
            if !cpu && !viewed && !supported {
                continue;
            }
            for &tile in &entry.tiles {
                if let Some(row) = demand.iter_mut().find(|d| d.tile == tile) {
                    row.required |= supported;
                    row.cpu_required |= cpu;
                    row.gpu_requested |= viewed;
                    row.priority = row.priority.min(if supported { 0 } else { 100 });
                } else {
                    ensure!(demand.len() < 49, "whole authored Source family residency limit");
                    demand.push(Demand { cpu_required: cpu, gpu_requested: viewed,
                        tile,
                        priority: if supported { 0 } else { 100 },
                        required: supported,
                    });
                }
            }
        }
        Ok(())
    }
}
