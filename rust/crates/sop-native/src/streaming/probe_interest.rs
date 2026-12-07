//! Six-face Source probe interest through the SAME authenticated Cache publisher.
use super::*;
use std::sync::{Mutex, Weak};
pub(super) const TILES: usize = 18; // Two genuine working/prospective150m cubes.
#[derive(Clone, Copy, Default)]
pub(super) struct Tiles {
    pub rows: [Option<TileId>; TILES],
    pub len: usize,
}
impl Tiles {
    pub fn iter(&self) -> impl Iterator<Item = TileId> + '_ {
        self.rows[..self.len]
            .iter()
            .map(|p| p.expect("filled probe tile prefix"))
    }
    pub fn add(&self, demand: &mut Vec<sop_world::streaming::Demand>) -> Result<()> {
        let mut union = [None; 49];
        let mut len = 0;
        for id in demand
            .iter()
            .filter(|d| d.required || d.cpu_required)
            .map(|d| d.tile)
            .chain(self.iter())
        {
            if union[..len].contains(&Some(id)) {
                continue;
            }
            anyhow::ensure!(
                len < union.len(),
                "complete probe/support render union exceeds49 owners"
            );
            union[len] = Some(id);
            len += 1;
        }
        for tile in self.iter() {
            if let Some(row) = demand.iter_mut().find(|r| r.tile == tile) {
                row.required = true;
                row.gpu_requested = true;
                row.priority = row.priority.min(1900);
            } else {
                anyhow::ensure!(
                    demand.len() < demand.capacity(),
                    "prepaid probe row capacity"
                );
                demand.push(sop_world::streaming::Demand {
                    tile,
                    priority: 1900,
                    required: true,
                    cpu_required: false,
                    gpu_requested: true,
                });
            }
        }
        Ok(())
    }
}
struct Interest {
    epoch: u32,
    map: Weak<MapIndex>,
    point: [f64; 2],
    working: Option<[f64; 2]>,
}
#[derive(Default)]
pub(super) struct State {
    interest: Mutex<Option<Interest>>,
}
pub(super) const CPU_BYTES: usize = std::mem::size_of::<State>()
    + 4 * std::mem::size_of::<Tiles>()
    + 49 * std::mem::size_of::<Option<TileId>>();
impl Streaming {
    /// Prospective admission only; never claims donor preparation or pixels.
    pub fn validate_probe_extent(&self,point:[f64;2],working:Option<[f64;2]>)->Result<()>{
        collect(&self.coverage,&self.index,point,working).map(|_|())
    }
    pub fn configure_probe_interest(
        &mut self,
        epoch: u32,
        point: Option<[f64; 2]>,
        working: Option<[f64; 2]>,
    ) -> Result<()> {
        let index = Arc::clone(&self.index);
        let urgent = {
            let state = self.probe_interest.interest.lock().unwrap();
            match (state.as_ref(), point) {
                (None, None) => false,
                (Some(s), Some(_)) => s.epoch != epoch || !s.map.ptr_eq(&Arc::downgrade(&index)),
                _ => true,
            }
        };
        if self.set_probe_interest(epoch, &index, point, working)? && urgent {
            self.last_demand = None;
        }
        Ok(())
    }
    pub fn set_probe_interest(
        &self,
        epoch: u32,
        map: &Arc<MapIndex>,
        point: Option<[f64; 2]>,
        working: Option<[f64; 2]>,
    ) -> Result<bool> {
        anyhow::ensure!(
            Arc::ptr_eq(map, &self.index)
                && point
                    .into_iter()
                    .chain(working)
                    .flatten()
                    .all(f64::is_finite),
            "probe actual Source map/anchor"
        );
        let mut old = self.probe_interest.interest.lock().unwrap();
        let changed = match (old.as_ref(), point) {
            (None, None) => false,
            (Some(a), Some(p)) => {
                a.epoch != epoch
                    || a.point != p
                    || a.working != working
                    || !a.map.ptr_eq(&Arc::downgrade(map))
            }
            _ => true,
        };
        if changed {
            *old = point.map(|point| Interest {
                epoch,
                map: Arc::downgrade(map),
                point,
                working,
            });
        }
        Ok(changed)
    }
    pub(super) fn probe_tiles(&self) -> Result<Option<Tiles>> {
        let interest = self.probe_interest.interest.lock().unwrap();
        let Some(s) = interest.as_ref() else {
            return Ok(None);
        };
        anyhow::ensure!(
            s.map.ptr_eq(&Arc::downgrade(&self.index)),
            "probe foreign Source map"
        );
        collect(&self.coverage, &self.index, s.point, s.working).map(Some)
    }
    pub fn probe_interest_ready(
        &self,
        epoch: u32,
        point: [f64; 2],
        working: Option<[f64; 2]>,
        renderer: &Renderer,
    ) -> Result<bool> {
        {
            let state = self.probe_interest.interest.lock().unwrap();
            if !state.as_ref().is_some_and(|s| {
                s.epoch == epoch
                    && s.point == point
                    && s.working == working
                    && s.map.ptr_eq(&Arc::downgrade(&self.index))
            }) {
                return Ok(false);
            }
        }
        let Some(tiles) = self.probe_tiles()? else {
            return Ok(false);
        };
        for tile in tiles.iter() {
            let Some(r) = self.cache.resident(tile) else {
                return Ok(false);
            };
            anyhow::ensure!(
                r.readiness != Readiness::Failed,
                "actual requested probe page failed"
            );
            let Some(p) = r.payload.as_ref() else {
                return Ok(false);
            };
            if !self.coarse_image_ready(r.ticket)
                || !renderer.source_tile_drawn(self.upgrades.fallback_ticket(&self.cache,r.ticket).unwrap_or(r.ticket))
            {
                return Ok(false);
            }
            anyhow::ensure!(
                Arc::ptr_eq(&p.world.index, &self.index),
                "probe foreign prepared World"
            );
            anyhow::ensure!(
                self.upgrades.fallback_probe_ready(&self.cache,r.ticket).unwrap_or_else(||p.facade_error.is_none()
                    && p.shell.is_ok()
                    && p.world.source_roof_readiness().is_ready()),
                "probe requested Source building/roof preparation is incomplete"
            );
        }
        Ok(true)
    }
    pub fn probe_interest_status(&self, epoch: u32) -> serde_json::Value {
        let state = self.probe_interest.interest.lock().unwrap();
        let current = state
            .as_ref()
            .is_some_and(|s| s.epoch == epoch && s.map.ptr_eq(&Arc::downgrade(&self.index)));
        let point = state.as_ref().map(|s| s.point);
        let working = state.as_ref().and_then(|s| s.working);
        drop(state);
        let result = self.probe_tiles();
        let (error, tiles) = match result {
            Ok(tiles) => (None, tiles),
            Err(error) => (Some(format!("{error:#}")), None),
        };
        let mut resident = 0;
        let mut ready = 0;
        let mut failed = 0;
        if let Some(tiles) = tiles {
            for id in tiles.iter() {
                if let Some(r) = self.cache.resident(id) {
                    resident += usize::from(r.payload.is_some());
                    ready += usize::from(
                        r.payload.is_some()
                            && matches!(r.readiness, Readiness::Coarse | Readiness::Fine),
                    );
                    failed += usize::from(r.readiness == Readiness::Failed);
                }
            }
        }
        serde_json::json!({"resident":resident,"pages_ready":ready,"failed":failed,"current_owner":current,"epoch":epoch,"point":point,"working":working,"declared_tiles":tiles.map_or(0,|t|t.len),"error":error,"horizontal_half_extent":sop_render::car_probe::FAR,"six_directions":true,"physics_demand_changed":false})
    }
}

pub(super) fn collect(
    coverage: &Coverage,
    index: &MapIndex,
    point: [f64; 2],
    working: Option<[f64; 2]>,
) -> Result<Tiles> {
    let bounds = index.countryside.as_ref().map_or(
        [
            -index.origin[0],
            -index.origin[1],
            index.size[0] - index.origin[0],
            index.size[1] - index.origin[1],
        ],
        |c| c.bounds(),
    );
    let mut out = Tiles::default();
    for point in std::iter::once(point).chain(working) {
        let lo = point.map(|v| v - sop_render::car_probe::FAR);
        let hi = point.map(|v| v + sop_render::car_probe::FAR);
        anyhow::ensure!(
            (0..2).all(|a| lo[a] >= bounds[a] && hi[a] <= bounds[a + 2]),
            "probe cube crosses authenticated Source extent"
        );
        let cell = |v: f64, a: usize| ((v + index.origin[a]) / index.tile).floor();
        let x = [cell(lo[0], 0), cell(hi[0], 0)];
        let y = [cell(lo[1], 1), cell(hi[1], 1)];
        anyhow::ensure!(
            x.into_iter()
                .chain(y)
                .all(|v| v >= f64::from(i32::MIN) && v <= f64::from(i32::MAX))
                && (x[1] - x[0] + 1.) * (y[1] - y[0] + 1.) <= 9.,
            "Source probe actual150m grid bound"
        );
        // A far plane exactly on the authenticated outer boundary belongs to
        // its final declared tile, never to an invented outside-grid donor.
        let limits = index.grid_limits();
        for i in (x[0] as i32).max(limits[0][0])..=(x[1] as i32).min(limits[1][0]) {
            for j in (y[0] as i32).max(limits[0][1])..=(y[1] as i32).min(limits[1][1]) {
                let tile = TileId(i, j);
                anyhow::ensure!(
                    coverage.contains_tile(tile) && index.tile_bounds(tile).is_some(),
                    "probe requested Source tile is undeclared"
                );
                if !out.rows[..out.len].contains(&Some(tile)) {
                    anyhow::ensure!(
                        out.len < TILES,
                        "complete working/prospective probe tile union"
                    );
                    out.rows[out.len] = Some(tile);
                    out.len += 1;
                }
            }
        }
    }
    Ok(out)
}
