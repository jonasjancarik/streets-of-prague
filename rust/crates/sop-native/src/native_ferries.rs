//! Actual clock-driven ferry passenger owner. No road-car lease or second mover.
use crate::*;
use anyhow::ensure;
use sop_core::{ferries, network::NetworkError};
use sop_world::{
    MapIndex,
    models::{
        ferry_service::{CACHE_LIMIT, CPU_CREDIT, Prepared},
        funicular::Standing,
    },
    streaming::TemporaryCpu,
};
use std::sync::{
    Weak,
    atomic::{AtomicBool, Ordering},
};

pub enum Failure {
    Budget(String),
    Data(String),
}
pub struct Completed {
    scope: Arc<()>,
    map: Weak<MapIndex>,
    result: std::result::Result<(Arc<Prepared>, ferries::State, TemporaryCpu), Failure>,
}
pub struct State {
    pub owner: Option<ferries::State>,
    pub prepared: Option<Arc<Prepared>>,
    map: Weak<MapIndex>,
    scope: Arc<()>,
    pending: Option<Arc<AtomicBool>>,
    cpu: Option<TemporaryCpu>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    pub hold: Option<&'static str>,
    pub pid: sop_core::money::PidRide,
    pub permit: Option<native_police::inspector::NoTicketPermit>,
    pub epoch: u32,
    pub standing: Option<Standing>,
    pub needed: Option<[[f64; 2]; 2]>,
    at: Option<Option<usize>>,
    ticket_was: bool,
    initialized: bool,
    close: [bool; 64],
    instances: Vec<sop_render::ferry_service::Instance>,
    rows: [String; 12],
    pub last_landing: Option<Landing>,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Landing {
    pub ferry: usize,
    pub stop: usize,
    pub exit: [f64; 2],
    pub point: [f64; 2],
}
impl Default for State {
    fn default() -> Self {
        Self {
            owner: None,
            prepared: None,
            map: Weak::new(),
            scope: Arc::new(()),
            pending: None,
            cpu: None,
            gpu_attempt: None,
            error: None,
            gpu_error: None,
            hold: None,
            pid: Default::default(),
            permit: None,
            epoch: 0,
            standing: None,
            needed: None,
            at: None,
            ticket_was: false,
            initialized: false,
            close: [false; 64],
            instances: Vec::new(),
            rows: std::array::from_fn(|_| String::new()),
            last_landing: None,
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(cancel) = &self.pending {
            cancel.store(true, Ordering::Release);
        }
    }
}
impl State {
    pub fn active(&self) -> bool {
        self.owner.as_ref().is_some_and(|o| o.me.is_some())
    }
    pub fn passenger(&self) -> Option<native_funicular_passenger::Passenger> {
        native_funicular_passenger::Passenger::for_active_ferry(
            self.scope.clone(),
            self.epoch,
            self.owner.as_ref()?.me.map(|id| id.0),
        )
    }
    pub fn camera_ground<'a, G: sop_core::play::Ground>(
        &'a self,
        world: &'a G,
        epoch: u32,
    ) -> Option<native_ferry_camera::View<'a, G>> {
        if epoch != self.epoch {
            return None;
        }
        let owner = self.owner.as_ref()?;
        let id = owner.me?;
        let pose = owner.pose(id)?;
        let model = self.prepared.as_ref()?;
        let floor = self.standing?;
        if !Arc::ptr_eq(&owner.data, &model.data)
            || floor.point != [pose.x, pose.y]
            || pose
                .z
                .is_none_or(|z| (floor.height - z - ferries::DECK).abs() > 1e-8)
        {
            return None;
        }
        Some(native_ferry_camera::View {
            world,
            owner,
            model,
            floor,
        })
    }
    pub fn capture_anchor(&self) -> Option<[f64; 2]> {
        let owner = self.owner.as_ref()?;
        let p = owner.pose(owner.me?)?;
        Some([p.x, p.y])
    }
    pub fn reset_scene(&mut self, epoch: u32) {
        if let Some(owner) = &mut self.owner {
            owner.leave();
        }
        self.pid.leave();
        self.permit = None;
        self.at = None;
        self.ticket_was = false;
        self.standing = None;
        self.needed = None;
        self.last_landing = None;
        self.epoch = epoch;
        self.initialized = false;
        self.instances.clear();
    }
    pub fn near(&self, point: [f64; 2], any: bool) -> Option<ferries::Id> {
        self.owner.as_ref()?.near(point, any)
    }
    pub fn ready(&self, r: Option<&Renderer>) -> bool {
        self.prepared
            .as_ref()
            .is_some_and(|p| self.owner.is_some() && r.is_some_and(|r| r.ferry_service_ready(p)))
    }
    pub fn update(
        &mut self,
        game: &mut sop_core::play::Game,
        world: &impl sop_core::play::Ground,
        clock: f64,
        day: f64,
        dt: f64,
    ) -> Result<()> {
        let Some(owner) = &mut self.owner else {
            return Ok(());
        };
        owner
            .update(clock, day, dt, |x, y| water(world, x, y))
            .map_err(|e| anyhow::anyhow!("Source ferry step: {e:?}"))?;
        self.initialized = true;
        if let Some(id) = owner.me {
            let pose = owner.pose(id).context("actual ferry rider")?;
            let floor = self
                .prepared
                .as_ref()
                .and_then(|p| p.standing(id, pose, world))
                .context("actual ferry standing support was not prepared")?;
            [game.walker.x, game.walker.y] = floor.point;
            game.walker.h = pose.h;
            [game.walker.vx, game.walker.vy] = [pose.vx * owner.scale, pose.vy * owner.scale];
            game.walker_support
                .track(world, floor.point[0], floor.point[1]);
            game.walker.perch = floor.height
                - game
                    .walker_support
                    .view(world)
                    .height(floor.point[0], floor.point[1]);
            anyhow::ensure!(game.walker.perch.is_finite(), "ferry actual support delta");
            self.standing = Some(floor);
        }
        Ok(())
    }
    pub fn ride_ready(
        &mut self,
        clock: f64,
        day: f64,
        dt: f64,
        world: &impl sop_core::play::Ground,
    ) -> Result<bool> {
        let Some(owner) = &self.owner else {
            return Ok(!self.active());
        };
        let Some(id) = owner.me else {
            self.needed = None;
            return Ok(true);
        };
        let next = owner
            .preview(id, clock + dt, day, dt, |x, y| water(world, x, y))
            .map_err(|e| anyhow::anyhow!("ferry next Source state: {e:?}"))?;
        let current = owner.pose(id).context("actual ferry support identity")?;
        self.needed = Some([
            [current.x.min(next.x) - 8., current.y.min(next.y) - 8.],
            [current.x.max(next.x) + 8., current.y.max(next.y) + 8.],
        ]);
        if let Some(landing) = owner.landing(id) {
            let exit = ferries::State::ashore(landing);
            if let Some(bounds) = &mut self.needed {
                for a in 0..2 {
                    bounds[0][a] = bounds[0][a].min(exit[a] - 30.);
                    bounds[1][a] = bounds[1][a].max(exit[a] + 30.);
                }
            }
        }
        let ready = self.needed.is_some_and(|b| world.ready_region(b))
            && self
                .prepared
                .as_ref()
                .is_some_and(|p| p.standing(id, &next, world).is_some());
        self.hold = (!ready).then_some("actual_ferry_water_and_deck_support");
        Ok(ready)
    }
    pub fn interests(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        self.needed.into_iter().map(|b| (b[0], b[1]))
    }
    pub fn picture(
        &mut self,
        r: &mut Renderer,
        world: &impl sop_core::play::Ground,
        camera: sop_core::Camera,
        street: bool,
        quality:sop_app::persistence::graphics::Street,
    ) -> Result<()> {
        let Some(p) = &self.prepared else {
            return Ok(());
        };
        let Some(owner) = &self.owner else {
            return Ok(());
        };
        if !r.ferry_service_ready(p) {
            return Ok(());
        }
        self.instances.clear();
        for (id, pose) in owner.poses() {
            if let Some(z) = pose.z {
                let at = glam::DVec3::new(pose.x, z, -pose.y);
                self.close[id.0]=street&&quality.few_near(self.close[id.0],(at-glam::DVec3::from_array(camera.eye)).length_squared(),50.);
                let model =
                    glam::DMat4::from_translation(at) * glam::DMat4::from_rotation_y(pose.h);
                self.instances.push(sop_render::ferry_service::Instance {
                    ferry: id.0,
                    part: sop_render::ferry_service::Part::Body {
                        close: self.close[id.0],
                    },
                    model: model.to_cols_array_2d(),
                    opacity: 1.,
                });
                let speed = pose.vx.hypot(pose.vy) / ferries::SPEED;
                if speed > 0.12 {
                    self.instances.push(sop_render::ferry_service::Instance {
                        ferry: id.0,
                        part: sop_render::ferry_service::Part::Wake,
                        model: (glam::DMat4::from_translation(glam::DVec3::new(
                            pose.x,
                            z + 0.07,
                            -pose.y,
                        )) * glam::DMat4::from_rotation_y(pose.h))
                        .to_cols_array_2d(),
                        opacity: ((speed - 0.12) / 0.6).clamp(0., 1.) as f32,
                    });
                }
            }
            for (stop, landing) in owner.data.ferries()[id.0].stops.iter().enumerate() {
                if let Some(z) = water(world, landing.berth[0], landing.berth[1]) {
                    let h = (landing.berth[1] - landing.gate[1])
                        .atan2(landing.berth[0] - landing.gate[0]);
                    let model = glam::DMat4::from_translation(glam::DVec3::new(
                        landing.gate[0],
                        z,
                        -landing.gate[1],
                    )) * glam::DMat4::from_rotation_y(h);
                    self.instances.push(sop_render::ferry_service::Instance {
                        ferry: id.0,
                        part: sop_render::ferry_service::Part::Pier { stop },
                        model: model.to_cols_array_2d(),
                        opacity: 1.,
                    });
                }
            }
        }
        r.update_ferry_service(p, &self.instances)
    }
    pub fn rows(&mut self, point: [f64; 2], day: f64, balance: f64) -> Option<&[String]> {
        use std::fmt::Write;
        let owner = self.owner.as_ref()?;
        let id = owner.me.or_else(|| owner.near(point, true))?;
        let line = &owner.data.ferries()[id.0];
        let pose = owner.pose(id)?;
        for row in &mut self.rows {
            row.clear();
        }
        let _ = write!(self.rows[0], "FERRY {}", line.r#ref);
        if self.active() {
            if let Some(stop) = pose.stop {
                let _ = write!(self.rows[1], "AT {}   E GET OFF", line.stops[stop].name);
            } else {
                let _ = write!(self.rows[1], "TO {}", line.stops[pose.to].name);
                self.rows[2].push_str("HOLD SHIFT TO SPEED UP");
            }
            if self.pid.on() {
                self.rows[4].push_str("1 30MIN 36KC  2/B 90MIN 46KC");
                self.rows[5].push_str("3 24H 140KC  4 72H 340KC");
                let _ = write!(self.rows[6], "{:.0} S", self.pid.left.max(0.));
            } else {
                self.rows[4].push_str("VALID PID TICKET");
            }
        } else if pose.open {
            let _ = write!(self.rows[1], "E TAKE FERRY TO {}", line.stops[pose.to].name);
        } else {
            self.rows[1].push_str("FERRY CLOSED");
            if !line.all_year && !(91. ..=304.).contains(&day) {
                self.rows[2].push_str("SAILS APRIL TO OCTOBER");
            } else {
                let minutes = line.hours.map(|h| (h * 60.).floor() as usize);
                let _ = write!(
                    self.rows[2],
                    "SAILS {:02}:{:02}-{:02}:{:02}",
                    minutes[0] / 60,
                    minutes[0] % 60,
                    minutes[1] / 60,
                    minutes[1] % 60
                );
            }
        }
        let _ = write!(self.rows[8], "MONEY {:.0} KC", balance);
        Some(&self.rows)
    }
    pub fn status(&self, r: Option<&Renderer>) -> serde_json::Value {
        serde_json::json!({"profile":"actual_source_ferries","epoch":self.epoch,"preparing":self.pending.is_some(),"ready":self.ready(r),"error":self.error,"gpu_error":self.gpu_error,"hold":self.hold,"active":self.active(),"rider":self.owner.as_ref().and_then(|o|o.me),"poses":self.owner.as_ref().map(|o|o.poses().collect::<Vec<_>>()),"scale":self.owner.as_ref().map(|o|o.scale),"standing":self.standing,"needed":self.needed,"last_landing":self.last_landing,"pid":self.pid.state.map(|p|format!("{p:?}")),"grace":self.pid.left,"render":r.and_then(Renderer::ferry_service_status),"cpu_credit":self.cpu.as_ref().map(TemporaryCpu::bytes),"motion_authority":"Source_ferry_clock_no_road_car_body"})
    }
}
fn water(world: &impl sop_core::play::Ground, x: f64, y: f64) -> Option<f64> {
    if !world.ready(x, y) {
        return None;
    }
    let z = world.water_height(x, y);
    z.is_finite().then_some(z)
}

impl App {
    pub(super) fn prepare_ferries(&mut self) -> Result<()> {
        if !self.options.ferries {
            return Ok(());
        }
        let Some(stream) = &self.streaming else {
            return Ok(());
        };
        if !self.ferries.map.ptr_eq(&Arc::downgrade(stream.index())) {
            self.ferries = State::default();
            self.ferries.map = Arc::downgrade(stream.index());
            self.ferries.epoch = self.scene_epoch;
        }
        if self.ferries.prepared.is_none()
            && self.ferries.pending.is_none()
            && self.ferries.error.is_none()
            && let Some(cpu) = stream.cache.reserve_temporary_cpu(CPU_CREDIT)
        {
            let scope = self.ferries.scope.clone();
            let map = self.ferries.map.clone();
            let cancel = Arc::new(AtomicBool::new(false));
            self.ferries.pending = Some(cancel.clone());
            let budget = stream.navigation.drive.budget().clone();
            let data = self.options.data.clone();
            let cache = self
                .options
                .ferry_model_cache
                .clone()
                .context("ferry model cache")?;
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle.block_on(async move {
                        anyhow::ensure!(
                            !cancel.load(Ordering::Acquire),
                            "ferry preparation cancelled"
                        );
                        let source = assets::Assets::new(&data)?;
                        let river = source
                            .read_bounded("river.json", sop_core::river::MAX_BYTES)
                            .await?;
                        let source = assets::Assets::new(
                            cache
                                .parent()
                                .context("ferry cache parent")?
                                .to_str()
                                .context("ferry cache UTF8")?,
                        )?;
                        let raw = source
                            .read_bounded(
                                cache
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .context("ferry cache filename")?,
                                CACHE_LIMIT,
                            )
                            .await?;
                        let prepared = Prepared::decode(&raw, &river, &budget)?;
                        let owner = ferries::State::new(prepared.data.clone(), &budget).map_err(
                            |e| match e {
                                ferries::Error::Budget(e) => anyhow::Error::new(e),
                                other => anyhow::anyhow!("Source ferry constructor: {other:?}"),
                            },
                        )?;
                        drop(raw);
                        drop(river);
                        anyhow::ensure!(
                            !cancel.load(Ordering::Acquire),
                            "ferry preparation cancelled"
                        );
                        Ok::<_, anyhow::Error>((prepared, owner, cpu))
                    })
                }))
                .map_err(|_| Failure::Data("ferry preparation worker panicked".to_owned()))
                .and_then(|r| {
                    r.map_err(|e| {
                        if e.downcast_ref::<NetworkError>()
                            .is_some_and(|e| matches!(e, NetworkError::Limit(_)))
                        {
                            Failure::Budget(format!("{e:#}"))
                        } else {
                            Failure::Data(format!("{e:#}"))
                        }
                    })
                });
                let _ = proxy.send_event(Event::FerriesPrepared(Box::new(Completed {
                    scope,
                    map,
                    result,
                })));
            });
        }
        let Some(prepared) = &self.ferries.prepared else {
            return Ok(());
        };
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if !gpu.renderer.ferry_service_ready(prepared)
            && !self
                .ferries
                .gpu_attempt
                .as_ref()
                .is_some_and(|o| o.current(&gpu.renderer))
        {
            self.ferries.gpu_attempt = Some(gpu.renderer.owner_stamp());
            let result = self.runtime.block_on(async {
                let ready = gpu.renderer.prepare_ferry_service(prepared).await?;
                gpu.renderer.install_ferry_service(ready, prepared)
            });
            self.ferries.gpu_error = result.err().map(|e| format!("{e:#}"));
        }
        if self.ferries.gpu_error.is_none() && gpu.renderer.ferry_service_ready(prepared) {
            let retained = prepared.retained_bytes()
                + std::mem::size_of::<State>()
                + 32
                + self.ferries.instances.capacity()
                    * std::mem::size_of::<sop_render::ferry_service::Instance>()
                + self
                    .ferries
                    .rows
                    .iter()
                    .map(String::capacity)
                    .sum::<usize>()
                + gpu.renderer.retained_ferry_cpu_bytes();
            if let Some(cpu) = self.ferries.cpu.as_mut() {
                cpu.shrink_to(retained)?;
            }
            if !self.ferries.initialized {
                let world = GroundView::new(
                    &self.mvp.as_ref().context("ferry world")?.world,
                    self.streaming.as_ref(),
                );
                self.ferries.update(
                    &mut self.game,
                    &world,
                    self.progress.clock.t,
                    self.progress.season_day,
                    0.,
                )?;
            }
        }
        Ok(())
    }
    pub(super) fn finish_ferry_preparation(&mut self, completed: Completed) -> Result<()> {
        if !Arc::ptr_eq(&completed.scope, &self.ferries.scope)
            || !completed.map.ptr_eq(&self.ferries.map)
        {
            return Ok(());
        }
        self.ferries.pending = None;
        match completed.result {
            Ok((prepared, owner, cpu)) => {
                let capacity = prepared.metadata.lines.len() * 2
                    + prepared
                        .data
                        .ferries()
                        .iter()
                        .map(|f| f.stops.len())
                        .sum::<usize>();
                let row_capacity = 128
                    + prepared
                        .data
                        .ferries()
                        .iter()
                        .flat_map(|f| {
                            std::iter::once(f.r#ref.len())
                                .chain(f.stops.iter().map(|s| s.name.len()))
                        })
                        .max()
                        .unwrap_or(0);
                let required = prepared.retained_bytes()
                    + std::mem::size_of::<State>()
                    + capacity * std::mem::size_of::<sop_render::ferry_service::Instance>()
                    + 12 * row_capacity;
                anyhow::ensure!(
                    required <= cpu.bytes(),
                    "actual ferry retained CPU owner exceeds cold permit"
                );
                self.ferries.instances = Vec::with_capacity(capacity);
                self.ferries.rows = std::array::from_fn(|_| String::with_capacity(row_capacity));
                self.ferries.owner = Some(owner);
                self.ferries.prepared = Some(prepared);
                self.ferries.cpu = Some(cpu);
                self.ferries.hold = None;
            }
            Err(Failure::Budget(detail)) => {
                self.ferries.hold = Some("actual_ferry_graph_credit");
                tracing::debug!(detail, "ferry preparation awaits same graph owner");
            }
            Err(Failure::Data(error)) => self.ferries.error = Some(error),
        }
        Ok(())
    }
    pub(super) fn ferry_status(&self) -> serde_json::Value {
        let mut status = self.ferries.status(self.gpu.as_ref().map(|g| &g.renderer));
        status["requested"] = self.options.ferries.into();
        let q=self.graphics_settings.inputs().street;
        status["source_detail_policy"]=serde_json::json!({"few_reach":q.few_reach,"enter_m":50.*q.few_reach,"keep_m":50.*q.few_reach*1.15});
        status["near"] = serde_json::json!(
            self.ferries
                .near([self.game.walker.x, self.game.walker.y], false)
        );
        status["time"] = self.tram_service.status(None)["time"].clone();
        status["lines"] = serde_json::json!(self.ferries.owner.as_ref().map(|o| o.data.ferries()));
        status
    }
    pub(super) fn ferry_frame_steps(
        &mut self,
        dt: f64,
        steps: sop_core::trams::WorldSteps,
    ) -> Result<sop_core::trams::WorldSteps> {
        if !self.ferries.active() {
            return Ok(steps);
        }
        ensure!(
            !self.boats.active() && !self.funicular.active() && !self.tram_service.active() && !self.bus_service.active(),
            "one actual active ride authority"
        );
        let real = if self.game.paused { 0. } else { dt };
        self.ferries.pid.update(real);
        let scale = self
            .ferries
            .owner
            .as_mut()
            .unwrap()
            .speed_up(real, self.input.run)
            .map_err(|e| anyhow::anyhow!("ferry fast ride: {e:?}"))?;
        sop_core::trams::WorldSteps::new(dt, scale, self.game.paused).map_err(Into::into)
    }
    pub(super) fn finish_ferry_frame(&mut self) -> Result<()> {
        let Some(id) = self.ferries.owner.as_ref().and_then(|o| o.me) else {
            self.ferries.at = None;
            return Ok(());
        };
        let ticket = self.progress.wallet.has_ticket(self.progress.clock.t);
        if self.ferries.ticket_was && !ticket {
            self.ferries
                .pid
                .board(&mut self.progress.wallet, self.progress.clock.t);
            self.progress.ticket_capture = sop_app::persistence::live::TicketCapture::Expired;
        }
        self.ferries.ticket_was = ticket;
        let pose = *self
            .ferries
            .owner
            .as_ref()
            .unwrap()
            .pose(id)
            .context("actual ferry ride")?;
        if self.ferries.at == Some(None) && pose.stop.is_some() {
            let roll = self.camera_random.draw();
            if self.ferries.pid.check(sop_core::money::CHECK_STOP, roll) {
                self.police
                    .inspector
                    .as_mut()
                    .context("ferry inspector")?
                    .start_ferry(
                        self.ferries.permit.as_ref().context("ferry permit")?,
                        u64::from(self.scene_epoch),
                        [pose.x, pose.y],
                        roll,
                    )?;
            }
        }
        self.ferries.at = Some(pose.stop);
        if pose.stop.is_none()
            && self.police.inspector.as_ref().is_some_and(|i| {
                i.core.phase == sop_core::inspector::Phase::Decide
                    && i.core.place == sop_core::inspector::Where::Ferry
            })
        {
            self.inspector_step_transit(0., true, false)?;
        }
        Ok(())
    }
    pub(super) fn ferry_interact(&mut self) -> Result<bool> {
        if !self.options.ferries
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.police.active()
            || self.tram_service.active()
            || self.bus_service.active()
            || self.boats.active()
            || self.funicular.active()
            || self.recovery.state.frozen > 0.
            || self.progress.health.dead()
        {
            return Ok(false);
        }
        if self.ferries.active() {
            self.ferry_alight()?;
            return Ok(true);
        }
        if self.game.walker.flight.is_some() || self.game.walker_support.level != Some(0) {
            return Ok(false);
        }
        let Some(id) = self
            .ferries
            .near([self.game.walker.x, self.game.walker.y], false)
        else {
            return Ok(false);
        };
        if !self.ferries.ready(self.gpu.as_ref().map(|g| &g.renderer)) {
            return Ok(true);
        }
        let floor = {
            let world = GroundView::new(
                &self.mvp.as_ref().context("ferry world")?.world,
                self.streaming.as_ref(),
            );
            let owner = self.ferries.owner.as_ref().unwrap();
            self.ferries
                .prepared
                .as_ref()
                .unwrap()
                .standing(id, owner.pose(id).unwrap(), &world)
        };
        let Some(_floor) = floor else {
            return Ok(true);
        };
        let Some(permit) = self.reserve_inspector_trip()? else {
            return Ok(true);
        };
        self.ferries
            .owner
            .as_mut()
            .unwrap()
            .board(id)
            .map_err(|e| anyhow::anyhow!("actual ferry boarding: {e:?}"))?;
        // Source E hides the shore Walker; the original ferry update/seat
        // phase attaches it on the next actual world step. Do not expose a
        // remote deck plane to the still-on-shore camera before that phase.
        self.ferries.standing = None;
        self.ferries.permit = Some(permit);
        self.ferries.at = None;
        self.ferries
            .pid
            .board(&mut self.progress.wallet, self.progress.clock.t);
        self.ferries.ticket_was = self.progress.wallet.has_ticket(self.progress.clock.t);
        self.input.jump = false;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("ferry camera: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn ferry_alight(&mut self) -> Result<bool> {
        let Some(owner) = self.ferries.owner.as_ref() else {
            return Ok(false);
        };
        let Some(id) = owner.me else {
            return Ok(false);
        };
        let Some(landing) = owner.landing(id) else {
            return Ok(false);
        };
        let pose = *owner.pose(id).unwrap();
        let stop = pose.stop.unwrap();
        let exit = ferries::State::ashore(landing);
        let world = GroundView::new(
            &self.mvp.as_ref().context("ferry world")?.world,
            self.streaming.as_ref(),
        );
        let region = [
            [exit[0] - 30., exit[1] - 30.],
            [exit[0] + 30., exit[1] + 30.],
        ];
        self.ferries.needed = Some(region);
        if !world.ready_region(region) {
            return Ok(false);
        }
        let point = sop_world::placement::nearest_walkable(
            |x, y| {
                ensure!(world.ready(x, y), "ferry landing preparing");
                Ok(world.base_cell(x, y))
            },
            exit[0],
            exit[1],
            30.,
        )?;
        ensure!(
            !sop_core::play::foot_blocked(&world, point[0], point[1])
                && world.water_at(point[0], point[1]) == Some(false),
            "actual Source ferry landing must be walkable bank"
        );
        let run = self
            .police
            .inspector
            .as_ref()
            .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide);
        self.ferries.owner.as_mut().unwrap().leave();
        self.ferries.standing = None;
        self.ferries.needed = None;
        self.ferries.last_landing = Some(Landing {
            ferry: id.0,
            stop,
            exit,
            point,
        });
        [self.game.walker.x, self.game.walker.y] = point;
        self.game.walker.h = pose.h;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.game.walker.perch = 0.;
        self.game.walker_support.level = Some(0);
        self.game.walker_support.track(&world, point[0], point[1]);
        self.ferries.pid.leave();
        self.ferries.at = None;
        self.ferries.permit = None;
        if run {
            self.inspector_step_transit(0., false, true)?;
        }
        if let Some(i) = &mut self.police.inspector {
            i.cancel_trip();
        }
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("ferry camera: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn ferry_key(&mut self, key: KeyCode) -> Result<bool> {
        if !self.ferries.active() {
            return Ok(false);
        }
        ensure!(
            self.city_continuation.is_none(),
            "city Source phase is preparing"
        );
        match key {
            KeyCode::KeyE => {
                self.ferry_interact()?;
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
                if !self.ferries.pid.on() {
                    return Ok(false);
                }
                let n = match key {
                    KeyCode::Digit1 => 0,
                    KeyCode::Digit3 => 2,
                    KeyCode::Digit4 => 3,
                    _ => 1,
                };
                if self.ferries.pid.buy(
                    &mut self.progress.wallet,
                    self.progress.clock.t,
                    sop_core::money::TICKETS[n],
                ) {
                    self.progress.ticket_capture =
                        sop_app::persistence::live::TicketCapture::Purchased;
                }
            }
            KeyCode::KeyR | KeyCode::Space => {}
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn ferry_command(&mut self, key: sop_app::mvp::TramKey) -> Result<()> {
        ensure!(
            self.options.ferries
                && self.city_continuation.is_none()
                && self.tram_service.takeover.is_none()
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
            "ferry controls unavailable during another operation"
        );
        use sop_app::mvp::TramKey;
        let handled = if matches!(key, TramKey::Interact) {
            self.ferry_interact()?
        } else {
            self.ferry_key(match key {
                TramKey::Ticket | TramKey::Ticket90 => KeyCode::KeyB,
                TramKey::Ticket30 => KeyCode::Digit1,
                TramKey::TicketDay => KeyCode::Digit3,
                TramKey::TicketThreeDays => KeyCode::Digit4,
                _ => anyhow::bail!("ferry has no selectable destination"),
            })?
        };
        ensure!(handled, "no ferry action available here");
        Ok(())
    }
}
