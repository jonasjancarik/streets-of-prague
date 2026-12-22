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
        self.index.tile_interior(id).is_some_and(|[x, y]| {
            self.coverage.at([x, y]) == Some(id)
                && !matches!(self.landmark_base_cell_in(id, x, y), BaseCell::Unready)
        })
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
    pub(super) fn landmark_base_cell_in(&self, id: TileId, x: f64, y: f64) -> BaseCell {
        let Some(sources) = self.sources.as_ref() else {
            return BaseCell::Unchanged;
        };
        if !sources.known() {
            return BaseCell::Unready;
        }
        if !sop_world::landmarks::may_receive_patch(id) {
            return BaseCell::Unchanged;
        }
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
    fn landmark_bounds(&self, entry: &sop_world::tile_sources::LandmarkEntry) -> Result<[[f64; 3]; 2]> {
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
        Ok(bounds)
    }

    fn visit_landmarks(
        &self,
        physics: Option<&crate::native_physics_main::State>,
        walker: Option<[f64; 2]>,
        mut visit: impl FnMut(&sop_world::tile_sources::LandmarkEntry, bool) -> Result<()>,
    ) -> Result<()> {
        let Some(sources) = self.sources.as_ref() else { return Ok(()) };
        let mut entries = sources.all_landmark_entries()?.filter(|entry| entry.shared());
        // Keep only this read's scratch. A replacement can change the
        // physical bounds between admission and the camera demand pass.
        loop {
            let mut rows = arrayvec::ArrayVec::<_, 16>::new();
            let mut queries = arrayvec::ArrayVec::<_, 16>::new();
            for entry in entries.by_ref().take(rows.capacity()) {
                let b = self.landmark_bounds(entry)?;
                let valid = b[0][0].is_finite();
                let person = valid && walker.is_some_and(|[x, y]| {
                    x >= b[0][0] - 0.5 && x <= b[1][0] + 0.5
                        && -y >= b[0][2] - 0.5 && -y <= b[1][2] + 0.5
                });
                let query = (valid && !person && physics.is_some()).then(|| {
                    let i = queries.len();
                    queries.push((b, false));
                    i
                });
                rows.push((entry, person, query));
            }
            if rows.is_empty() { return Ok(()); }
            if !queries.is_empty() && let Some(p) = physics {
                ensure!(walker.is_none_or(|v| v.into_iter().all(f64::is_finite)), "invalid landmark walker");
                p.mark_landmark_support(&self.index, &mut queries)?;
            }
            for (entry, person, query) in rows {
                visit(entry, person || query.is_some_and(|i| queries[i].1))?;
            }
        }
    }

    pub(super) fn refresh_landmark_physics(
        &self,
        physics: &mut crate::native_physics_main::State,
        walker: Option<[f64; 2]>,
    ) -> Result<()> {
        let mut homes = [TileId(0, 0); sop_world::landmarks::COUPLED_HOMES];
        let mut count = 0;
        self.visit_landmarks(Some(physics), walker, |entry, supported| {
            if supported {
                let home = entry.home.context("authored actual home")?;
                if !homes[..count].contains(&home) {
                    ensure!(count < homes.len(), "all admitted authored source homes");
                    homes[count] = home;
                    count += 1;
                }
            }
            Ok(())
        })?;
        physics.plan_landmark_sources(&self.index, &homes[..count])
    }

    pub(super) fn add_landmark_source_demands(
        &self,
        demand: &mut Vec<Demand>,
        physics: Option<&crate::native_physics_main::State>,
        walker: Option<[f64; 2]>,
    ) -> Result<()> {
        if self.sources.is_none() { return Ok(()); }
        let add = sop_world::landmarks::source_demand_writer(demand, self.cache.tile_limit());
        self.visit_landmarks(physics, walker, add)
    }
}
