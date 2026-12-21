//! Live actual-feed bus adapter. Traffic owns scheduled movement/leases; the existing
//! transit real-frame loop owns Clock/Wallet/weather/save time for both modes.
use crate::*;
use anyhow::ensure;
use sop_world::{MapIndex, streaming::TemporaryCpu};
use std::sync::{
    Weak,
    atomic::{AtomicBool, Ordering},
};

// Compatibility ports retain the existing Native host API and reset boundary.
pub(crate) use crate::native_bus_passenger::{RecoveryLanding,PreparedRecoveryLanding};
impl State {
    pub(crate) fn recovery_landing(&self,traffic:&native_traffic::NativeTraffic,motion:&native_motion::NativeMotion,world:&impl Ground,run:bool)->Result<RecoveryLanding>{
        crate::native_bus_passenger::recovery_landing(self.owner.as_ref(),traffic,motion,world,run)
    }
    pub(crate) fn publish_recovery_landing(&mut self,prepared:PreparedRecoveryLanding,traffic:&mut native_traffic::NativeTraffic,game:&mut Game,world:&impl Ground)->Result<()>{
        crate::native_bus_passenger::publish_recovery_landing(self.owner.as_mut().context("wasted bus owner disappeared")?,prepared,traffic,game,world)?;
        self.permit=None;self.ride_at=None;self.pid.leave();Ok(())
    }
}
/// Source's lost-bus leave after Fires, borrowing the same owners as the
/// ordinary E path. A pure landing query can wait before any leave/Wallet/ID
/// mutation; the caller retains its existing late Source cursor.
#[allow(clippy::too_many_arguments,reason="Actual linear city owners remain separately borrowed")]
pub(crate) fn late_fire_alight<H:native_motion::HostBodies,E:native_police::Environment>(
    state:&mut State,bodies:&mut native_police::Bodies<'_,H>,traffic:&mut native_traffic::NativeTraffic,
    motion:&native_motion::NativeMotion,world:&GroundView<'_>,inspector:&mut Option<native_police::inspector::Inspector>,
    environment:&E,fire_environment:&native_fire_main::Environment<'_,'_>,crowd:&native_crowd::NativeCrowd,
    model:&sop_world::models::Model,figures:&sop_world::models::figure_parts::PreparedFigureParts,
    wardrobe:sop_core::crowd::Wardrobe,epoch:u64,dim:f64,random:&mut dyn FnMut()->f64,
    wallet:&mut sop_core::money::Wallet,follow:&mut native_follow::NativeFollow,eye:&mut sop_core::camera::EyeCamera,
)->Result<bool>{
    let Some(owner)=state.owner.as_ref().filter(|o|o.active())else{return Ok(true);};
    if !owner.ride.lost(traffic.core_traffic())?{return Ok(true);}
    let id=owner.ride.vehicle.context("lost bus actual full ID")?;
    let v=traffic.vehicle(id).or_else(||motion.vehicle(id)).context("lost bus same leased body")?;
    let exit=owner.ride.exit_at(v)?;
    let mut preparing=false;
    let point=sop_world::placement::nearest_walkable(|x,y|{
        if !native_fire::Environment::scope(fire_environment,[x,y],[x,y],0.)?{
            preparing=true;anyhow::bail!("late bus landing source preparing");
        }
        let cell = sop_core::support::untracked_cell(world, x, y);
        preparing = cell.is_none();
        cell.context("late bus landing source preparing")
    },exit.position[0],exit.position[1],60.);
    if preparing{return Ok(false);}
    let point=point?;
    let run=inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide);
    if run{
        for side in [0.,1.,-1.]{let h=exit.heading+side*std::f64::consts::FRAC_PI_2;let d=if side==0.{0.}else{1.5};
            let p=[point[0]+h.cos()*d,point[1]+h.sin()*d];
            if !native_fire::Environment::scope(fire_environment,p,p,0.)?{return Ok(false);}
        }
    }
    let route=owner.route_of(id).context("late bus actual Source line")?;
    let halt=traffic.core_traffic().bus_agent(id).and_then(|a|a.bus()).map_or_else(||owner.last_halt(id).unwrap_or(0),|r|r.stop);
    state.owner.as_mut().unwrap().leave(traffic,Some(native_buses::Landing{id,route,halt,exit:exit.position,point}))?;
    let game=bodies.base.game_mut();[game.walker.x,game.walker.y]=point;game.walker.h=exit.heading;
    game.walker.vx=0.;game.walker.vy=0.;game.walker_support.track(world,point[0],point[1]);
    state.permit=None;state.ride_at=None;state.pid.leave();
    if run&&let(Some(i),Some(police))=(inspector.as_mut(),bodies.police.as_deref_mut()){
        i.update_with_transit(epoch,0.,&*bodies.base,police,traffic,crowd,&fire_environment.stream.navigation,
            &fire_environment.stream.coverage,environment,dim,wardrobe,model,figures,random,wallet,false,false,false,true)?;
    }
    if let Some(i)=inspector{i.cancel_trip();}
    follow.reset().map_err(|e|anyhow::anyhow!("late bus camera reset: {e:?}"))?;*eye=Default::default();
    Ok(true)
}

pub struct Completed {
    scope: Arc<()>,
    epoch: u32,
    result: Result<(Arc<native_bus_assets::Prepared>, Arc<std::sync::Mutex<TemporaryCpu>>), String>,
}
pub struct Platform<'a> {
    pub board:Option<crate::native_touch_timetable::Display>,
    pub driven_stop: Option<&'a str>,
    pub assist: Option<(f64,i8)>,
    pub wait_scale: f64,
    pub departures: &'a crate::native_departures::State,
    pub door: Option<&'a str>,
}
pub struct State {
    pub owner: Option<native_buses::State>,
    pub(crate) driver:Option<(sop_core::traffic::BusDriver,native_crowd::Driver)>,
    pub(crate) last_driver:Option<sop_core::city_identity::CityActorId>,
    pub(crate) takeovers:u64,
    pub(crate) restored_bus:Option<sop_core::city_identity::CityActorId>,
    prepared: Option<Arc<native_bus_assets::Prepared>>,
    map: Weak<MapIndex>,
    scope: Arc<()>,
    pending: Option<Arc<AtomicBool>>,
    cpu: Option<Arc<std::sync::Mutex<TemporaryCpu>>>,
    cpu_compact: bool,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    pub pid: sop_core::money::PidRide,
    permit: Option<native_police::inspector::NoTicketPermit>,
    ride_at: Option<bool>,
    ticket_was: bool,
    rows: [String; 12],
    caption_jobs: Vec<Arc<AtomicBool>>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            owner: None,
            driver:None,last_driver:None,takeovers:0,restored_bus:None,
            prepared: None,
            map: Weak::new(),
            scope: Arc::new(()),
            pending: None,
            cpu: None,
            cpu_compact: false,
            gpu_attempt: None,
            error: None,
            gpu_error: None,
            pid: Default::default(),
            permit: None,
            ride_at: None,
            ticket_was: false,
            rows: std::array::from_fn(|_| String::with_capacity(256)),
            caption_jobs: Vec::with_capacity(64),
        }
    }
}
impl State {
    pub(super) fn check_population(&self, gpu: Option<&crate::Gpu>) -> Result<()> {
        if let Some(error) = &self.error {
            anyhow::bail!("initial bus service: {error}");
        }
        if let (Some(error), Some(attempt), Some(gpu)) = (&self.gpu_error, &self.gpu_attempt, gpu)
            && attempt.current(&gpu.renderer)
        {
            anyhow::bail!("initial bus models: {error}");
        }
        Ok(())
    }
    pub(crate) fn restore_bank(&self)->Option<&Arc<native_bus_assets::Prepared>>{self.prepared.as_ref()}
    pub fn active(&self) -> bool {
        self.owner.as_ref().is_some_and(|o| o.active())
    }
    pub fn ready(&self) -> bool {
        self.owner.is_some() && self.error.is_none()
    }
    pub fn complete(&mut self, done: Completed, index: Option<&Arc<MapIndex>>, epoch: u32) {
        if !Arc::ptr_eq(&self.scope, &done.scope) {
            return;
        }
        self.pending = None;
        if epoch != done.epoch {
            return;
        }
        match done.result {
            Ok((prepared, cpu)) => {
                if index.is_none_or(|i| !Arc::ptr_eq(i, &prepared.service.index)) {
                    return;
                }
                self.prepared = Some(prepared);
                self.cpu = Some(cpu);
                self.cpu_compact = false;
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub fn replace_scene(&mut self, epoch: u32) {
        for c in &self.caption_jobs {
            c.store(true, Ordering::Release);
        }
        self.caption_jobs.clear();
        self.owner = None;
        self.driver=None;self.last_driver=None;self.restored_bus=None;
        self.permit = None;
        self.ride_at = None;
        self.pid = Default::default();
        if let Some(cancel) = self.pending.take() {
            cancel.store(true, Ordering::Release);
            self.scope = Arc::new(());
        }
        let _ = epoch;
    }
    pub fn rebind(&mut self, epoch: u32) {
        if let Some(o) = &mut self.owner {
            o.rebind(epoch);
        }
    }
    pub fn interests(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        self.owner
            .iter()
            .filter_map(|o| o.spawn_point())
            .map(|p| (p, p))
    }
    pub fn status(
        &self,
        traffic: Option<&native_traffic::NativeTraffic>,
        renderer: Option<&Renderer>,
    ) -> serde_json::Value {
        let actors=traffic.map(|t|t.agents().iter().filter_map(|a|{let b=a.bus()?;let ahead=a.route().lookahead(80.).p;
            // Keep control intent and route position separate from the solved chassis.
            let lane = a.route().lookahead(0.).p;
            let station = a.route().station();
            let section = a.route().legs().front()?.edge().map(|edge| {
                serde_json::json!({
                    "width":edge.stretch_at(station).width,
                    "relative":edge.relative_at(station),
                    "kerbs":edge.raw().source_lane.as_ref().and_then(|l|l.kerbs),
                    "oneway":edge.raw().oneway
                })
            });
            Some(serde_json::json!({"intent":a.motion_intent(),"rear_lane":[lane.x,lane.y,lane.ang],"section":section,"id":a.vehicle().id(),"kind":a.vehicle().car.body_key(),"driving_goal":[ahead.x,ahead.y],"route":self.owner.as_ref().and_then(|o|o.route_of(a.vehicle().id())),"reference":b.line.reference,"to":b.line.destination,"stop":b.stop,"along":b.along,"dwell":b.dwell,"lost":b.lost,"x":a.vehicle().car.x,"y":a.vehicle().car.y,"h":a.vehicle().car.h,"speed":a.speed(),"doors":a.vehicle().car.door,"hired":a.hired(),"external_motion":a.vehicle().car.external_motion}))}).collect::<Vec<_>>());
        let runtime=self.owner.as_ref().map(|o|{let mut v=serde_json::json!({"epoch":o.epoch,"initial_left":o.initial_left,"hold":o.hold,"vehicle":o.ride.vehicle,"destination":o.ride.destination,"scale":o.ride.scale,"waiting":o.ride.waiting,"held":o.ride.held,"off":o.ride.off,"boardings":o.boardings,"alightings":o.alightings,"last_landing":o.last_landing});v["captions"]=o.pool.status();v["selected_stop"]=o.board.selected.into();v["due"]=serde_json::json!(o.board.due.iter().map(|d|serde_json::json!({"id":d.id,"route":d.route,"eta":d.eta,"here":d.here,"mine":d.mine,"scheduled":d.scheduled,"late":d.late})).collect::<Vec<_>>());v["metadata_tiles"]=o.metadata_tiles().len().into();v["actors"]=serde_json::json!(actors);v});
        serde_json::json!({"profile":"native_known_actual_complete_bus_feed","ready":self.ready(),"preparing":self.pending.is_some(),"error":self.error,"gpu_error":self.gpu_error,"active":self.active(),"pid":self.pid.state.map(|p|format!("{p:?}")),"grace":self.pid.left,"runtime":runtime,"render":renderer.and_then(|r|r.buses_status()),"required_gaps":["complete_ambient_constructor_order","ambient_stop_queue_qualification","scheduled_bus_finite_gpu_qualification","bus_driving_ordinary_gpu_qualification","bus_dent_burnt_weather_finish"]})
    }
    pub fn rows(
        &mut self,
        traffic: &native_traffic::NativeTraffic,
        platform: Platform<'_>,
        hud: crate::native_passenger_hud::PassengerHud,
        balance: f64,
        driven:Option<(sop_core::city_identity::CityActorId,f64,bool)>,
        mission:Option<&[String;crate::native_mission_hud::ROWS]>,
    ) -> Option<(&[String],sop_render::DepartureBadges)> {
        let owner = self.owner.as_ref()?;
        let (_,mut badges)=crate::native_bus_hud::rows_with_badges(owner,traffic,(hud.lang,hud.touch),balance,driven,&self.pid,&mut self.rows)?;
        if let Some((_,_,open))=driven {
            hud.bus_controls(&mut self.rows,platform.driven_stop,open,platform.assist);
        }
        if driven.is_none() && !owner.active() {
            let cs = hud.lang == sop_app::persistence::preferences::Lang::Cs;
            if let Some(action) = platform.door {
                self.rows[1].clear();
                self.rows[1].push_str(action);
            } else if platform.wait_scale > 1.5 {
                self.rows[1].clear();
                crate::native_bus_hud::departure::platform(&mut self.rows[1], cs, false, platform.wait_scale, None);
            }
            if let Some(sign) = owner.board.selected {
                if let Some(board)=platform.board {
                    let live=owner.shown();
                    badges.scheduled(platform.departures.fill_page(sign,live,cs,&mut self.rows,!board.expanded));
                    let mine=owner.board.due.iter().take(6).position(|r|r.mine)
                        .or_else(|| {
                            let next=live.count.min(6);
                            (!self.rows[3+next].is_empty()).then_some(next)
                        });
                    let n=board.apply(&mut self.rows,cs,mine);
                    return Some((&self.rows[..n],badges));
                }
                badges.scheduled(platform.departures.fill_board(sign, owner.shown(), cs, &mut self.rows));
            }
        }
        if driven.is_none() && self.active() {
            hud.fare(&mut self.rows[10..12], &self.pid, true);
            if hud.decision.is_some() {
                self.rows[2].clear();
                self.rows[9].clear();
            }
        }
        if driven.is_some() && let Some(mission)=mission {
            // Driven Bus uses rows 0..4; these eight existing 256-byte buffers
            // fit the actual mission card's 64-cell bounded UTF-8 rows.
            for (row,source) in self.rows[4..].iter_mut().zip(mission) {
                row.push_str(source);
            }
        }
        Some((&self.rows,badges))
    }
}
impl Drop for State {
    fn drop(&mut self) {
        for c in &self.caption_jobs {
            c.store(true, Ordering::Release);
        }
        if let Some(c) = &self.pending {
            c.store(true, Ordering::Release);
        }
    }
}

impl App {
    pub(super) fn bus_active(&self) -> bool {
        self.bus_service.active()
    }
    pub(super) fn prepare_bus_service(&mut self) -> Result<()> {
        if !self.options.buses {
            return Ok(());
        }
        let startup_pending = self.startup_pending();
        let Some(stream) = &self.streaming else {
            return Ok(());
        };
        if !self.bus_service.map.ptr_eq(&Arc::downgrade(stream.index())) {
            self.bus_service.replace_scene(self.scene_epoch);
            self.bus_service.prepared = None;
            self.bus_service.cpu = None;
            self.bus_service.cpu_compact = false;
            self.bus_service.error = None;
            self.bus_service.gpu_error = None;
            self.bus_service.gpu_attempt = None;
            self.bus_service.map = Arc::downgrade(stream.index());
        }
        if self.bus_service.prepared.is_none()
            && self.bus_service.pending.is_none()
            && self.bus_service.error.is_none()
            && let Some(cpu) = stream
                .cache
                .reserve_temporary_cpu(sop_world::models::bus_service::PREPARATION_PEAK_BYTES)
        {
            let scope = self.bus_service.scope.clone();
            let epoch = self.scene_epoch;
            let cancel = Arc::new(AtomicBool::new(false));
            self.bus_service.pending = Some(cancel.clone());
            let index = stream.index().clone();
            let graph = stream.navigation.drive.identity();
            let budget = stream.navigation.drive.budget().clone();
            let data = self.options.data.clone();
            let assets = self.options.assets.clone();
            let cache = self
                .options
                .bus_model_cache
                .clone()
                .context("bus model cache")?;
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle.block_on(async {
                        let data = assets::Assets::new(&data)?;
                        let assets = assets::Assets::new(&assets)?;
                        native_bus_assets::prepare(
                            &data, &assets, &cache, index, graph, &budget, &cancel,
                        )
                        .await
                        .map(|mut p|{let cpu=Arc::new(std::sync::Mutex::new(cpu));p.credit=Some(cpu.clone());(Arc::new(p),cpu)})
                    })
                }))
                .map_err(|_| "bus preparation worker panicked".to_owned())
                .and_then(|r: Result<_>| r.map_err(|e| format!("{e:#}")));
                let _ = proxy.send_event(Event::BusServicePrepared(Box::new(Completed {
                    scope,
                    epoch,
                    result,
                })));
            });
        }
        let Some(prepared) = &self.bus_service.prepared else {
            return Ok(());
        };
        ensure!(
            prepared
                .service
                .owns(stream.index(), &stream.navigation.drive),
            "actual bus map/graph changed"
        );
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if !gpu.renderer.buses_ready(&prepared.models)
            && !self
                .bus_service
                .gpu_attempt
                .as_ref()
                .is_some_and(|s| s.current(&gpu.renderer))
        {
            self.bus_service.gpu_attempt = Some(gpu.renderer.owner_stamp());
            let renderer = &gpu.renderer;
            let runtime = &self.runtime;
            let companion = if self.options.funiculars && native_transport_gpu::available(renderer) {
                self.funicular.begin_gpu(stream.index(), renderer)
            } else { None };
            let (bank, other) = native_transport_gpu::prepare(
                || {
                    let _phase = crate::native_cpu_phase("prepare_bus_gpu");
                    runtime.block_on(renderer.prepare_buses(&prepared.models))
                },
                companion.as_ref().map(|p| move || {
                    let _phase = crate::native_cpu_phase("prepare_funicular_gpu");
                    runtime.block_on(renderer.prepare_funicular(p))
                }),
            );
            let result = bank.and_then(|ready| gpu.renderer.install_buses(ready, &prepared.models));
            self.bus_service.gpu_error = result.err().map(|e| format!("{e:#}"));
            if let (Some(p), Some(bank)) = (companion, other) {
                self.funicular.gpu_error = bank
                    .and_then(|ready| gpu.renderer.install_funicular(ready, &p))
                    .err().map(|e| format!("{e:#}"));
            }
        }
        if !gpu.renderer.buses_ready(&prepared.models) {
            return Ok(());
        }
        // No retained caption may alias a slot still visible in the old city.
        // Candidate and live owners share only this map's paid caption pool.
        let staging = if let Some(c) = self.menu_candidate.as_mut().filter(|c| {
            c.startup_contacts.as_ref().is_some_and(|v| v.0.source_population_enabled())
        }) {
            Some((c.epoch, &mut c.buses))
        } else {
            self.source_crowd.cold.as_mut().filter(|c| c.stages_buses()).map(|c| (c.epoch, &mut c.buses))
        };
        let candidate = staging.is_some();
        let owner = if let Some((epoch, slot)) = staging {
            if slot.is_none() {
                let owner = native_buses::State::for_population(
                    prepared.clone(), epoch, &stream.navigation.drive, self.bus_service.owner.as_ref(),
                )?;
                *slot = Some(Box::new(owner));
            }
            let owner = slot.as_deref_mut().unwrap();
            owner.pool.upload_turn(&mut gpu.renderer, &prepared.models)?;
            owner
        } else {
            if startup_pending || self.menu_loading { return Ok(()); }
            if self.city_traffic.is_none() {
                let ids = match &self.city_ids {
                    Some(ids) => ids.clone(),
                    None => {
                        sop_core::city_identity::CityIds::new(stream.navigation.drive.budget(), 1024)?
                    }
                };
                self.city_traffic = Some(native_traffic::NativeTraffic::new(
                    &stream.navigation.drive,
                    ids.clone(),
                    Default::default(),
                )?);
                self.city_ids = Some(ids);
            }
            if self.city_motion.is_none() {
                self.city_motion = Some((
                    native_motion::NativeMotion::with_storage(Default::default(), native_motion::MotionStorage::cache(&stream.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)
                        .map_err(|e| anyhow::anyhow!("bus actual motion owner: {e:?}"))?,
                    native_motion_bridge::NativeMotionBridge::new(stream.navigation.drive.budget())
                        .map_err(|e| anyhow::anyhow!("bus actual bridge owner: {e:?}"))?,
                ));
            }
            let traffic = self.city_traffic.as_mut().unwrap();
            traffic.prepare_buses(&stream.navigation.drive)?;
            if self.bus_service.owner.is_none() {
                self.bus_service.owner = Some(native_buses::State::new(
                    prepared.clone(),
                    self.scene_epoch,
                    &stream.navigation.drive,
                )?);
            }
            let owner = self.bus_service.owner.as_mut().unwrap();
            owner.restored=self.bus_service.restored_bus;
            owner
        };
        self.bus_service
            .caption_jobs
            .retain(|c| Arc::strong_count(c) > 1);
        if let Some(work) = owner.caption_work(&stream.cache)? {
            ensure!(
                self.bus_service.caption_jobs.len() < 64,
                "bounded bus caption worker cohort"
            );
            self.bus_service.caption_jobs.push(work.cancel_flag());
            let proxy = self.proxy.clone();
            self.runtime.spawn_blocking(move || {
                let _ = proxy.send_event(Event::BusCaptionPrepared(Box::new(work.run())));
            });
        }
        if candidate { return Ok(()); }
        // The prepared graph, timetable and models are immutable. Recount
        // all routes/stops only on first live publication of a new bank.
        // Each decoded caption retains its own worker credit in the pool.
        if !self.bus_service.cpu_compact && let Some(cpu) = &self.bus_service.cpu {
            let retained = prepared.retained_bytes()? + 2 * 1024 * 1024;
            let mut loan = cpu.lock().map_err(|_| anyhow::anyhow!("bus retained credit lock"))?;
            if loan.bytes() > retained { loan.shrink_to(retained)?; }
            self.bus_service.cpu_compact = true;
        }
        Ok(())
    }
    // Source samples both kinds of stop before BusRide.watch can cause
    // alighting. Only the tram board can suppress a bus sign on that sample.
    pub(super) fn bus_board_frame(&mut self, dt: f64, at: [f64; 2], eligible: bool) -> Result<Option<native_buses::waiting::Search>> {
        let (Some(owner), Some(traffic), Some(gpu)) = (
            &mut self.bus_service.owner,
            &mut self.city_traffic,
            &self.gpu,
        ) else {
            return Ok(None);
        };
        if let Some(prepared) = &self.departures.prepared {
            let send = owner.update_board(
                dt,
                at,
                eligible,
                self.progress.clock.t,
                &prepared.stops,
                traffic,
            )?;
            if owner.board.sampled {
                self.departures.for_sign(&self.progress.clock,owner.board.selected)?;
            }
            if send && owner.can_select(&gpu.renderer) {
                let radius = self.overhead_zoom.offscreen_radius(
                    self.camera.context("bus waiting camera")?.fov,
                    self.window.as_ref().map_or(1., |w| {
                        let s = w.inner_size();
                        s.width.max(1) as f64 / s.height.max(1) as f64
                    }),
                )?;
                let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,self.camera.unwrap(),radius);
                return Ok(Some(native_buses::waiting::Search::new(at, centre, radius)));
            }
        }
        Ok(None)
    }

    pub(super) fn bus_begin_frame(
        &mut self,
        real_dt: f64,
        fast: bool,
        ahead:&mut crate::streaming::PassengerAhead,
    ) -> Result<Option<sop_core::trams::WorldSteps>> {
        let dt = if self.game.paused { 0. } else { real_dt };
        let mut service_lost=false;
        let leave = if let (Some(owner), Some(traffic)) =
            (&mut self.bus_service.owner, &self.city_traffic)
        {
            if owner.active() {
                let lost = owner.ride.lost(traffic.core_traffic())?;
                service_lost=lost;
                if !lost {
                    owner.ride.watch(traffic.core_traffic(), dt)?;
                }
                lost || (!self
                    .police
                    .inspector
                    .as_ref()
                    .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide)
                    && owner.ride.arrived(traffic.core_traffic())?)
            } else {
                false
            }
        } else {
            false
        };
        if !self.game.paused && leave {
            if !self.bus_alight(native_surface_exit::BusExit::Automatic{lost:service_lost})? {
                // watch() has already advanced. Retain the sampled frame at
                // the post-departure scale until the real landing is ready.
                return Ok(None);
            }
            if service_lost&&!self.bus_service.active(){self.ticket_notice.bus_lost(self.pause_menu.status().language);}
        }
        let (Some(owner), Some(traffic), Some(stream), Some(mvp)) = (
            &mut self.bus_service.owner, &self.city_traffic, &self.streaming, &self.mvp,
        ) else {
            return Ok(None);
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        if !owner.active() {
            return Ok(None);
        }
        let scale = owner.ride.speed_up(
            traffic.core_traffic(), dt, fast,
            &mut |x, y| ahead.probe(&stream.coverage,[x,y],||world.ready(x,y)).unwrap_or(false),
        )?;
        Ok(Some(sop_core::trams::WorldSteps::new(real_dt, scale, self.game.paused)?))
    }
    pub(super) fn finish_bus_frame(&mut self) -> Result<()> {
        let Some(owner) = self.bus_service.owner.as_mut().filter(|o| o.active()) else {
            self.bus_service.ride_at = None;
            return Ok(());
        };
        crate::native_bus_passenger::finish(owner,self.city_traffic.as_mut().context("bus actual Traffic")?,&mut self.bus_service.pid,self.bus_service.permit.as_ref(),self.police.inspector.as_mut(),&mut self.bus_service.ticket_was,&mut self.bus_service.ride_at,&mut self.progress,u64::from(self.scene_epoch),[self.game.walker.x,self.game.walker.y],&mut||self.transit_random.check())
    }

    pub(super) fn bus_interact(&mut self) -> Result<bool> {
        if self.funicular.active()||self.ferries.active()||self.boats.active(){return Ok(false);}
        if !self.options.buses
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.police.active()
            || self.tram_service.active()
        {
            return Ok(false);
        }
        if self.bus_active() {
            let id=self.bus_service.owner.as_ref().unwrap().ride.vehicle.context("bus passenger identity")?;
            if self.defer_surface_action(native_surface_exit::Action::Bus(id,native_surface_exit::BusExit::Manual)){return Ok(true);}
            let owner = self.bus_service.owner.as_ref().unwrap();
            if owner.ride.can_leave(
                self.city_traffic
                    .as_ref()
                    .context("bus actual traffic")?
                    .core_traffic(),
            )? {
                self.bus_alight(native_surface_exit::BusExit::Manual)?;
            } else {
                self.bus_service.owner.as_mut().unwrap().ride.off = true;
            }
            return Ok(true);
        }
        if !crate::native_interaction::street_level(&self.game) {
            return Ok(false);
        }
        let id = match (&self.bus_service.owner, &self.city_traffic, &self.gpu) {
            (Some(o), Some(t), Some(g)) => o.boardable(&self.game, t, &g.renderer)?,
            _ => None,
        };
        let Some(id) = id else {
            return Ok(false);
        };
        let Some(permit) = self.reserve_inspector_trip()? else {
            self.bus_service.owner.as_mut().unwrap().hold = Some("inspector_preparing");
            return Ok(true);
        };
        let owner = self.bus_service.owner.as_mut().unwrap();
        if let Err(e) = owner.board(
            &self.game,
            self.city_traffic.as_mut().unwrap(),
            &self.gpu.as_ref().unwrap().renderer,
            id,
        ) {
            self.police.inspector.as_mut().unwrap().cancel_trip();
            return Err(e);
        }
        crate::native_bus_passenger::board_ticket(&mut self.bus_service.pid,&mut self.progress);
        self.pointer.invalidate();
        self.bus_service.ticket_was = self.progress.wallet.held().is_some();
        self.bus_service.permit = Some(permit);
        self.bus_service.ride_at = None;
        self.input.jump = false;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("bus camera reset: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn bus_alight(&mut self, reason:native_surface_exit::BusExit) -> Result<bool> {
        let Some(owner) = self.bus_service.owner.as_ref().filter(|o| o.active()) else {
            return Ok(false);
        };
        let id = owner.ride.vehicle.unwrap();
        let traffic = self.city_traffic.as_ref().context("bus actual traffic")?;
        let v = traffic
            .vehicle(id)
            .or_else(|| self.city_motion.as_ref().and_then(|(m, _)| m.vehicle(id)))
            .context("bus passenger lost actual leased body")?;
        let exit = owner.ride.exit_at(v)?;
        let world = GroundView::new(
            &self.mvp.as_ref().context("bus world")?.world,
            self.streaming.as_ref(),
        );
        let run = self
            .police
            .inspector
            .as_ref()
            .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide);
        let Some(point)=native_surface_exit::landing(&mut self.tram_service.exit,
            native_surface_exit::Action::Bus(id,reason),&world,exit.position,exit.heading,run)?
            else{return Ok(false);};
        let route = owner.route_of(id).context("bus landing actual line")?;
        let halt = traffic
            .core_traffic()
            .bus_agent(id)
            .and_then(|a| a.bus())
            .map_or_else(|| owner.last_halt(id).unwrap_or(0), |r| r.stop);
        let landing = native_buses::Landing {
            id,
            route,
            halt,
            exit: exit.position,
            point,
        };
        self.bus_service
            .owner
            .as_mut()
            .unwrap()
            .leave(self.city_traffic.as_mut().unwrap(), Some(landing))?;
        [self.game.walker.x, self.game.walker.y] = point;
        self.game.walker.h = exit.heading;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.game.walker_support.track(&world, point[0], point[1]);
        self.bus_service.permit = None;
        self.bus_service.ride_at = None;
        self.bus_service.pid.leave();
        if run {
            self.inspector_step_transit(0., false, true)?;
        }
        if let Some(i) = &mut self.police.inspector {
            i.cancel_trip();
        }
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("bus camera reset: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn bus_interrupt(&mut self) -> Result<()> {
        if let (Some(o), Some(t)) = (&mut self.bus_service.owner, &mut self.city_traffic) {
            o.interrupted(t)?;
            o.cancel_pending_for_arrival();
        }
        for c in &self.bus_service.caption_jobs {
            c.store(true, Ordering::Release);
        }
        self.bus_service.permit = None;
        self.bus_service.ride_at = None;
        self.bus_service.pid.leave();
        Ok(())
    }
    pub(super) fn bus_key(&mut self, key: KeyCode) -> Result<bool> {
        if key==KeyCode::KeyX && self.game.driving&&sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car){
            ensure!(self.options.stop_waiting,"bus passenger doors require actual stop queues");
            let id=self.player_vehicle.city_id().context("actual driven bus identity")?;
            if self.profile_frame_pending() { return self.retain_bus_doors(id); }
            let result=self.stop_waiting.toggle_driven_doors(id,&mut self.game.car);
            if matches!(result,crate::native_stop_waiting::DoorAction::Opened(_)) {
                self.statistics.did(crate::native_statistics::Event::BusDoors);
            }
            self.ticket_notice.bus_doors(result,self.pause_menu.status().language);
            return Ok(true);
        }
        if key==KeyCode::KeyF && self.bus_active(){self.bus_takeover()?;return Ok(true);}
        if key==KeyCode::KeyE && self.bus_service.driver.is_some() && self.game.boarding.walking(){self.bus_cancel_entry()?;return Ok(true);}
        if !self.bus_active() {
            if matches!(key, KeyCode::PageUp | KeyCode::PageDown)
                && !self.game.driving && !self.game.paused && self.game.walker.flight.is_none()
                && !self.tram_service.owner.as_ref().is_some_and(|o| o.active() || o.board.selected().is_some())
                && let Some(owner) = &self.bus_service.owner
                && let Some(sign) = owner.board.selected
            {
                return Ok(self.departures.turn_page(sign, owner.shown(), key == KeyCode::PageDown));
            }
            // A shown board owns Space even inside eight seconds. Only the
            // speed-up policy depends on ETA, and flight keeps parachute input.
            return Ok(key == KeyCode::Space && self.game.walker.flight.is_none()
                && self.bus_service.owner.as_ref().is_some_and(|o|o.board.selected.is_some()));
        }
        if let Some(step)=crate::native_transit_input::stop_step(key) {
            if self.profile_frame_pending() { return self.retain_stop(crate::native_fares::Seat::Bus, key); }
            self.bus_service.owner.as_mut().unwrap().ride
                .pick(self.city_traffic.as_ref().unwrap().core_traffic(),step)?;
            return Ok(true);
        }
        match key {
            KeyCode::KeyE => {
                self.bus_interact()?;
            }
            KeyCode::KeyB | KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4 =>
                return self.seat_fare(crate::native_fares::Seat::Bus, key),
            KeyCode::Space | KeyCode::KeyR => {}
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn bus_command(&mut self, key: sop_app::mvp::BusKey) -> Result<()> {
        ensure!(
            self.options.buses
                && !self.game.paused
                && !self.menu_loading
                && self.pending_restore.is_none()
                && !self.photo.active()
                && !self.metro_trip.active()
                && !self.navigation_map.active()
                && !self.controls_help.is_open()
                && !self.pause_menu.is_open()
                && !self.audio_settings.is_open()
                && !self.first_person_settings.is_open()
                && !self.saved_games.is_open()
                && !self.transfer.is_open()
                && !self.missions.as_ref().is_some_and(|m| m.dialog_active()),
            "Bus controls are unavailable during another operation"
        );
        use sop_app::mvp::BusKey;
        let code = match key {
            BusKey::Interact => KeyCode::KeyE,
            BusKey::Takeover=>KeyCode::KeyF,
            BusKey::Doors=>KeyCode::KeyX,
            BusKey::Ticket => KeyCode::KeyB,
            BusKey::Next => KeyCode::KeyS,
            BusKey::Previous => KeyCode::KeyW,
            BusKey::Ticket30 => KeyCode::Digit1,
            BusKey::Ticket90 => KeyCode::Digit2,
            BusKey::TicketDay => KeyCode::Digit3,
            BusKey::TicketThreeDays => KeyCode::Digit4,
        };
        let handled = if matches!(key, BusKey::Interact) {
            self.interact_native()?
        } else {
            self.bus_key(code)?
        };
        ensure!(handled, "No bus action is available here");
        Ok(())
    }
    pub(super) fn bus_status(&self) -> serde_json::Value {
        let mut status = self.bus_service.status(
            self.city_traffic.as_ref(),
            self.gpu.as_ref().map(|g| &g.renderer),
        );
        status["stop"]=self.bus_service.owner.as_ref().and_then(|o|o.board.selected).and_then(|i|self.departures.prepared.as_ref().and_then(|p|p.stops.stops.get(i).map(|s|serde_json::json!({"index":i,"name":s.name,"point":[s.x,s.y],"angle":s.angle,"placed":s.placed,"lines":s.lines.iter().map(|l|serde_json::json!({"route":l.line,"halt":l.halt})).collect::<Vec<_>>()})))).into();
        status["navigation"] = self
            .city_traffic
            .as_ref()
            .map(|t| t.bus_navigation_status())
            .into();
        status["time"] = self.tram_service.status(None)["time"].clone();
        status["captions_ready"] = self
            .bus_service
            .owner
            .as_ref()
            .zip(self.gpu.as_ref())
            .is_some_and(|(o, g)| o.pictures_ready(&g.renderer))
            .into();
        status["owned_dents"] = self.player_vehicle.city_id().filter(|_| sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car))
            .and_then(|id| self.gpu.as_ref().and_then(|g| g.renderer.bus_draw_dents(id.encoded()))).map(serde_json::to_value).transpose().expect("finite validated bus dents").unwrap_or(serde_json::Value::Null);
        status["driver_pending"]=self.bus_service.driver.is_some().into();
        status["last_driver"]=serde_json::json!(self.bus_service.last_driver);
        status["wait_scale"]=self.tram_service.wait_scale.into();
        status["takeovers"]=self.bus_service.takeovers.into();
        status["requested"] = self.options.buses.into();
        status["boardable"] = match (&self.bus_service.owner, &self.city_traffic, &self.gpu) {
            (Some(o), Some(t), Some(g)) => o
                .boardable(&self.game, t, &g.renderer)
                .ok()
                .flatten()
                .map(|id| id.encoded())
                .into(),
            _ => serde_json::Value::Null,
        };
        status
    }
}

#[path="native_bus_driving.rs"]
mod driving;
