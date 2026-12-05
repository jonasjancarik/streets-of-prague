//! Live actual-feed bus adapter. Traffic owns scheduled movement/leases; the existing
//! transit real-frame loop owns Clock/Wallet/weather/save time for both modes.
use crate::*;
use anyhow::ensure;
use sop_world::{MapIndex, streaming::TemporaryCpu};
use std::sync::{
    Weak,
    atomic::{AtomicBool, Ordering},
};

/// A synchronous Source leaveBus query, sealed to the actual live run. The
/// selected landing is never replaced by a guessed safe point during death.
pub(crate) enum RecoveryLanding {
    Inactive,
    Preparing([f64;2]),
    Ready(PreparedRecoveryLanding),
}
pub(crate) struct PreparedRecoveryLanding {
    epoch:u32,
    landing:native_buses::Landing,
    heading:f64,
}
impl PreparedRecoveryLanding{pub(crate) fn point(&self)->[f64;2]{self.landing.point}}
impl State {
    pub(crate) fn recovery_landing(
        &self,
        traffic: &native_traffic::NativeTraffic,
        motion: &native_motion::NativeMotion,
        world: &impl Ground,
        run: bool,
    ) -> Result<RecoveryLanding> {
        let Some(owner) = self.owner.as_ref().filter(|o| o.active()) else {
            return Ok(RecoveryLanding::Inactive);
        };
        let id = owner.ride.vehicle.context("wasted bus actual lease")?;
        let vehicle = traffic
            .vehicle(id)
            .or_else(|| motion.vehicle(id))
            .context("wasted bus actual body")?;
        let exit = owner.ride.exit_at(vehicle)?;
        let mut missing = None;
        let point = sop_world::placement::nearest_walkable(
            |x, y| {
                if !world.ready(x, y) {
                    missing = Some([x, y]);
                    anyhow::bail!("wasted bus actual landing preparing");
                }
                Ok(world.base_cell(x, y))
            },
            exit.position[0],
            exit.position[1],
            60.,
        );
        if let Some(point) = missing {
            return Ok(RecoveryLanding::Preparing(point));
        }
        let point = point?;
        if run {
            for side in [0., 1., -1.] {
                let h = exit.heading + side * std::f64::consts::FRAC_PI_2;
                let d = if side == 0. { 0. } else { 1.5 };
                let p = [point[0] + h.cos() * d, point[1] + h.sin() * d];
                if !world.ready(p[0], p[1]) {
                    return Ok(RecoveryLanding::Preparing(p));
                }
            }
        }
        let route = owner.route_of(id).context("wasted bus actual route")?;
        let halt = traffic
            .core_traffic()
            .bus_agent(id)
            .and_then(|a| a.bus())
            .map_or_else(|| owner.last_halt(id).unwrap_or(0), |r| r.stop);
        Ok(RecoveryLanding::Ready(PreparedRecoveryLanding {
            epoch: owner.epoch,
            landing: native_buses::Landing {
                id,
                route,
                halt,
                exit: exit.position,
                point,
            },
            heading: exit.heading,
        }))
    }
    pub(crate) fn publish_recovery_landing(
        &mut self,
        prepared: PreparedRecoveryLanding,
        traffic: &mut native_traffic::NativeTraffic,
        game: &mut Game,
        world: &impl Ground,
    ) -> Result<()> {
        let owner = self
            .owner
            .as_mut()
            .context("wasted bus owner disappeared")?;
        ensure!(
            owner.epoch == prepared.epoch && owner.ride.vehicle == Some(prepared.landing.id),
            "wasted bus full identity changed"
        );
        let point = prepared.landing.point;
        ensure!(
            world.ready(point[0], point[1]),
            "wasted bus ready landing changed"
        );
        owner.leave(traffic, Some(prepared.landing))?;
        [game.walker.x, game.walker.y] = point;
        game.walker.h = prepared.heading;
        game.walker.vx = 0.;
        game.walker.vy = 0.;
        game.walker_support.track(world, point[0], point[1]);
        self.permit = None;
        self.ride_at = None;
        self.pid.leave();
        Ok(())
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
        Ok(world.base_cell(x,y))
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
    result: Result<(Arc<native_bus_assets::Prepared>, TemporaryCpu), String>,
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
    cpu: Option<TemporaryCpu>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    pub pid: sop_core::money::PidRide,
    permit: Option<native_police::inspector::NoTicketPermit>,
    ride_at: Option<bool>,
    ticket_was: bool,
    wait_scale: f64,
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
            gpu_attempt: None,
            error: None,
            gpu_error: None,
            pid: Default::default(),
            permit: None,
            ride_at: None,
            ticket_was: false,
            wait_scale: 1.,
            rows: std::array::from_fn(|_| String::with_capacity(256)),
            caption_jobs: Vec::with_capacity(64),
        }
    }
}
impl State {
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
        self.wait_scale = 1.;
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
    /// The ordinary board has the same priority as Source: tram, then bus.
    pub fn waiting(&self) -> bool {
        self.owner.as_ref().is_some_and(|o| {
            o.board.selected.is_some()
                && o.board
                    .due
                    .iter()
                    .filter(|d| d.mine)
                    .map(|d| d.eta)
                    .fold(f64::INFINITY, f64::min)
                    > 8.
        })
    }
    pub fn status(
        &self,
        traffic: Option<&native_traffic::NativeTraffic>,
        renderer: Option<&Renderer>,
    ) -> serde_json::Value {
        let actors=traffic.map(|t|t.agents().iter().filter_map(|a|{let b=a.bus()?;let ahead=a.route().lookahead(80.).p;Some(serde_json::json!({"id":a.vehicle().id(),"kind":a.vehicle().car.body_key(),"driving_goal":[ahead.x,ahead.y],"route":self.owner.as_ref().and_then(|o|o.route_of(a.vehicle().id())),"reference":b.line.reference,"to":b.line.destination,"stop":b.stop,"along":b.along,"dwell":b.dwell,"lost":b.lost,"x":a.vehicle().car.x,"y":a.vehicle().car.y,"h":a.vehicle().car.h,"speed":a.speed(),"doors":a.vehicle().car.door,"hired":a.hired(),"external_motion":a.vehicle().car.external_motion}))}).collect::<Vec<_>>());
        let runtime=self.owner.as_ref().map(|o|{let mut v=serde_json::json!({"epoch":o.epoch,"initial_left":o.initial_left,"hold":o.hold,"vehicle":o.ride.vehicle,"destination":o.ride.destination,"scale":o.ride.scale,"waiting":o.ride.waiting,"held":o.ride.held,"off":o.ride.off,"boardings":o.boardings,"alightings":o.alightings,"last_landing":o.last_landing});v["captions"]=o.pool.status();v["selected_stop"]=o.board.selected.into();v["due"]=serde_json::json!(o.board.due.iter().map(|d|serde_json::json!({"id":d.id,"route":d.route,"eta":d.eta,"here":d.here,"mine":d.mine})).collect::<Vec<_>>());v["metadata_tiles"]=o.metadata_tiles().len().into();v["actors"]=serde_json::json!(actors);v});
        serde_json::json!({"profile":"native_known_actual_complete_bus_feed","ready":self.ready(),"preparing":self.pending.is_some(),"error":self.error,"gpu_error":self.gpu_error,"active":self.active(),"pid":self.pid.state.map(|p|format!("{p:?}")),"grace":self.pid.left,"runtime":runtime,"render":renderer.and_then(|r|r.buses_status()),"required_gaps":["complete_ambient_constructor_order","ambient_stop_queue_qualification","scheduled_bus_finite_gpu_qualification","bus_driving_ordinary_gpu_qualification","bus_dent_burnt_weather_finish"]})
    }
    pub fn rows(
        &mut self,
        traffic: &native_traffic::NativeTraffic,
        lang: sop_app::persistence::preferences::Lang,
        balance: f64,
        driven:Option<(sop_core::city_identity::CityActorId,f64,bool)>,
    ) -> Option<&[String]> {
        use std::fmt::Write;
        let o = self.owner.as_ref()?;
        if driven.is_none() && !o.active() && o.board.selected.is_none() {
            return None;
        }
        for r in &mut self.rows {
            r.clear();
        }
        let cs = lang == sop_app::persistence::preferences::Lang::Cs;
        let _ = write!(self.rows[0], "BUS   {balance:.0} KC");
        if let Some((id,speed,open))=driven{
            let _=write!(self.rows[0],"   {:.0} KM/H",speed*3.6);
            self.rows[1].push_str(if cs{"E VYSTOUPIT  X DVERE"}else{"E GET OUT  X PASSENGER DOORS"});
            if open{self.rows[2].push_str(if cs{"CEKANI NA CESTUJICI"}else{"WAITING FOR PASSENGERS"});}
            if let Some(i)=o.route_of(id){let l=&o.assets.service.lines[i];let _=write!(self.rows[3],"{} {}",l.reference,l.destination);}
        }else if o.active() {
            let a = o.ride.actual(traffic.core_traffic()).ok()?;
            let run = a.bus()?;
            let _ = write!(
                self.rows[0],
                "   {}   {:.0} KM/H",
                run.line.reference,
                a.speed() * 3.6
            );
            self.rows[1].extend(run.line.destination.chars().take(58));
            self.rows[2].push_str(if o.ride.can_leave(traffic.core_traffic()).ok()? {
                if cs { "E VYSTOUPIT" } else { "E GET OFF" }
            } else {
                if cs {
                    "E PRISTI ZASTAVKA"
                } else {
                    "E REQUEST NEXT STOP"
                }
            });
            for (i, h) in o.ride.upcoming(traffic.core_traffic()).ok()?.enumerate() {
                self.rows[3 + i].push_str(if o.ride.destination == Some(h) {
                    "> "
                } else {
                    "  "
                });
                self.rows[3 + i].extend(run.line.stops[h].name.chars().take(58));
            }
            self.rows[9].push_str(if cs {
                "W/S CIL  SHIFT ZRYCHLIT"
            } else {
                "W/S DESTINATION  SHIFT SPEED UP"
            });
            self.rows[10].push_str(if self.pid.on() {
                "1 30MIN 36KC  2/B 90MIN 46KC  3 24H 140KC"
            } else {
                if cs { "JIZDENKA PLATI" } else { "VALID TICKET" }
            });
            if self.pid.on() {
                let _ = write!(
                    self.rows[11],
                    "4 72H 340KC   {:.0} S",
                    self.pid.left.max(0.).ceil()
                );
            }
        } else {
            self.rows[1].push_str(if cs {
                "MEZERNIK CEKAT  E NASTOUPIT"
            } else {
                "HOLD SPACE TO WAIT  E BOARD"
            });
            for (i, d) in o.board.due.iter().take(6).enumerate() {
                let l = &o.assets.service.lines[d.route];
                let _ = write!(
                    self.rows[3 + i],
                    "{} {} {} {:.0} MIN ",
                    if d.mine { ">" } else { " " },
                    l.reference,
                    if d.here { "HERE" } else { "DUE" },
                    (d.eta / 60.).ceil()
                );
                self.rows[3 + i].extend(l.destination.chars().take(36));
            }
        }
        Some(&self.rows)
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
                        .map(|p| (Arc::new(p), cpu))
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
            let result = self.runtime.block_on(async {
                let ready = gpu.renderer.prepare_buses(&prepared.models).await?;
                gpu.renderer.install_buses(ready, &prepared.models)
            });
            self.bus_service.gpu_error = result.err().map(|e| format!("{e:#}"));
        }
        if startup_pending || self.menu_loading || !gpu.renderer.buses_ready(&prepared.models) {
            return Ok(());
        }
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
        // Cold reservation covers decode and initial publication. Compact only
        // after reserving the retained bank plus the bounded decoded-caption pool.
        let retained = prepared.retained_bytes()?
            + 64 * sop_world::models::bus_service::CAPTION_PEAK_BYTES
            + 2 * 1024 * 1024;
        if self
            .bus_service
            .cpu
            .as_ref()
            .is_some_and(|c| c.bytes() > retained)
            && let Some(cpu) = stream.cache.reserve_temporary_cpu(retained)
        {
            self.bus_service.cpu = Some(cpu);
        }
        Ok(())
    }
    /// Source board update/send/watch BEFORE scale selection, once per real frame.
    pub(super) fn bus_begin_frame(
        &mut self,
        real_dt: f64,
        tram_priority: bool,
    ) -> Result<Option<sop_core::trams::WorldSteps>> {
        let dt = if self.game.paused { 0. } else { real_dt };
        let was_active = self.bus_service.active();
        let leave = if let (Some(owner), Some(traffic)) =
            (&mut self.bus_service.owner, &self.city_traffic)
        {
            if owner.active() {
                let lost = owner.ride.lost(traffic.core_traffic())?;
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
            self.bus_alight()?;
        }
        let (Some(owner), Some(traffic), Some(stream), Some(mvp), Some(gpu)) = (
            &mut self.bus_service.owner,
            &mut self.city_traffic,
            &self.streaming,
            &self.mvp,
            &self.gpu,
        ) else {
            return Ok(None);
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let eligible = !was_active
            && !self.game.driving
            && !self.game.boarding.active()
            && !owner.active()
            && !tram_priority
            && self.game.walker.flight.is_none()
            && self.game.walker_support.level != Some(sop_core::support::ROOFTOP);
        if let Some(prepared) = &self.departures.prepared {
            let send = owner.update_board(
                dt,
                [self.game.walker.x, self.game.walker.y],
                eligible,
                &prepared.stops,
                traffic,
            )?;
            if send && owner.can_select(&gpu.renderer) {
                let at = [self.game.walker.x, self.game.walker.y];
                let edges =
                    stream
                        .navigation
                        .traffic_edges(&stream.coverage, at, &mut self.city_nearby)?;
                let radius = self.overhead_zoom.offscreen_radius(
                    self.camera.context("bus waiting camera")?.fov,
                    self.window.as_ref().map_or(1., |w| {
                        let s = w.inner_size();
                        s.width.max(1) as f64 / s.height.max(1) as f64
                    }),
                )?;
                let camera = self.camera.unwrap();
                for _ in 0..4 {
                    if owner.board.ways.is_empty() {
                        break;
                    }
                    let call = owner.board.ways
                        [(self.random.draw() * owner.board.ways.len() as f64).floor() as usize];
                    let back = 220. + self.random.draw() * 180.;
                    let along = owner.assets.service.lines[call.line].stops[call.halt].along;
                    let mut avoid = |x: f64, y: f64| {
                        (x - camera.eye[0]).hypot(y + camera.eye[2]) > radius
                            && (!world.ready(x, y) || world.base_cell(x, y) != 255)
                    };
                    if owner.select_at(
                        traffic.core_traffic(),
                        &stream.navigation.drive,
                        call.line,
                        (along - back).max(0.),
                        &edges,
                        &mut avoid,
                    )? {
                        break;
                    }
                }
            }
        }
        self.bus_service.pid.update(dt);
        let wait = !tram_priority
            && owner.board.selected.is_some()
            && owner
                .board
                .due
                .iter()
                .filter(|d| d.mine)
                .map(|d| d.eta)
                .fold(f64::INFINITY, f64::min)
                > 8.
            && self.input.handbrake
            && self.input.throttle == 0.;
        let target = if wait { 12. } else { 1. };
        self.bus_service.wait_scale +=
            (target - self.bus_service.wait_scale) * (dt * if wait { 1.5 } else { 4. }).min(1.);
        if (self.bus_service.wait_scale - target).abs() < 0.02 {
            self.bus_service.wait_scale = target;
        }
        let scale = if owner.active() {
            owner.ride.speed_up(
                self.city_traffic.as_ref().unwrap().core_traffic(),
                dt,
                self.input.run,
                &mut |x, y| stream.coverage.at([x, y]).is_some() && world.ready(x, y),
            )?
        } else {
            self.bus_service.wait_scale
        };
        Ok(
            (owner.active() || (!tram_priority && owner.board.selected.is_some()))
                .then(|| sop_core::trams::WorldSteps::new(real_dt, scale, self.game.paused))
                .transpose()?,
        )
    }
    pub(super) fn finish_bus_frame(&mut self) -> Result<()> {
        let Some(owner) = self.bus_service.owner.as_mut().filter(|o| o.active()) else {
            self.bus_service.ride_at = None;
            return Ok(());
        };
        let ticket = self.progress.wallet.has_ticket(self.progress.clock.t);
        if self.bus_service.ticket_was && !ticket {
            self.bus_service
                .pid
                .board(&mut self.progress.wallet, self.progress.clock.t);
            self.progress.ticket_capture = sop_app::persistence::live::TicketCapture::Expired;
        }
        self.bus_service.ticket_was = ticket;
        let traffic = self.city_traffic.as_mut().context("bus actual traffic")?;
        if !owner.ride.lost(traffic.core_traffic())? {
            let at = owner.ride.at_stop(traffic.core_traffic())?;
            if self.bus_service.ride_at == Some(false) && at {
                let roll = self.camera_random.draw();
                if self
                    .bus_service
                    .pid
                    .check(sop_core::money::CHECK_STOP, roll)
                {
                    self.police
                        .inspector
                        .as_mut()
                        .context("bus inspector owner")?
                        .start_tram(
                            self.bus_service
                                .permit
                                .as_ref()
                                .context("bus inspector permit")?,
                            u64::from(self.scene_epoch),
                            [self.game.walker.x, self.game.walker.y],
                            roll,
                        )?;
                }
            }
            self.bus_service.ride_at = Some(at);
            if self.police.inspector.as_ref().is_some_and(|i| {
                i.core.phase == sop_core::inspector::Phase::Decide
                    && i.core.place == sop_core::inspector::Where::Tram
            }) {
                traffic.hold_bus(owner.ride.vehicle.unwrap())?;
            }
        }
        Ok(())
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
            let owner = self.bus_service.owner.as_ref().unwrap();
            if owner.ride.can_leave(
                self.city_traffic
                    .as_ref()
                    .context("bus actual traffic")?
                    .core_traffic(),
            )? {
                self.bus_alight()?;
            } else {
                self.bus_service.owner.as_mut().unwrap().ride.off = true;
            }
            return Ok(true);
        }
        if self.game.walker.flight.is_some() || self.game.walker_support.level != Some(0) {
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
        let held_ticket = self.progress.wallet.held().is_some();
        self.bus_service
            .pid
            .board(&mut self.progress.wallet, self.progress.clock.t);
        if held_ticket && self.progress.wallet.held().is_none() {
            self.progress.ticket_capture = sop_app::persistence::live::TicketCapture::Expired;
        }
        self.bus_service.ticket_was = self.progress.wallet.has_ticket(self.progress.clock.t);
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
    pub(super) fn bus_alight(&mut self) -> Result<bool> {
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
        let point = sop_world::placement::nearest_walkable(
            |x, y| {
                ensure!(world.ready(x, y), "bus landing is preparing");
                Ok(world.base_cell(x, y))
            },
            exit.position[0],
            exit.position[1],
            60.,
        )?;
        let run = self
            .police
            .inspector
            .as_ref()
            .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide);
        if run {
            for side in [0., 1., -1.] {
                let h = exit.heading + side * std::f64::consts::FRAC_PI_2;
                let d = if side == 0. { 0. } else { 1.5 };
                ensure!(
                    world.ready(point[0] + h.cos() * d, point[1] + h.sin() * d),
                    "bus landing is preparing"
                );
            }
        }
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
            self.stop_waiting.toggle_driven_doors(id,&mut self.game.car);return Ok(true);
        }
        if key==KeyCode::KeyF && self.bus_active(){self.bus_takeover()?;return Ok(true);}
        if key==KeyCode::KeyE && self.bus_service.driver.is_some() && self.game.boarding.walking(){self.bus_cancel_entry()?;return Ok(true);}
        if !self.bus_active() {
            return Ok(key == KeyCode::Space && self.bus_service.waiting());
        }
        match key {
            KeyCode::KeyE => {
                self.bus_interact()?;
            }
            KeyCode::KeyW | KeyCode::ArrowUp => self
                .bus_service
                .owner
                .as_mut()
                .unwrap()
                .ride
                .pick(self.city_traffic.as_ref().unwrap().core_traffic(), -1)?,
            KeyCode::KeyS | KeyCode::ArrowDown => self
                .bus_service
                .owner
                .as_mut()
                .unwrap()
                .ride
                .pick(self.city_traffic.as_ref().unwrap().core_traffic(), 1)?,
            KeyCode::KeyB
            | KeyCode::Digit1
            | KeyCode::Digit2
            | KeyCode::Digit3
            | KeyCode::Digit4 => {
                if key == KeyCode::KeyB && self.inspector_pay()? {
                    return Ok(true);
                }
                if self
                    .police
                    .inspector
                    .as_ref()
                    .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide)
                {
                    return Ok(true);
                }
                let n = match key {
                    KeyCode::Digit1 => 0,
                    KeyCode::Digit3 => 2,
                    KeyCode::Digit4 => 3,
                    _ => 1,
                };
                if self.bus_service.pid.buy(
                    &mut self.progress.wallet,
                    self.progress.clock.t,
                    sop_core::money::TICKETS[n],
                ) {
                    self.progress.ticket_capture =
                        sop_app::persistence::live::TicketCapture::Purchased;
                }
            }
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
