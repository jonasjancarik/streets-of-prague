//! Fire application resources and explicit retained Source-prefix credit.
//! Main owns the shared clock, Scene and final city/contact tail.
use crate::*;
use anyhow::ensure;
use sop_core::network::NetworkError;
use sop_world::streaming::{NearbyTiles, TemporaryCpu, TileId};
use std::{
    cell::RefCell,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone)]
struct JobKey {
    scope: Arc<()>,
    serial: u64,
    epoch: u32,
}
impl JobKey {
    fn same(&self, k: &Self) -> bool {
        Arc::ptr_eq(&self.scope, &k.scope) && self.serial == k.serial && self.epoch == k.epoch
    }
}
struct Pending {
    key: JobKey,
    cancel: Arc<AtomicBool>,
}
pub(crate) struct Completed {
    key: JobKey,
    result: Result<Arc<native_fire_assets::Assets>, String>,
    _permit: Arc<TemporaryCpu>,
}
#[derive(Clone, Copy)]
pub(crate) struct Prefix {
    pub epoch: u32,
    pub dt: f64,
    pub stamp: u64,
    pub me: [f64; 2],
    pub centre: [f64;2],
    pub radius: f64,
    pub conditions: sop_core::vehicle::RoadConditions,
}
pub(crate) struct Waits {
    nearby: NearbyTiles,
    pub target: Option<[f64; 2]>,
    nav: Vec<TileId>,
}
impl Default for Waits {
    fn default() -> Self {
        Self {
            nearby: NearbyTiles::new(128).expect("bounded fire source regions"),
            target: None,
            nav: Vec::with_capacity(128),
        }
    }
}
#[derive(Default)]
pub(crate) struct State {
    pub owner: Option<Box<native_fire::State>>,
    pub fires: Option<Box<native_fires::State>>,
    pub sources: Option<Box<native_fire_sources::Sources>>,
    pub semantic_wait:Option<&'static str>,
    pub particles: Option<Box<native_fire_particles::Particles>>,
    pub cannon: sop_core::cannon::Cannon,
    pub birth:native_fire_callbacks::Birth,
    pub view: Option<Box<native_fire_view::View>>,
    pub assets: Option<Arc<native_fire_assets::Assets>>,
    scope: Arc<()>,
    serial: u64,
    pending: Option<Pending>,
    cpu: Option<Arc<TemporaryCpu>>,
    compact: bool,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub credit: Option<Prefix>,
    pub cannon_credit:Option<(Prefix,bool)>,
    pub knocked:u64,
    pub waits: RefCell<Waits>,
    pub precredit_pages: crate::streaming::ServicePages,
    epoch: Option<u32>,
}
// Production owners/retirement/impact tables are also charged by their Graph
// budgets. Keep their conservative Scene wrapper double-charge inside the
// explicitly measured and paid service wrapper ceiling; service phases are separate.
pub(crate) const SERVICE_WRAPPER_ACTUAL:usize=
    std::mem::size_of::<native_medical_main::State>()
        + std::mem::size_of::<native_medical::State>()
        + sop_core::ambulance::RETAINED_RIGS*std::mem::size_of::<native_medical::Rig>()
        + std::mem::size_of::<native_medical_view::View>()
        + std::mem::size_of::<State>()
        + std::mem::size_of::<native_fire::State>()
        + sop_core::brigade::RETAINED_ENGINES * std::mem::size_of::<native_fire::Rig>()
        + std::mem::size_of::<native_fire_view::View>()
        + std::mem::size_of::<Option<native_city_continuation::CityContinuation>>()
        + std::mem::size_of::<native_service_packets::Packets>();
const _:()=assert!(SERVICE_WRAPPER_ACTUAL<=native_motion::SERVICE_WRAPPER_BYTES);
#[cfg(test)]
mod role_picture_wrapper_tests{
    use super::*;
    use sop_core::network::{GraphBudget,GraphLimits};
    #[test]
    fn actual_owned_headers_preserve_fixed_service_and_refuse_wrappers(){
        let header=std::mem::size_of::<native_avatar_roles::Pictures>();
        let medical=native_medical_view::View::capacity_bytes(1);
        let fire=native_fire_view::View::capacity_bytes(1);
        let refuse=native_refuse_view::View::capacity_bytes();
        // This is the actual production constructor, including both nested
        // boxed moves. One missing byte must refuse before an owner escapes.
        let limited=GraphBudget::new(GraphLimits{bytes:medical+std::mem::size_of::<native_medical_view::View>()+header-1,..Default::default()});
        assert!(native_medical_view::View::new_owned(&limited,1).is_err());assert_eq!(limited.usage().bytes,0);
        let exact=GraphBudget::new(GraphLimits{bytes:medical+std::mem::size_of::<native_medical_view::View>()+header,..Default::default()});
        let view=native_medical_view::View::new_owned(&exact,1).unwrap();assert_eq!(exact.usage().bytes,medical);drop(view);assert_eq!(exact.usage().bytes,0);
        let limited=GraphBudget::new(GraphLimits{bytes:fire+std::mem::size_of::<native_fire_view::View>()+header-1,..Default::default()});
        assert!(native_fire_view::View::new_owned(&limited,1).is_err());assert_eq!(limited.usage().bytes,0);
        let exact=GraphBudget::new(GraphLimits{bytes:fire+std::mem::size_of::<native_fire_view::View>()+header,..Default::default()});
        let view=native_fire_view::View::new_owned(&exact,1).unwrap();assert_eq!(exact.usage().bytes,fire);drop(view);assert_eq!(exact.usage().bytes,0);
        let limited=GraphBudget::new(GraphLimits{bytes:refuse+std::mem::size_of::<native_refuse_view::View>()+header-1,..Default::default()});
        assert!(native_refuse_view::View::new_owned(&limited).is_err());assert_eq!(limited.usage().bytes,0);
        let exact=GraphBudget::new(GraphLimits{bytes:refuse+std::mem::size_of::<native_refuse_view::View>()+header,..Default::default()});
        let view=native_refuse_view::View::new_owned(&exact).unwrap();assert_eq!(exact.usage().bytes,refuse);drop(view);assert_eq!(exact.usage().bytes,0);
        println!("{}",serde_json::json!({"service_wrapper_actual":SERVICE_WRAPPER_ACTUAL,"service_wrapper_paid":native_motion::SERVICE_WRAPPER_BYTES,"refuse_wrapper_actual":native_refuse_main::REFUSE_WRAPPER_ACTUAL,"refuse_wrapper_paid":native_motion::REFUSE_WRAPPER_BYTES,"picture_header":header,"view_headers":{"medical":std::mem::size_of::<native_medical_view::View>(),"fire":std::mem::size_of::<native_fire_view::View>(),"refuse":std::mem::size_of::<native_refuse_view::View>()},"main_states":{"medical":std::mem::size_of::<native_medical_main::State>(),"fire":std::mem::size_of::<State>(),"refuse":std::mem::size_of::<native_refuse_main::State>()},"complete_view_credit":{"medical1024":native_medical_view::View::capacity_bytes(1024),"fire1024":native_fire_view::View::capacity_bytes(1024),"refuse16":refuse},"picture_owned1024":native_avatar_roles::Pictures::owned_bytes(1024),"picture_rows1024":native_avatar_roles::Pictures::heap_bytes(1024),"fixed_record_limits_unchanged":true}));
    }
}
impl State {
    pub(crate) fn source_epoch(&self)->Option<u32>{self.epoch}
    pub fn pending(&self) -> bool {
        self.credit.is_some()||self.cannon_credit.is_some()||self.birth.pending()
    }
    pub fn source_target(&self) -> Option<[f64; 2]> {
        self.waits.borrow().target
    }
    pub fn navigation_tiles(&self) -> std::cell::Ref<'_, [TileId]> {
        std::cell::Ref::map(self.waits.borrow(), |w| w.nav.as_slice())
    }
    pub(crate) fn prepare_semantic_owner(&mut self,epoch:u32,graph:&sop_core::network::DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<bool>{
        self.prepare_semantic_owner_for_parked(epoch,graph,ids,cache,0)
    }
    pub(crate) fn prepare_semantic_owner_for_parked(&mut self,epoch:u32,graph:&sop_core::network::DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,required:usize)->Result<bool>{
        if self.epoch!=Some(epoch){self.replace_scene(epoch);}
        if self.sources.is_none(){
            let Some(source)=native_fire_sources::Sources::new_with_cache(graph,ids,cache)?else{self.semantic_wait=Some("same_cache_source_semantic_retention_credit");return Ok(false);};
            self.sources=Some(Box::new(source));
        }
        let ready=self.sources.as_mut().unwrap().prepare_cache_room_for_parked(graph,ids,cache,required)?;
        self.semantic_wait=(!ready).then_some("same_cache_source_semantic_retention_credit");Ok(ready)
    }
    /// Only the exact just-published candidate survives the later effect reset.
    /// A same-numbered epoch alone cannot preserve an unrelated old car owner.
    pub(crate) fn replace_scene_with_prepared_source(&mut self,epoch:u32,prepared:Option<*const native_fire_sources::Sources>){
        let keep=self.epoch==Some(epoch)&&self.sources.as_ref().is_some_and(|s|prepared.is_some_and(|p|std::ptr::eq(&**s,p)));
        let source=if keep{self.sources.take()}else{None};
        self.replace_scene(epoch);self.sources=source;
    }
    pub fn replace_scene(&mut self, epoch: u32) {
        if let Some(p) = self.pending.take() {
            p.cancel.store(true, Ordering::Release);
        }
        self.owner = None;
        self.fires = None;
        self.sources = None;
        self.semantic_wait=None;
        self.particles = None;
        self.cannon = Default::default();
        self.birth=Default::default();
        self.view = None;
        self.credit = None;
        self.cannon_credit=None;
        self.epoch = Some(epoch);
        self.waits = Default::default();
        self.precredit_pages = Default::default();
        // A new semantic scene cancels policy and bodies. Assets remain only
        // while their real cache charge is still owned by the current cache.
        self.error = None;
        self.gpu_error = None;
        self.gpu_attempt = None;
    }
    pub fn rebind_presentation(&mut self, epoch: u32) -> Result<()> {
        ensure!(
            self.credit.is_none(),
            "settle actual fire Source prefix before rebind"
        );
        if let Some(p) = self.pending.take() {
            p.cancel.store(true, Ordering::Release);
        }
        self.epoch = Some(epoch);
        self.gpu_attempt = None;
        if let Some(owner) = self.owner.as_deref_mut() {
            owner.rebind_physics()?;
        }
        Ok(())
    }
    pub fn complete(&mut self, done: Completed, epoch: u32) {
        if self
            .pending
            .as_ref()
            .is_none_or(|p| !p.key.same(&done.key) || p.cancel.load(Ordering::Acquire))
            || done.key.epoch != epoch
        {
            return;
        }
        self.pending = None;
        match done.result {
            Ok(assets) => {
                self.assets = Some(assets);
                self.cpu = Some(done._permit);
                self.compact = false;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
    pub fn status(&self, renderer: Option<&Renderer>) -> serde_json::Value {
        serde_json::json!({"initialized":self.owner.is_some(),"assets_ready":self.assets.is_some(),"pending_source_prefix":self.credit.map(|c|c.stamp),"source_target":self.source_target(),"precredit_pages":self.precredit_pages.held(),"paid_service_pages":self.precredit_pages.warm(),"navigation_tiles":self.waits.borrow().nav,
            "loading":self.pending.is_some(),"error":self.error,"gpu_error":self.gpu_error,"cpu_credit":self.cpu.as_ref().map(|p|p.bytes()),
            "role_lod":self.view.as_ref().map(|v|v.role_status()),"runtime":self.owner.as_ref().map(|o|o.status()),"fires":self.fires.as_ref().map(|f|f.status()),"cannon":self.cannon,"birth_bytes":self.birth.retained_bytes(),"cannon_knocked":self.knocked,"source_target_bytes":self.sources.as_ref().map(|s|s.actual_bytes()),"semantic_owner":serde_json::json!({"ready":self.sources.is_some()&&self.semantic_wait.is_none(),"wait":self.semantic_wait,"cache_bytes":self.sources.as_ref().and_then(|s|s.cache_bytes())}),"particle_cpu_bytes":self.particles.as_ref().map(|p|p.actual_bytes()),"render":renderer.map(|r|serde_json::json!({"body":r.fire_engine_status(),"crew":r.fire_people_status(),"particles":r.fire_particle_status()}))})
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
}

pub(crate) struct Environment<'a, 'b> {
    pub world: &'a GroundView<'b>,
    pub stream: &'a Streaming,
    pub renderer: Option<&'a Renderer>,
    pub assets: Option<&'a native_fire_assets::Assets>,
    pub centre: [f64;2],
    pub radius: f64,
    pub signals: Option<&'a native_signal_placement::State>,
    pub clock: f64,
    pub waits: &'a RefCell<Waits>,
    /// Only a brigade tick uses CPU scopes. Player interactions and
    /// presentation effects retain the normal playable tile requirement.
    pub ground: Option<&'a RefCell<crate::streaming::ServicePages>>,
    pub population: usize,
}
fn scope_bounds(a: [f64;2], b: [f64;2], padding: f64) -> Result<[[f64;2];2], NetworkError> {
    if !a.into_iter().chain(b).chain([padding]).all(f64::is_finite)
        || !(0. ..=36.).contains(&padding)
    {
        return Err(NetworkError::Invalid("fire actual source region"));
    }
    let lo = [a[0].min(b[0]) - padding, a[1].min(b[1]) - padding];
    let hi = [a[0].max(b[0]) + padding, a[1].max(b[1]) + padding];
    Ok([lo, hi])
}

impl<'a, 'b> native_fire::Environment for Environment<'a, 'b> {
    type World = GroundView<'b>;
    fn world(&self) -> &Self::World {
        self.world
    }
    fn offscreen(&self, p: [f64; 2]) -> bool {
        (p[0] - self.centre[0]).hypot(p[1] - self.centre[1]) > self.radius
    }
    fn pictures_ready(
        &self,
        assets: &native_fire_assets::Assets,
        people: usize,
    ) -> Result<bool, NetworkError> {
        let Some(owner)=self.assets else{return Ok(false);};
        if !assets.body.owns(&owner.body.identity())
            || !(0..2).all(|member| {
                assets.fighters[member]
                    .source
                    .owns(&owner.fighters[member].source.identity())
            })
            || people > self.population
        {
            return Err(NetworkError::Invalid("fire real model/population owner"));
        }
        Ok(self.renderer.is_some_and(|r| {
            r.fire_engines_ready(&assets.body)
                && r.fire_gear_ready(&assets.body)
                && r.fire_particles_ready(&assets.body)
                && (0..2).all(|member| {
                    r.fire_people_ready(member, &assets.fighters[member].source, self.population)
                })
        }))
    }
    fn scope(&self, a: [f64; 2], b: [f64; 2], padding: f64) -> Result<bool, NetworkError> {
        let bounds = scope_bounds(a,b,padding)?;
        if let Some(pages) = self.ground {
            return pages.borrow_mut().brigade_scope(self.stream, bounds);
        }
        self.stream.service_scope(bounds, 128, &mut self.waits.borrow_mut().target)
    }
    fn navigation_scope(&self, at: [f64; 2], radius: f64) -> Result<bool, NetworkError> {
        let mut waits = self.waits.borrow_mut();
        self.stream
            .coverage
            .around(at, radius, &mut waits.nearby)
            .map_err(|_| NetworkError::Limit("fire actual navigation coverage"))?;
        let ready = self.stream.navigation.near(&waits.nearby).is_ok();
        for i in 0..waits.nearby.entries().len() {
            let tile = waits.nearby.entries()[i].1;
            if !waits.nav.contains(&tile) {
                if waits.nav.len() == waits.nav.capacity() {
                    return Err(NetworkError::Limit("fire required navigation tile union"));
                }
                waits.nav.push(tile);
            }
        }
        Ok(ready)
    }
    fn signals_ready(&self)->bool{
        self.signals.is_some_and(native_signal_placement::State::gathering_ready)
    }
    fn red_against(&self, p: [f64; 2], h: f64, far: f64) -> Result<bool, NetworkError> {
        self.signals
            .ok_or(NetworkError::Invalid("fire actual signals preparing"))?
            .against(p, h, far, self.clock)
            .map_err(|_| NetworkError::Invalid("fire actual signals preparing"))
    }
}
impl App {
    /// water.ts consumes the final brigade picture once, after all city
    /// continuations. Only the cosmetic launch count and ages live here.
    pub(super) fn finish_water_frame(&mut self, dt: f64) {
        let (Some(particles), Some(mvp)) = (&mut self.fire.particles, &self.mvp) else { return };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let crew = self.fire.owner.as_deref().into_iter().flat_map(|f| f.jets(&world));
        let player = self.fire.cannon.jet.map(|jet| {
            use sop_core::fire::Key;
            (self.player_vehicle.city_id().map_or(Key::Original, Key::City), jet)
        });
        particles.water(dt, crew.chain(player));
    }

    pub(crate) fn fire_status(&self) -> serde_json::Value {
        let mut status = self.fire.status(self.gpu.as_ref().map(|g| &g.renderer));
        status["requested"] = self.options.fire_brigade.into();
        status["owned"]=self.player_vehicle.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_fire_body(&self.game.car)).map(|id|serde_json::json!({"id":id,"driving":self.game.driving,"beacon":self.game.car.beacon.unwrap_or(sop_core::driving::Beacon::Lights),"draw_dents":self.gpu.as_ref().and_then(|g|g.renderer.fire_engine_draw_dents(id.encoded()))})).unwrap_or(serde_json::Value::Null);
        status
    }
    pub(crate) fn fire_key(&mut self, key: KeyCode) -> bool {
        if key != KeyCode::KeyX
            || !self.game.driving
            || self.player_vehicle.city_id().is_none()
            || !sop_core::traffic::CityVehicle::supported_fire_body(&self.game.car)
        {
            return false;
        }
        if self.fire.pending() || self.game.paused || self.game.boarding.active() {
            return true;
        }
        self.switch_vehicle_beacon();
        true
    }
    /// Same current canonical map/model and actual global selector budget.
    /// A preparing selector supplies no full claims; genuine figures stay coarse.
    pub(crate) fn current_service_claims(&self)->Option<sop_core::presentation::avatar_claims::Selection>{
        let (Some(stream),Some(mvp),Some(view))=(&self.streaming,&self.mvp,&self.cycle_visuals)else{return None;};
        if !Arc::ptr_eq(stream.index(),&mvp.world.index)||!view.assets.owns(&mvp.avatar)||!view.natural_budget_matches(stream.navigation.drive.budget()){return None;}
        view.avatar_selection()
    }
    pub(crate) fn refresh_fire_view(&mut self) -> Result<()> {
        let fleet = self.camera.map(|camera| self.fleet_view(camera));
        let peers = self.street_lamps.peer_view(self.scene_epoch, self.source_cutaway_picture().cut_option());
        if self.fire.owner.is_none(){return Ok(());}
        if self.population_picture_held()?||self.city_continuation.is_some(){
            if let(Some(owner),Some(view),Some(mvp),Some(gpu))=(&self.fire.owner,&self.fire.view,&self.mvp,&mut self.gpu)&&gpu.renderer.fire_engines_ready(&owner.assets().body)&&gpu.renderer.fire_gear_ready(&owner.assets().body)&&(0..2).all(|m|gpu.renderer.fire_people_ready(m,&owner.assets().fighters[m].source,1024)){view.replay(owner.assets(),owner.gear(),&mvp.avatar,&mvp.world.index,self.scene_epoch,&mut gpu.renderer)?;}return Ok(());
        }
        let actual_claims=self.current_service_claims();
        let claims=actual_claims.or_else(||self.options.stream.then_some(sop_core::presentation::avatar_claims::Selection{keys:[None;48],foreground:false}));
        if let Some(stream)=&self.streaming&&!native_service_packets::Packets::prepare_room(&mut self.service_packets,&stream.navigation.drive,actual_claims.as_ref(),self.options.stream)?{return Ok(());}
        let (
            Some(owner),
            Some(view),
            Some((motion, _)),
            Some(mvp),
            Some(stream),
            Some(gpu),
            Some(camera),
            Some(fleet),
            Some(window),
        ) = (
            &mut self.fire.owner,
            &mut self.fire.view,
            &self.city_motion,
            &self.mvp,
            &self.streaming,
            &mut self.gpu,
            self.camera,
            fleet,
            &self.window,
        )
        else {
            return Ok(());
        };
        if !gpu.renderer.fire_engines_ready(&owner.assets().body)
            || !gpu.renderer.fire_gear_ready(&owner.assets().body)
            || !gpu.renderer.fire_particles_ready(&owner.assets().body)
            || !(0..2).all(|member| {
                gpu.renderer.fire_people_ready(
                    member,
                    &owner.assets().fighters[member].source,
                    1024,
                )
            })
        {
            return Ok(());
        }
        let size = window.inner_size();
        let radius = self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        )?;
        let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,radius);
        let visible =
            |p: [f64; 2]| (p[0] - centre[0]).hypot(p[1] - centre[1]) <= radius + 10.;
        let world = GroundView::new(&mvp.world, Some(stream));
        let eye = matches!(self.cockpit.map(|c| c.body), Some(CockpitBody::Fire(_)));
        view.update(
            owner,
            self.service_packets.as_mut().context("same global service packet scratch")?,
            self.fire.sources.as_deref().context("same Source Fire target frame")?,
            motion,
            &self.player_vehicle,
            &self.game,
            &world,
            &mut gpu.renderer,
            self.game.view != View::Overhead,
            fleet,
            eye,
            self.progress.clock.night(),
            self.weather.borrow().time,
            &visible,
            &|v| if peers.view.is_some() { peers.vehicle(v) } else { visible([v.car.x, v.car.y]) },
            &mut|id,at,lamps|self.car_areas.pack(id.encoded(),at,lamps,&world),
            &mvp.avatar,claims.as_ref(),&mvp.world.index,self.scene_epoch,
        )?;
        if let Some(particles) = &mut self.fire.particles {
            let sky = self
                .sky_state
                .as_ref()
                .context("same-frame Source sprite atmosphere")?;
            gpu.renderer
                .update_fire_particles(&owner.assets().body, particles.packets(sky.atmosphere.tint,sky.lighting.exposure,gpu.config.height)?)?;
        }
        Ok(())
    }
    pub(crate) fn fire_precredit_ready(&mut self) -> Result<bool> {
        if !self.options.fire_brigade {
            self.fire.precredit_pages = Default::default();
            return Ok(true);
        }
        if self.fire.pending() { return Ok(true); }
        self.fire.precredit_pages = Default::default();
        let (
            Some(owner),
            Some(assets),
            Some(stream),
            Some(mvp),
            Some(gpu),
            Some(camera),
            Some(window),
        ) = (
            &self.fire.owner,
            &self.fire.assets,
            &self.streaming,
            &self.mvp,
            &self.gpu,
            self.camera,
            &self.window,
        )
        else {
            return Ok(false);
        };
        {
            let mut waits = self.fire.waits.borrow_mut();
            waits.target = None;
            waits.nav.clear();
        }
        let world = GroundView::new(&mvp.world, Some(stream));
        let size = window.inner_size();
        let radius = self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        )?;
        let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,radius);
        let ground = RefCell::default();
        let env = Environment {
            ground: Some(&ground),
            world: &world,
            stream,
            renderer: Some(&gpu.renderer),
            assets:Some(assets),
            centre,
            radius,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            waits: &self.fire.waits,
            population: 1024,
        };
        use native_fire::Environment as _;
        if !env.pictures_ready(assets, owner.crew().len())? {
            return Ok(false);
        }
        // Keep checked ground and each first missing site until the live
        // engines and crew have support in a single pass.
        let mut scope = |a,b,pad| env.scope(a,b,pad);
        let mut ready = true;
        for r in owner.rigs() {
            ready &= r.policy_ready(&mut scope, |at,radius| env.navigation_scope(at,radius))?;
        }
        for m in owner.crew() {
            ready &= scope(m.policy.point, m.policy.point, 36.)?;
        }
        let mut pages = ground.into_inner();
        if ready { pages.release_claim(); }
        self.fire.precredit_pages = pages;
        Ok(ready)
    }
    /// Source object references exist independently of the Fire renderer.
    /// Nothing is detached/adopted until the real common destination is paid.
    pub(crate) fn prepare_source_retention(&mut self)->Result<bool>{
        let Some(ids)=self.city_ids.as_ref()else{return Ok(true);};
        let Some(stream)=self.streaming.as_ref()else{return Ok(false);};
        self.fire.prepare_semantic_owner(self.scene_epoch,&stream.navigation.drive,ids,&stream.cache)
    }
    pub(crate) fn prepare_fire(&mut self) -> Result<()> {
        if !self.prepare_source_retention()?{return Ok(());}
        let actual_claims=self.current_service_claims();
        if self.options.fire_brigade||self.options.player_helicopters {
            if self.fire.epoch!=Some(self.scene_epoch){self.fire.replace_scene(self.scene_epoch);}
            if let (Some(stream),Some(ids))=(&self.streaming,&self.city_ids){
                let population=ids.capacity();
                if self.fire.fires.is_none(){self.fire.fires=Some(Box::new(native_fires::State::new(&stream.navigation.drive,population)?));}
                if self.fire.particles.is_none(){self.fire.particles=Some(Box::new(native_fire_particles::Particles::new(&stream.navigation.drive,self.scene_epoch)?));}
            }
        }
        if !self.options.fire_brigade {
            return Ok(());
        }
        let Some(stream) = &mut self.streaming else {
            return Ok(());
        };
        if self
            .fire
            .cpu
            .as_ref()
            .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
        {
            self.fire.assets = None;
            self.fire.cpu = None;
            self.fire.compact = false;
            self.fire.gpu_attempt = None;
        }
        if self.fire.epoch != Some(self.scene_epoch) {
            self.fire.replace_scene(self.scene_epoch);
        }
        if self.options.ambulances && (!self.medical.compact_for_services()) {
            return Ok(());
        }
        if self.fire.assets.is_none()
            && self.fire.pending.is_none()
            && self.fire.error.is_none()
            && let Some(cpu) = stream
                .cache
                .reserve_temporary_cpu(native_fire_assets::Assets::staging_bound())
        {
            let permit = Arc::new(cpu);
            let cancel = Arc::new(AtomicBool::new(false));
            self.fire.serial = self
                .fire
                .serial
                .checked_add(1)
                .context("fire preparation serial")?;
            let key = JobKey {
                scope: self.fire.scope.clone(),
                serial: self.fire.serial,
                epoch: self.scene_epoch,
            };
            self.fire.pending = Some(Pending {
                key: key.clone(),
                cancel: cancel.clone(),
            });
            let source = self.options.assets.clone();
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            // The actual escaping blocking worker owns its guard. Cancellation
            // cannot detach decoding from its charged208MiB preparation bound.
            self.runtime.spawn_blocking(move || {
                let result = handle
                    .block_on(async {
                        let source = assets::Assets::new(&source)?;
                        native_fire_assets::Assets::prepare(&source, &cancel).await
                    })
                    .map_err(|e| format!("{e:#}"));
                let _ = proxy.send_event(Event::FirePrepared(Box::new(Completed {
                    key,
                    result,
                    _permit: permit,
                })));
            });
        }
        let Some(assets) = self.fire.assets.clone() else {
            return Ok(());
        };
        if let Some(gpu) = &mut self.gpu {
            let ready = gpu.renderer.fire_engines_ready(&assets.body)
                && gpu.renderer.fire_gear_ready(&assets.body)
                && gpu.renderer.fire_particles_ready(&assets.body)
                && (0..2).all(|member| {
                    gpu.renderer
                        .fire_people_ready(member, &assets.fighters[member].source, 1024)
                });
            // A live service on this renderer already paid for its immutable assets.
            // Recheck the retained byte invoice on installation or recovery only.
            if ready && self.fire.compact && self.fire.owner.is_some() {
                return Ok(());
            }
            if !ready
                && !self
                    .fire
                    .gpu_attempt
                    .as_ref()
                    .is_some_and(|o| o.current(&gpu.renderer))
            {
                let preparation_bytes = sop_render::fire_service::PREPARATION_CPU_BYTES;
                let held = self.fire.cpu.as_ref().map_or(0, |p| p.bytes());
                // Startup's escaping decode permit already backs this phase.
                // Recovery takes a real additional temporary credit; waiting
                // never reallocates first or spends a future release.
                let extra = if held >= assets.retained_bytes() + preparation_bytes {
                    None
                } else {
                    let Some(permit) = stream.cache.reserve_temporary_cpu(preparation_bytes) else {
                        return Ok(());
                    };
                    Some(permit)
                };
                let _gpu_preparation = extra;
                {
                    let mut funding=stream.actor_funding();let cache=funding.cache;
                    let ready=self.runtime.block_on(async{for role in &assets.fighters{if !gpu.renderer.prepare_source_avatar_immutable(cache,role,&mut|bytes|funding.reserve(bytes)).await?{return Ok::<bool,anyhow::Error>(false);}}Ok(true)})?;
                    if !ready{return Ok(());}
                    if gpu.service_candidate_credit[1].is_none(){let quote=native_service_gpu::Quote::fire(&gpu.renderer,&assets)?;let Some(credit)=native_service_gpu::Credit::reserve(&mut funding,quote)?else{return Ok(());};gpu.service_candidate_credit[1]=Some(credit);}
                    gpu.service_candidate_credit[1].as_mut().expect("actual funded service candidate").begin(&gpu.renderer.device);
                }
                self.fire.gpu_attempt = Some(gpu.renderer.owner_stamp());
                // Body/glass share one lane, with one each for LED and halo.
                // The fourth lane can prepare equipment only after funding
                // both its concurrent scratch and the complete GPU quote.
                let concurrent = crate::native_transport_gpu::available(&gpu.renderer)
                    .then(|| stream.cache.reserve_temporary_cpu(preparation_bytes))
                    .flatten();
                let result = (|| {
                    let _phase = crate::native_cpu_phase("prepare_fire_gpu");
                    let runtime = &self.runtime;
                    let renderer = &gpu.renderer;
                    let source = &assets.body;
                    let (body, equipment) = crate::native_transport_gpu::prepare(
                        || {
                            let _body = crate::native_cpu_phase("prepare_fire_body_gpu");
                            runtime.block_on(renderer.prepare_fire_engines(source))
                        },
                        concurrent.is_some().then_some(|| {
                            let _equipment = crate::native_cpu_phase("prepare_fire_equipment_gpu");
                            let gear = runtime.block_on(renderer.prepare_fire_gear(source))?;
                            let particles = runtime.block_on(renderer.prepare_fire_particles(source));
                            Ok::<_, anyhow::Error>((gear, particles))
                        }),
                    );
                    gpu.renderer.install_fire_engines(body?, source)?;
                    if let Some(equipment) = equipment {
                        let (gear, particles) = equipment?;
                        gpu.renderer.install_fire_gear(gear, source)?;
                        gpu.renderer.install_fire_particles(particles?, source)?;
                    } else {
                        let gear = runtime.block_on(gpu.renderer.prepare_fire_gear(source))?;
                        gpu.renderer.install_fire_gear(gear, source)?;
                        let particles = runtime.block_on(gpu.renderer.prepare_fire_particles(source))?;
                        gpu.renderer.install_fire_particles(particles, source)?;
                    }
                    for (member, role) in assets.fighters.iter().enumerate() {
                        let people = runtime.block_on(gpu.renderer.prepare_fire_people(role, 1024))?;
                        gpu.renderer
                            .install_fire_people(member, people, &role.source)?;
                    }
                    Ok::<(), anyhow::Error>(())
                })();
                drop(concurrent);
                if result.is_ok(){self.runtime.block_on(gpu.renderer.wait_source_preparation())?;let actual=gpu.renderer.fire_engine_status().map_or(0,|p|p.buffers+p.textures)+gpu.renderer.fire_people_status().map_or(0,|p|p.buffers+p.textures)+gpu.renderer.fire_gear_status().map_or(0,|p|p.buffers)+gpu.renderer.fire_particle_status().map_or(0,|p|p.buffers);gpu.service_candidate_credit[1].as_mut().expect("actual funded service candidate").acknowledged(actual)?;gpu.service_credit[1]=gpu.service_candidate_credit[1].take();}
                self.fire.gpu_error = result.err().map(|e| format!("{e:#}"));
            }
            let gpu_cpu = gpu.renderer.fire_engine_status().map_or(0, |p| p.cpu)
                + gpu.renderer.fire_people_status().map_or(0, |p| p.cpu)
                + gpu.renderer.fire_gear_status().map_or(0, |p| p.cpu)
                + gpu.renderer.fire_particle_status().map_or(0, |p| p.cpu);
            ensure!(
                gpu_cpu <= 16 * 1024 * 1024,
                "fire actual retained renderer CPU invoice"
            );
            if !self.fire.compact
                && ready
                && let Some(cpu) = self.fire.cpu.as_mut().and_then(Arc::get_mut)
            {
                // The actual child has returned and no reader/worker can retain
                // this exclusive guard. Shrink the SAME paid credit in place;
                // compaction never needs a second overlapping reservation.
                cpu.shrink_to(assets.retained_bytes() + gpu_cpu + 4096)?;
                self.fire.compact = true;
            }
        }
        if self.fire.owner.is_none()
            && let Some(traffic) = &self.city_traffic
        {
            if !native_service_packets::Packets::prepare_room(&mut self.service_packets,&stream.navigation.drive,actual_claims.as_ref(),self.options.stream)?{return Ok(());}
            let owner = native_fire::State::new(&stream.navigation, traffic, assets)?;
            let view = native_fire_view::View::new_owned(
                stream.navigation.drive.budget(),
                traffic.police_ids().capacity(),
            )?;
            self.fire.owner = Some(Box::new(owner));
            self.fire.view = Some(view);
        }
        Ok(())
    }
}
