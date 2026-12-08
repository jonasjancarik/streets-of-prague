//! Application ownership for the actual Refuse phase, assets and ordinary E.
//! Main keeps the sole Source clock/R2 step and common final Population tail.
use crate::*;
use anyhow::ensure;
use sop_core::{
    city_identity::ActorCapacity,
    network::NetworkError,
    traffic::{SpawnCandidate, SpawnSampler},
};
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
    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.scope, &other.scope)
            && self.serial == other.serial
            && self.epoch == other.epoch
    }
}
struct Pending {
    key: JobKey,
    cancel: Arc<AtomicBool>,
}
pub(crate) struct Completed {
    key: JobKey,
    result: Result<Arc<native_refuse_assets::Assets>, String>,
    _permit: Arc<TemporaryCpu>,
}
#[derive(Clone, Copy)]
pub(crate) struct Prefix {
    pub epoch: u32,
    pub dt: f64,
    pub stamp: u64,
    pub scope: (u64, u64),
    pub me: [f64; 2],
    pub camera: Camera,
    pub radius: f64,
}
#[derive(Default)]
pub(crate) struct Waits {
    pub target: Option<[f64; 2]>,
    pub scene: Option<[[f64; 2]; 2]>,
}
struct Send {
    capacity: Option<ActorCapacity>,
    candidate: Option<SpawnCandidate>,
    sampler: SpawnSampler,
    cursor: sop_core::traffic::SpawnCursor,
    _memory: sop_core::network::GraphMemory,
}
#[derive(Default)]
pub(crate) struct State {
    record_credit: Option<(
        sop_core::network::GraphMemory,
        sop_core::network::DriveGraphIdentity,
    )>,
    pub owner: Option<Box<native_refuse::State>>,
    pub view: Option<Box<native_refuse_view::View>>,
    pub assets: Option<Arc<native_refuse_assets::Assets>>,
    scope: Arc<()>,
    serial: u64,
    pending: Option<Pending>,
    cpu: Option<Arc<TemporaryCpu>>,
    compact: bool,
    gpu_attempt: Option<sop_render::RendererOwner>,
    epoch: Option<u32>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    pub credit: Option<Prefix>,
    pub navigation_scope: Option<(u64, u64)>,
    send: Option<Send>,
    pub waits: RefCell<Waits>,
    next_crew: u64,
    pub driver: Option<(sop_core::traffic::RefuseDriver, native_crowd::Driver)>,
    pub last_driver: Option<sop_core::city_identity::CityActorId>,
}
// This actual fixed physics-consumer record allowance is separately paid in
// the existing19MiB R2 category; all growable logical jobs remain Graph-owned.
pub(crate) const REFUSE_WRAPPER_ACTUAL:usize = {
    let bytes = std::mem::size_of::<State>()
        + std::mem::size_of::<native_refuse::State>()
        + std::mem::size_of::<native_refuse_view::View>();
    #[cfg(feature = "rapier-physics")]
    let bytes = bytes
        + 2 * (std::mem::size_of::<native_police::r2_bounds::Cache>()
            + 2 * std::mem::size_of::<usize>());
    bytes
};
const _:()=assert!(REFUSE_WRAPPER_ACTUAL<=native_motion::REFUSE_WRAPPER_BYTES);
impl State {
    pub(crate) const fn send_record_bytes()->usize {std::mem::size_of::<Send>()}
    pub fn pending(&self) -> bool {
        self.credit.is_some()
    }
    pub fn target(&self) -> Option<[f64; 2]> {
        self.waits
            .borrow()
            .target
            .or_else(|| {
                self.waits
                    .borrow()
                    .scene
                    .map(|b| [(b[0][0] + b[1][0]) / 2., (b[0][1] + b[1][1]) / 2.])
            })
            .or_else(|| {
                self.view.as_ref().and_then(|v| {
                    v.needed
                        .map(|b| [(b[0][0] + b[1][0]) / 2., (b[0][1] + b[1][1]) / 2.])
                })
            })
            .or_else(|| self.owner.as_ref().and_then(|o| o.r2_needed))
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
    pub fn replace_scene(&mut self, epoch: u32) {
        if let Some(p) = self.pending.take() {
            p.cancel.store(true, Ordering::Release);
        }
        if let Some(owner) = self.owner.take() {
            self.next_crew = owner.next_crew();
        }
        self.record_credit = None;
        self.view = None;
        self.credit = None;
        self.send = None;
        self.navigation_scope = None;
        self.driver = None;
        self.waits = Default::default();
        self.epoch = Some(epoch);
        self.error = None;
        self.gpu_error = None;
        self.gpu_attempt = None;
    }
    pub fn rebind_presentation(&mut self, epoch: u32) -> Result<()> {
        ensure!(
            self.credit.is_none() && self.navigation_scope.is_none(),
            "settle actual Refuse prefix before semantic presentation rebind"
        );
        self.epoch = Some(epoch);
        self.gpu_attempt = None;
        Ok(())
    }
    pub fn status(&self, renderer: Option<&Renderer>) -> serde_json::Value {
        serde_json::json!({"initialized":self.owner.is_some(),"assets_ready":self.assets.is_some(),"loading":self.pending.is_some(),"error":self.error,"gpu_error":self.gpu_error,"pending_source_prefix":self.credit.map(|c|c.stamp),"navigation_scope":self.navigation_scope,"driver_pending":self.driver.is_some(),"last_driver":self.last_driver,"target":self.target(),"cpu_credit":self.cpu.as_ref().map(|p|p.bytes()),"role_lod":self.view.as_ref().map(|v|v.role_status()),"runtime":self.owner.as_ref().map(|o|o.status()),"render":renderer.map(|r|serde_json::json!({"crew":r.refuse_people_status(),"bins":r.refuse_bin_status()}))})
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
    pub retired: &'a [sop_core::traffic::CityVehicle],
    pub world: &'a GroundView<'b>,
    pub stream: &'a Streaming,
    pub camera: Camera,
    pub radius: f64,
    pub waits: &'a RefCell<Waits>,
    pub tracks: Option<&'a native_police_main::TrackSource>,
}
impl<'a, 'b> native_refuse::Environment for Environment<'a, 'b> {
    type World = GroundView<'b>;
    fn retained_cart(&self,id:sop_core::city_identity::CityActorId)->Result<Option<sop_core::refuse::Cart>,NetworkError>{self.retired.iter().find(|v|v.id()==id).map(|v|sop_core::refuse::Cart::from_car(id,&v.car)).transpose()}
    fn world(&self) -> &Self::World {
        self.world
    }
    fn offscreen(&self, p: [f64; 2]) -> bool {
        (p[0] - self.camera.eye[0]).hypot(p[1] + self.camera.eye[2]) > self.radius
    }
    fn scope(&self, p: [f64; 2], padding: f64) -> Result<bool, NetworkError> {
        if !p.into_iter().chain([padding]).all(f64::is_finite) || !(0. ..=36.).contains(&padding) {
            return Err(NetworkError::Invalid("actual Refuse Source region"));
        }
        let Some(lo) = self.stream.coverage.at([p[0] - padding, p[1] - padding]) else {
            return Err(NetworkError::Invalid("Refuse indexed Source region absent"));
        };
        let Some(hi) = self.stream.coverage.at([p[0] + padding, p[1] + padding]) else {
            return Err(NetworkError::Invalid("Refuse indexed Source region absent"));
        };
        if lo.cells_through(hi).unwrap_or(u64::MAX) > 16 {
            return Err(NetworkError::Limit(
                "actual Refuse chosen Source tile envelope",
            ));
        }
        let mut ready = true;
        let mut waits = self.waits.borrow_mut();
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                if !self.stream.cache.playable(TileId(x, y)) {
                    ready = false;
                    if waits.target.is_none() {
                        let map = self.stream.index();
                        waits.target = Some([
                            (f64::from(x) + 0.5) * map.tile - map.origin[0],
                            (f64::from(y) + 0.5) * map.tile - map.origin[1],
                        ]);
                    }
                }
            }
        }
        Ok(ready)
    }
    fn tram_near(&self, p: [f64; 2], radius: f64) -> Result<bool, NetworkError> {
        match self
            .tracks
            .filter(|tracks| tracks.owns(self.stream.index()))
        {
            Some(tracks) => tracks.near(p, radius),
            None => Err(NetworkError::Invalid(
                "actual Refuse tram track source preparing",
            )),
        }
    }
}
impl App {
    pub(crate) fn prepare_refuse(&mut self) -> Result<()> {
        let actual_claims=self.current_service_claims();
        if !self.options.refuse {
            return Ok(());
        }
        let Some(stream) = &mut self.streaming else {
            return Ok(());
        };

        if self
            .refuse
            .cpu
            .as_ref()
            .is_some_and(|p| !stream.cache.owns_temporary_cpu(p))
        {
            let assets = self
                .refuse
                .assets
                .as_ref()
                .context("actual retained Refuse CPU owner")?;
            let picture_cpu = self.gpu.as_ref().map_or(0, |g| {
                g.renderer.refuse_people_status().map_or(0, |p| p.cpu)
                    + g.renderer.retained_refuse_bin_cpu_bytes()
            });
            let Some(next) = stream
                .cache
                .reserve_temporary_cpu(assets.retained_bytes() + picture_cpu + 4096)
            else {
                return Ok(());
            };
            self.refuse.cpu = Some(Arc::new(next));
            self.refuse.compact = true;
        }
        if self.refuse.epoch != Some(self.scene_epoch) {
            self.refuse.replace_scene(self.scene_epoch);
        }
        if self
            .refuse
            .record_credit
            .as_ref()
            .is_none_or(|(_, owner)| !stream.navigation.drive.owns_identity(owner))
        {
            let credit =
                stream.navigation.drive.budget().reserve_memory(
                    std::mem::size_of::<State>() + 2 * std::mem::size_of::<usize>(),
                )?;
            self.refuse.record_credit = Some((credit, stream.navigation.drive.identity()));
        }
        if self.refuse.assets.is_none()
            && self.refuse.pending.is_none()
            && self.refuse.error.is_none()
            && let Some(cpu) = stream
                .cache
                .reserve_temporary_cpu(native_refuse_assets::Assets::staging_bound())
        {
            let permit = Arc::new(cpu);
            let cancel = Arc::new(AtomicBool::new(false));
            self.refuse.serial = self
                .refuse
                .serial
                .checked_add(1)
                .context("Refuse preparation serial")?;
            let key = JobKey {
                scope: self.refuse.scope.clone(),
                serial: self.refuse.serial,
                epoch: self.scene_epoch,
            };
            self.refuse.pending = Some(Pending {
                key: key.clone(),
                cancel: cancel.clone(),
            });
            let source = self.options.assets.clone();
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = handle
                    .block_on(async {
                        let source = assets::Assets::new(&source)?;
                        native_refuse_assets::Assets::prepare(&source, &cancel).await
                    })
                    .map_err(|e| format!("{e:#}"));
                let _ = proxy.send_event(Event::RefusePrepared(Box::new(Completed {
                    key,
                    result,
                    _permit: permit,
                })));
            });
        }
        let Some(assets) = self.refuse.assets.clone() else {
            return Ok(());
        };
        if let Some(gpu) = &mut self.gpu {
            let ready = gpu.renderer.refuse_bins_ready(&assets.bins)
                && assets.workers.iter().enumerate().all(|(i, w)| {
                    gpu.renderer
                        .refuse_people_ready(i, &w.source, sop_core::refuse::FIGURES)
                });
            if !ready
                && !self
                    .refuse
                    .gpu_attempt
                    .as_ref()
                    .is_some_and(|o| o.current(&gpu.renderer))
            {
                let preparation = 16 * 1024 * 1024;
                let held = self.refuse.cpu.as_ref().map_or(0, |p| p.bytes());
                let extra = if held >= assets.retained_bytes() + preparation {
                    None
                } else {
                    let Some(p) = stream.cache.reserve_temporary_cpu(preparation) else {
                        return Ok(());
                    };
                    Some(p)
                };
                let _preparation = extra;
                gpu.renderer
                    .preflight_refuse_pictures([&assets.workers[0], &assets.workers[1]])?;
                {
                    let mut funding=stream.actor_funding();let cache=funding.cache;
                    let ready=self.runtime.block_on(async{for role in &assets.workers{if !gpu.renderer.prepare_source_avatar_immutable(cache,role,&mut|bytes|funding.reserve(bytes)).await?{return Ok::<bool,anyhow::Error>(false);}}Ok(true)})?;
                    if !ready{return Ok(());}
                    if gpu.service_candidate_credit[2].is_none(){let quote=native_service_gpu::Quote::refuse(&gpu.renderer,&assets)?;let Some(credit)=native_service_gpu::Credit::reserve(&mut funding,quote)?else{return Ok(());};gpu.service_candidate_credit[2]=Some(credit);}
                    gpu.service_candidate_credit[2].as_mut().expect("actual funded service candidate").begin(&gpu.renderer.device);
                }
                self.refuse.gpu_attempt = Some(gpu.renderer.owner_stamp());
                let result = self.runtime.block_on(async {
                    let bins = gpu.renderer.prepare_refuse_bins(&assets.bins).await?;
                    gpu.renderer.install_refuse_bins(bins, &assets.bins)?;
                    for (member, role) in assets.workers.iter().enumerate() {
                        let ready = gpu
                            .renderer
                            .prepare_refuse_people(role, sop_core::refuse::FIGURES)
                            .await?;
                        gpu.renderer
                            .install_refuse_people(member, ready, &role.source)?;
                    }
                    Ok::<(), anyhow::Error>(())
                });
                if result.is_ok(){self.runtime.block_on(gpu.renderer.wait_source_preparation())?;let actual=gpu.renderer.retained_refuse_bin_buffer_bytes()+gpu.renderer.refuse_people_status().map_or(0,|p|p.buffers+p.textures);gpu.service_candidate_credit[2].as_mut().expect("actual funded service candidate").acknowledged(actual)?;gpu.service_credit[2]=gpu.service_candidate_credit[2].take();}
                self.refuse.gpu_error = result.err().map(|e| format!("{e:#}"));
            }
            let cpu = gpu.renderer.refuse_people_status().map_or(0, |s| s.cpu)
                + gpu.renderer.retained_refuse_bin_cpu_bytes();
            ensure!(cpu <= 16 * 1024 * 1024, "Refuse retained picture CPU bound");
            if !self.refuse.compact
                && ready
                && let Some(credit) = self.refuse.cpu.as_mut().and_then(Arc::get_mut)
            {
                credit.shrink_to(assets.retained_bytes() + cpu + 4096)?;
                self.refuse.compact = true;
            }
        }
        if self.refuse.owner.is_none() && self.source_crowd.cold.is_none()
            && let Some(traffic) = &self.city_traffic
        {
            if !native_service_packets::Packets::prepare_room(&mut self.service_packets,&stream.navigation.drive,actual_claims.as_ref(),self.options.stream)?{return Ok(());}
            let mut owner = native_refuse::State::new(
                &stream.navigation.drive,
                traffic.police_ids().clone(),
                assets,
            )?;
            owner.restore_crew_counter(self.refuse.next_crew)?;
            self.refuse.view = Some(native_refuse_view::View::new_owned(
                stream.navigation.drive.budget(),
            )?);
            self.refuse.owner = Some(Box::new(owner));
        }
        Ok(())
    }
    pub(crate) fn refuse_ready(&self) -> bool {
        !self.options.refuse
            || self.refuse.error.is_none()
                && self.refuse.gpu_error.is_none()
                && self.refuse.owner.is_some()
                && self.streaming.as_ref().is_some_and(|s| {
                    self.police
                        .tracks
                        .as_ref()
                        .is_some_and(|t| t.owns(s.index()))
                })
                && self.refuse.assets.as_ref().is_some_and(|a| {
                    self.gpu.as_ref().is_some_and(|g| {
                        g.renderer.refuse_bins_ready(&a.bins)
                            && a.workers.iter().enumerate().all(|(i, w)| {
                                g.renderer.refuse_people_ready(
                                    i,
                                    &w.source,
                                    sop_core::refuse::FIGURES,
                                )
                            })
                    })
                })
    }
    pub(crate) fn refuse_status(&self) -> serde_json::Value {
        let mut status = self.refuse.status(self.gpu.as_ref().map(|g| &g.renderer));
        status["requested"] = self.options.refuse.into();
        status
    }
}

impl State {
    /// Existing positive Source credit and navigation topology remain linear;
    /// only a genuinely unknown selected query suspends this ordinary phase.
    #[allow(
        clippy::too_many_arguments,
        reason = "Refuse borrows the existing shared Source owners rather than creating a second mover or clock"
    )]
    pub(crate) fn advance<H: native_motion::HostBodies>(
        &mut self,
        prefix: Prefix,
        env: &Environment<'_, '_>,
        navigation: &navigation::Navigation,
        nearby: &NearbyTiles,
        traffic: &mut native_traffic::NativeTraffic,
        motion: &mut native_motion::NativeMotion,
        host: &mut H,
        queries: &impl native_mission_fetch::PlacementQueries,
        hour: f64,
        quiet: bool,
        ready: &mut impl FnMut(sop_core::vehicle::FourWheelClass) -> bool,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool> {
        use native_refuse::Environment as _;
        let owner = self
            .owner
            .as_mut()
            .context("actual preadmitted Refuse owner")?;
        let graph = &navigation.drive;
        let send = owner.begin(
            graph,
            native_refuse::Start {
                epoch: prefix.epoch,
                stamp: prefix.stamp,
                dt: prefix.dt,
                me: prefix.me,
                hour,
                quiet,
            },
        )?;
        if send {
            if self.send.is_none() && !owner.has_birth() {
                // Count and reserve the actual loaded neighborhood BEFORE its
                // escaping edge vector/selection cursor allocation or RNG.
                let near = navigation
                    .near(nearby)
                    .map_err(|_| anyhow::anyhow!("actual Refuse route receipts unavailable"))?;
                let eligible = |e: &&Arc<sop_core::network::DriveEdge>| {
                    sop_core::refuse::street(&e.raw().hw, e.raw().bridge, e.raw().tunnel)
                        && e.path().length() > 30.
                };
                let count = near.drive_shared().filter(eligible).count();
                ensure!(
                    count <= graph.budget().limits().candidates,
                    "Refuse actual candidate bound"
                );
                let capacity = match owner.reserve_crew() {
                    Ok(c) => Some(c),
                    Err(NetworkError::Limit(_)) => None,
                    Err(e) => return Err(e.into()),
                };
                if count == 0 || capacity.is_none() {
                    owner.sent()?;
                } else {
                    let memory = graph.budget().reserve_memory(State::send_record_bytes())?;
                    let overlap = graph.budget().reserve_memory(
                        count
                            .checked_mul(std::mem::size_of::<Arc<sop_core::network::DriveEdge>>())
                            .context("Refuse selected edge bytes")?,
                    )?;
                    let mut edges = Vec::new();
                    edges.try_reserve_exact(count)?;
                    edges.extend(near.drive_shared().filter(eligible).cloned());
                    let sampler = SpawnSampler::new(
                        graph,
                        edges,
                        sop_core::traffic::SpawnKind::Explicit("garbage".into()),
                    )?;
                    drop(overlap);
                    let cursor = sop_core::traffic::SpawnCursor::new(graph, &sampler);
                    self.send = Some(Send {
                        capacity,
                        candidate: None,
                        sampler,
                        cursor,
                        _memory: memory,
                    });
                }
            }
            if let Some(send) = &mut self.send {
                if !owner.has_birth() && send.candidate.is_none() {
                    match traffic.advance_refuse_candidate(
                        graph,
                        &send.sampler,
                        &mut send.cursor,
                        random,
                        &mut |point, _, _| {
                            let d = (point[0] - prefix.me[0]).hypot(point[1] - prefix.me[1]);
                            if !env.offscreen(point) || d <= 40. || d >= 330. {
                                return Ok(Some(false));
                            }
                            if !env.scope(point, 0.)? {
                                return Ok(None);
                            }
                            Ok(Some(env.world.base_cell(point[0], point[1]) != 255))
                        },
                    )? {
                        sop_core::traffic::SpawnProgress::Waiting(_) => return Ok(false),
                        sop_core::traffic::SpawnProgress::Empty => {
                            self.send = None;
                            owner.sent()?;
                        }
                        sop_core::traffic::SpawnProgress::Ready(candidate) => {
                            send.candidate = Some(candidate)
                        }
                    }
                }
                if let Some(send) = &mut self.send
                    && let Some(candidate) = send.candidate.take()
                {
                    match traffic.stage_refuse(
                        graph,
                        candidate,
                        Some(prefix.scope),
                        ready,
                        random,
                    )? {
                        native_traffic::RefuseConstruction::Blocked { candidate, gate } => {
                            match gate {
                                sop_core::traffic::AdmissionGate::BodyNotReady => {
                                    send.candidate = Some(candidate);
                                    return Ok(false);
                                }
                                sop_core::traffic::AdmissionGate::ActorCapacity
                                | sop_core::traffic::AdmissionGate::AgentCapacity => {
                                    drop(candidate);
                                    self.send = None;
                                    owner.sent()?;
                                }
                                _ => anyhow::bail!(
                                    "actual canonical Refuse constructor refused: {gate:?}"
                                ),
                            }
                        }
                        native_traffic::RefuseConstruction::Ready(actual) => owner.stage_birth(
                            traffic,
                            graph,
                            actual,
                            send.capacity
                                .take()
                                .context("actual reserved two-person Refuse crew")?,
                            random,
                        )?,
                    }
                }
            }
            if owner.has_birth() {
                match owner.finish_birth(traffic, graph, env.world, queries)? {
                    native_refuse::BirthOutcome::WaitingGround(b) => {
                        env.waits.borrow_mut().target =
                            Some([(b[0][0] + b[1][0]) / 2., (b[0][1] + b[1][1]) / 2.]);
                        return Ok(false);
                    }
                    native_refuse::BirthOutcome::WaitingScene(b) => {
                        env.waits.borrow_mut().scene = Some(b);
                        return Ok(false);
                    }
                    native_refuse::BirthOutcome::Occupied
                    | native_refuse::BirthOutcome::Published => self.send = None,
                }
            }
        }
        let mut frame = native_refuse::Frame {
            graph,
            traffic,
            motion,
            host,
            environment: env,
            epoch: prefix.epoch,
            stamp: prefix.stamp,
            dt: prefix.dt,
            me: prefix.me,
        };
        Ok(owner.update(&mut frame, random)?)
    }
}

impl App {
    /// The unpublished birth already owns its Source choice, crew credit and
    /// exact solved prefix. Re-publish its missing collider query AFTER normal
    /// actor-demand refresh, before Streaming plans required Source work.
    #[cfg(feature="rapier-physics")]
    pub(crate) fn prepare_refuse_birth_source(&mut self,continuation:Option<(u64,u64)>)->Result<()> {
        if !self.options.rapier_r2{return Ok(());}
        let Some(held)=self.city_continuation.filter(|c|c.phase==crate::native_city_continuation::Phase::Refuse)else{return Ok(());};
        let Some(bounds)=self.refuse.waits.borrow().scene else{return Ok(());};
        let prefix=self.refuse.credit.context("Refuse retained birth Source prefix absent")?;
        ensure!(held.epoch==self.scene_epoch&&prefix.epoch==held.epoch&&prefix.dt==held.dt
            &&continuation==Some(prefix.scope)&&self.refuse.navigation_scope==Some(prefix.scope)
            &&self.refuse.owner.as_ref().is_some_and(|o|o.has_birth()),"Refuse actual held birth/query owner");
        self.physics.prepare_sealed_car_placement(prefix.scope,bounds)?;
        Ok(())
    }
    pub(crate) fn refresh_refuse_view(&mut self) -> Result<bool> {
        if !self.options.refuse{return Ok(true);}
        if self.held_start_preview() && self.refuse.owner.is_none() {
            // No Refuse actors exist before the ordinary Start publication.
            // Authenticate the actual empty prepared banks, without creating a
            // gameplay owner or changing the normal live readiness contract.
            return Ok(self.refuse.error.is_none() && self.refuse.gpu_error.is_none()
                && self.refuse.assets.as_ref().is_some_and(|a| self.gpu.as_ref().is_some_and(|g|
                    g.renderer.refuse_bins_ready(&a.bins)
                    && a.workers.iter().enumerate().all(|(i,w)|
                        g.renderer.refuse_people_ready(i,&w.source,sop_core::refuse::FIGURES))
                    && g.renderer.refuse_bin_status().is_some_and(|s|s.visible==0)
                    && g.renderer.refuse_people_status().is_some_and(|s|s.visible==0))));
        }
        if self.population_picture_held()?||self.city_continuation.is_some(){
            if let(Some(owner),Some(view),Some(mvp),Some(gpu))=(&self.refuse.owner,&self.refuse.view,&self.mvp,&mut self.gpu)&&gpu.renderer.refuse_bins_ready(&owner.assets.bins)&&(0..2).all(|m|gpu.renderer.refuse_people_ready(m,&owner.assets.workers[m].source,sop_core::refuse::FIGURES)){view.replay(&owner.assets,&mvp.avatar,&mvp.world.index,self.scene_epoch,&mut gpu.renderer,self.game.view!=View::Overhead)?;}return Ok(true);
        }
        let actual_claims=self.current_service_claims();
        let claims=actual_claims.or_else(||self.options.stream.then_some(sop_core::presentation::avatar_claims::Selection{keys:[None;48],foreground:false}));
        if let Some(stream)=&self.streaming&&!native_service_packets::Packets::prepare_room(&mut self.service_packets,&stream.navigation.drive,actual_claims.as_ref(),self.options.stream)?{return Ok(false);}
        if !self.refuse_ready() {
            return Ok(false);
        }
        let (
            Some(owner),
            Some(view),
            Some(traffic),
            Some((motion, _)),
            Some(mvp),
            Some(stream),
            Some(gpu),
        ) = (
            &mut self.refuse.owner,
            &mut self.refuse.view,
            &self.city_traffic,
            &self.city_motion,
            &self.mvp,
            &self.streaming,
            &mut self.gpu,
        )
        else {
            return Ok(false);
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let mut base = self
            .player_vehicle
            .bodies(&mut self.game)
            .with_player_air(self.player_air.player_context());
        let host = native_police::Bodies::optional(&mut base, self.police.owner.as_mut())?
            .with_medical(self.medical.owner.as_deref_mut())?
            .with_fire(self.fire.owner.as_deref_mut())?;
        view.update(
            owner,
            self.service_packets
                .as_mut()
                .context("same global Refuse packet scratch")?,
            traffic,
            motion,
            &host,
            &world,
            &mut gpu.renderer,
            host.game().view != View::Overhead,
            1.,
            &mvp.avatar,claims.as_ref(),&mvp.world.index,self.scene_epoch,
        )?;
        let complete = view.needed.is_none();
        if complete {
            gpu.renderer
                .update_refuse_beacons(self.progress.clock.t, owner.lit_ids())?;
        }
        Ok(complete)
    }
}

/// Both actual Source cab drivers use the established reserved spawnAt cursor.
/// Their distinct private vacancy permits remain in their original owners.
pub(crate) fn driver<'a>(
    bus: &'a mut native_bus_main::State,
    refuse: &'a mut State,
) -> Option<&'a mut native_crowd::Driver> {
    if let Some((_, driver)) = &mut bus.driver {
        Some(driver)
    } else {
        refuse.driver.as_mut().map(|(_, driver)| driver)
    }
}
impl App {
    pub(crate) fn refuse_interact(&mut self) -> Result<bool> {
        if !self.options.refuse
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.game.walker.flight.is_some()
            || self.player_vehicle.city_id().is_some()
        {
            return Ok(false);
        }
        #[cfg(feature = "rapier-physics")]
        if self.r2_prefix.is_some() {
            return Ok(true);
        }
        ensure!(
            self.refuse.driver.is_none() && self.bus_service.driver.is_none(),
            "actual Source cab driver already reserved"
        );
        let (
            Some(owner),
            Some(stream),
            Some(mvp),
            Some(traffic),
            Some((motion, _)),
            Some(crowd),
            Some(camera),
            Some(window),
        ) = (
            &mut self.refuse.owner,
            &self.streaming,
            &self.mvp,
            &mut self.city_traffic,
            &mut self.city_motion,
            &mut self.city_crowd,
            self.camera,
            &self.window,
        )
        else {
            return Ok(false);
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let at = [self.game.walker.x, self.game.walker.y];
        let foot = &self.game.walker_support;
        let mut best = f64::INFINITY;
        let mut selected = None;
        let mut inspect = |id: Option<sop_core::city_identity::CityActorId>,
                           car: &sop_core::driving::Car,
                           support: &sop_core::support::Support|
         -> Result<()> {
            if car.burnt == Some(true) || car.overturned() {
                return Ok(());
            }
            let gap = car.interaction_vehicle().gap(at);
            if gap > 1.8 || gap >= best {
                return Ok(());
            }
            ensure!(
                world.ready(car.x, car.y),
                "ordinary Refuse selection support preparing"
            );
            if sop_core::driving::body_contact::apart(foot.height, support.height) {
                return Ok(());
            }
            best = gap;
            selected = id.filter(|_| {
                car.four_wheel()
                    .is_some_and(|p| p.class == sop_core::vehicle::FourWheelClass::Garbage)
            });
            Ok(())
        };
        if self.player_vehicle.original_present() {
            inspect(None, &self.game.car, &self.game.car_support)?;
        }
        for v in motion.loose() {
            let v = v.vehicle();
            inspect(Some(v.id()), &v.car, &v.support)?;
        }
        for a in traffic.agents() {
            let v = a.vehicle();
            inspect(Some(v.id()), &v.car, &v.support)?;
        }
        if let Some(p) = &self.police.owner {
            for c in p.cars() {
                inspect(Some(c.vehicle.id()), &c.vehicle.car, &c.vehicle.support)?;
            }
        }
        if let Some(m) = &self.medical.owner {
            for r in m.rigs() {
                inspect(Some(r.vehicle.id()), &r.vehicle.car, &r.vehicle.support)?;
            }
        }
        if let Some(f) = &self.fire.owner {
            for r in f.rigs() {
                inspect(Some(r.vehicle.id()), &r.vehicle.car, &r.vehicle.support)?;
            }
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
        if !owner.references(id) || traffic.vehicle(id).is_none() {
            return Ok(false);
        }
        if self.player_vehicle.original_present()
            && self
                .player_vehicle
                .retained_transform(native_motion::Key::Foreground)
                .is_none()
        {
            self.player_vehicle
                .prepare_original(&mut self.game, &world)
                .map_err(|e| anyhow::anyhow!("Refuse Original: {e:?}"))?;
        }
        self.player_vehicle
            .preflight_refuse_entry(
                &self.game,
                traffic.vehicle(id).unwrap(),
                &world,
                sop_core::crowd::Look::SOURCE_SELF,
            )
            .map_err(|e| anyhow::anyhow!("ordinary Refuse door: {e:?}"))?;
        let reservation = motion
            .reserve_city_control_slot(id)
            .map_err(|e| anyhow::anyhow!("Refuse same-body return destination: {e:?}"))?;
        let driver = crowd.reserve_bus_driver(
            &stream.navigation.walk,
            traffic.mounted_riders() + motion.mounted_riders(),
            self.options.stop_waiting,
        )?;
        let size = window.inner_size();
        let radius = self.overhead_zoom.offscreen_radius(
            camera.fov,
            f64::from(size.width.max(1)) / f64::from(size.height.max(1)),
        )?;
        let env = Environment {
            retired:self.fire.sources.as_deref().map_or(&[],|s|s.retired()),
            world: &world,
            stream,
            camera,
            radius,
            waits: &self.refuse.waits,
            tracks: self.police.tracks.as_ref(),
        };
        let taken = match owner.take(traffic, id, &env) {
            Ok(Some(taken)) => taken,
            Ok(None) => {
                crowd.cancel_bus_driver_reservation(driver);
                return Ok(false);
            }
            Err(e) => {
                crowd.cancel_bus_driver_reservation(driver);
                return Err(e.into());
            }
        };
        let (vehicle, authority) = taken;
        let transfer = reservation.attach(vehicle);
        self.refuse.driver = Some((authority, driver));
        if let Err(rejected) = self.player_vehicle.enter_refuse(
            &mut self.game,
            transfer,
            motion,
            &world,
            sop_core::crowd::Look::SOURCE_SELF,
        ) {
            let error = self.player_vehicle.retain_bus_refusal(rejected);
            anyhow::bail!("preflighted Refuse takeover changed; actual owner retained: {error:?}");
        }
        self.controlled_appearance = Some(presentation::ControlledAppearance::from_owner(
            &self.game,
            &self.player_vehicle,
        )?);
        self.foreground_bodies = None;
        Ok(true)
    }
}

impl State {
    pub(crate) fn cancel_source(
        &mut self,
        traffic: &mut native_traffic::NativeTraffic,
        motion: &mut native_motion::NativeMotion,
        host: &mut impl native_motion::HostBodies,
    ) -> Result<()> {
        self.send = None;
        self.credit = None;
        self.waits = Default::default();
        if let Some(owner) = self.owner.as_deref_mut() {
            owner.reset(traffic, motion, host)?;
        }
        Ok(())
    }
}
impl App {
    pub(crate) fn reset_refuse_policy(&mut self) -> Result<()> {
        if let Some((_, driver)) = self.refuse.driver.take()
            && let Some(crowd) = &mut self.city_crowd
        {
            crowd.cancel_bus_driver_reservation(driver);
        }
        if let (Some(traffic), Some((motion, _))) = (&mut self.city_traffic, &mut self.city_motion)
        {
            let mut base = self.player_vehicle.bodies(&mut self.game);
            let mut host = native_police::Bodies::optional(&mut base, self.police.owner.as_mut())?
                .with_medical(self.medical.owner.as_deref_mut())?
                .with_fire(self.fire.owner.as_deref_mut())?;
            self.refuse.cancel_source(traffic, motion, &mut host)?;
        }
        if self.refuse.navigation_scope.take().is_some()
            && let Some(stream) = &mut self.streaming
        {
            stream.navigation.cancel_city();
        }
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.clear_refuse_people();
            gpu.renderer.clear_refuse_bins();
        }
        Ok(())
    }
}
