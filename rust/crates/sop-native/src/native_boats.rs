//! Actual Source boat owner. The shared world step is its only motion clock.
use crate::*;
use anyhow::ensure;
use sop_core::{boats, network::NetworkError};
use sop_world::{
    MapIndex,
    models::boats::{CACHE_LIMIT, CPU_CREDIT, Prepared},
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
    result: std::result::Result<(Arc<Prepared>, boats::State, TemporaryCpu), Failure>,
}
pub struct State {
    pub owner: Option<boats::State>,
    pub prepared: Option<Arc<Prepared>>,
    scope: Arc<()>,
    map: Weak<MapIndex>,
    pending: Option<Arc<AtomicBool>>,
    cpu_compact: bool,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    pub hold: Option<&'static str>,
    pub epoch: u32,
    pub needed: Option<[[f64; 2]; 2]>,
    exit_request: Option<boats::Id>,
    approach:Option<ApproachDemand>,
    attached: bool,
    close: [bool; 13],
    occupant_close:[bool;13],
    instances: Vec<sop_render::river_boats::Instance>,
    rows: [String; 4],
    pub last_landing: Option<[f64; 2]>,
    // Actual model/picture/owner payloads drop before their retained Cache loan.
    cpu: Option<TemporaryCpu>,
}
#[derive(Clone,Copy)]
struct ApproachDemand{id:usize,bank:[f64;2],bounds:[[f64;2];2]}
impl Default for State {
    fn default() -> Self {
        Self {
            owner: None,
            prepared: None,
            scope: Arc::new(()),
            map: Weak::new(),
            pending: None,
            cpu: None,
            cpu_compact: false,
            gpu_attempt: None,
            error: None,
            gpu_error: None,
            hold: None,
            epoch: 0,
            needed: None,
            exit_request: None,
            approach:None,
            attached: false,
            close: [false; 13],
            occupant_close:[false;13],
            instances: Vec::new(),
            rows: std::array::from_fn(|_| String::new()),
            last_landing: None,
        }
    }
}
const _: () = assert!(
    std::mem::size_of::<State>()
        + 39 * std::mem::size_of::<sop_render::river_boats::Instance>()
        + 4 * 128
        <= 128 * 1024
);
impl Drop for State {
    fn drop(&mut self) {
        if let Some(c) = &self.pending {
            c.store(true, Ordering::Release);
        }
    }
}
impl State {
    pub(super) fn begin_gpu(&mut self, map: &Arc<MapIndex>, renderer: &sop_render::Renderer) -> Option<Arc<Prepared>> {
        let p = self.prepared.as_ref()?;
        if !self.map.ptr_eq(&Arc::downgrade(map))
            || renderer.river_boats_ready(p)
            || self.gpu_attempt.as_ref().is_some_and(|o| o.current(renderer))
        {
            return None;
        }
        self.cpu_compact = false;
        self.gpu_attempt = Some(renderer.owner_stamp());
        Some(p.clone())
    }

    pub fn active(&self) -> bool {
        self.owner.as_ref().is_some_and(|o| o.me.is_some())
    }
    pub fn passenger(&self) -> Option<native_funicular_passenger::Passenger> {
        native_funicular_passenger::Passenger::for_active_boat(
            self.scope.clone(),
            self.epoch,
            self.owner.as_ref()?.me.map(|id| id.0),
        )
    }
    pub fn camera_ground<'a, G: sop_core::play::Ground>(
        &'a self,
        world: &'a G,
        epoch: u32,
        game: &sop_core::play::Game,
    ) -> Option<native_boat_camera::View<'a, G>> {
        if epoch != self.epoch || !self.attached {
            return None;
        }
        let owner = self.owner.as_ref()?;
        let b = owner.list.get(owner.me?.0)?;
        let model = self.prepared.as_ref()?;
        if !Arc::ptr_eq(&owner.data, &model.data) || [b.x, b.y] != [game.walker.x, game.walker.y] {
            return None;
        }
        let base = game.active_ground(world).height(b.x, b.y) + game.walker.z + game.walker.perch;
        if !base.is_finite() {
            return None;
        }
        Some(native_boat_camera::View {
            world,
            owner,
            model,
            base,
        })
    }
    pub fn capture_anchor(&self) -> Option<[f64; 2]> {
        let o = self.owner.as_ref()?;
        let b = o.list.get(o.me?.0)?;
        Some([b.x, b.y])
    }
    pub fn reset_scene(&mut self, epoch: u32) {
        if let Some(o) = &mut self.owner {
            o.leave();
        }
        self.epoch = epoch;
        self.exit_request = None;
        self.hold = None;
        self.needed = None;
        self.approach=None;
        self.attached = false;
        self.last_landing = None;
        self.instances.clear();
    }
    pub fn ready(&self, r: Option<&Renderer>) -> bool {
        self.error.is_none()&&self.gpu_error.is_none()&&self.prepared
            .as_ref()
            .is_some_and(|p| self.owner.is_some() && r.is_some_and(|r| r.river_boats_ready(p)))
    }
    pub fn interests(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        self.needed.into_iter().map(|b| (b[0], b[1]))
    }
    pub fn approach_region(&self)->Option<[[f64;2];2]>{self.approach.map(|a|a.bounds)}
    pub fn cancel_approach(&mut self){self.approach=None;}
    pub fn query_approach(&mut self,id:usize,epoch:u32,graph:&sop_core::network::WalkGraph,coverage:&sop_world::streaming::Coverage,world:&GroundView<'_>,revision:u64)->Result<crate::native_mission_walk::boat::Approach>{
        ensure!(epoch==self.epoch&&!self.active(),"boat approach scene/active owner changed");
        let map=match world{GroundView::Bounded(w)=>&w.index,GroundView::Stream(s)=>s.index()};
        ensure!(self.map.ptr_eq(&Arc::downgrade(map)),"boat approach map owner changed");
        let owner=self.owner.as_ref().context("actual boat owner absent")?;let row=owner.list.get(id).context("actual boat row absent")?;
        ensure!(row.live&&row.moored&&row.kind!=boats::Kind::Cruise,"actual moored passenger boat required");
        let bank=owner.landing(boats::Id(id),&world.boat_waters()).context("actual boat landing unready")?;
        let reply=crate::native_mission_walk::boat::query(graph,coverage,world,&|p|world.water_at(p[0],p[1]),bank,revision);
        if let Some(point)=reply.missing(){
            let mut bounds=self.approach.filter(|a|a.id==id&&a.bank==bank).map_or([bank,bank],|a|a.bounds);
            for axis in 0..2{bounds[0][axis]=bounds[0][axis].min(point[axis]-1.);bounds[1][axis]=bounds[1][axis].max(point[axis]+1.);}
            let lo=coverage.at(bounds[0]).context("boat approach support outside map")?;let hi=coverage.at(bounds[1]).context("boat approach support outside map")?;
            ensure!(lo.cells_through(hi).unwrap_or(u64::MAX)<=16,"actual boat approach residency envelope");
            self.approach=Some(ApproachDemand{id,bank,bounds});
        }else if let crate::native_mission_walk::boat::Approach::Ready{points,..}=&reply{
            let mut bounds=[bank,bank];for point in points{for axis in 0..2{bounds[0][axis]=bounds[0][axis].min(point[axis]-1.);bounds[1][axis]=bounds[1][axis].max(point[axis]+1.);}}
            let lo=coverage.at(bounds[0]).context("boat approach support outside map")?;let hi=coverage.at(bounds[1]).context("boat approach support outside map")?;
            ensure!(lo.cells_through(hi).unwrap_or(u64::MAX)<=16,"actual boat approach residency envelope");self.approach=Some(ApproachDemand{id,bank,bounds});
        }else{self.approach=None;}
        Ok(reply)
    }
    pub fn ride_ready(&mut self, dt: f64, world: &GroundView<'_>) -> Result<bool> {
        ensure!(
            dt.is_finite() && (0. ..=1.).contains(&dt),
            "actual boat fixed step"
        );
        let Some(o) = &self.owner else {
            return Ok(true);
        };
        let Some(id) = o.me else {
            self.needed = None;
            return Ok(true);
        };
        let b = o.list.get(id.0).context("actual boat identity")?;
        // Full Source pedal hull plus the maximum twelve pair pushes. This is
        // residency, never a request to cook water into a road-car collider.
        let reach = 8. + (b.v.abs() + 0.8 * dt) * dt + 24. * dt;
        let bounds = [[b.x - reach, b.y - reach], [b.x + reach, b.y + reach]];
        self.needed = Some(bounds);
        let ready = world.placement_region_ready(bounds);
        self.hold = (!ready).then_some("actual_boat_water_and_bank_support");
        Ok(ready)
    }
    pub fn update(
        &mut self,
        game: &mut sop_core::play::Game,
        world: &GroundView<'_>,
        dt: f64,
        controls: Controls,
    ) -> Result<bool> {
        let Some(o) = &mut self.owner else {
            return Ok(false);
        };
        let waters = world.boat_waters();
        o.update(
            dt,
            [game.walker.x, game.walker.y],
            o.me.map(|_| boats::Controls {
                move_by: controls.throttle,
                turn: controls.steer,
            }),
            &waters,
        )
        .map_err(|e| anyhow::anyhow!("Source boats: {e:?}"))?;
        if self.approach.is_some_and(|a|o.me.is_some()||o.list.get(a.id).is_none_or(|b|!b.live||!b.moored)||o.landing(boats::Id(a.id),&waters)!=Some(a.bank)){self.approach=None;}
        let Some(id) = o.me else {
            self.attached = false;
            return Ok(false);
        };
        let b = o.list.get(id.0).context("actual occupied boat")?;
        ensure!(
            b.live && b.z.is_some(),
            "actual boat water support after preflight"
        );
        [game.walker.x, game.walker.y] = [b.x, b.y];
        game.walker.h = b.h;
        game.walker.vx = 0.;
        game.walker.vy = 0.;
        game.walker_support.track(world, b.x, b.y);
        let first = !self.attached;
        self.attached = true;
        Ok(first)
    }
    fn detail_at(body:&mut bool,occupants:&mut bool,street:bool,distance2:f64,quality:sop_app::persistence::graphics::Street,cruise:bool){
        *body=street&&quality.few_near(*body,distance2,50.);
        if cruise{*occupants=street&&quality.few_near(*occupants,distance2,(1.5*quality.avatar_reach).min(32.));}
    }
    pub fn picture(
        &mut self,
        r: &mut Renderer,
        near: [f64;3],
        street: bool,
        quality:sop_app::persistence::graphics::Street,
    ) -> Result<()> {
        let (Some(p), Some(o)) = (&self.prepared, &self.owner) else {
            return Ok(());
        };
        if !r.river_boats_ready(p) {
            return Ok(());
        }
        self.instances.clear();
        for (i, b) in o.list.iter().enumerate() {
            if !b.live {
                continue;
            }
            let Some(z) = b.z else { continue };
            let spec = b.kind.spec();
            let bob = spec.bob;
            let at = glam::DVec3::new(b.x, z + bob * (b.phase * 1.4).sin(), -b.y);
            let root = glam::DMat4::from_translation(at)
                * glam::DMat4::from_euler(
                    glam::EulerRot::YXZ,
                    b.h,
                    bob * 0.6 * (b.phase * 1.1 + 1.).sin(),
                    bob * 0.4 * (b.phase * 0.9 + 2.).sin(),
                );
            let distance2=at.distance_squared(glam::DVec3::from_array(near));
            Self::detail_at(&mut self.close[i],&mut self.occupant_close[i],street,distance2,quality,b.kind==boats::Kind::Cruise);
            self.instances.push(sop_render::river_boats::Instance {
                boat: i,
                part: sop_render::river_boats::Part::Body {
                    close: self.close[i],
                },
                model: root.to_cols_array_2d(),
                opacity: 1.,
            });
            if b.kind == boats::Kind::Cruise {
                if self.occupant_close[i] {
                    self.instances.push(sop_render::river_boats::Instance {
                        boat: i,
                        part: sop_render::river_boats::Part::Occupants,
                        model: root.to_cols_array_2d(),
                        opacity: 1.,
                    });
                }
                let speed = b.v.abs() / spec.speed;
                if speed > 0.12 {
                    self.instances.push(sop_render::river_boats::Instance {
                        boat: i,
                        part: sop_render::river_boats::Part::Wake,
                        model: (glam::DMat4::from_translation(glam::DVec3::new(
                            b.x,
                            z + 0.07,
                            -b.y,
                        )) * glam::DMat4::from_rotation_y(b.h))
                        .to_cols_array_2d(),
                        opacity: ((speed - 0.12) / 0.6).clamp(0., 1.) as f32,
                    });
                }
            }
        }
        r.update_river_boats(p, &self.instances)
    }
    pub fn rows(
        &mut self,
        world: &GroundView<'_>,
        game: &sop_core::play::Game,
        hud: crate::native_passenger_hud::PassengerHud,
    ) -> Option<&[String]> {
        let o = self.owner.as_ref()?;
        let waters = world.boat_waters();
        let id = o.me.or_else(|| {
            o.near(
                [game.walker.x, game.walker.y],
                game.active_ground(world)
                    .height(game.walker.x, game.walker.y)
                    + game.walker.z
                    + game.walker.perch,
                &waters,
            )
        })?;
        let aboard = o.me.is_some();
        hud.boat(&mut self.rows, o.list[id.0].kind, aboard, aboard && o.landing(id, &waters).is_some())?;
        Some(&self.rows)
    }
    pub fn status(&self, r: Option<&Renderer>) -> serde_json::Value {
        serde_json::json!({"profile":"actual_source_boats","epoch":self.epoch,"preparing":self.pending.is_some(),"ready":self.ready(r),"error":self.error,"gpu_error":self.gpu_error,"hold":self.hold,"active":self.active(),"rider":self.owner.as_ref().and_then(|o|o.me),"boats":self.owner.as_ref().map(|o|&o.list),"rng":self.owner.as_ref().map(boats::State::rng_state),"needed":self.needed,"exit_request":self.exit_request,"last_landing":self.last_landing,"render":r.and_then(Renderer::river_boats_status),"cpu_credit":self.cpu.as_ref().map(TemporaryCpu::bytes),"motion_authority":"Source_boats_single_world_step_no_CityCar"})
    }
}

impl App {
    pub(super) fn prepare_boats(&mut self) -> Result<()> {
        if !self.options.boats {
            return Ok(());
        }
        let Some(stream) = &self.streaming else {
            return Ok(());
        };
        if !self.boats.map.ptr_eq(&Arc::downgrade(stream.index())) {
            self.boats = State::default();
            self.boats.map = Arc::downgrade(stream.index());
            self.boats.epoch = self.scene_epoch;
        }
        if self.boats.prepared.is_none()
            && self.boats.pending.is_none()
            && self.boats.error.is_none()
            && let Some(river) = self.ferries.prepared.clone()
            && let Some(cpu) = stream.cache.reserve_temporary_cpu(CPU_CREDIT)
        {
            let scope = self.boats.scope.clone();
            let map = self.boats.map.clone();
            let index = stream.index().clone();
            let cancel = Arc::new(AtomicBool::new(false));
            self.boats.pending = Some(cancel.clone());
            let budget = stream.navigation.drive.budget().clone();
            let cache = self
                .options
                .boat_model_cache
                .clone()
                .context("boat model cache")?;
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle.block_on(async move {
                        ensure!(
                            !cancel.load(Ordering::Acquire),
                            "boat preparation cancelled"
                        );
                        let source = assets::Assets::new(
                            cache
                                .parent()
                                .context("boat cache parent")?
                                .to_str()
                                .context("boat cache UTF8")?,
                        )?;
                        let raw = source
                            .read_bounded(
                                cache
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .context("boat cache filename")?,
                                CACHE_LIMIT,
                            )
                            .await?;
                        let metadata=u32::from_le_bytes(raw.get(12..16).context("boat cold header")?.try_into()?)as usize;
                        let peak=metadata.checked_mul(8).and_then(|v|v.checked_add(raw.capacity())).and_then(|v|v.checked_add(raw.len())).and_then(|v|v.checked_add(128*1024));
                        ensure!(peak.is_some_and(|v|v<=CPU_CREDIT),"actual boat raw-capacity/decoded/descriptor/coordinator cold overlap");
                        let prepared = Prepared::decode(&raw, &index, &river)?;
                        let owner = boats::State::new(
                            prepared.data.clone(),
                            prepared.metadata.islands,
                            &budget,
                        )
                        .map_err(|e| match e {
                            boats::Error::Budget(e) => anyhow::Error::new(e),
                            other => anyhow::anyhow!("Source boat constructor: {other:?}"),
                        })?;
                        ensure!(
                            owner
                                .list
                                .iter()
                                .zip(&prepared.metadata.boats)
                                .all(|(a, b)| a.kind == b.kind
                                    && a.phase == b.phase
                                    && a.moored == b.moored),
                            "actual Source initial boat RNG/kind identity"
                        );
                        drop(raw);
                        drop(river);
                        ensure!(
                            !cancel.load(Ordering::Acquire),
                            "boat preparation cancelled"
                        );
                        Ok::<_, anyhow::Error>((prepared, owner, cpu))
                    })
                }))
                .map_err(|_| Failure::Data("boat preparation worker panicked".into()))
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
                let _ = proxy.send_event(Event::BoatsPrepared(Box::new(Completed {
                    scope,
                    map,
                    result,
                })));
            });
        }
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if let Some(p) = self.boats.begin_gpu(stream.index(), &gpu.renderer) {
            let result = self.runtime.block_on(async {
                let _phase = crate::native_cpu_phase("prepare_river_boats_gpu");
                let ready = gpu.renderer.prepare_river_boats(&p).await?;
                gpu.renderer.install_river_boats(ready, &p)
            });
            self.boats.gpu_error = result.err().map(|e| format!("{e:#}"));
        }
        let Some(p) = &self.boats.prepared else {
            return Ok(());
        };
        if !self.boats.cpu_compact && self.boats.gpu_error.is_none() && gpu.renderer.river_boats_ready(p) {
            let retained = p.retained_bytes()
                + std::mem::size_of::<State>()
                + 32
                + self.boats.instances.capacity()
                    * std::mem::size_of::<sop_render::river_boats::Instance>()
                + self.boats.rows.iter().map(String::capacity).sum::<usize>()
                + gpu.renderer.retained_boat_cpu_bytes();
            if let Some(cpu) = &mut self.boats.cpu {
                cpu.shrink_to(retained)?;
                self.boats.cpu_compact = true;
            }
        }
        Ok(())
    }
    pub(super) fn finish_boat_preparation(&mut self, done: Completed) -> Result<()> {
        if !Arc::ptr_eq(&done.scope, &self.boats.scope) || !done.map.ptr_eq(&self.boats.map) {
            return Ok(());
        }
        self.boats.pending = None;
        match done.result {
            Ok((p, owner, cpu)) => {
                let capacity = p.metadata.boats.len() * 3;
                ensure!(
                    p.retained_bytes()
                        + std::mem::size_of::<State>()
                        + capacity * std::mem::size_of::<sop_render::river_boats::Instance>()
                        + 4 * 128
                        <= cpu.bytes(),
                    "actual boat retained cold credit"
                );
                ensure!(
                    std::mem::size_of::<State>()
                        + 32
                        + capacity * std::mem::size_of::<sop_render::river_boats::Instance>()
                        + 4 * 128
                        + sop_render::river_boats::cpu_preparation_bytes(&p)
                        <= 128 * 1024,
                    "actual boat native/renderer cold coordinator allowance"
                );
                self.boats.instances = Vec::with_capacity(capacity);
                self.boats.rows = std::array::from_fn(|_| String::with_capacity(128));
                self.boats.owner = Some(owner);
                self.boats.prepared = Some(p);
                self.boats.cpu = Some(cpu);
                self.boats.cpu_compact = false;
                self.boats.hold = None;
            }
            Err(Failure::Budget(detail)) => {
                self.boats.hold = Some("actual_boat_graph_credit");
                tracing::debug!(detail, "boat preparation awaits same graph owner");
            }
            Err(Failure::Data(e)) => self.boats.error = Some(e),
        }
        Ok(())
    }
    // A held frame owns its rider through its final step. Re-evaluate the
    // bank from that actual hull position, never from a saved shore pose.
    pub(super) fn resume_boat_exit(&mut self) -> Result<bool> {
        let Some(id) = self.boats.exit_request else { return Ok(true) };
        if self.shore_exit_deferred() {
            return Ok(true);
        }
        if self.boats.owner.as_ref().and_then(|o| o.me) != Some(id)
            || self.recovery.state.frozen > 0. || self.recovery.pending.is_some()
            || self.progress.health.dead() || self.police.active()
        {
            self.boats.exit_request = None;
            return Ok(true);
        }
        self.boat_interact()?;
        Ok(self.boats.exit_request.is_none())
    }

    pub(super) fn boat_interact(&mut self) -> Result<bool> {
        if !self.options.boats
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.police.active()
            || self.tram_service.active()
            || self.bus_service.active()
            || self.funicular.active()
            || self.ferries.active()
            || self.recovery.state.frozen > 0.
            || self.progress.health.dead()
        {
            return Ok(false);
        }
        if let Some(id) = self.boats.owner.as_ref().and_then(|o| o.me) {
            self.boats.exit_request = Some(id);
            if self.shore_exit_deferred() {
                return Ok(true);
            }
            // The zero-step hull envelope covers the 4.5 m reach, the four
            // 1 m bank samples, and the water crossing back to the hull.
            let world = GroundView::new(
                &self.mvp.as_ref().context("boat world")?.world,
                self.streaming.as_ref(),
            );
            if !self.boats.ride_ready(0., &world)? {
                return Ok(true);
            }
            self.boats.exit_request = None;
        } else {
            ensure!(self.city_continuation.is_none(), "city Source phase preparing");
        }
        let world = GroundView::new(
            &self.mvp.as_ref().context("boat world")?.world,
            self.streaming.as_ref(),
        );
        let waters = world.boat_waters();
        let Some(o) = &mut self.boats.owner else {
            return Ok(false);
        };
        if let Some(id) = o.me {
            let Some(bank) = o.landing(id, &waters) else {
                return Ok(true);
            };
            let h = o.list[id.0].h;
            // Source main.ts assigns the actual bank terrain/gz before sync.
            // Normal sync still tracks from that height, not stale water support.
            let floor = boats::Waters::terrain_at(&waters,bank[0],bank[1],false);
            let support = bank_support(&self.game.walker_support,bank,floor,&world)?;
            o.leave();
            self.boats.attached = false;
            self.boats.needed = None;
            self.boats.last_landing = Some(bank);
            [self.game.walker.x, self.game.walker.y] = bank;
            self.game.walker.h = h;
            self.game.walker.vx = 0.;
            self.game.walker.vy = 0.;
            self.game.walker_support = support;
        } else {
            if !crate::native_interaction::street_level(&self.game) {
                return Ok(false);
            }
            let p = [self.game.walker.x, self.game.walker.y];
            let z = self.game.active_ground(&world).height(p[0], p[1])
                + self.game.walker.z
                + self.game.walker.perch;
            let Some(id) = o.near(p, z, &waters) else {
                return Ok(false);
            };
            if !self.boats.prepared.as_ref().is_some_and(|p| {
                self.gpu
                    .as_ref()
                    .is_some_and(|g| g.renderer.river_boats_ready(p))
            }) {
                return Ok(true);
            }
            self.boats.exit_request = None;
            o.board(id, p, z, &waters)
                .map_err(|e| anyhow::anyhow!("Source boat E: {e:?}"))?;
            self.statistics.did(crate::native_statistics::Event::Boat);
            self.input.jump = false;
        }
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("boat camera: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn boat_key(&mut self, key: KeyCode) -> Result<bool> {
        if !self.boats.active() {
            return Ok(false);
        }
        if matches!(key, KeyCode::KeyE) {
            return self.boat_interact();
        }
        Ok(matches!(
            key,
            KeyCode::KeyF | KeyCode::KeyR | KeyCode::Space
        ))
    }
    pub(super) fn boat_command(&mut self, key: sop_app::mvp::TramKey) -> Result<()> {
        ensure!(
            matches!(key, sop_app::mvp::TramKey::Interact)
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
                && !self.saved_games.is_open(),
            "boat controls unavailable"
        );
        ensure!(self.boat_interact()?, "no actual boat action here");
        Ok(())
    }
    pub(super) fn boat_status(&self) -> serde_json::Value {
        let mut status = self.boats.status(self.gpu.as_ref().map(|g| &g.renderer));
        status["requested"] = self.options.boats.into();
        let q=self.graphics_settings.inputs().street;
        status["source_detail_policy"]=serde_json::json!({"few_reach":q.few_reach,"enter_m":50.*q.few_reach,"keep_m":50.*q.few_reach*1.15,"occupant_base_m":(1.5*q.avatar_reach).min(32.),"occupant_enter_m":(1.5*q.avatar_reach).min(32.)*q.few_reach,"occupant_keep_m":(1.5*q.avatar_reach).min(32.)*q.few_reach*1.15,"body_close":self.boats.close,"occupant_close":self.boats.occupant_close});
        if let (Some(mvp), Some(o)) = (&self.mvp, &self.boats.owner) {
            let world = GroundView::new(&mvp.world, self.streaming.as_ref());
            let w = &self.game.walker;
            status["moorings"] = serde_json::json!(
                o.list
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.live && b.moored)
                    .filter_map(|(id, b)| o
                        .landing(boats::Id(id), &world.boat_waters())
                        .map(|bank| serde_json::json!({"id":id,"kind":b.kind,"bank":bank})))
                    .collect::<Vec<_>>()
            );
            status["bank"]=serde_json::json!(o.me.and_then(|id|o.landing(id,&world.boat_waters())));
            status["near"] = serde_json::json!(o.near(
                [w.x, w.y],
                self.game.active_ground(&world).height(w.x, w.y) + w.z + w.perch,
                &world.boat_waters()
            ));
        }
        status
    }
}

// Seed the actual Source level/gz before the ordinary sync/track, retaining the
// previous position so genuine nearby deck transitions remain unchanged.
fn bank_support(current:&sop_core::support::Support,bank:[f64;2],floor:f64,world:&impl sop_core::play::Ground)->Result<sop_core::support::Support>{
    ensure!([bank[0],bank[1],floor].into_iter().all(f64::is_finite),"actual boat bank terrain support");
    let mut support=current.clone();
    support.level=Some(0);support.height=Some(floor);support.track(world,bank[0],bank[1]);
    Ok(support)
}

#[cfg(test)]
mod bank_exit_tests{
    use super::*;
    struct BankUnderDeck(f64);
    impl sop_core::play::Ground for BankUnderDeck{
        fn height(&self,x:f64,_:f64)->f64{if x<0.5{6.}else{5.8}}
        fn solid(&self,_:f64,_:f64)->bool{false}
        fn has_levels(&self,_:f64,_:f64)->bool{true}
        fn each_level(&self,_:f64,_:f64,visit:&mut dyn FnMut(i32,f64)){visit(1,self.0);}
        fn level_height(&self,x:f64,y:f64,level:i32)->f64{if level==1{self.0}else{sop_core::play::Ground::height(self,x,y)}}
    }
    #[test]
    fn source_boat_bank_exit_seeds_actual_terrain_before_deck_tracking(){
        let world=BankUnderDeck(7.4);let mut current=sop_core::support::Support::default();current.place(&world,0.,0.,0);
        let mut old=current.clone();old.level=Some(0);old.track(&world,1.,0.);assert_eq!(old.level,Some(1),"stale water height selected an unreachable deck");
        let mut accepted=bank_support(&current,[1.,0.],5.8,&world).unwrap();assert_eq!(accepted.level,Some(0));assert_eq!(accepted.height,Some(5.8));assert_eq!(accepted.track(&world,1.,0.),0);
        let nearby=bank_support(&current,[1.,0.],5.8,&BankUnderDeck(7.2)).unwrap();assert_eq!(nearby.level,Some(1),"genuine Source climb remains available");
        assert_eq!(current.level,Some(0));assert_eq!(current.height,Some(6.));assert!(bank_support(&current,[1.,0.],f64::NAN,&world).is_err());assert!(bank_support(&current,[f64::NAN,0.],5.8,&world).is_err());
    }
}

#[cfg(test)]
mod detail_tests{
    use super::*;
    #[test]
    fn cruise_occupants_have_separate_source_hysteresis_in_same_paid_boat_scope(){
        let mut state=State::default();let scope=state.scope.clone();let q=sop_app::persistence::graphics::Street::from_source("high").unwrap();
        // Source boat0 is one of the first four real Cruise rows; boat1 remains
        // untouched while this pure presentation state changes.
        State::detail_at(&mut state.close[0],&mut state.occupant_close[0],true,40_f64.powi(2),q,true);assert!(state.close[0]);assert!(!state.occupant_close[0]);
        State::detail_at(&mut state.close[0],&mut state.occupant_close[0],true,39_f64.powi(2),q,true);assert!(state.occupant_close[0]);
        State::detail_at(&mut state.close[0],&mut state.occupant_close[0],true,45_f64.powi(2),q,true);assert!(state.occupant_close[0]);
        State::detail_at(&mut state.close[0],&mut state.occupant_close[0],true,46_f64.powi(2),q,true);assert!(state.close[0]);assert!(!state.occupant_close[0]);
        assert!(!state.close[1]&&!state.occupant_close[1]);
        State::detail_at(&mut state.close[0],&mut state.occupant_close[0],true,39_f64.powi(2),q,true);state.reset_scene(1);
        assert!(state.close[0]&&state.occupant_close[0]);assert!(Arc::ptr_eq(&state.scope,&scope));
        State::detail_at(&mut state.close[0],&mut state.occupant_close[0],false,0.,q,true);assert!(!state.close[0]&&!state.occupant_close[0]);
        let state=State::default();assert!(state.close.iter().chain(&state.occupant_close).all(|v|!*v));
        println!("boat coordinator State={}B occupant_flags={}B (same128KiB prepay/assertion)",std::mem::size_of::<State>(),std::mem::size_of::<[bool;13]>());
    }
}
