//! Optional portable Original-Hatch authority over the SAME shared CPU Scene.
//! No IO, alternate movement/boarding, wall clock or GPU ownership.
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Controls,
    play::{Game, Ground, PlayOptions},
    presentation::car_transform,
};
use sop_physics::{CookLimits, Cooked, Error, Limits, Scene, actors::Inputs, bins};
use sop_world::{
    MapIndex,
    streaming::{Cache, Coverage, Demand, TemporaryCpu, Ticket, TileId},
    tile_job::PreparedTile,
};
use std::sync::Arc;
pub const SCENE_BYTES: usize = sop_physics::R2_OWNER_RECORD_BYTES + sop_physics::R2_SHAPE_BYTES;
mod credit;
use credit::SceneCredit;
pub(super) use credit::WorkerCredit;
/// No mutable dereference: every external Scene preparation, allocation and
/// mutation must pass the same explicit funding hold. Readonly pictures keep
/// borrowing the actual unchanged Scene while a required worker owns slack.
pub(crate) struct SceneAccess {
    inner:Box<Scene>,
    credit:Arc<std::sync::Mutex<SceneCredit>>,
}
impl std::ops::Deref for SceneAccess {
    type Target=Scene;
    fn deref(&self)->&Scene {&self.inner}
}
impl SceneAccess {
    fn funded(&self)->bool { self.credit.lock().expect("exclusive Scene credit").funded() }
    pub(crate) fn checked_mut(&mut self)->Result<&mut Scene> {
        ensure!(self.funded(),"Source Scene awaits returned capturing-worker shape credit");
        Ok(&mut self.inner)
    }
}
pub struct State {
    pub(crate) scene: SceneAccess,
    pub epoch: u64,
    pub owner:Option<Box<crate::van::Owner>>,
    pub(crate) input: Inputs,
    required: Vec<TileId>,
    birth_required:Vec<TileId>,
    // Preserve the actual Scene refusal until its next successful preflight.
    // Not every support refusal originates in the Scene's footprint pin bank.
    support_wait: Option<TileId>,
    pub wait: Option<&'static str>,
}
fn error(e: Error) -> anyhow::Error {
    anyhow::anyhow!("Source Rapier authority: {e:?}")
}
#[inline(never)]
fn boxed_scene(epoch: u64, index: Arc<MapIndex>, assets: Arc<bins::Assets>) -> Result<Box<Scene>> {
    Scene::new_boxed(
        epoch,
        index,
        assets,
        Limits {
            shape_bytes: sop_physics::R2_SHAPE_BYTES,
            ..Default::default()
        },
    )
    .map_err(error)
}
impl State {
    pub fn new(cache: &Cache<PreparedTile>, index: Arc<MapIndex>, epoch: u64) -> Result<Self> {
        // Canonical fixed bins recipe:180229B decode +3984*44+108*36 geometry
        // +32768B JSON reservation and owner headers fit this prepaid child.
        const ASSET_COLD: usize = 512 * 1024;
        let host = Inputs::heap_capacity_bytes()
            + std::mem::size_of::<Self>()
            + 18 * std::mem::size_of::<TileId>()
            + 6 * std::mem::size_of::<usize>()
            + std::mem::size_of::<std::sync::Mutex<SceneCredit>>()
            + 2 * std::mem::size_of::<usize>();
        let mut charge = cache
            .reserve_temporary_cpu(SCENE_BYTES + host + ASSET_COLD)
            .context("Source Rapier cold Scene/host CPU reservation")?;
        let model = Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare()?);
        let assets = Arc::new(bins::Assets::prepare(model)?);
        ensure!(
            assets.source_bytes() + assets.owned_bytes() <= ASSET_COLD,
            "Source Rapier actual asset envelope"
        );
        charge.shrink_to(SCENE_BYTES + host + assets.source_bytes() + assets.owned_bytes())?;
        let mut scene = boxed_scene(epoch, index, assets)?;
        scene.configure_r2_budget().map_err(error)?;
        let full_charge=charge.bytes();
        Ok(Self {
            scene:SceneAccess {inner:scene,credit:Arc::new(std::sync::Mutex::new(SceneCredit{charge,full:full_charge}))},
            epoch,
            owner:None,
            input: Inputs::default(),
            required: Vec::with_capacity(9),
            birth_required:Vec::with_capacity(9),
            support_wait: None,
            wait: Some("source_colliders"),
        })
    }
    pub fn credit_ready(&self)->bool { self.scene.funded() }
    /// Only unused SHAPE allowance is eligible. The complete owner/backend
    /// record bank, host, actual assets and every currently retained shape
    /// stay paid. An unfinished solve/event/birth cannot enter this boundary.
    pub fn lend_worker_credit(&mut self, target:&mut TemporaryCpu, bytes:usize)->Result<bool> {
        if !self.credit_ready() || !self.scene.external_stop_epoch_ready(self.epoch).map_err(error)? {return Ok(false);}
        self.lend_shape_credit(target,bytes)
    }
    pub(crate) fn lend_birth_worker_credit(&mut self,target:&mut TemporaryCpu,bytes:usize,ticket:Ticket,scope:&crate::traffic::BirthWorkerScope)->Result<bool>{
        if !self.credit_ready()||!self.birth_required.contains(&ticket.tile)||!scope.matches(&self.scene,self.epoch,ticket){return Ok(false);}
        self.lend_shape_credit(target,bytes)
    }
    pub(crate) fn shape_worker_recipe(&self,head:usize)->Result<Option<(sop_world::tile_job::physics_budget::WorkerBudget,usize)>>{
        if !self.credit_ready(){return Ok(None);}
        let unused=sop_physics::R2_SHAPE_BYTES.checked_sub(self.scene.status().shape_reservation_bytes).context("Source actual shapes exceed prepaid category")?;
        Ok(credit::generated_shape_recipe(head,unused))
    }
    fn lend_shape_credit(&mut self,target:&mut TemporaryCpu,bytes:usize)->Result<bool>{
        let shape=self.scene.status().shape_reservation_bytes;
        let available=sop_physics::R2_SHAPE_BYTES.checked_sub(shape).context("Source actual shapes exceed prepaid category")?;
        if bytes==0||bytes>available {return Ok(false);}
        // Validate the transfer first. No Scene borrow can escape this call;
        // same-cache exclusive tokens then publish the hold before returning.
        self.scene.credit.lock().expect("exclusive Scene credit").charge.move_bytes_to(target,bytes)?;
        Ok(true)
    }
    pub(super) fn worker_credit(&self,permit:TemporaryCpu)->WorkerCredit {WorkerCredit::new(permit,(!self.credit_ready()).then(||self.scene.credit.clone()))}
    pub fn borrowed_credit(&self)->usize {let c=self.scene.credit.lock().expect("exclusive Scene credit");c.full-c.charge.bytes()}
    pub fn demands(&self) -> impl Iterator<Item = Demand> + '_ {
        self.required
            .iter()
            .map(|&tile| Demand { cpu_required: false, gpu_requested: true,
                tile,
                required: true,
                priority: 0,
            })
            .chain(self.support_wait.into_iter().map(|tile| Demand {
                cpu_required: false, gpu_requested: true,
                tile, required: true, priority: 0,
            }))
            .chain(self.scene.support_demands())
            .chain(self.birth_required.iter().map(|&tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false}))
    }
    pub fn plan(&mut self, coverage: &Coverage, game: &Game) -> Result<()> {
        self.required.clear();
        self.birth_required.clear();
        let mut positions=[None;2];let mut n=0;
        if let Some(owner)=self.owner.as_ref(){owner.positions(game,&mut|p,v|{positions[n]=Some((p,v));n+=1;})?;}
        else{let c=&game.car;positions[0]=Some(([c.x,c.y],[c.vx,c.vy]));}
        for (p,v) in positions.into_iter().flatten(){
            for at in [p,[p[0]+v[0],p[1]+v[1]]]{for dx in [-8.,0.,8.]{for dy in [-8.,0.,8.]{
                if let Some(tile)=coverage.at([at[0]+dx,at[1]+dy])&&!self.required.contains(&tile){
                    ensure!(self.required.len()<9,"complete Source Rapier actual body support tile bound");self.required.push(tile);
                }
            }}}
        }
        Ok(())
    }
    /// Actual pending Police constructors borrow the existing canonical IR
    /// page/cook lane. This cannot certify placement from a Ground-only donor.
    pub fn plan_police_sources(&mut self,coverage:&Coverage,regions:impl Iterator<Item=Result<[[f64;2];2]>>)->Result<()>{
        let mut union=[None;9];let mut count=0;
        for tile in self.required.iter().copied().chain(self.support_wait).chain(self.scene.support_demands().map(|d|d.tile)){
            if union.contains(&Some(tile)){continue;}
            ensure!(count<union.len(),"complete current player/finite Source IR union exceeds existing room9: {union:?}, next={tile:?}");
            union[count]=Some(tile);count+=1;
        }
        for region in regions{
            for tile in coverage.source_support(region?)?{
                if union.contains(&Some(tile)){continue;}
                ensure!(count<union.len(),"complete player/finite/Police birth Source IR union exceeds existing room9: {union:?}, next={tile:?}");
                union[count]=Some(tile);count+=1;
                self.birth_required.push(tile);
            }
        }Ok(())
    }

    pub fn needs(&self, ticket: Ticket, tile: &PreparedTile) -> bool {
        (self.required.contains(&ticket.tile)||self.birth_required.contains(&ticket.tile)
            || self.support_wait == Some(ticket.tile)
            || self.scene.support_demands().any(|d| d.tile == ticket.tile))
            && tile
                .physics
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .is_none_or(|p| !self.scene.matches_source(ticket, p))
    }
    pub fn ready(&mut self, game: &Game, ground: &impl Ground) -> Result<bool> {
        if !self.credit_ready(){return Ok(false);}
        if let Some(owner)=self.owner.as_mut(){let ready=owner.ready(self.scene.checked_mut()?,game,ground,&self.input)?;self.wait=if ready{None}else{Some("saved_van_real_support")};return Ok(ready);}
        if !game.step_ready_with_options(ground, 1. / 60., PlayOptions::default()) {
            self.wait = Some("source_ground");
            return Ok(false);
        }
        let matrix = car_transform(&game.car, &game.car_support, ground)
            .map_err(|e| anyhow::anyhow!("Source Rapier car support pose: {e:?}"))?
            .render_matrix_f64()
            .to_cols_array_2d();
        match self
            .scene.checked_mut()?
            .prepare_r2(self.epoch, &game.car, matrix, &self.input)
        {
            Ok(()) => {
                self.support_wait = None;
                self.wait = None;
                Ok(true)
            }
            Err(Error::Support(tile)) => {
                self.support_wait = Some(tile);
                self.wait = Some("source_colliders");
                Ok(false)
            }
            Err(e) => Err(error(e)),
        }
    }
    pub fn step(
        &mut self,
        game: &mut Game,
        ground: &impl Ground,
        controls: Controls,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<bool> {
        if !self.credit_ready(){return Ok(false);}
        if let Some(owner)=self.owner.as_mut(){return owner.step(self.scene.checked_mut()?,game,ground,&self.input,controls,road);}
        let options = PlayOptions {
            road_conditions: road,
            ..Default::default()
        };
        let scene = self.scene.checked_mut()?;
        let input = &self.input;
        let epoch = self.epoch;
        let ran = game.tick_with_car_step(
            ground,
            controls,
            1. / 60.,
            options,
            |car, support, request, _| -> Result<sop_core::play::native_car::Step> {
                ensure!(
                    !request.held,
                    "Source Rapier actual body held after preflight"
                );
                let step = scene
                    .run_r2(epoch, car, request.controls, input, road)
                    .map_err(error)?;
                support.track(ground, car.x, car.y);
                Ok(step)
            },
        )?;
        if ran {
            // This bounded profile has no admitted loose prop participants. Consume the
            // actual empty same-step tail; future family owners must consume their rules.
            let batch = scene.take_r2_prop_impacts(epoch).map_err(error)?;
            ensure!(
                batch.records().next().is_none(),
                "Source prop effects require their actual family consumer"
            );
            scene.acknowledge_r2(epoch).map_err(error)?;
        }
        Ok(ran)
    }
    pub fn retire(&mut self, ticket: Ticket) -> Result<()> {
        self.scene.checked_mut()?.retire(self.epoch, ticket).map_err(error)
    }
    #[allow(clippy::too_many_arguments, reason="Restore validates the same cache, map, coverage, game, support and actual optional source body assets before publication")]
    pub fn reset(
        &self,
        cache: &Cache<PreparedTile>,
        index: Arc<MapIndex>,
        coverage: &Coverage,
        game: &mut Game,
        ground: &impl Ground,
        restored:Option<crate::van::Restored>,
        assets:Option<&crate::van::Assets>,
        mvp:&sop_app::mvp::Mvp,
    ) -> Result<Self> {
        self.reset_in_city(cache,index,coverage,game,ground,restored,assets,mvp,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same candidate Scene; optional authenticated city issuer belongs to the same Source replacement")]
    pub fn reset_in_city(
        &self,
        cache: &Cache<PreparedTile>,
        index: Arc<MapIndex>,
        coverage: &Coverage,
        game: &mut Game,
        ground: &impl Ground,
        restored:Option<crate::van::Restored>,
        assets:Option<&crate::van::Assets>,
        mvp:&sop_app::mvp::Mvp,
        city:Option<(&sop_core::network::GraphBudget,&sop_core::city_identity::CityIds)>,
    ) -> Result<Self> {
        let mut candidate = Self::new(
            cache,
            index,
            self.epoch
                .checked_add(1)
                .context("Source physics epoch overflow")?,
        )?;
        if let Some(restored)=restored{candidate.owner=Some(Box::new(match city{Some(scope)=>crate::van::Owner::restore_in_city(cache,assets.context("requested saved Van assets absent")?,mvp,game,restored,ground,candidate.epoch,Some(scope))?,None=>crate::van::Owner::restore(cache,assets.context("requested saved Van assets absent")?,mvp,game,restored,ground,candidate.epoch)?}));}
        if candidate.owner.is_none()&&let Some((graph,ids))=city{candidate.owner=Some(Box::new(crate::van::Owner::traffic_startup(cache,mvp,candidate.epoch,graph,ids)?));}
        candidate.install_current(cache,coverage,game,ground)?;
        Ok(candidate)
    }
    /// The candidate body/issuer is already constructed once. Delay this rigid
    /// owner until its CPU-only cold population/support work has completed.
    pub(crate) fn from_prepared_owner(cache:&Cache<PreparedTile>,index:Arc<MapIndex>,coverage:&Coverage,game:&Game,ground:&impl Ground,epoch:u64,owner:Box<crate::van::Owner>)->Result<Self>{
        ensure!(owner.epoch==epoch,"candidate same prepared body epoch");
        let mut candidate=Self::new(cache,index,epoch)?;candidate.owner=Some(owner);
        candidate.install_current(cache,coverage,game,ground)?;Ok(candidate)
    }
    fn install_current(&mut self,cache:&Cache<PreparedTile>,coverage:&Coverage,game:&Game,ground:&impl Ground)->Result<()>{
        self.plan(coverage, game)?;
        for resident in cache.residents() {
            if !self.required.contains(&resident.ticket.tile){continue;}
            let Some(tile)=resident.payload.as_ref()else{continue;};
            let source = tile
                .physics
                .as_ref()
                .map_err(|e| anyhow::anyhow!("Source restore physics IR: {e}"))?
                .as_ref()
                .context("Source restore physics IR absent")?;
            let conversion = Cooked::conversion_bytes(source)
                .map_err(|e| anyhow::anyhow!("Source cook conversion: {e:?}"))?;
            // The borrowed resident tile already has its real Cache owner; no
            // World or IR copy is made by this synchronous cooker. Only actual
            // conversion and bounded cook construction need a new loan.
            let bytes=conversion.checked_add(CookLimits::default().reservation_bytes).context("Source restored cook overlap")?;
            let base=bytes.min(cache.cpu_headroom());
            let mut permit=cache.reserve_temporary_cpu(base).context("Source restore collider construction credit")?;
            if base<bytes {
                ensure!(self.lend_worker_credit(&mut permit,bytes-base)?,"stopped candidate Scene cook shape credit");
            }
            let mut credit=self.worker_credit(permit);
            let cooked = cook(tile, || false)?;
            // Restore BEFORE any Scene mutation. Keep the escaping World pin
            // conservatively in this proof beside the genuine resident owner.
            let live=tile.cpu_budget_bytes.checked_add(cooked.owned_bytes_without_world().map_err(|e|anyhow::anyhow!("Source restored cook owner: {e:?}"))?).context("Source restored cook escaping overlap")?;
            ensure!(credit.restore(live)?,"Source restored cook exceeds unborrowed worker credit");
            // Tuple fields drop in order on every failed expect/install path:
            // the unpublished shape dies before its genuine temporary loan.
            let mut paid=(Some(cooked),credit.into_inner());
            self
                .scene.checked_mut()?
                .expect(self.epoch, resident.ticket)
                .map_err(error)?;
            self
                .scene.checked_mut()?
                .install(self.epoch, resident.ticket, paid.0.take().expect("same prepared restored cook"))
                .map_err(error)?;
        }
        // Readiness with a paused candidate is checked without advancing Game/Scene.
        let mut query = game.clone();
        query.paused = false;
        ensure!(
            self.ready(&query, ground)?,
            "Source restored Rapier support unavailable"
        );
        Ok(())
    }
    /// This Scene's same-cache CPU loan (for the browser CPU ledger).
    pub fn cpu_reservation(&self) -> usize {
        self.scene.credit.lock().expect("exclusive Scene credit").charge.bytes()
    }
    pub fn status(&self) -> serde_json::Value {
        let wait=self.scene.credit.lock().expect("exclusive Scene credit").reported_wait(self.wait);
        serde_json::json!({"requested":true,"epoch":self.epoch,"scene":self.scene.status(),"r2":self.scene.r2_status(),"wait":wait,"support_wait_tile":self.support_wait,"cpu_reservation":self.cpu_reservation(),"worker_borrowed_shape_bytes":self.borrowed_credit(),"worker_credit_ready":self.credit_ready(),"scene_category_bytes":SCENE_BYTES,"owned":self.owner.as_ref().map(|o|o.status()),"remaining_full_browser_gameplay":true})
    }
}
pub fn cold_bytes(
    source: &sop_world::physics_source::Prepared,
    world_bytes: usize,
) -> Result<usize> {
    let conversion = Cooked::conversion_bytes(source)
        .map_err(|e| anyhow::anyhow!("Source cook conversion: {e:?}"))?;
    let bytes = world_bytes
        .checked_add(conversion)
        .and_then(|b| b.checked_add(CookLimits::default().reservation_bytes))
        .context("Source cook cold accounting")?;
    ensure!(
        bytes <= sop_world::tile_job::physics_budget::WORKER_BYTES,
        "Source collider construction overlap exceeds cold credit"
    );
    Ok(bytes)
}
pub fn cook(tile: &PreparedTile, cancelled: impl Fn() -> bool) -> Result<Cooked> {
    let source = tile
        .physics
        .as_ref()
        .map_err(|e| anyhow::anyhow!("Source physics capture: {e}"))?
        .as_ref()
        .context("requested Source physics IR absent")?;
    ensure!(
        Arc::ptr_eq(source.world(), &tile.world),
        "Source physics World owner mismatch"
    );
    cook_source(source, tile.cpu_budget_bytes, cancelled)
}
pub fn cook_source(
    source: &Arc<sop_world::physics_source::Prepared>,
    world_bytes: usize,
    cancelled: impl Fn() -> bool,
) -> Result<Cooked> {
    cold_bytes(source, world_bytes)?;
    let conversion = Cooked::conversion_bytes(source)
        .map_err(|e| anyhow::anyhow!("Source cook conversion: {e:?}"))?;
    Cooked::prepare_with_conversion(source, CookLimits::default(), conversion, cancelled)
        .map_err(|e| anyhow::anyhow!("Source real collider cook: {e:?}"))
}
