//! Ambulance application resources and explicit retained Source-prefix credit.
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
    result: Result<Arc<native_medical_assets::Assets>, String>,
    _permit: Arc<TemporaryCpu>,
}
#[derive(Clone, Copy)]
pub(crate) struct Prefix {
    pub epoch: u32,
    pub dt: f64,
    pub stamp: u64,
    pub me: [f64; 2],
    pub camera: Camera,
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
            nearby: NearbyTiles::new(128).expect("bounded medical source regions"),
            target: None,
            nav: Vec::with_capacity(128),
        }
    }
}
#[derive(Default)]
pub(crate) struct State {
    pub owner: Option<Box<native_medical::State>>,
    pub view: Option<Box<native_medical_view::View>>,
    pub assets: Option<Arc<native_medical_assets::Assets>>,
    scope: Arc<()>,
    serial: u64,
    pending: Option<Pending>,
    cpu: Option<Arc<TemporaryCpu>>,
    compact: bool,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub credit: Option<Prefix>,
    pub waits: RefCell<Waits>,
    epoch: Option<u32>,
}
// Production owners/retirement/impact tables are also charged by their Graph
// budgets. Keep their conservative Scene wrapper double-charge inside the
// already reserved32KiB; the separate fire phase remains available unchanged.
const _: () = assert!(
    std::mem::size_of::<State>()
        + std::mem::size_of::<native_medical::State>()
        + sop_core::ambulance::RETAINED_RIGS * std::mem::size_of::<native_medical::Rig>()
        + std::mem::size_of::<native_medical_view::View>()
        + std::mem::size_of::<Option<native_city_continuation::CityContinuation>>()
        <= 32 * 1024
);
impl State {
    /// Serialise actual cold responder-bank recipes without reserving two
    /// simultaneous208MiB workers. The shared cache/permit remains the owner.
    pub(crate) fn compact_for_services(&self)->bool{self.assets.is_some()&&self.compact&&self.pending.is_none()}
    pub fn pending(&self) -> bool {
        self.credit.is_some()
    }
    pub fn source_target(&self) -> Option<[f64; 2]> {
        self.waits.borrow().target
    }
    pub fn navigation_tiles(&self) -> std::cell::Ref<'_, [TileId]> {
        std::cell::Ref::map(self.waits.borrow(), |w| w.nav.as_slice())
    }
    pub fn replace_scene(&mut self, epoch: u32) {
        if let Some(p) = self.pending.take() {
            p.cancel.store(true, Ordering::Release);
        }
        self.owner = None;
        self.view = None;
        self.credit = None;
        self.epoch = Some(epoch);
        self.waits = Default::default();
        // A new semantic scene cancels policy and bodies. Assets remain only
        // while their real cache charge is still owned by the current cache.
        self.error = None;
        self.gpu_error = None;
        self.gpu_attempt = None;
    }
    pub fn rebind_presentation(&mut self, epoch: u32) -> Result<()> {
        ensure!(
            self.credit.is_none(),
            "settle actual medical Source prefix before rebind"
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
        serde_json::json!({"initialized":self.owner.is_some(),"assets_ready":self.assets.is_some(),"pending_source_prefix":self.credit.map(|c|c.stamp),"source_target":self.source_target(),"navigation_tiles":self.waits.borrow().nav,
            "loading":self.pending.is_some(),"error":self.error,"gpu_error":self.gpu_error,"cpu_credit":self.cpu.as_ref().map(|p|p.bytes()),
            "role_lod":self.view.as_ref().map(|v|v.role_status()),"runtime":self.owner.as_ref().map(|o|o.status()),"render":renderer.map(|r|serde_json::json!({"body":r.ambulance_status(),"crew":r.medical_people_status()}))})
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
    pub assets: &'a native_medical_assets::Assets,
    pub camera: Camera,
    pub radius: f64,
    pub signals: Option<&'a native_signal_placement::State>,
    pub clock: f64,
    pub waits: &'a RefCell<Waits>,
    pub population: usize,
}
impl<'a, 'b> native_medical::Environment for Environment<'a, 'b> {
    type World = GroundView<'b>;
    fn world(&self) -> &Self::World {
        self.world
    }
    fn offscreen(&self, p: [f64; 2]) -> bool {
        (p[0] - self.camera.eye[0]).hypot(p[1] + self.camera.eye[2]) > self.radius
    }
    fn pictures_ready(
        &self,
        assets: &native_medical_assets::Assets,
        people: usize,
    ) -> Result<bool, NetworkError> {
        if !assets.body.owns(&self.assets.body.identity())
            || !(0..2).all(|member| {
                assets.medics[member]
                    .source
                    .owns(&self.assets.medics[member].source.identity())
            })
            || people > self.population
        {
            return Err(NetworkError::Invalid("medical real model/population owner"));
        }
        Ok(self.renderer.is_some_and(|r| {
            r.ambulances_ready(&assets.body)
                && (0..2).all(|member| {
                    r.medical_people_ready(member, &assets.medics[member].source, self.population)
                })
        }))
    }
    fn scope(&self, a: [f64; 2], b: [f64; 2], padding: f64) -> Result<bool, NetworkError> {
        if !a.into_iter().chain(b).chain([padding]).all(f64::is_finite)
            || !(0. ..=36.).contains(&padding)
        {
            return Err(NetworkError::Invalid("medical actual source region"));
        }
        let lo = [a[0].min(b[0]) - padding, a[1].min(b[1]) - padding];
        let hi = [a[0].max(b[0]) + padding, a[1].max(b[1]) + padding];
        let Some(first) = self.stream.coverage.at(lo) else {
            return Err(NetworkError::Invalid("medical source region outside map"));
        };
        let Some(last) = self.stream.coverage.at(hi) else {
            return Err(NetworkError::Invalid("medical source region outside map"));
        };
        let count = first.cells_through(last).unwrap_or(u64::MAX);
        if count > 128 {
            return Err(NetworkError::Limit("medical whole source region"));
        }
        let mut ready = true;
        let mut waits = self.waits.borrow_mut();
        for x in first.0..=last.0 {
            for y in first.1..=last.1 {
                let tile = TileId(x, y);
                if !self.stream.cache.playable(tile) {
                    ready = false;
                    if waits.target.is_none() {
                        let index = self.stream.index();
                        waits.target = Some([
                            (f64::from(x) + 0.5) * index.tile - index.origin[0],
                            (f64::from(y) + 0.5) * index.tile - index.origin[1],
                        ]);
                    }
                }
            }
        }
        Ok(ready)
    }
    fn navigation_scope(&self, at: [f64; 2], radius: f64) -> Result<bool, NetworkError> {
        let mut waits = self.waits.borrow_mut();
        self.stream
            .coverage
            .around(at, radius, &mut waits.nearby)
            .map_err(|_| NetworkError::Limit("medical actual navigation coverage"))?;
        let ready = self.stream.navigation.near(&waits.nearby).is_ok();
        for i in 0..waits.nearby.entries().len() {
            let tile = waits.nearby.entries()[i].1;
            if !waits.nav.contains(&tile) {
                if waits.nav.len() == waits.nav.capacity() {
                    return Err(NetworkError::Limit(
                        "medical required navigation tile union",
                    ));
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
            .ok_or(NetworkError::Invalid("medical actual signals preparing"))?
            .against(p, h, far, self.clock)
            .map_err(|_| NetworkError::Invalid("medical actual signals preparing"))
    }
}
impl App {
    pub(crate) fn medical_status(&self) -> serde_json::Value {
        let mut status = self.medical.status(self.gpu.as_ref().map(|g| &g.renderer));
        status["requested"] = self.options.ambulances.into();
        status["owned"]=self.player_vehicle.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_ambulance_body(&self.game.car)).map(|id|serde_json::json!({"id":id,"driving":self.game.driving,"beacon":self.game.car.beacon.unwrap_or(sop_core::driving::Beacon::Lights),"draw_dents":self.gpu.as_ref().and_then(|g|g.renderer.ambulance_draw_dents(id.encoded()))})).unwrap_or(serde_json::Value::Null);
        status
    }
    pub(crate) fn medical_key(&mut self, key: KeyCode) -> bool {
        if key != KeyCode::KeyX
            || !self.game.driving
            || self.player_vehicle.city_id().is_none()
            || !sop_core::traffic::CityVehicle::supported_ambulance_body(&self.game.car)
        {
            return false;
        }
        if self.medical.pending() || self.game.paused || self.game.boarding.active() {
            return true;
        }
        use sop_core::driving::Beacon;
        self.game.car.beacon = Some(match self.game.car.beacon.unwrap_or(Beacon::Lights) {
            Beacon::Lights => Beacon::Siren,
            Beacon::Siren => Beacon::Off,
            Beacon::Off => Beacon::Lights,
        });
        true
    }
    pub(crate) fn refresh_medical_view(&mut self) -> Result<()> {
        if self.medical.owner.is_none(){return Ok(());}
        if self.population_picture_held()?||self.city_continuation.is_some(){
            if let(Some(owner),Some(view),Some(mvp),Some(gpu))=(&self.medical.owner,&self.medical.view,&self.mvp,&mut self.gpu)&&gpu.renderer.ambulances_ready(&owner.assets().body)&&(0..2).all(|m|gpu.renderer.medical_people_ready(m,&owner.assets().medics[m].source,1024)){view.replay(owner.assets(),&mvp.avatar,&mvp.world.index,self.scene_epoch,&mut gpu.renderer)?;}return Ok(());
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
            Some(window),
        ) = (
            &mut self.medical.owner,
            &mut self.medical.view,
            &self.city_motion,
            &self.mvp,
            &self.streaming,
            &mut self.gpu,
            self.camera,
            &self.window,
        )
        else {
            return Ok(());
        };
        if !gpu.renderer.ambulances_ready(&owner.assets().body)
            || !(0..2).all(|member| {
                gpu.renderer.medical_people_ready(
                    member,
                    &owner.assets().medics[member].source,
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
        let visible =
            |p: [f64; 2]| (p[0] - camera.eye[0]).hypot(p[1] + camera.eye[2]) <= radius + 10.;
        let world = GroundView::new(&mvp.world, Some(stream));
        let eye = matches!(self.cockpit.map(|c| c.body), Some(CockpitBody::Medical(_)));
        view.update(
            owner,
            self.service_packets.as_mut().context("same global service packet scratch")?,
            motion,
            &self.player_vehicle,
            &self.game,
            &world,
            &mut gpu.renderer,
            self.game.view != View::Overhead,
            eye,
            self.progress.clock.night(),
            self.progress.clock.t,
            &visible,
            &mut|id,at,lamps|self.car_areas.pack(id.encoded(),at,lamps,&world),
            &mvp.avatar,claims.as_ref(),&mvp.world.index,self.scene_epoch,
        )
    }
    pub(crate) fn medical_precredit_ready(&mut self) -> Result<bool> {
        if !self.options.ambulances || self.medical.pending() {
            return Ok(true);
        }
        let (
            Some(owner),
            Some(assets),
            Some(stream),
            Some(mvp),
            Some(gpu),
            Some(camera),
            Some(window),
        ) = (
            &self.medical.owner,
            &self.medical.assets,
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
            let mut waits = self.medical.waits.borrow_mut();
            waits.target = None;
            waits.nav.clear();
        }
        let world = GroundView::new(&mvp.world, Some(stream));
        let size = window.inner_size();
        let radius = self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        )?;
        let env = Environment {
            world: &world,
            stream,
            renderer: Some(&gpu.renderer),
            assets,
            camera,
            radius,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            waits: &self.medical.waits,
            population: 1024,
        };
        use native_medical::Environment as _;
        if !env.pictures_ready(assets, owner.crew().len())? {
            return Ok(false);
        }
        let mut ready = true;
        for r in owner.rigs() {
            let p = [r.vehicle.car.x, r.vehicle.car.y];
            ready &= env.scope(p, p, 16.)?
                && env.scope(p, r.patient.point, 1.)?
                && env.navigation_scope(p, 431.)?
                && env.navigation_scope(r.patient.point, 101.)?;
        }
        for m in owner.crew() {
            ready &= env.scope(m.policy.point, m.policy.point, 36.)?;
        }
        Ok(ready)
    }
    pub(crate) fn prepare_medical(&mut self) -> Result<()> {
        let actual_claims=self.current_service_claims();
        if !self.options.ambulances {
            return Ok(());
        }
        let Some(stream) = &mut self.streaming else {
            return Ok(());
        };
        if self
            .medical
            .cpu
            .as_ref()
            .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
        {
            self.medical.assets = None;
            self.medical.cpu = None;
            self.medical.compact = false;
            self.medical.gpu_attempt = None;
        }
        if self.medical.epoch != Some(self.scene_epoch) {
            self.medical.replace_scene(self.scene_epoch);
        }
        if self.medical.assets.is_none()
            && self.medical.pending.is_none()
            && self.medical.error.is_none()
            && let Some(cpu) = stream
                .cache
                .reserve_temporary_cpu(native_medical_assets::Assets::staging_bound())
        {
            let permit = Arc::new(cpu);
            let cancel = Arc::new(AtomicBool::new(false));
            self.medical.serial = self
                .medical
                .serial
                .checked_add(1)
                .context("medical preparation serial")?;
            let key = JobKey {
                scope: self.medical.scope.clone(),
                serial: self.medical.serial,
                epoch: self.scene_epoch,
            };
            self.medical.pending = Some(Pending {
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
                        native_medical_assets::Assets::prepare(&source, &cancel).await
                    })
                    .map_err(|e| format!("{e:#}"));
                let _ = proxy.send_event(Event::MedicalPrepared(Box::new(Completed {
                    key,
                    result,
                    _permit: permit,
                })));
            });
        }
        let Some(assets) = self.medical.assets.clone() else {
            return Ok(());
        };
        if let Some(gpu) = &mut self.gpu {
            let ready = gpu.renderer.ambulances_ready(&assets.body)
                && (0..2).all(|member| {
                    gpu.renderer
                        .medical_people_ready(member, &assets.medics[member].source, 1024)
                });
            if !ready
                && !self
                    .medical
                    .gpu_attempt
                    .as_ref()
                    .is_some_and(|o| o.current(&gpu.renderer))
            {
                let preparation_bytes = sop_render::ambulance_service::PREPARATION_CPU_BYTES;
                let held = self.medical.cpu.as_ref().map_or(0, |p| p.bytes());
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
                    let ready=self.runtime.block_on(async{for role in &assets.medics{if !gpu.renderer.prepare_source_avatar_immutable(cache,role,&mut|bytes|funding.reserve(bytes)).await?{return Ok::<bool,anyhow::Error>(false);}}Ok(true)})?;
                    if !ready{return Ok(());}
                    if gpu.service_candidate_credit[0].is_none(){let quote=native_service_gpu::Quote::medical(&gpu.renderer,&assets)?;let Some(credit)=native_service_gpu::Credit::reserve(&mut funding,quote)?else{return Ok(());};gpu.service_candidate_credit[0]=Some(credit);}
                    gpu.service_candidate_credit[0].as_mut().expect("actual funded service candidate").begin(&gpu.renderer.device);
                }
                self.medical.gpu_attempt = Some(gpu.renderer.owner_stamp());
                let result = self.runtime.block_on(async {
                    let body = gpu.renderer.prepare_ambulances(&assets.body).await?;
                    gpu.renderer.install_ambulances(body, &assets.body)?;
                    for (member, role) in assets.medics.iter().enumerate() {
                        let people = gpu.renderer.prepare_medical_people(role, 1024).await?;
                        gpu.renderer
                            .install_medical_people(member, people, &role.source)?;
                    }
                    Ok::<(), anyhow::Error>(())
                });
                if result.is_ok(){self.runtime.block_on(gpu.renderer.wait_source_preparation())?;let actual=gpu.renderer.ambulance_status().map_or(0,|p|p.buffers+p.textures)+gpu.renderer.medical_people_status().map_or(0,|p|p.buffers+p.textures);gpu.service_candidate_credit[0].as_mut().expect("actual funded service candidate").acknowledged(actual)?;gpu.service_credit[0]=gpu.service_candidate_credit[0].take();}
                self.medical.gpu_error = result.err().map(|e| format!("{e:#}"));
            }
            let gpu_cpu = gpu.renderer.ambulance_status().map_or(0, |p| p.cpu)
                + gpu.renderer.medical_people_status().map_or(0, |p| p.cpu);
            ensure!(
                gpu_cpu <= 16 * 1024 * 1024,
                "medical actual retained renderer CPU invoice"
            );
            if !self.medical.compact
                && ready
                && let Some(cpu) = self.medical.cpu.as_mut().and_then(Arc::get_mut)
            {
                // The actual child has returned and no reader/worker can retain
                // this exclusive guard. Shrink the SAME paid credit in place;
                // compaction never needs a second overlapping reservation.
                cpu.shrink_to(assets.retained_bytes() + gpu_cpu + 4096)?;
                self.medical.compact = true;
            }
        }
        if self.medical.owner.is_none()
            && let Some(traffic) = &self.city_traffic
        {
            if !native_service_packets::Packets::prepare_room(&mut self.service_packets,&stream.navigation.drive,actual_claims.as_ref(),self.options.stream)?{return Ok(());}
            let owner = native_medical::State::new(&stream.navigation, traffic, assets)?;
            let view = native_medical_view::View::new_owned(
                stream.navigation.drive.budget(),
                traffic.police_ids().capacity(),
            )?;
            self.medical.owner = Some(Box::new(owner));
            self.medical.view = Some(view);
        }
        Ok(())
    }
}

impl App {
    /// Ordinary E uses the same Source nearest-body/bag order. No special
    /// responder hotkey, fabricated driver or forced seat is introduced.
    pub(crate) fn medical_interact(&mut self) -> Result<bool> {
        if !self.options.ambulances
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.game.walker.flight.is_some()
            || self.medical.pending()
            || self.player_vehicle.city_id().is_some()
        {
            return Ok(false);
        }
        let (
            Some(owner),
            Some(assets),
            Some(stream),
            Some(mvp),
            Some(gpu),
            Some(traffic),
            Some((motion, _)),
            Some(police),
            Some(crowd),
            Some(camera),
            Some(window),
        ) = (
            &mut self.medical.owner,
            &self.medical.assets,
            &self.streaming,
            &self.mvp,
            &self.gpu,
            &self.city_traffic,
            &mut self.city_motion,
            &mut self.police.owner,
            &mut self.city_crowd,
            self.camera,
            &self.window,
        )
        else {
            return Ok(false);
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let foot = &self.game.walker_support;
        let at = [self.game.walker.x, self.game.walker.y];
        let mut best = f64::INFINITY;
        let mut selected = None;
        let mut inspect = |id: Option<sop_core::city_identity::CityActorId>,
                           car: &sop_core::driving::Car,
                           support: &sop_core::support::Support,
                           medical: bool|
         -> Result<()> {
            if car.overturned() {
                return Ok(());
            }
            let gap = car.interaction_vehicle().gap(at);
            if gap > 1.8 || gap >= best {
                return Ok(());
            }
            anyhow::ensure!(
                world.ready(car.x, car.y),
                "ordinary ambulance selection support preparing"
            );
            if sop_core::driving::body_contact::apart(foot.height, support.height) {
                return Ok(());
            }
            best = gap;
            selected = if medical { id } else { None };
            Ok(())
        };
        if self.player_vehicle.original_present() {
            inspect(None, &self.game.car, &self.game.car_support, false)?;
        }
        for v in motion.loose() {
            let v = v.vehicle();
            inspect(Some(v.id()), &v.car, &v.support, false)?;
        }
        for a in traffic.agents() {
            let v = a.vehicle();
            inspect(Some(v.id()), &v.car, &v.support, false)?;
        }
        for c in police.cars() {
            inspect(
                Some(c.vehicle.id()),
                &c.vehicle.car,
                &c.vehicle.support,
                false,
            )?;
        }
        if let Some(other)=&self.fire.owner { for r in other.rigs() { inspect(Some(r.vehicle.id()),&r.vehicle.car,&r.vehicle.support,false)?; } }
        for r in owner.rigs() {
            inspect(
                Some(r.vehicle.id()),
                &r.vehicle.car,
                &r.vehicle.support,
                true,
            )?;
        }
        let Some(id) = selected else {
            return Ok(false);
        };
        if self.carried_bag.carried().is_none()
            && self.cycle_contacts.as_ref().is_some_and(|c| {
                c.bags().iter().any(|b| {
                    (b.x - at[0]).hypot(b.y - at[1]) < 2.
                        && (b.x - at[0]).hypot(b.y - at[1]) <= best
                })
            })
        {
            return Ok(false);
        }
        let rig = owner.vehicle(id).context("actual selected medical rig")?;
        anyhow::ensure!(
            self.game
                .interaction_plan_for_car(&rig.car, &rig.support, &world)
                .is_some(),
            "actual ambulance door is unreachable"
        );
        anyhow::ensure!(
            rig.car.physical.is_none()
                && rig
                    .car
                    .external_motion
                    .is_some_and(|m| m.wheel_count == 4 && m.valid_wheels()),
            "actual ambulance finite body preparing"
        );
        if self.player_vehicle.original_present()
            && self
                .player_vehicle
                .retained_transform(native_motion::Key::Foreground)
                .is_none()
        {
            self.player_vehicle
                .prepare_original(&mut self.game, &world)
                .map_err(|e| anyhow::anyhow!("ambulance Original: {e:?}"))?;
        }
        self.player_vehicle
            .preflight_medical_entry(
                &self.game,
                owner.vehicle(id).unwrap(),
                &world,
                sop_core::crowd::Look::SOURCE_SELF,
            )
            .map_err(|e| anyhow::anyhow!("ordinary ambulance entry preparing: {e:?}"))?;
        let size = window.inner_size();
        let radius = self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        )?;
        let env = Environment {
            world: &world,
            stream,
            renderer: Some(&gpu.renderer),
            assets,
            camera,
            radius,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            waits: &self.medical.waits,
            population: 1024,
        };
        let stamp = owner
            .completed_stamp()
            .context("actual medical completed Source frame")?;
        let protected =
            traffic.mounted_riders() + motion.mounted_riders() + crowd.future_actor_obligations();
        let frame = native_medical::Frame {
            retirement:None,
            environment: &env,
            navigation: &stream.navigation,
            coverage: &stream.coverage,
            traffic,
            motion,
            routes: police.medical_routes(),
            crowd,
            me: at,
            view_radius: radius,
            dt: 0.,
            stamp,
            conditions: sop_core::vehicle::RoadConditions {
                wet: self.progress.weather.conditions().wet,
                snow: self.progress.weather.conditions().cover,
                street_snow: 1. - self.progress.weather.conditions().cleared,
                driven: false,
            },
            protected_ids: protected,
        };
        let Some(proof) = owner.prepare_takeover(id, &frame)? else {
            anyhow::bail!("actual ambulance crew/ground/presentation preparing");
        };
        let reservation = motion
            .reserve_city_control_slot(proof.id())
            .map_err(|e| anyhow::anyhow!("ambulance return reservation: {e:?}"))?;
        let vehicle = owner.take_vehicle(proof, &frame)?;
        if let Err(rejected) = self.player_vehicle.enter_medical(
            &mut self.game,
            reservation.attach(vehicle),
            motion,
            &world,
            sop_core::crowd::Look::SOURCE_SELF,
        ) {
            let error = self.player_vehicle.retain_bus_refusal(rejected);
            anyhow::bail!(
                "preflighted ambulance takeover changed, actual owner retained: {error:?}"
            );
        }
        self.controlled_appearance = Some(presentation::ControlledAppearance::from_owner(
            &self.game,
            &self.player_vehicle,
        )?);
        self.foreground_bodies = None;
        let crime_env = native_police_main::Environment {
            world: &world,
            stream,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            camera,
            radius,
            nearby: self.police.nearby.as_ref(),
        tracks:self.police.tracks.as_ref(),
        };
        police.crime(
            sop_core::police::Crime::Carjack,
            [self.game.car.x, self.game.car.y],
            None,
            &crime_env,
            self.city_traffic.as_mut().unwrap(),
            motion,
            crowd,
            &stream.navigation,
            &stream.coverage,
            self.lighting_state.map_or(0., |s| s.dark),
            &mut || self.random.draw(),
        )?;
        Ok(true)
    }
}
