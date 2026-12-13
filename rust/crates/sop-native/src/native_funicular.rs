//! Actual three-car passenger owner; one common transit/world clock in Main.
use crate::*;
use anyhow::ensure;
use sop_core::funicular;
use sop_world::{
    MapIndex,
    models::funicular::{CACHE_LIMIT, CPU_CREDIT, Prepared},
    streaming::TemporaryCpu,
};
use std::sync::{
    Weak,
    atomic::{AtomicBool, Ordering},
};
#[cfg(feature="rapier-physics")]
#[path="native_funicular_physics.rs"]
mod physics;
pub struct Completed {
    scope: Arc<()>,
    index: Arc<MapIndex>,
    result: Result<(Arc<Prepared>, TemporaryCpu), String>,
}
pub use crate::native_funicular_passenger::Passenger;
#[derive(Clone, Copy, serde::Serialize)]
pub struct Landing {
    pub car: usize,
    pub line: usize,
    pub stop: Option<usize>,
    pub exit: [f64; 2],
    pub point: [f64; 2],
}
pub struct State {
    pub prepared: Option<Arc<Prepared>>,
    pub owner: funicular::State,
    map: Weak<MapIndex>,
    scope: Arc<()>,
    pending: Option<Arc<AtomicBool>>,
    cpu: Option<TemporaryCpu>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    pub pid: sop_core::money::PidRide,
    pub permit: Option<native_police::inspector::NoTicketPermit>,
    at: Option<Option<usize>>,
    ticket_was: bool,
    close: [bool; 3],
    instances: Vec<sop_render::funicular::Instance>,
    rows: [String; 12],
    pub last_landing: Option<Landing>,
    pub epoch: u32,
    pub standing: Option<sop_world::models::funicular::Standing>,
    #[cfg(feature="rapier-physics")]
    physics: physics::Clock,
}
impl Default for State {
    fn default() -> Self {
        Self {
            prepared: None,
            owner: Default::default(),
            map: Weak::new(),
            scope: Arc::new(()),
            pending: None,
            cpu: None,
            gpu_attempt: None,
            error: None,
            gpu_error: None,
            pid: Default::default(),
            permit: None,
            at: None,
            ticket_was: false,
            close: [false; 3],
            instances: Vec::with_capacity(4),
            rows: std::array::from_fn(|_| String::with_capacity(256)),
            last_landing: None,
            epoch: 0,
            standing: None,
            #[cfg(feature="rapier-physics")]
            physics: Default::default(),
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(c) = &self.pending {
            c.store(true, Ordering::Release);
        }
    }
}
impl State {
    pub(crate) fn contact_frame(&self)->Option<native_person_contacts::funicular::Frame>{
        let p=self.prepared.as_ref()?;
        Some(native_person_contacts::funicular::Frame{epoch:self.epoch,bodies:std::array::from_fn(|id|{
            let pose=self.owner.poses[id];if !pose.visible||self.owner.rider==Some(id){return None;}
            let spec=&p.metadata.lines[p.cars[id].line].spec;
            Some(native_person_contacts::funicular::Body{car:id,point:pose.point,heading:pose.heading,height:pose.height,slope:pose.slope,velocity:pose.velocity,length:spec.length,width:spec.width})
        })})
    }
    pub fn passenger(&self) -> Option<Passenger> {
        self.prepared.as_ref()?;
        Passenger::for_active_car(self.scope.clone(), self.epoch, self.owner.rider)
    }
    pub fn active(&self) -> bool {
        self.owner.rider.is_some()
    }
    pub fn reset_scene(&mut self, epoch: u32) {
        self.owner = Default::default();
        self.pid = Default::default();
        self.permit = None;
        self.at = None;
        self.close.fill(false);
        self.instances.clear();
        self.last_landing = None;
        self.standing = None;
        self.epoch = epoch;
        #[cfg(feature="rapier-physics")]
        {self.physics=Default::default();}
    }
    pub fn complete(&mut self, c: Completed, index: Option<&Arc<MapIndex>>) {
        if !Arc::ptr_eq(&self.scope, &c.scope) {
            return;
        }
        self.pending = None;
        if index.is_none_or(|i| !Arc::ptr_eq(i, &c.index)) {
            return;
        }
        match c.result {
            Ok((p, cpu)) => {
                self.prepared = Some(p);
                self.cpu = Some(cpu);
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub fn step(&mut self, game: &mut Game, world: &impl Ground, clock: f64) -> Result<()> {
        if let Some(p) = &self.prepared {
            #[cfg(feature="rapier-physics")]
            if self.physics.enabled {
                let next=self.physics.next.take().context("actual R2 funicular Source step was not prepared")?;
                ensure!(next.clock==clock&&next.epoch==self.epoch,"actual R2 funicular Source clock/epoch changed");
                // Only update()'s poses are predicted. Preserve genuine later
                // arrest/leaving/Inspector mutations to the live ride owner.
                self.owner.poses=next.poses;self.physics.committed=Some(clock);
            } else {self.owner.update(&p.metadata.lines,&p.cars,clock,world);}
            #[cfg(not(feature="rapier-physics"))]
            self.owner.update(&p.metadata.lines,&p.cars,clock,world);
            if let Some((seat, velocity)) = self.owner.seat() {
                let id=self.owner.rider.context("actual funicular rider")?;
                let floor=self.standing_at(id,&seat,world).context("actual funicular standing volume unavailable")?;
                [game.walker.x, game.walker.y] = floor.point;
                game.walker.h = seat.heading;
                [game.walker.vx, game.walker.vy] = velocity;
                game.walker_support
                    .track(world, floor.point[0], floor.point[1]);
                game.walker.perch=floor.height-game.walker_support.view(world).height(floor.point[0],floor.point[1]);
                self.standing=Some(floor);
            }
        }
        Ok(())
    }
    fn standing_at(&self,id:usize,pose:&funicular::Pose,world:&impl Ground)->Option<sop_world::models::funicular::Standing>{
        self.prepared.as_ref()?.standing_clear(id,pose,self.standing,world)
    }
    pub fn rider_line_name(&self) -> Option<&str> {
        let id = self.owner.rider?;
        let p = self.prepared.as_ref()?;
        Some(&p.metadata.lines[p.cars[id].line].spec.name)
    }
    pub fn capture_anchor(&self)->Option<[f64;2]>{self.owner.rider.map(|id|self.owner.poses[id].point)}
    pub fn boardable(&self, point: [f64; 2], any: bool) -> Option<usize> {
        let p = self.prepared.as_ref()?;
        self.owner.near(&p.metadata.lines, &p.cars, point, any)
    }
    pub fn interests(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        #[cfg(feature="rapier-physics")]
        let needed=self.physics.needed;
        #[cfg(not(feature="rapier-physics"))]
        let needed=None;
        self.owner.rider.into_iter().flat_map(|id| {
            let p = &self.prepared.as_ref().unwrap().cars[id];
            let pose = self.owner.poses[id];
            let next = p
                .path
                .at(pose.along + if pose.up { 110. } else { -110. })
                .point;
            [
                (pose.point, next),
                (
                    p.path.at(pose.along - 8.).point,
                    p.path.at(pose.along + 8.).point,
                ),
            ]
        }).chain(self.owner.rider.and(needed))
    }
    pub fn ride_ready(&mut self, clock: f64, dt: f64, world: &impl Ground) -> bool {
        let Some(id) = self.owner.rider else {
            return true;
        };
        let Some(p) = &self.prepared else {
            return false;
        };
        let mut next = self.owner.clone();
        next.update(&p.metadata.lines, &p.cars, clock + dt, world);
        #[cfg(feature="rapier-physics")]
        if self.physics.enabled&&!next.poses[id].visible{
            let at=next.poses[id].along;
            self.physics.needed=Some((p.cars[id].path.at(at-8.).point,p.cars[id].path.at(at+8.).point));
        }
        next.poses[id].visible && self.standing_at(id,&next.poses[id],world).is_some()
    }
    pub fn picture(
        &mut self,
        r: &mut Renderer,
        world: &impl Ground,
        clock: f64,
        camera: sop_core::Camera,
        street: bool,
        quality:sop_app::persistence::graphics::Street,
    ) -> Result<()> {
        let Some(p) = &self.prepared else {
            return Ok(());
        };
        if !r.funicular_ready(p) {
            return Ok(());
        }
        #[cfg(feature="rapier-physics")]
        if !self.physics.enabled {self.owner.update(&p.metadata.lines,&p.cars,clock,world);}
        #[cfg(not(feature="rapier-physics"))]
        self.owner.update(&p.metadata.lines,&p.cars,clock,world);
        self.instances.clear();
        for c in &p.metadata.cars {
            let id = c.source.id;
            let pose = self.owner.poses[id];
            if !pose.visible
                || (pose.point[0] - camera.eye[0]).hypot(pose.point[1] + camera.eye[2]) > 550.
            {
                continue;
            }
            self.close[id]=street&&quality.few_near(self.close[id],(glam::DVec3::new(pose.point[0],pose.height,-pose.point[1])-glam::DVec3::from_array(camera.eye)).length_squared(),50.);
            let model = p.body_matrix(id,&pose);
            self.instances.push(sop_render::funicular::Instance {
                car: id,
                page: if self.close[id] { c.close } else { c.simple },
                model: model.to_cols_array_2d(),
            });
            if let Some(frame) = c.frame {
                let model = p.frame_matrix(id,&pose).context("actual separate funicular frame transform")?;
                self.instances.push(sop_render::funicular::Instance {
                    car: id,
                    page: frame,
                    model: model.to_cols_array_2d(),
                });
            }
        }
        r.update_funicular(p, &self.instances)
    }
    pub fn rows(&mut self, point: [f64; 2], balance: f64) -> Option<&[String]> {
        use std::fmt::Write;
        let id = self.owner.rider.or_else(|| self.boardable(point, true))?;
        let p = self.prepared.as_ref()?;
        let car = &p.cars[id];
        let line = &p.metadata.lines[car.line];
        let pose = &self.owner.poses[id];
        for r in &mut self.rows {
            r.clear();
        }
        self.rows[0].push_str(&line.spec.name);
        let _ = write!(
            self.rows[1],
            "{balance:.0} KC   {:.0} KM/H",
            pose.velocity[0].hypot(pose.velocity[1]) * 3.6
        );
        if self.active() {
            if let Some(st) = pose.stop {
                let _ = write!(self.rows[2], "AT {}   E GET OFF", line.stops[st].name);
            } else {
                let _ = write!(
                    self.rows[2],
                    "{}   HOLD SHIFT TO SPEED UP",
                    if pose.up { "GOING UP" } else { "GOING DOWN" }
                );
            }
            if self.pid.on() {
                self.rows[4].push_str("1 30MIN 36KC  2/B 90MIN 46KC");
                self.rows[5].push_str("3 24H 140KC  4 72H 340KC");
                let _ = write!(self.rows[6], "{:.0} S", self.pid.left.max(0.));
            } else if line.spec.ticket {
                self.rows[4].push_str("VALID PID TICKET");
            } else {
                self.rows[4].push_str("FREE RIDE");
            }
        } else if pose.open {
            self.rows[2].push_str("E RIDE THE FUNICULAR");
        } else {
            self.rows[2].push_str("FUNICULAR CLOSED");
            for h in &line.spec.hours {
                let _ = write!(
                    self.rows[3],
                    "{:02}:{:02}-{:02}:{:02} ",
                    h[0].floor() as u8,
                    ((h[0] % 1.) * 60.).round() as u8,
                    h[1].floor() as u8,
                    ((h[1] % 1.) * 60.).round() as u8
                );
            }
        }
        Some(&self.rows)
    }
    pub fn status(&self, r: Option<&Renderer>) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_actual_source_funiculars","epoch":self.epoch,"preparing":self.pending.is_some(),"ready":self.prepared.as_ref().is_some_and(|p|r.is_some_and(|r|r.funicular_ready(p))),"error":self.error,"gpu_error":self.gpu_error,"active":self.active(),"standing":self.standing,"runtime":self.owner,"lines":self.prepared.as_ref().map(|p|&p.metadata.lines),"pid":self.pid.state.map(|p|format!("{p:?}")),"grace":self.pid.left,"render":r.and_then(|r|r.funicular_status()),"last_landing":self.last_landing,"cpu_credit":self.cpu.as_ref().map(TemporaryCpu::bytes),"source_mid_stop_limit":"car1 pause at mirror distance does not meet Source Nebozizek stop detection","required_gaps":["ordinary_R2_device_interoperability","funicular_waiting_crowd_ordinary_acceptance","NH_ordinary_route_acceptance","device_appearance_acceptance"]})
    }
}
impl App {
    pub(super) fn funicular_status(&self) -> serde_json::Value {
        let mut v = self
            .funicular
            .status(self.gpu.as_ref().map(|g| &g.renderer));
        v["requested"] = self.options.funiculars.into();
        let q=self.graphics_settings.inputs().street;
        v["source_detail_policy"]=serde_json::json!({"few_reach":q.few_reach,"enter_m":50.*q.few_reach,"keep_m":50.*q.few_reach*1.15});
        v["time"] = self.tram_service.status(None)["time"].clone();
        v["near"] = self
            .funicular
            .boardable([self.game.walker.x, self.game.walker.y], false)
            .into();
        v["cars"] = serde_json::json!(self.funicular.prepared.as_ref().map(|p| &p.cars));
        v["source_contacts"]=serde_json::json!(self.city_motion.as_ref().and_then(|m|m.0.funicular_receipt()));
        #[cfg(feature="rapier-physics")]
        {v["rail"]=serde_json::json!({"requested":self.options.rapier_r2,"epoch":self.funicular.epoch,"committed_clock":self.funicular.physics.committed,"pending_clock":self.funicular.physics.next.as_ref().map(|n|n.clock),"actual_parts":4,"kinematic_only":true,"contacts":self.city_motion.as_ref().and_then(|m|m.0.funicular_receipt())});}
        v
    }
    pub(super) fn prepare_funicular(&mut self) -> Result<()> {
        if !self.options.funiculars {
            return Ok(());
        }
        let Some(stream) = &self.streaming else {
            return Ok(());
        };
        if !self.funicular.map.ptr_eq(&Arc::downgrade(stream.index())) {
            self.funicular = State::default();
            self.funicular.map = Arc::downgrade(stream.index());
            self.funicular.epoch = self.scene_epoch;
        }
        #[cfg(feature="rapier-physics")]
        {self.funicular.physics.enabled=self.options.rapier_r2;}
        if self.funicular.prepared.is_none()
            && self.funicular.pending.is_none()
            && self.funicular.error.is_none()
            && let Some(cpu) = stream.cache.reserve_temporary_cpu(CPU_CREDIT)
        {
            let scope = self.funicular.scope.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            self.funicular.pending = Some(cancel.clone());
            let index = stream.index().clone();
            let data = self.options.data.clone();
            let cache = self
                .options
                .funicular_model_cache
                .clone()
                .context("funicular model cache")?;
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let proof = index.clone();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle.block_on(async {
                        ensure!(
                            !cancel.load(Ordering::Acquire),
                            "funicular preparation cancelled"
                        );
                        let data = assets::Assets::new(&data)?;
                        let raw = data.read_bounded("index.json", 8 * 1024 * 1024).await?;
                        let hash = sop_world::asset_hash::sha256(&raw);
                        drop(raw);
                        let source = assets::Assets::new(
                            cache
                                .parent()
                                .context("funicular cache parent")?
                                .to_str()
                                .context("funicular cache UTF8")?,
                        )?;
                        let bytes = source
                            .read_bounded(
                                cache
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .context("funicular cache filename")?,
                                CACHE_LIMIT,
                            )
                            .await?;
                        let model = Prepared::decode(&bytes, hash)?;
                        ensure!(
                            index.area == "praha" && !cancel.load(Ordering::Acquire),
                            "funicular actual map/cancellation"
                        );
                        Ok::<_, anyhow::Error>((model, cpu))
                    })
                }))
                .map_err(|_| "funicular preparation worker panicked".to_owned())
                .and_then(|r| r.map_err(|e| format!("{e:#}")));
                let _ = proxy.send_event(Event::FunicularPrepared(Box::new(Completed {
                    scope,
                    index: proof,
                    result,
                })));
            });
        }
        let Some(p) = &self.funicular.prepared else {
            return Ok(());
        };
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if !gpu.renderer.funicular_ready(p)
            && !self
                .funicular
                .gpu_attempt
                .as_ref()
                .is_some_and(|o| o.current(&gpu.renderer))
        {
            self.funicular.gpu_attempt = Some(gpu.renderer.owner_stamp());
            let result = self.runtime.block_on(async {
                let ready = gpu.renderer.prepare_funicular(p).await?;
                gpu.renderer.install_funicular(ready, p)
            });
            self.funicular.gpu_error = result.err().map(|e| format!("{e:#}"));
        }
        Ok(())
    }
    pub(super) fn funicular_frame_steps(
        &mut self,
        dt: f64,
        steps: sop_core::trams::WorldSteps,
    ) -> Result<sop_core::trams::WorldSteps> {
        if !self.funicular.active() {
            return Ok(steps);
        }
        ensure!(
            !self.tram_service.active() && !self.bus_service.active(),
            "one actual active ride authority"
        );
        let real = if self.game.paused { 0. } else { dt };
        self.funicular.pid.update(real);
        let scale = self.funicular.owner.speed_up(real, self.input.run);
        sop_core::trams::WorldSteps::new(dt, scale, self.game.paused).map_err(Into::into)
    }
    pub(super) fn finish_funicular_frame(&mut self) -> Result<()> {
        let Some(id) = self.funicular.owner.rider else {
            self.funicular.at = None;
            return Ok(());
        };
        let ticket = self.progress.wallet.has_ticket(self.progress.clock.t);
        if self.funicular.ticket_was && !ticket {
            self.funicular
                .pid
                .board(&mut self.progress.wallet, self.progress.clock.t);
            self.progress.ticket_capture = sop_app::persistence::live::TicketCapture::Expired;
        }
        self.funicular.ticket_was = ticket;
        let at = self.funicular.owner.poses[id].stop;
        if self.funicular.at == Some(None) && at.is_some() {
            let roll = self.camera_random.draw();
            if self.funicular.pid.check(sop_core::money::CHECK_STOP, roll) {
                self.police
                    .inspector
                    .as_mut()
                    .context("funicular inspector")?
                    .start_funicular(
                        self.funicular.permit.as_ref().context("funicular permit")?,
                        u64::from(self.scene_epoch),
                        self.funicular.owner.poses[id].point,
                        roll,
                    )?;
            }
        }
        self.funicular.at = Some(at);
        if at.is_none()
            && self.police.inspector.as_ref().is_some_and(|i| {
                i.core.phase == sop_core::inspector::Phase::Decide
                    && i.core.place == sop_core::inspector::Where::Funicular
            })
        {
            self.inspector_step_transit(0., true, false)?;
        }
        Ok(())
    }
    pub(super) fn funicular_interact(&mut self) -> Result<bool> {
        if !self.options.funiculars
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.police.active()
            || self.tram_service.active()
            || self.bus_service.active()
            || (self.ferries.active()||self.boats.active())
            || self.recovery.state.frozen > 0.
            || self.progress.health.dead()
        {
            return Ok(false);
        }
        if self.funicular.active() {
            if self.funicular.owner.can_leave() {
                self.funicular_alight()?;
            }
            return Ok(true);
        }
        if self.game.walker.flight.is_some() || self.game.walker_support.level != Some(0) {
            return Ok(false);
        }
        let Some(id) = self
            .funicular
            .boardable([self.game.walker.x, self.game.walker.y], false)
        else {
            return Ok(false);
        };
        let prepared = self.funicular.prepared.as_ref().unwrap();
        if !self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.funicular_ready(prepared))
        {
            return Ok(true);
        }
        let ticketed = prepared.metadata.lines[prepared.cars[id].line].spec.ticket;
        let floor={let world=GroundView::new(&self.mvp.as_ref().context("funicular world")?.world,self.streaming.as_ref());self.funicular.standing_at(id,&self.funicular.owner.poses[id],&world)};
        let Some(floor)=floor else{return Ok(true);};
        // Source's global expiry transition can start PID while any funicular
        // ride is active, including one initially boarded without a ticket.
        let Some(permit) = self.reserve_inspector_trip()? else {
            return Ok(true);
        };
        let permit = Some(permit);
        ensure!(self.funicular.owner.board(id), "actual funicular admission");
        self.funicular.standing=Some(floor);
        self.funicular.permit = permit;
        self.funicular.at = None;
        if ticketed {
            self.funicular
                .pid
                .board(&mut self.progress.wallet, self.progress.clock.t);
        }
        self.funicular.ticket_was = self.progress.wallet.has_ticket(self.progress.clock.t);
        self.input.jump = false;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("funicular camera: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn funicular_alight(&mut self) -> Result<bool> {
        let Some(id) = self.funicular.owner.rider else {
            return Ok(false);
        };
        ensure!(
            self.funicular.owner.can_leave(),
            "funicular exits only at actual stations"
        );
        let pose = self.funicular.owner.poses[id];
        let world = GroundView::new(
            &self.mvp.as_ref().context("funicular world")?.world,
            self.streaming.as_ref(),
        );
        let mut point = None;
        let mut exit = pose.point;
        for side in [1., -1.] {
            let at = [
                pose.point[0] - pose.heading.sin() * side * 2.8,
                pose.point[1] + pose.heading.cos() * side * 2.8,
            ];
            ensure!(
                world.ready(at[0], at[1]),
                "funicular landing support preparing"
            );
            if !sop_core::play::foot_blocked(&self.game.walker_support.view(&world), at[0], at[1]) {
                point = Some(at);
                exit = at;
                break;
            }
        }
        let point = match point {
            Some(p) => p,
            None => sop_world::placement::nearest_walkable(
                |x, y| {
                    sop_core::support::untracked_cell(&world, x, y)
                        .context("funicular landing preparing")
                },
                pose.point[0],
                pose.point[1],
                60.,
            )?,
        };
        ensure!(world.ready(point[0], point[1]), "funicular actual landing");
        let run = self
            .police
            .inspector
            .as_ref()
            .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide);
        let line = self.funicular.prepared.as_ref().unwrap().cars[id].line;
        ensure!(self.funicular.owner.leave(), "actual funicular departure");
        self.street = None;
        self.funicular.standing=None;
        self.funicular.last_landing = Some(Landing {
            car: id,
            line,
            stop: pose.stop,
            exit,
            point,
        });
        [self.game.walker.x, self.game.walker.y] = point;
        self.game.walker.h = pose.heading;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.game.walker.perch = 0.;
        self.game.walker_support.track(&world, point[0], point[1]);
        self.funicular.pid.leave();
        self.funicular.at = None;
        self.funicular.permit = None;
        if run {
            self.inspector_step_transit(0., false, true)?;
        }
        if let Some(i) = &mut self.police.inspector {
            i.cancel_trip();
        }
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("funicular camera: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn funicular_key(&mut self, key: KeyCode) -> Result<bool> {
        if !self.funicular.active() {
            return Ok(false);
        }
        match key {
            KeyCode::KeyE => {
                self.funicular_interact()?;
            }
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
                let id = self.funicular.owner.rider.unwrap();
                if !self.funicular.pid.on() {
                    return Ok(false);
                }
                let p = self.funicular.prepared.as_ref().unwrap();
                if p.metadata.lines[p.cars[id].line].spec.ticket || self.funicular.pid.on() {
                    let n = match key {
                        KeyCode::Digit1 => 0,
                        KeyCode::Digit3 => 2,
                        KeyCode::Digit4 => 3,
                        _ => 1,
                    };
                    if self.funicular.pid.buy(
                        &mut self.progress.wallet,
                        self.progress.clock.t,
                        sop_core::money::TICKETS[n],
                    ) {
                        self.progress.ticket_capture =
                            sop_app::persistence::live::TicketCapture::Purchased;
                    }
                }
            }
            KeyCode::KeyR | KeyCode::Space => {}
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn funicular_command(&mut self, key: sop_app::mvp::TramKey) -> Result<()> {
        ensure!(
            self.options.funiculars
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
            "funicular controls unavailable during another operation"
        );
        use sop_app::mvp::TramKey;
        let handled = if matches!(key, TramKey::Interact) {
            self.funicular_interact()?
        } else {
            let code = match key {
                TramKey::Ticket | TramKey::Ticket90 => KeyCode::KeyB,
                TramKey::Ticket30 => KeyCode::Digit1,
                TramKey::TicketDay => KeyCode::Digit3,
                TramKey::TicketThreeDays => KeyCode::Digit4,
                _ => anyhow::bail!("funicular has no selectable destination"),
            };
            self.funicular_key(code)?
        };
        ensure!(handled, "no funicular action available here");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn authentic_material_shader_layout() {
        let code = sop_render::funicular::shader().unwrap();
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        let pose = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("FuniPose"))
            .unwrap()
            .1;
        assert!(matches!(
            pose.inner,
            wgpu::naga::TypeInner::Struct { span: 144, .. }
        ));
    }
}
