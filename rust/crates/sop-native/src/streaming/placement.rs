//! A remote relocation may inspect CPU-only ground without publishing a tile.
//! Only the pending scatter cursor sees these copies. Each owns a cache loan.
use super::*;
use sop_world::{
    streaming::{Preparation, TemporaryCpu},
    tile_job::{SupportWorld, physics_budget::WorkerBudget},
};
use std::sync::atomic::{AtomicBool, Ordering};
type Streets = Result<sop_world::navigation::Input, String>;
type Built = (SupportWorld, Streets);
type Bounds = [[f64; 2]; 2];

pub(crate) struct Finished {
    job: Preparation,
    bounds: Bounds,
    result: Result<Built>,
    permit: Arc<TemporaryCpu>,
    map: Arc<crate::native_physics_main::MapScope>,
}
struct Page {
    ticket: Ticket,
    streets: Streets,
    since: Instant,
    support: SupportWorld,
    _credit: TemporaryCpu,
}
struct Slot {
    id: TileId,
    page: Option<Box<Page>>,
}
#[derive(Default)]
pub(super) struct Trial {
    pub(super) target: Option<Bounds>,
    failed: bool,
    slots: [Option<Slot>; 8],
}
impl Trial {
    pub(super) fn nav(&self, ticket: Ticket) -> Option<(Ticket, &Streets, &World)> {
        let p = self.slot(ticket.tile)?.page.as_ref()?;
        Some((p.ticket, &p.streets, &p.support.world))
    }
    fn slot(&self, id: TileId) -> Option<&Slot> {
        self.slots.iter().flatten().find(|s| s.id == id)
    }
    pub(super) fn ready(&self, id: TileId) -> bool {
        self.slot(id).is_some_and(|s| s.page.is_some())
    }
    pub(super) fn queue(&mut self, id: TileId) -> bool {
        if self.slot(id).is_some() {
            return true;
        }
        let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) else {
            return false;
        };
        *slot = Some(Slot { id, page: None });
        true
    }
}
impl Streaming {
    pub(crate) fn private_search_active(&self) -> bool {
        self.placement.target.is_some()
            && self
                .placement
                .slots
                .iter()
                .flatten()
                .any(|s| s.page.is_some())
    }
    pub(crate) fn set_private_target(&mut self, bounds: Option<Bounds>) {
        if bounds != self.placement.target {
            self.placement.target = bounds;
            self.placement.failed = false;
            for slot in &mut self.placement.slots {
                if slot.as_ref().is_some_and(|s| s.page.is_none()) {
                    *slot = None;
                }
            }
            self.last_demand = None;
        }
    }
    fn fallback_placement(&mut self) {
        self.placement.failed = true;
        self.prune_private(true);
        self.last_demand = None;
    }
    pub(super) fn prune_private(&mut self, clear: bool) {
        if self.placement.slots.iter().all(Option::is_none) {
            return;
        }
        let mut room = self
            .cache
            .tile_limit()
            .saturating_sub(self.cache.residents().count());
        for slot in &mut self.placement.slots {
            let Some(s) = slot else { continue };
            if clear
                || room == 0
                || self.memory.pressure()
                || self.cache.resident(s.id).is_some()
                || s.page
                    .as_ref()
                    .is_some_and(|p| p.since.elapsed() > Duration::from_secs(12))
            {
                if let Some(page) = s.page.take() {
                    self.navigation.retire(page.ticket);
                }
                *slot = None;
                self.last_demand = None;
            } else {
                room -= 1;
            }
        }
    }
    pub(super) fn dispatch_placement(
        &mut self,
        physics: &crate::native_physics_main::State,
        runtime: &tokio::runtime::Runtime,
        proxy: &EventLoopProxy<Event>,
        external: usize,
    ) {
        let Some(bounds) = self.placement.target else {
            return;
        };
        if self.placement.failed
            || !self.physics_jobs.is_empty()
            || self.upgrades.active()
            || self.r1_worker_lent()
            || self.worker_pool.optional_jobs() != 0
        {
            return;
        }
        let Some(id) = self
            .placement
            .slots
            .iter()
            .flatten()
            .find(|s| s.page.is_none())
            .map(|s| s.id)
        else {
            return;
        };
        if self.cache.resident(id).is_some()
            || self.memory.pressure()
            || physics.capture_required(id)
            || self.constructor_source_bounds() != Some(bounds)
            || self.parking_wire_priority().is_some()
        {
            self.fallback_placement();
            return;
        }
        let (Some(map), Some(sources), Some(catalogue)) = (
            self.map_scope.clone(),
            self.sources.clone(),
            self.bin_catalogue.clone(),
        ) else {
            self.fallback_placement();
            return;
        };
        let needed = WorkerBudget::SourceSupport.bytes();
        let Some(mut loan) = self
            .take_r1_worker()
            .or_else(|| self.cache.reserve_temporary_cpu(needed))
        else {
            self.fallback_placement();
            return;
        };
        if loan.shrink_to(needed).is_err() {
            self.fallback_placement();
            return;
        }
        let Some(job) = self.cache.claim_preparation(id, external) else {
            drop(loan);
            self.fallback_placement();
            return;
        };
        let ticket = job.ticket();
        let cancel = Arc::new(AtomicBool::new(false));
        self.physics_jobs.insert(ticket, cancel.clone());
        let index = self.index.clone();
        let source = self.source.clone();
        let proxy = proxy.clone();
        let work = physics.source_ground_work_profile();
        let trees = self.standing_request;
        let roof = self.roof_clutter;
        let permit = Arc::new(loan);
        tracing::debug!(target:"sop_native::scatter",?ticket,?bounds,"private dispatch");
        runtime.spawn(async move {
            let begin = Instant::now();
            let result: Result<Built> = async {
                let input = crate::native_physics_io::Capped(&source);
                let mut bytes = TileBytes::fetch(&input, &index, id)
                    .await?
                    .with_ground_work(work)
                    .with_roof_clutter(roof)
                    .with_standing_request(trees)
                    .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested);
                bytes
                    .fetch_shell(
                        &input,
                        &index,
                        sop_world::building_shell::Request::Requested,
                    )
                    .await;
                bytes
                    .fetch_traffic_signs(&input, &index, &sources, Default::default(), &|| {
                        cancel.load(Ordering::Acquire)
                    })
                    .await?;
                let pins = (permit.clone(), map.clone());
                let (out, _pins) = tokio::task::spawn_blocking(move || {
                    let out = bytes.build_support_with_navigation(
                        index,
                        sources,
                        Some(catalogue),
                        || cancel.load(Ordering::Acquire),
                    );
                    (out, pins)
                })
                .await?;
                out
            }
            .await;
            source.trace.span(
                format!("placement_build_{}_{}", id.0, id.1),
                begin,
                result.as_ref().ok().and_then(|s| s.0.retained_bytes().ok()),
            );
            let _ = proxy.send_event(Event::PrivatePlacement(Box::new(Finished {
                job,
                bounds,
                result,
                permit,
                map,
            })));
        });
    }
    pub(crate) fn finish_placement(
        &mut self,
        done: Finished,
        physics: &crate::native_physics_main::State,
    ) {
        let Finished {
            job,
            bounds,
            result,
            permit,
            map,
        } = done;
        let ticket = job.ticket();
        if !map.uses_cache(&self.cache) || !self.cache.finish_preparation(&job) {
            return;
        }
        let cancelled = self
            .physics_jobs
            .remove(&ticket)
            .is_none_or(|c| c.load(Ordering::Acquire));
        let id = ticket.tile;
        let publish = || -> Result<()> {
            anyhow::ensure!(
                !cancelled
                    && self.placement.target == Some(bounds)
                    && !self.placement.failed
                    && self.constructor_source_bounds() == Some(bounds)
                    && !self.memory.pressure()
                    && self.cache.resident(id).is_none()
                    && !physics.capture_required(id),
                "private demand changed"
            );
            let (support, streets) = result?;
            let nav_bytes = streets
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .retained_bytes();
            #[cfg(feature = "rapier-physics")]
            physics.refresh_private_fences(id, &support)?;
            let mut credit = Arc::try_unwrap(permit)
                .map_err(|_| anyhow::anyhow!("private worker still running"))?;
            let bytes = support
                .retained_bytes()?
                .checked_add(nav_bytes)
                .and_then(|n| n.checked_add(std::mem::size_of::<Page>() + 64))
                .context("private placement size")?;
            credit.shrink_to(bytes)?;
            let slot = self
                .placement
                .slots
                .iter_mut()
                .flatten()
                .find(|s| s.id == id && s.page.is_none())
                .context("old private job")?;
            self.navigation.queue(ticket);
            slot.page = Some(Box::new(Page {
                ticket,
                streets,
                since: Instant::now(),
                support,
                _credit: credit,
            }));
            tracing::debug!(target:"sop_native::scatter",?ticket,bytes,"private placement ready");
            Ok(())
        };
        if let Err(error) = publish() {
            tracing::debug!(target:"sop_native::scatter",?ticket,%error,"private fallback");
            if self.placement.target == Some(bounds) {
                self.fallback_placement();
            }
        }
        self.restore_r1_worker();
    }
    pub(super) fn placement_candidate(
        &self,
        id: TileId,
        bounds: Bounds,
        player: [f64; 2],
        destination: Option<([f64; 2], f64)>,
        physics: Option<&crate::native_physics_main::State>,
    ) -> bool {
        let remote = |point| {
            self.coverage
                .at(point)
                .is_some_and(|t| t.0.abs_diff(id.0).max(t.1.abs_diff(id.1)) > 3)
        };
        #[cfg(feature = "rapier-physics")]
        if let Some(page) = self.placement.slot(id).and_then(|s| s.page.as_ref())
            && !physics.is_some_and(|p| p.refresh_private_fences(id, &page.support).is_ok())
        {
            return false;
        }
        self.placement.target == Some(bounds)
            && !self.placement.failed
            && self.scatter_pending
            && self.signs_requested
            && self.mapped_fences_request == sop_world::mapped_fences::Request::Requested
            && self.source.inner.dynamic_country().is_none()
            && self.cache.resident(id).is_none()
            && self.sources.as_ref().is_some_and(|s| {
                s.landmark_entries(id)
                    .is_ok_and(|mut it| it.next().is_none())
            })
            && !self.memory.pressure()
            && self.parking_wire_priority().is_none()
            && physics.is_some_and(|p| p.requested() && !p.capture_required(id))
            && remote(player)
            && destination.is_none_or(|(p, _)| remote(p))
    }
}

pub(crate) struct Search<'a>(pub &'a Streaming);
impl Search<'_> {
    fn private(&self, id: TileId) -> Option<&World> {
        let stream = self.0;
        if stream.cache.resident(id).is_some() {
            return None;
        }
        Some(&self.0.placement.slot(id)?.page.as_ref()?.support.world)
    }
    pub fn ready_for(&self, bounds: Bounds) -> bool {
        let s = self.0;
        s.placement.target == Some(bounds)
            && s.coverage.source_support(bounds).is_ok_and(|mut ids| {
                ids.all(|id| {
                    self.private(id).is_some()
                        || (s.cache.resident(id).is_some_and(|r| r.payload.is_some())
                            && s.landmark_tile_ready(id))
                })
            })
    }
}
// Only NativeEnvironment's placement queries may consult private data.
// All support tracking, pictures and body admission use the original Ground.
impl Ground for Search<'_> {
    fn height(&self, x: f64, y: f64) -> f64 {
        self.0.height(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.0.solid(x, y)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        self.0.ready(x, y)
    }
    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        let Some(id) = self.0.coverage.at([x, y]) else {
            return self.0.placement_cell(x, y);
        };
        let Some(w) = self.private(id) else {
            return self.0.placement_cell(x, y);
        };
        Some(w.crowd_grid_at(x, y, self.0.street_furniture(id, w, x, y)))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        if let Some(w) = self.0.coverage.at([x, y]).and_then(|id| self.private(id)) {
            return w.road_at(x, y);
        }
        self.0.road_at(x, y)
    }
    fn crowd_fence(
        &self,
        x: f64,
        y: f64,
        r: f64,
        up: f64,
        include: &dyn Fn(i32, i32) -> bool,
    ) -> Result<bool, sop_core::network::NetworkError> {
        if self.0.crowd_fence(x, y, r, up, include)? {
            return Ok(true);
        }
        for slot in self.0.placement.slots.iter().flatten() {
            if let Some(w) = self.private(slot.id)
                && w.crowd_fence(x, y, r, up, include)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
