//! Opt-in Source streaming owner. An exported cold job owns its loan and fetch
//! cancellation; no WebGame borrow survives its IO or CPU preparation.
use anyhow::{Context, Result, ensure};
use sop_core::play::{Game, Ground};
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Coverage, Demand, Readiness, TemporaryCpu, Ticket},
    tile_job::{PreparedTile, TileBytes},
    tile_sources::TileSources,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen::{JsCast, prelude::*};
pub(crate) const COLD: usize = 384 * 1024 * 1024;
pub(crate) const FRAME: usize = 4 * 1024 * 1024;
const CPU: usize = 768 * 1024 * 1024;
const GPU: usize = 512 * 1024 * 1024;
const METADATA: usize = 256 * 1024;
struct Cancel {
    flag: Arc<AtomicBool>,
    controller: JsValue,
}
impl Cancel {
    fn stop(&self) {
        self.flag.store(true, Ordering::Release);
        if let Ok(abort) = js_sys::Reflect::get(&self.controller, &JsValue::from_str("abort"))
            && let Some(abort) = abort.dyn_ref::<js_sys::Function>()
        {
            let _ = abort.call0(&self.controller);
        }
    }
}
struct Data {
    base: crate::browser::FetchAssets,
    signal: Option<JsValue>,
}
impl Data {
    fn limit(path: &str) -> usize {
        if matches!(path, "index.json" | "landmarks.json") {
            4 * 1024 * 1024
        } else if path.starts_with("tiles/") && path.ends_with(".json") {
            512 * 1024
        } else {
            2 * 1024 * 1024
        }
    }
}
impl AssetSource for Data {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        self.base
            .read_limited(path, self.signal.as_ref(), Self::limit(path), false)
            .await?
            .context("required Source tile absent")
    }
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.base
            .read_limited(path, self.signal.as_ref(), Self::limit(path), true)
            .await
    }
}
#[wasm_bindgen]
pub struct SourceJob {
    ticket: Ticket,
    index: Arc<MapIndex>,
    sources: Arc<TileSources>,
    scene: Weak<()>,
    flag: Arc<AtomicBool>,
    data: Data,
    permit: TemporaryCpu,
    materials:bool,
}
#[wasm_bindgen]
pub struct SourceResult {
    ticket: Ticket,
    scene: Weak<()>,
    permit: TemporaryCpu,
    result: Result<(PreparedTile, usize)>,
}
#[wasm_bindgen]
impl SourceJob {
    pub async fn run(self) -> SourceResult {
        let Self {
            ticket,
            index,
            sources,
            scene,
            flag,
            data,
            permit,
            materials,
        } = self;
        let cancelled = || flag.load(Ordering::Acquire) || scene.strong_count() == 0;
        let result = async {
            ensure!(!cancelled(), "Source job cancelled");
            let mut bytes = TileBytes::fetch(&data, &index, ticket.tile).await?;
            if materials {bytes.fetch_shell(&data,&index,sop_world::building_shell::Request::Requested).await;}
            ensure!(!cancelled(), "Source job cancelled");
            let tile = bytes
                .with_source_ground()
                .with_worker_budget(sop_world::tile_job::physics_budget::WorkerBudget::Maximum)
                .build_with_sources_and_coverage_and_bins(
                    index,
                    Some(sources),
                    &[],
                    None,
                    cancelled,
                )?;
            ensure!(!cancelled(), "Source job cancelled");
            if materials {check_shell(&tile,&tile.world.index)?;}
            let bytes = tile
                .cpu_budget_bytes
                .checked_add(sop_render::Renderer::streamed_page_cpu_bytes(&tile)?)
                .context("Source retained page accounting")?;
            Ok((tile, bytes))
        }
        .await;
        SourceResult {
            ticket,
            scene,
            permit,
            result,
        }
    }
}
fn check_shell(tile:&PreparedTile,index:&Arc<MapIndex>)->Result<()>{
    let receipt=tile.shell.as_ref().map_err(|e|anyhow::anyhow!("Source material Shell: {e}"))?.as_ref().context("requested Source Shell producer absent")?;ensure!(receipt.owns(index),"Source material Shell owner");Ok(())
}
struct MaterialHold {pub pixels:Arc<sop_render::source_material_assets::Prepared>,_permit:TemporaryCpu}
struct Upload {
    ticket: Ticket,
    normal: usize,
    facades: usize,
}
pub(crate) struct State {
    pub cache: Cache<PreparedTile>,
    pub index: Arc<MapIndex>,
    pub coverage: Coverage,
    sources: Arc<TileSources>,
    scene: Arc<()>,
    base: String,
    active: Option<(Ticket, Cancel)>,
    upload: Option<Upload>,
    _retained: TemporaryCpu,
    pub actor_gpu: usize,
    pub holds: u64,
    restore_target: Option<[f64; 2]>,
    restore_parked: Option<[f64; 2]>,
    materials_requested:bool,
    material:Option<MaterialHold>,
    pub material_gpu_charge:usize,
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some((_, c)) = &self.active {
            c.stop();
        }
    }
}
impl State {
    pub async fn load(
        base: String,
        assets: &impl AssetSource,
        materials:bool,
        foreground:sop_app::mvp::ForegroundRequest,
    ) -> Result<(Self, sop_app::mvp::Mvp)> {
        ensure!(base.len()<=2048,"Source data URL exceeds bounded host metadata");
        let mut cache = Cache::new(Budget {
            tiles: 9,
            jobs: 1,
            cpu_bytes: CPU,
            gpu_bytes: GPU,
        })?;
        let cold = cache
            .reserve_temporary_cpu(COLD)
            .context("Source initial cold credit")?;
        let data = Data {
            base: crate::browser::FetchAssets(base.clone()),
            signal: None,
        };
        let index = Arc::new(MapIndex::decode(&data.read("index.json").await?)?);
        ensure!(
            index.area == "ujezd",
            "Source browser foundation requires actual Ujezd data"
        );
        let coverage = Coverage::new(&index);
        let id = coverage
            .at([2.7, -184.])
            .context("actual initial Source home")?;
        let sources = Arc::new(TileSources::fetch(&data).await?);
        cache.reconcile([Demand {
            tile: id,
            priority: 0,
            required: true,
        }])?;
        let ticket = cache.requests()[0];
        let mut tile_bytes=TileBytes::fetch(&data,&index,id).await?.with_source_ground().with_worker_budget(sop_world::tile_job::physics_budget::WorkerBudget::Maximum);
        if materials{tile_bytes.fetch_shell(&data,&index,sop_world::building_shell::Request::Requested).await;}
        let tile=tile_bytes.build_with_sources(index.clone(),Some(sources.clone()))?;
        if materials{check_shell(&tile,&index)?;}
        let (mvp, tile) = sop_app::mvp::finish_prepared_home_with_foreground(assets, tile,foreground).await?;
        let (foreground_cpu, portable_gpu) =
            sop_render::Renderer::portable_foreground_residency(&mvp.avatar, &mvp.car)?;
        let actor_gpu=portable_gpu+crate::detailed::gpu_bytes(&mvp)?;
        // Actual actor buffers/textures plus their initial Queue copies, prepaid
        // separately from pages inside this same World-tile GPU admission.
        ensure!(actor_gpu * 2 < GPU, "Source actor GPU allowance");
        let retained = index.retained_bytes()?
            + coverage.retained_bytes_bound()
            + sources.retained_bytes()
            + mvp.avatar.retained_bytes()
            + mvp.car.retained_bytes()
            + mvp.avatar.evaluator().retained_bytes()
            + mvp.car.evaluator().retained_bytes()
            + mvp
                .traffic_bodies
                .as_ref()
                .map_or(0, |t| t.retained_bytes())
            + mvp
                .tunnel_finishes
                .as_ref()
                .map_or(0, |a| a.iter().map(Vec::capacity).sum())
            + foreground_cpu
            + crate::detailed::cpu_bytes(&mvp)
            + METADATA;
        let shared = cache
            .reserve_temporary_cpu(retained)
            .context("Source shared/model retained credit")?;
        let bytes = tile
            .cpu_budget_bytes
            .checked_add(sop_render::Renderer::streamed_page_cpu_bytes(&tile)?)
            .context("Source retained page accounting")?;
        ensure!(
            cache.finish_prepared(ticket, Ok((tile, bytes)), cold),
            "Source initial ticket publication"
        );
        ensure!(
            cache
                .resident(id)
                .is_some_and(|r| r.readiness == Readiness::Collision),
            "Source initial CPU admission"
        );
        Ok((
            Self {
                cache,
                index,
                coverage,
                sources,
                scene: Arc::new(()),
                base,
                active: None,
                upload: None,
                _retained: shared,
                actor_gpu,
                holds: 0,
                restore_target: None,
                restore_parked: None,
                materials_requested:materials,material:None,material_gpu_charge:0,
            },
            mvp,
        ))
    }
    pub async fn load_materials(&mut self,assets:&impl AssetSource,tunnels:&[Vec<u8>;2])->Result<()> {
        ensure!(self.materials_requested&&self.material.is_none(),"Source materials request/owner");
        ensure!(sop_render::source_material_assets::Prepared::cold_bound()<COLD,"Source material cold child envelope");
        sop_render::source_material_assets::Prepared::validate_tunnels(tunnels)?;
        let cold=self.cache.reserve_temporary_cpu(COLD).context("Source material decode cold credit")?;
        let pixels=Arc::new(sop_render::source_material_assets::Prepared::fetch(assets,4096).await?);
        let permit=self.cache.reserve_temporary_cpu(pixels.retained_bytes()+sop_render::source_material_assets::META_CPU_BYTES).context("Source material retained CPU credit")?;
        self.material=Some(MaterialHold{pixels,_permit:permit});drop(cold);Ok(())
    }
    pub fn materials(&self)->Option<Arc<sop_render::source_material_assets::Prepared>>{self.material.as_ref().map(|m|m.pixels.clone())}
    pub fn actor_preparation_credit(&self)->Result<TemporaryCpu>{
        self.cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES)
            .context("Source detailed GPU preparation CPU credit")
    }
    pub fn begin_material_gpu(&mut self,target_bytes:usize)->Result<TemporaryCpu>{
        let charge=usize::try_from(sop_render::source_material_assets::Prepared::gpu_bound()+sop_render::source_material_assets::Prepared::upload_overlap_bound())?.checked_add(target_bytes).context("Source material GPU charge overflow")?;
        ensure!(self.cache.counts().gpu_bytes+self.actor_gpu*2+charge<=GPU,"Source whole material/target GPU cold admission");
        let permit=self.cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES).context("Source GPU preparation CPU credit")?;
        self.material_gpu_charge=charge;Ok(permit)
    }
    pub fn material_ready(&mut self,target_bytes:usize){self.material_gpu_charge=sop_render::source_material_assets::Prepared::gpu_bound()as usize+target_bytes;}
    pub fn begin_target(&mut self,new_bytes:usize)->Result<usize>{
        ensure!(self.cache.counts().gpu_bytes+self.actor_gpu*2+self.material_gpu_charge+new_bytes<=GPU,"Source HDR target old/current overlap budget");
        let prior=self.material_gpu_charge;self.material_gpu_charge+=new_bytes;Ok(prior)
    }
    pub fn target_failed(&mut self,prior:usize){self.material_gpu_charge=prior;}
    pub fn ground(&self) -> sop_world::cache_ground::CacheGround<'_> {
        sop_world::cache_ground::CacheGround {
            cache: &self.cache,
            index: &self.index,
            coverage: &self.coverage,
        }
    }
    pub fn plan(
        &mut self,
        game: &Game,
        eye: Option<[f64; 2]>,
        renderer: &mut sop_render::Renderer,
    ) -> Result<()> {
        let mut demand = Vec::with_capacity(32);
        for (x, y, vx, vy) in [
            (game.walker.x, game.walker.y, 0., 0.),
            (game.car.x, game.car.y, game.car.vx, game.car.vy),
        ] {
            // Genuine current and swept support neighbourhood, including the
            // parked car after exiting. No source body or fake clear tile.
            for p in [[x, y], [x + vx, y + vy]] {
                for dx in [-8., 0., 8.] {
                    for dy in [-8., 0., 8.] {
                        if let Some(tile) = self.coverage.at([p[0] + dx, p[1] + dy]) {
                            demand.push(Demand {
                                tile,
                                priority: 0,
                                required: true,
                            });
                        }
                    }
                }
            }
        }
        for p in [self.restore_target, self.restore_parked]
            .into_iter()
            .flatten()
        {
            for dx in [-8., 0., 8.] {
                for dy in [-8., 0., 8.] {
                    if let Some(tile) = self.coverage.at([p[0] + dx, p[1] + dy]) {
                        demand.push(Demand {
                            tile,
                            priority: 0,
                            required: true,
                        });
                    }
                }
            }
        }
        let p = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        // View interest is optional and cannot displace genuine support.
        for mut d in self.coverage.demand(p, eye.unwrap_or(p), p, 1)? {
            d.required = false;
            d.priority += 100;
            demand.push(d);
        }
        let retired = self.cache.reconcile(demand)?;
        for t in retired {
            renderer.retire_tile(t);
            if self.upload.as_ref().is_some_and(|u| u.ticket == t) {
                self.upload = None;
            }
            if let Some((ticket, c)) = &self.active
                && *ticket == t
            {
                c.stop();
            }
        }
        Ok(())
    }
    pub fn job(&mut self) -> Result<Option<SourceJob>> {
        if self.active.is_some() {
            return Ok(None);
        }
        let window = web_sys::window().context("Source browser window")?;
        let constructor = js_sys::Reflect::get(&window, &JsValue::from_str("AbortController"))
            .map_err(|e| anyhow::anyhow!("Source AbortController: {e:?}"))?;
        let controller = js_sys::Reflect::construct(
            &constructor.unchecked_into::<js_sys::Function>(),
            &js_sys::Array::new(),
        )
        .map_err(|e| anyhow::anyhow!("Source AbortController: {e:?}"))?;
        let signal = js_sys::Reflect::get(&controller, &JsValue::from_str("signal"))
            .map_err(|e| anyhow::anyhow!("Source abort signal: {e:?}"))?;
        let mut permit = None;
        let tickets = self.cache.requests_admitted(0, |cache, _| {
            permit = cache.reserve_temporary_cpu(COLD);
            permit.is_some()
        });
        let Some(ticket) = tickets.first().copied() else {
            return Ok(None);
        };
        let flag = Arc::new(AtomicBool::new(false));
        let data = Data {
            base: crate::browser::FetchAssets(self.base.clone()),
            signal: Some(signal),
        };
        self.active = Some((
            ticket,
            Cancel {
                flag: flag.clone(),
                controller,
            },
        ));
        Ok(Some(SourceJob {
            ticket,
            index: self.index.clone(),
            sources: self.sources.clone(),
            scene: Arc::downgrade(&self.scene),
            flag,
            data,
            permit: permit.context("Source admitted loan")?,
            materials:self.materials_requested,
        }))
    }
    pub fn finish(&mut self, r: SourceResult) -> Result<()> {
        ensure!(
            r.scene.ptr_eq(&Arc::downgrade(&self.scene)),
            "foreign Source scene result"
        );
        ensure!(
            self.active.as_ref().is_some_and(|(t, _)| *t == r.ticket),
            "foreign Source worker ticket"
        );
        self.cache.finish_prepared(r.ticket, r.result, r.permit);
        self.active = None;
        Ok(())
    }
    pub fn cancel(&mut self) {
        if let Some((_, c)) = &self.active {
            c.stop();
        }
    }
    pub fn upload(&mut self, renderer: &mut sop_render::Renderer) -> Result<()> {
        if self.upload.is_none() {
            let Some(r) = self
                .cache
                .residents()
                .find(|r| r.readiness == Readiness::Collision)
            else {
                return Ok(());
            };
            let ticket = r.ticket;
            let p = r.payload.as_ref().context("Source collision payload")?;
            let bytes = p.chunks.iter().map(|c| c.bytes()).sum::<usize>()
                + p.facade_chunks.iter().map(|c| c.bytes()).sum::<usize>();
            let used = self.cache.counts().gpu_bytes;
            if bytes * 2 > GPU.saturating_sub(used + self.actor_gpu * 2 + self.material_gpu_charge)
                || !self.cache.reserve_upload(ticket, bytes * 2)
            {
                return Ok(());
            }
            self.upload = Some(Upload {
                ticket,
                normal: 0,
                facades: 0,
            });
        }
        let u = self.upload.as_mut().unwrap();
        let p = self
            .cache
            .resident(u.ticket.tile)
            .filter(|r| r.ticket == u.ticket)
            .and_then(|r| r.payload.as_ref())
            .context("Source current upload owner")?;
        let mut debit = 0;
        while let Some(c) = p.chunks.get(u.normal) {
            ensure!(c.bytes() <= FRAME, "Source chunk exceeds frame debit");
            if debit + c.bytes() > FRAME {
                return Ok(());
            }
            renderer.upload_chunk(u.ticket, c)?;
            debit += c.bytes();
            u.normal += 1;
        }
        while let Some(c) = p.facade_chunks.get(u.facades) {
            ensure!(
                c.bytes() <= FRAME,
                "Source facade chunk exceeds frame debit"
            );
            if debit + c.bytes() > FRAME {
                return Ok(());
            }
            renderer.upload_facade_chunk(u.ticket, c)?;
            debit += c.bytes();
            u.facades += 1;
        }
        renderer.commit_tile_with_facades(u.ticket, u.normal, u.facades)?;
        let bytes = p.chunks.iter().map(|c| c.bytes()).sum::<usize>()
            + p.facade_chunks.iter().map(|c| c.bytes()).sum::<usize>();
        ensure!(
            self.cache.coarse_ready(u.ticket, bytes),
            "Source atomic page publication"
        );
        self.upload = None;
        Ok(())
    }
    pub fn restore_request(&mut self, raw: &str) -> Result<()> {
        let data = match sop_app::persistence::check(raw, &self.index.area) {
            sop_app::persistence::Check::Ok(data) => data,
            _ => anyhow::bail!("invalid/foreign Source save; original retained"),
        };
        let plan = sop_app::persistence::live::prepare_restore(&data, &self.index)?;
        ensure!(
            self.coverage.at(plan.target).is_some(),
            "saved position outside indexed Source map"
        );
        self.restore_parked = if plan.car.is_none() {
            let car = Game::default().car;
            Some([car.x, car.y])
        } else {
            None
        };
        self.restore_target = Some(plan.target);
        Ok(())
    }
    pub fn restore_ready(&self) -> bool {
        self.restore_target.is_some()
            && [self.restore_target, self.restore_parked]
                .into_iter()
                .flatten()
                .all(|p| {
                    self.ground()
                        .ready_region([[p[0] - 8., p[1] - 8.], [p[0] + 8., p[1] + 8.]])
                })
    }
    pub fn restore_cancel(&mut self) {
        self.restore_target = None;
        self.restore_parked = None;
    }
    pub fn reset_render(&mut self) {
        self.upload = None;
        self.cache.reset_render();
    }
    pub async fn restore_pages(&mut self, renderer: &mut sop_render::Renderer) -> Result<()> {
        while self
            .cache
            .residents()
            .any(|r| r.readiness == Readiness::Collision)
        {
            // collision_ready includes Coarse/Fine payloads too. Only the
            // exact Collision stage is unfinished GPU publication work.
            let before = self.cache.residents().filter(|r|r.readiness==Readiness::Collision).count();
            self.upload(renderer)?;
            ensure!(
                self.upload.is_some() || self.cache.residents().filter(|r|r.readiness==Readiness::Collision).count() < before,
                "Source GPU admission refused during recovery"
            );
            yield_browser().await?;
        }
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_ground_streaming","counts":self.cache.counts(),"cold_bytes":COLD,"shared_cpu_bytes":self._retained.bytes(),"actor_gpu_bytes":self.actor_gpu,"materials_requested":self.materials_requested,"material_gpu_charge":self.material_gpu_charge,"material_cpu_bytes":self.material.as_ref().map_or(0,|m|m._permit.bytes()),"page_upload_pending":self.upload.is_some(),"holds":self.holds,"resident_tickets":self.cache.residents().map(|r|serde_json::json!({"ticket":r.ticket,"readiness":r.readiness,"error":r.error})).collect::<Vec<_>>(),"remaining_native_parity":true})
    }
}

/// Sized borrowed union: Core's ordinary Game APIs remain shared and unchanged.
pub(crate) enum View<'a> {
    Legacy(&'a sop_world::bounded::World),
    Source(sop_world::cache_ground::CacheGround<'a>),
}
impl<'a> View<'a> {
    pub fn new(source: Option<&'a State>, mvp: &'a sop_app::mvp::Mvp) -> Self {
        source.map_or(Self::Legacy(&mvp.world), |s| Self::Source(s.ground()))
    }
}
macro_rules! delegate {($self:ident,$method:ident($($arg:expr),*))=>{match $self {Self::Legacy(w)=>w.$method($($arg),*),Self::Source(w)=>w.$method($($arg),*)}}}
impl Ground for View<'_> {
    fn ready_region(&self, b: [[f64; 2]; 2]) -> bool {
        delegate!(self, ready_region(b))
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        delegate!(self, ready(x, y))
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        delegate!(self, height(x, y))
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        delegate!(self, solid(x, y))
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        delegate!(self, road_at(x, y))
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        delegate!(self, terrain_height(x, y))
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        delegate!(self, water_at(x, y))
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        delegate!(self, water_height(x, y))
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        delegate!(self, rooftop_at(x, y))
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        delegate!(self, level_height(x, y, l))
    }
    fn raw_level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        delegate!(self, raw_level_height(x, y, l))
    }
    fn each_level(&self, x: f64, y: f64, v: &mut dyn FnMut(i32, f64)) {
        delegate!(self, each_level(x, y, v))
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        delegate!(self, has_levels(x, y))
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        delegate!(self, base_cell(x, y))
    }
    fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
        delegate!(self, cell_at(x, y, l, z))
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        delegate!(self, revision(x, y))
    }
}

/// Cooperative boundary between complete upload batches; never a simulation clock.
pub(crate) async fn yield_browser() -> Result<()> {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
        }
    });
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|e| anyhow::anyhow!("Source cooperative yield: {e:?}"))?;
    Ok(())
}
