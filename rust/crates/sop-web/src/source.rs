//! Opt-in Source streaming owner. An exported cold job owns its loan and fetch
//! cancellation; no WebGame borrow survives its IO or CPU preparation.
use anyhow::{Context, Result, ensure};
use sop_core::play::{Game, Ground};
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Coverage, Demand, Readiness, TemporaryCpu, Ticket, TileId},
    tile_job::{PreparedTile, TileBytes, physics_budget::WorkerBudget},
    tile_sources::TileSources,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen::{JsCast, prelude::*};
/// Material decode's cold child envelope (`load_materials`), unchanged.
pub(crate) const COLD: usize = 384 * 1024 * 1024;
/// The Source tile worker recipe. This browser never fetches the offline facade
/// cache, so it holds World's existing qualified no-facade recipe (capture
/// 336MiB + Source pavement scratch 32MiB), exactly as native's
/// `WorkerBudget::for_facade_cache(false)`. World's checked profile refuses any
/// facade buffer under it, and every phase is checked against this same loan.
pub(crate) const RECIPE: WorkerBudget = WorkerBudget::for_facade_cache(false);
/// The loan each seed/build job holds: exactly the recipe it builds with.
pub(crate) const JOB: usize = RECIPE.bytes();
const _: () = assert!(JOB == 368 * 1024 * 1024 && JOB < COLD);
pub(crate) const FRAME: usize = 4 * 1024 * 1024;
/// Ground relief/sky-view atlas slots: the 9 resident pages and one spare.
pub(crate) const RELIEF_CAPACITY: u32 = 10;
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
mod job;
pub use job::{SourceJob,SourceResult};
use job::{Work,Finished};
fn check_shell(tile:&PreparedTile,index:&Arc<MapIndex>)->Result<()>{
    let receipt=tile.shell.as_ref().map_err(|e|anyhow::anyhow!("Source material Shell: {e}"))?.as_ref().context("requested Source Shell producer absent")?;ensure!(receipt.owns(index),"Source material Shell owner");Ok(())
}
/// Every mandatory Source producer this profile requested, before a packet is
/// admitted (and so before its page can be shown): the Shell and ground
/// relief/sky view with materials, the actual physics IR with physics. A
/// failure is the tile's explicit failure receipt, never a page without it.
fn check_required(tile:&PreparedTile,index:&Arc<MapIndex>,materials:bool,physics:bool)->Result<()>{
    if materials{
        check_shell(tile,index)?;
        let relief=tile.ground_relief.as_ref().map_err(|e|anyhow::anyhow!("Source ground relief/sky view: {e}"))?.as_ref().context("requested Source ground relief absent")?;
        let m=&tile.world.tiles.first().context("Source relief World tile")?.metadata;
        ensure!(relief.tile==TileId(m.i,m.j),"Source ground relief belongs to another tile");
    }
    if physics{
        tile.physics.as_ref().map_err(|e|anyhow::anyhow!("Source physics IR: {e}"))?.as_ref().context("requested Source physics IR absent")?;
    }
    Ok(())
}
/// The page's relief: mandatory whenever this profile requested materials,
/// whose preparation creates the atlas before any page. Ok(None) = no materials.
fn page_relief(materials:bool,p:&PreparedTile,renderer:&sop_render::Renderer)->Result<Option<Arc<sop_world::ground_relief::Prepared>>>{
    if !materials{return Ok(None);}
    ensure!(renderer.ground_relief_ready(),"Source page before its ground relief atlas");
    let relief=p.ground_relief.as_ref().map_err(|e|anyhow::anyhow!("Source page ground relief: {e}"))?.as_ref().context("Source page ground relief absent")?;
    Ok(Some(relief.clone()))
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
    _retained: Arc<TemporaryCpu>,
    pub physics:Option<crate::rapier::State>,
    cold_wait:bool,
    pub actor_gpu: usize,
    pub holds: u64,
    restore_target: Option<[f64; 2]>,
    restore_parked: Option<[f64; 2]>,
    materials_requested:bool,
    material:Option<MaterialHold>,
    pub material_gpu_charge:usize,
    /// The Source material profile's relief/sky-view atlas (renderer-owned).
    relief_gpu:usize,
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some((_, c)) = &self.active { c.stop(); }
        // Scene owns real World Arcs; withdraw those before Cache charges drop.
        self.physics.take();
    }
}
impl State {
    pub async fn load(
        base: String,
        assets: &impl AssetSource,
        materials:bool,
        foreground:sop_app::mvp::ForegroundRequest,
        physics_requested:bool,
    ) -> Result<(Self, sop_app::mvp::Mvp)> {
        ensure!(base.len()<=2048,"Source data URL exceeds bounded host metadata");
        let mut cache = Cache::new(Budget {
            tiles: 9,
            jobs: 1,
            cpu_bytes: CPU,
            gpu_bytes: GPU,
        })?;
        let cold = cache
            .reserve_temporary_cpu(JOB)
            .context("Source initial worker-recipe credit")?;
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
        let mut physics=if physics_requested{Some(crate::rapier::State::new(&cache,index.clone(),1)?)}else{None};
        cache.reconcile([Demand {
            tile: id,
            priority: 0,
            required: true,
        }])?;
        let ticket = cache.requests()[0];
        let mut tile_bytes=TileBytes::fetch(&data,&index,id).await?.with_source_ground().with_worker_budget(RECIPE);
        if materials{tile_bytes.fetch_shell(&data,&index,sop_world::building_shell::Request::Requested).await;}
        // The same Source ground relief/sky view as native, after the shell.
        if materials{tile_bytes=tile_bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);tile_bytes.fetch_ground_relief(&data,&index).await;}
        let relief_gpu=if materials{usize::try_from(sop_render::ground_relief::gpu_bytes(RELIEF_CAPACITY,index.tile)?)?}else{0};
        let tile=tile_bytes.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,physics_requested,||false)?;
        check_required(&tile,&index,materials,physics_requested)?;
        let (mvp, tile) = sop_app::mvp::finish_prepared_home_with_foreground(assets, tile,foreground).await?;
        let (foreground_cpu, portable_gpu) =
            sop_render::Renderer::portable_foreground_residency(&mvp.avatar, &mvp.car)?;
        let actor_gpu=portable_gpu+crate::detailed::gpu_bytes(&mvp)?
            +if materials{0}else{sop_render::source_material_assets::TUNNEL_GPU_BYTES as usize};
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
            // The renderer's relief/sky-view directory, slot records and
            // uniform image (the atlas itself is in the material GPU charge).
            + if materials { sop_render::ground_relief::CPU_ALLOWANCE_BYTES } else { 0 }
            + METADATA;
        let shared = cache
            .reserve_temporary_cpu(retained)
            .context("Source shared/model retained credit")?;
        let bytes = tile
            .cpu_budget_bytes
            .checked_add(sop_render::Renderer::streamed_page_cpu_bytes(&tile)?)
            .context("Source retained page accounting")?;
        ensure!(bytes<=cold.bytes(),"Source initial packet exceeds cold credit");
        if let Some(state)=physics.as_mut(){
            let cooked=crate::rapier::cook(&tile,||false)?;
            state.scene.expect(state.epoch,ticket).map_err(|e|anyhow::anyhow!("Source initial Scene ticket: {e:?}"))?;
            let token=state.scene.prepare_install(state.epoch,ticket,cooked).map_err(|e|anyhow::anyhow!("Source initial Scene admission: {e:?}"))?;
            cache.finish_prepared_then(ticket,Ok((tile,bytes)),cold,|admitted|{if admitted{token.publish();}else{drop(token);}});
        }else{cache.finish_prepared(ticket,Ok((tile,bytes)),cold);}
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
                _retained: Arc::new(shared),
                physics,cold_wait:false,
                actor_gpu,
                holds: 0,
                restore_target: None,
                restore_parked: None,
                materials_requested:materials,material:None,material_gpu_charge:0,relief_gpu,
            },
            mvp,
        ))
    }
    pub async fn load_materials(&mut self,assets:&impl AssetSource,tunnels:&[Vec<u8>;2])->Result<()> {
        ensure!(self.materials_requested&&self.material.is_none(),"Source materials request/owner");
        ensure!(sop_render::source_material_assets::Prepared::cold_bound()<COLD,"Source material cold child envelope");
        sop_render::source_material_assets::Prepared::validate_tunnels(tunnels)?;
        let mut cold=self.cache.reserve_temporary_cpu(COLD).context("Source material decode cold credit")?;
        let pixels=Arc::new(sop_render::source_material_assets::Prepared::fetch(assets,4096).await?);
        // fetch has returned only the completed pixels; all encoded inputs,
        // decoder scratch and earlier scan futures have dropped. Those pixels
        // are already owned by this SAME cold credit, so transfer it rather
        // than charging a second copy while the384MiB loan is still held.
        let retained=pixels.retained_bytes().checked_add(sop_render::source_material_assets::META_CPU_BYTES).context("Source material retained CPU invoice overflow")?;
        ensure!(self.cache.owns_temporary_cpu(&cold)&&retained<=cold.bytes(),"Source completed material CPU invoice {retained} exceeds its same-cache cold owner {}",cold.bytes());
        cold.shrink_to(retained)?;
        self.material=Some(MaterialHold{pixels,_permit:cold});Ok(())
    }
    pub fn materials(&self)->Option<Arc<sop_render::source_material_assets::Prepared>>{self.material.as_ref().map(|m|m.pixels.clone())}
    pub fn actor_preparation_credit(&self)->Result<TemporaryCpu>{
        self.cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES)
            .context("Source detailed GPU preparation CPU credit")
    }
    pub fn begin_material_gpu(&mut self,target_bytes:usize)->Result<TemporaryCpu>{
        self.begin_material_gpu_deferred(target_bytes,0)
    }
    pub fn begin_material_gpu_deferred(&mut self,target_bytes:usize,deferred:usize)->Result<TemporaryCpu>{
        let current=self.actor_gpu.checked_sub(deferred).context("deferred road GPU exceeds actual actor recipe")?;
        let charge=usize::try_from(sop_render::source_material_assets::Prepared::gpu_bound()+sop_render::source_material_assets::Prepared::upload_overlap_bound())?.checked_add(target_bytes).and_then(|n|n.checked_add(self.relief_gpu)).context("Source material GPU charge overflow")?;
        ensure!(self.cache.counts().gpu_bytes+current*2+charge<=GPU,"Source whole current material/target GPU cold admission");
        let permit=self.cache.reserve_temporary_cpu(sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES).context("Source GPU preparation CPU credit")?;
        self.material_gpu_charge=charge;Ok(permit)
    }
    /// Prepay a renderer-retained presentation family in the SAME actor GPU
    /// allowance (resource plus its Queue copy, hence x2) before the renderer
    /// creating it exists. Additive; scheduling and cold credits are unchanged.
    pub fn charge_actor_gpu(&mut self,bytes:usize,what:&str)->Result<()>{
        let total=self.actor_gpu.checked_add(bytes).with_context(||format!("{what} actor GPU invoice overflow"))?;
        ensure!(total.checked_mul(2).is_some_and(|n|n<GPU),"{what} actor GPU admission ({bytes} B)");
        self.actor_gpu=total;Ok(())
    }
    pub fn admit_actor_gpu(&self)->Result<()>{
        ensure!(self.cache.counts().gpu_bytes+self.actor_gpu*2+self.material_gpu_charge<=GPU,"Source complete actor/current-material/page GPU admission");Ok(())
    }
    pub fn material_ready(&mut self,target_bytes:usize){self.material_gpu_charge=sop_render::source_material_assets::Prepared::gpu_bound()as usize+target_bytes+self.relief_gpu;}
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
        for (i,(x, y, vx, vy)) in [
            (game.walker.x, game.walker.y, 0., 0.),
            (game.car.x, game.car.y, game.car.vx, game.car.vy),
        ].into_iter().enumerate() {
            if i==0&&game.driving&&self.physics.as_ref().is_some_and(|p|p.owner.is_some()){continue;}
            if i==1&&self.physics.as_ref().and_then(|p|p.owner.as_ref()).is_some_and(|o|!o.player.current_present()){continue;}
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
        if let Some(physics)=self.physics.as_mut(){
            physics.plan(&self.coverage,game)?;
            demand.extend(physics.demands());
            if self.cold_wait{demand.retain(|d|d.required);}
            // Physics retains only actual body/swept/support Source, independent of
            // optional camera pages that Cache may truncate. Withdraw Scene
            // World Arcs before reconcile can release their resident charge.
            let retiring=self.cache.residents().filter(|r|!physics.demands().any(|d|d.tile==r.ticket.tile)).map(|r|r.ticket).collect::<Vec<_>>();
            for ticket in retiring {physics.retire(ticket)?;}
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
        if self.active.is_some() {return Ok(None);}
        let window=web_sys::window().context("Source browser window")?;
        let constructor=js_sys::Reflect::get(&window,&JsValue::from_str("AbortController")).map_err(|e|anyhow::anyhow!("Source AbortController: {e:?}"))?;
        let controller=js_sys::Reflect::construct(&constructor.unchecked_into::<js_sys::Function>(),&js_sys::Array::new()).map_err(|e|anyhow::anyhow!("Source AbortController: {e:?}"))?;
        let signal=js_sys::Reflect::get(&controller,&JsValue::from_str("signal")).map_err(|e|anyhow::anyhow!("Source abort signal: {e:?}"))?;
        let mut selected=None;
        self.cold_wait=false;
        if let Some(physics)=self.physics.as_ref(){
            // A camera page may already contain the genuine IR. Cook it in the
            // SAME exclusive job slot before requesting unrelated optional IO.
            if let Some(r)=self.cache.residents().find(|r|r.payload.as_ref().is_some_and(|p|physics.needs(r.ticket,p))){
                let tile=r.payload.as_ref().context("Source cook page")?;
                let source=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("Source physics IR: {e}"))?.as_ref().context("requested Source IR absent")?;
                let bytes=crate::rapier::cold_bytes(source,tile.cpu_budget_bytes)?;
                if let Some(permit)=self.cache.reserve_temporary_cpu(bytes){
                    selected=Some((r.ticket,permit,Work::Cook{source:source.clone(),world_bytes:tile.cpu_budget_bytes}));
                }else{self.cold_wait=true;return Ok(None);}
            }
        }
        if selected.is_none(){
            let mut permit=None;
            let mut refused_required=false;
            // The loan is the exact recipe the worker builds with (Work::Build
            // carries it); the job re-checks the pairing before any phase.
            let tickets=self.cache.requests_admitted(0,|cache,ticket|{
                permit=cache.reserve_temporary_cpu(JOB);
                refused_required|=permit.is_none()&&cache.resident(ticket.tile).is_some_and(|r|r.required());
                permit.is_some()
            });
            let Some(ticket)=tickets.first().copied() else{self.cold_wait=refused_required;return Ok(None);};
            let install=self.physics.as_ref().is_some_and(|p|p.demands().any(|d|d.tile==ticket.tile));
            selected=Some((ticket,permit.context("Source admitted loan")?,Work::Build{physics:self.physics.is_some(),install,recipe:RECIPE}));
        }
        let (ticket,permit,work)=selected.context("Source selected job")?;
        let flag=Arc::new(AtomicBool::new(false));
        self.active=Some((ticket,Cancel{flag:flag.clone(),controller}));
        Ok(Some(SourceJob{ticket,index:self.index.clone(),sources:self.sources.clone(),scene:Arc::downgrade(&self.scene),flag,
            data:Data{base:crate::browser::FetchAssets(self.base.clone()),signal:Some(signal)},
            materials:self.materials_requested,epoch:self.physics.as_ref().map(|p|p.epoch),work,scope:self._retained.clone(),permit}))
    }
    pub fn finish(&mut self,r:SourceResult)->Result<()> {
        ensure!(r.scene.ptr_eq(&Arc::downgrade(&self.scene)),"foreign Source scene result");
        ensure!(self.active.as_ref().is_some_and(|(t,_)|*t==r.ticket),"foreign Source worker ticket");
        // Declare the guards first: reverse local-drop order also protects all
        // early `?` paths below, not only the ordinary successful publication.
        let epoch=r.epoch;let permit=r.permit;let scope=r.scope;let ticket=r.ticket;let build=r.build;let result=r.result;
        let cancelled=self.active.as_ref().is_some_and(|(_,c)|c.flag.load(Ordering::Acquire))
            ||epoch!=self.physics.as_ref().map(|p|p.epoch);
        self.active=None;
        // The result and any prepared token always die before its actual cold
        // loan. A cancelled/current build is acknowledged then requeued once.
        let current=self.cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket);
        if cancelled||!current {
            drop(result);
            if build {self.cache.finish_prepared(ticket,Err(anyhow::anyhow!("Source job cancelled")),permit);if current{self.cache.retry(ticket.tile);}}
            else {drop(permit);}
            drop(scope);return Ok(());
        }
        match result {
            Ok(Finished::Build{tile,bytes,cooked:Some(cooked)})=>{
                let physics=self.physics.as_mut().context("Source Scene owner absent")?;
                physics.scene.expect(physics.epoch,ticket).map_err(|e|anyhow::anyhow!("Source Scene ticket: {e:?}"))?;
                let token=physics.scene.prepare_install(physics.epoch,ticket,cooked).map_err(|e|anyhow::anyhow!("Source Scene admission: {e:?}"))?;
                let mut installed=false;
                self.cache.finish_prepared_then(ticket,Ok((tile,bytes)),permit,|admitted|{if admitted{token.publish();installed=true;}else{drop(token);}});
                if !installed {physics.scene.cancel_expected(physics.epoch,ticket).map_err(|e|anyhow::anyhow!("Source Scene cancelled admission: {e:?}"))?;}
            },
            Ok(Finished::Build{tile,bytes,cooked:None})=>{self.cache.finish_prepared(ticket,Ok((tile,bytes)),permit);},
            Ok(Finished::Cook{source,cooked})=>{
                let actual=self.cache.resident(ticket.tile).and_then(|r|r.payload.as_ref()).and_then(|p|p.physics.as_ref().ok()).and_then(Option::as_ref).context("Source cook current IR")?;
                ensure!(Arc::ptr_eq(actual,&source),"Source cook current World/IR owner changed");
                let physics=self.physics.as_mut().context("Source Scene owner absent")?;
                physics.scene.expect(physics.epoch,ticket).map_err(|e|anyhow::anyhow!("Source Scene cook ticket: {e:?}"))?;
                physics.scene.prepare_install(physics.epoch,ticket,cooked).map_err(|e|anyhow::anyhow!("Source Scene cook admission: {e:?}"))?.publish();
                drop(source);drop(permit);
            },
            Err(e)=>{if build{self.cache.finish_prepared(ticket,Err(e),permit);}else{drop(permit);return Err(e);}}
        }
        drop(scope);Ok(())
    }
    pub fn cancel(&mut self) {
        if let Some((_, c)) = &self.active {
            c.stop();
        }
    }
    /// A Collision page may be shown once its mandatory Source parts exist: its
    /// packet passed check_required at admission, and a physics-demanded
    /// page's actual cooked payload is installed in the Scene (its cook job
    /// runs first). Materials precede every page (host order); a page before
    /// its relief atlas is page_relief's explicit error, never a silent wait.
    fn showable(&self, ticket: Ticket, p: &PreparedTile) -> bool {
        self.physics.as_ref().is_none_or(|s| !s.needs(ticket, p))
    }
    fn showable_pending(&self) -> usize {
        self.cache
            .residents()
            .filter(|r| r.readiness == Readiness::Collision && r.payload.as_ref().is_some_and(|p| self.showable(r.ticket, p)))
            .count()
    }
    pub fn upload(&mut self, renderer: &mut sop_render::Renderer) -> Result<()> {
        if self.upload.is_none() {
            let Some(r) = self.cache.residents().find(|r| {
                r.readiness == Readiness::Collision
                    && r.payload.as_ref().is_some_and(|p| self.showable(r.ticket, p))
            }) else {
                return Ok(());
            };
            let ticket = r.ticket;
            let p = r.payload.as_ref().context("Source collision payload")?;
            let bytes = p.chunks.iter().map(|c| c.bytes()).sum::<usize>()
                + p.facade_chunks.iter().map(|c| c.bytes()).sum::<usize>();
            // The page's relief/sky view goes up with it, before commit: its
            // atlas slot is prepaid in the material charge, its Queue copy here.
            let relief = page_relief(self.materials_requested, p, renderer)?;
            let queue = bytes
                .checked_mul(2)
                .and_then(|n| n.checked_add(relief.as_ref().map_or(0, |r| r.upload_bytes())))
                .context("Source page Queue invoice overflow")?;
            let used = self.cache.counts().gpu_bytes;
            if queue > GPU.saturating_sub(used + self.actor_gpu * 2 + self.material_gpu_charge)
                || !self.cache.reserve_upload(ticket, queue)
            {
                return Ok(());
            }
            renderer.expect_tile_ground_relief(ticket, relief.as_ref())?;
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
        if let Some(relief) = page_relief(self.materials_requested, p, renderer)?
            .filter(|_| !renderer.ground_relief_uploaded(u.ticket))
        {
            ensure!(relief.upload_bytes() <= FRAME, "Source relief exceeds frame debit");
            if debit + relief.upload_bytes() > FRAME {
                return Ok(());
            }
            renderer.upload_ground_relief(u.ticket, &relief)?;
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
    pub fn restore_request(&mut self, raw: &str, owned:bool) -> Result<()> {
        let data = match sop_app::persistence::check(raw, &self.index.area) {
            sop_app::persistence::Check::Ok(data) => data,
            _ => anyhow::bail!("invalid/foreign Source save; original retained"),
        };
        let plan = sop_app::persistence::live::prepare_restore(&data, &self.index)?;
        ensure!(
            self.coverage.at(plan.target).is_some(),
            "saved position outside indexed Source map"
        );
        self.restore_parked = if plan.car.is_none() || owned {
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
        // collision_ready includes Coarse/Fine payloads too. Only the exact
        // Collision stage whose mandatory parts exist is publication work; a
        // physics-demanded page still awaiting its cook is shown after it.
        while self.showable_pending() > 0 {
            let before = self.showable_pending();
            self.upload(renderer)?;
            ensure!(
                self.upload.is_some() || self.showable_pending() < before,
                "Source GPU admission refused during recovery"
            );
            yield_browser().await?;
        }
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_ground_streaming","physics":self.physics.as_ref().map(|p|p.status()),"physics_cold_wait":self.cold_wait,"counts":self.cache.counts(),"cold_bytes":JOB,"worker_recipe":format!("{RECIPE:?}"),"material_cold_bytes":COLD,"cpu_limit":self.cache.cpu_limit(),"cpu_headroom":self.cache.cpu_headroom(),"shared_cpu_bytes":self._retained.bytes(),"actor_gpu_bytes":self.actor_gpu,"materials_requested":self.materials_requested,"material_gpu_charge":self.material_gpu_charge,"material_cpu_bytes":self.material.as_ref().map_or(0,|m|m._permit.bytes()),"page_upload_pending":self.upload.is_some(),"source_job_pending":self.active.is_some(),"holds":self.holds,"resident_tickets":self.cache.residents().map(|r|serde_json::json!({"ticket":r.ticket,"readiness":r.readiness,"error":r.error})).collect::<Vec<_>>(),"remaining_native_parity":true})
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
