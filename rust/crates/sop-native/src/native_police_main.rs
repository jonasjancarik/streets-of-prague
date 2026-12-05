//! Installed bounded police profile. Main retains the shared clock, actor,
//! Wallet, mission, input and scene transactions.
use crate::*;
use sop_app::progress::Progress;
use sop_core::{network::NetworkError, play::Ground};
use sop_world::streaming::{NearbyTiles, TemporaryCpu};
use std::cell::RefCell;
#[path="native_police_tracks.rs"]mod tracks;
pub use tracks::Completed as TrackCompleted;
pub(crate) use tracks::Source as TrackSource;

#[derive(Default)]
struct Fade {
    from: f64,
    to: f64,
    at: f64,
}
impl Fade {
    fn value(&self, now: f64) -> f32 {
        let t = ((now - self.at) / 0.8).clamp(0., 1.);
        // CSS ease-in-out cubic-bezier(0.42,0,0.58,1), Source index.html.
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..16 {
            let u = (lo + hi) * 0.5;
            let x = 3. * 0.42 * u * (1. - u) * (1. - u) + 3. * 0.58 * u * u * (1. - u) + u * u * u;
            if x < t { lo = u } else { hi = u }
        }
        let u = (lo + hi) * 0.5;
        let y = 3. * u * u - 2. * u * u * u;
        (self.from + (self.to - self.from) * y) as f32
    }
    fn target(&mut self, on: bool, now: f64) {
        let to = if on { 1. } else { 0. };
        if to != self.to {
            self.from = f64::from(self.value(now));
            self.to = to;
            self.at = now;
        }
    }
}
#[derive(Default)]
pub struct State {
    pub owner: Option<native_police::State>,
    pub inspector: Option<native_police::inspector::Inspector>,
    pub inspector_updated: bool,
    pub arrest: Option<native_police::arrest::Scene>,
    pub view: Option<native_police_view::View>,
    pub assets: Option<Arc<native_police_assets::Assets>>,
    loading: bool,
    error: Option<String>,
    pub gpu_error: Option<String>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    air_gpu_attempt:Option<(sop_render::RendererOwner,usize)>,
    cpu: Option<Arc<TemporaryCpu>>,
    cpu_compact: bool,
    air_cpu:Option<TemporaryCpu>,
    pub(super) air_inputs:Vec<sop_render::police_air::AircraftInstance>,
    pub(super) air_capacity:usize,
    pub air_spot:Option<sop_render::police_air::Spot>,
    pub(crate) tracks:Option<tracks::Source>,
    tracks_pending:Option<u64>,
    tracks_serial:u64,
    tracks_error:Option<String>,
    pub heat: f64,
    pub epoch: Option<u32>,
    pub nearby: Option<RefCell<NearbyTiles>>,
    pub metadata: Option<crate::native_police_metadata::Local>,
    pub metadata_error: Option<String>,
    pub rows: [String; 4],
    ordinary_rows: [String; 14],
    pub people_snapshot: Vec<native_traffic::PersonObstacle>,
    // Detached service crew remain genuine global City actors. This read-only
    // Traffic bridge is separately charged; it does not enlarge finite people.
    people_snapshot_memory: Option<sop_core::network::GraphMemory>,
    pub wasted_seen: Option<u64>,
    fade: Fade,
    pub sight_target: Option<[f64;2]>,
}
impl State {
    pub fn complete_tracks(&mut self,done:TrackCompleted,stream:Option<&Streaming>){if self.tracks_pending!=Some(done.serial){return;}self.tracks_pending=None;let Some(stream)=stream else{return;};match done.finish(stream){Ok(Some(source))=>{self.tracks=Some(source);self.tracks_error=None;},Ok(None)=>{},Err(error)=>self.tracks_error=Some(format!("{error:#}"))}}
    pub fn complete(
        &mut self,
        result: Result<(Arc<native_police_assets::Assets>, TemporaryCpu), String>,
    ) {
        self.loading = false;
        match result {
            Ok((assets, permit)) => {
                self.assets = Some(assets);
                self.cpu = Some(Arc::new(permit));
                self.cpu_compact = false;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
    pub fn active(&self) -> bool {
        self.arrest.as_ref().is_some_and(|s| s.active())
    }
    pub(super) fn shared_air_assets(&self)->Option<(Arc<native_police_assets::Assets>,Arc<TemporaryCpu>)>{
        if !self.cpu_compact{return None;}
        Some((self.assets.as_ref()?.clone(),self.cpu.as_ref()?.clone()))
    }
    pub fn scripted(&self) -> bool {
        self.arrest.as_ref().is_some_and(|s| s.scripted())
    }
    pub fn demand(&self) -> Option<[f64; 2]> {
        self.arrest.as_ref().and_then(|s| s.demand())
    }
    pub fn rows(&mut self, language: sop_app::persistence::preferences::Lang) -> Option<&[String]> {
        use std::fmt::Write;
        let active = self.active();
        let stars = self.owner.as_ref().map_or(0, |p| p.wanted.stars());
        if !active && stars == 0 {
            return None;
        }
        let seen = self.owner.as_ref().is_some_and(|p| p.wanted.seen());
        let cs = language == sop_app::persistence::preferences::Lang::Cs;
        for row in &mut self.rows {
            row.clear();
        }
        if active {
            self.rows[0].push_str(if cs { "DOPADEN" } else { "BUSTED" });
            self.rows[1].push_str(
                if self.arrest.as_ref().is_some_and(|a| a.arrival.is_some()) {
                    if cs {
                        "Pripravujeme prijezd..."
                    } else {
                        "Preparing your arrival..."
                    }
                } else if cs {
                    "Policie vas odvadi na stanici."
                } else {
                    "The police are taking you to the station."
                },
            );
        } else {
            let _ = write!(self.rows[0], "{} ", if cs { "HLEDAN" } else { "WANTED" });
            for _ in 0..stars {
                self.rows[0].push('*');
            }
            self.rows[1].push_str(if seen {
                if cs {
                    "Policie vas vidi."
                } else {
                    "The police can see you."
                }
            } else if cs {
                "Policie vas hleda."
            } else {
                "The police are searching for you."
            });
        }
        Some(&self.rows)
    }
    /// One actual contextual line; keep the caller's essential rows and API.
    pub fn hud<'a>(
        &'a mut self,
        rows: &'a [String],
        language: sop_app::persistence::preferences::Lang,
    ) -> &'a [String] {
        let stars = self.owner.as_ref().map_or(0, |p| p.wanted.stars());
        if stars == 0 || rows.is_empty() || rows.len() > self.ordinary_rows.len() {
            return rows;
        }
        for (out, row) in self.ordinary_rows.iter_mut().zip(rows) {
            out.clear();
            out.push_str(row);
        }
        let index = self.ordinary_rows[..rows.len()]
            .iter()
            .position(String::is_empty)
            .unwrap_or(rows.len());
        if index == self.ordinary_rows.len() {
            return rows;
        }
        let line = &mut self.ordinary_rows[index];
        line.clear();
        line.push_str(if language == sop_app::persistence::preferences::Lang::Cs {
            "HLEDAN "
        } else {
            "WANTED "
        });
        for _ in 0..stars {
            line.push('*');
        }
        line.push_str(if self.owner.as_ref().is_some_and(|p| p.wanted.seen()) {
            "  POLICE"
        } else {
            "  SEARCH"
        });
        &self.ordinary_rows[..rows.len().max(index + 1)]
    }
    pub fn inspector_rows(
        &mut self,
        language: sop_app::persistence::preferences::Lang,
        wallet: &sop_core::money::Wallet,
    ) -> Option<&[String]> {
        use std::fmt::Write;
        let i = self.inspector.as_ref()?;
        let paid = i
            .last_paid
            .filter(|p| wallet.paid_t > 0. && wallet.paid == *p);
        if i.core.phase != sop_core::inspector::Phase::Decide && paid.is_none() && !i.core.called {
            return None;
        }
        let cs = language == sop_app::persistence::preferences::Lang::Cs;
        for r in &mut self.rows {
            r.clear();
        }
        self.rows[0].push_str(if cs {
            "KONTROLA JIZDENEK"
        } else {
            "TICKET INSPECTION"
        });
        if i.core.phase == sop_core::inspector::Phase::Decide {
            let _ = write!(
                self.rows[1],
                "B {} 1200 Kc",
                if cs {
                    "zaplatit pokutu"
                } else {
                    "pay the fine"
                }
            );
            let _ = write!(
                self.rows[2],
                "{} {} s",
                if cs {
                    "Rozhodnete se do"
                } else {
                    "Decide within"
                },
                i.core.left.ceil().max(0.)
            );
        } else if let Some(paid) = paid {
            let _ = write!(
                self.rows[1],
                "{} {:.0} Kc",
                if cs { "Pokuta" } else { "Fine" },
                paid
            );
            self.rows[2].push_str(if paid < sop_core::money::FINE {
                if cs {
                    "Zaplatili jste vsechny sve penize."
                } else {
                    "They took all the money you had."
                }
            } else if cs {
                "Jizda bez jizdenky."
            } else {
                "Riding without a ticket."
            });
        }
        if i.core.called && paid.is_none() {
            self.rows[1].push_str(if cs {
                "Revizor zavolal policii."
            } else {
                "The inspector called the police."
            });
            if i.core.owed > 0. {
                let _ = write!(
                    self.rows[2],
                    "{} {:.0} Kc",
                    if cs { "Dluzna pokuta" } else { "Fine owed" },
                    i.core.owed
                );
            }
        }
        let _ = write!(
            self.rows[3],
            "{} {:.0} Kc",
            if cs { "Penize" } else { "Money" },
            wallet.balance
        );
        Some(&self.rows)
    }
    pub fn on_wasted(&mut self, count: u64) {
        let previous = self.wasted_seen.replace(count);
        if previous.is_some_and(|p| p != count) {
            if let Some(police) = &mut self.owner {
                police.wanted.forgive();
            }
            if let Some(inspector) = &mut self.inspector {
                inspector.wasted();
            }
        }
    }
    pub fn rebind_presentation(&mut self, epoch: u32) {
        self.epoch = Some(epoch);
        if let Some(inspector) = &mut self.inspector {
            inspector.rebind(u64::from(epoch));
        }
    }

    pub fn fade_at(&self, now: f64) -> f32 {
        self.fade.value(now)
    }
    pub fn reset_scene(&mut self, heat: f64) {
        self.fade = Default::default();
        self.sight_target=None;self.air_spot=None;self.tracks_pending=None;
        self.wasted_seen = None;
        self.owner = None;
        self.inspector = None;
        self.arrest = None;
        self.view = None;
        self.metadata = None;
        self.metadata_error = None;
        self.epoch = None;
        self.heat = heat;
    }
}
pub struct Environment<'a, 'b> {
    pub world: &'a GroundView<'b>,
    pub stream: &'a Streaming,
    pub signals: Option<&'a native_signal_placement::State>,
    pub clock: f64,
    pub camera: Camera,
    pub radius: f64,
    pub nearby: Option<&'a RefCell<NearbyTiles>>,
    pub(crate) tracks:Option<&'a tracks::Source>,
}
pub struct Transitions<'a> {
    pub retirement:Option<&'a native_traffic::SourceRetirement<'a>>,
    pub inspector: &'a mut Option<native_police::inspector::Inspector>,
    pub recovery: &'a mut recovery::Recovery,
    pub book: &'a mut Option<Box<native_shared_bikes::NativeSharedBikes>>,
    pub book_ui: &'a mut native_shared_bikes_ui::State,
    pub camera_shake: &'a mut f64,
    pub renderer: Option<&'a mut Renderer>,
    pub contacts: Option<&'a mut native_person_contacts::NativePersonContacts>,
    pub epoch: u32,
}
impl native_police::arrest::Transitions for Transitions<'_> {
    fn busted(&mut self, wallet: &mut sop_core::money::Wallet) {
        if let Some(inspector) = self.inspector {
            inspector.busted(wallet);
        }
    }
    fn frozen(&self) -> f64 {
        self.recovery.state.frozen
    }
    fn set_frozen(&mut self, value: f64) {
        self.recovery.state.frozen = value;
    }
    fn left(
        &mut self,
        receipt: native_player_vehicle::ScriptLeave,
        game: &mut Game,
        motion: &mut native_motion::NativeMotion,
        progress: &mut Progress,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if let native_motion::Key::City(id) = receipt.key {
            native_shared_bikes_host::left(
                self.book,
                self.book_ui,
                id,
                motion,
                progress.clock.t,
                game.elapsed,
                &mut progress.wallet,
            )
            .map_err(|_| NetworkError::Invalid("arrest actual rental leave"))?;
        }
        if let Some(outcome) = receipt.outcome {
            let wasted = self.recovery.wasted;
            if outcome.hurt_points > 0. {
                self.recovery
                    .hurt_with_random(game, progress, random, outcome.hurt_points)
                    .map_err(|_| NetworkError::Invalid("arrest actual leave health"))?;
            }
            if self.recovery.wasted != wasted
                && let Some(i) = self.inspector
            {
                i.wasted();
            }
            *self.camera_shake = self.camera_shake.max(outcome.shake);
            outcome.after_hurt(game);
        }
        Ok(())
    }
    fn retired(
        &mut self,
        proof: &mut Option<native_player_vehicle::Retired>,
        police: &mut native_police::State,
    ) -> Result<(), NetworkError> {
        use native_player_vehicle::Retired;
        let actual = proof
            .as_ref()
            .ok_or(NetworkError::Invalid("arrest actual retirement absent"))?;
        match actual {
            Retired::Original(p) => {
                if p.epoch() != u64::from(self.epoch) {
                    return Err(NetworkError::Invalid("foreign original retirement epoch"));
                }
                if let Some(renderer) = self.renderer.as_deref_mut() {
                    renderer.original_hatch_visible(false);
                }
            }
            Retired::City(p) => {
                if p.epoch() != u64::from(self.epoch) || police.retired_logical.len() == 1024 {
                    return Err(NetworkError::Limit("actual retired rental table/epoch"));
                }
            }
            Retired::None => {}
        }
        #[cfg(feature="rapier-physics")]
        if police.r2_people.prepared(){
            let key=match actual{Retired::Original(_)=>Some(native_motion::Key::Foreground),Retired::City(p)=>Some(native_motion::Key::City(p.vehicle().id())),Retired::None=>None};
            if let Some(key)=key{
                if police.r2_retired.contains(&Some(key)){return Err(NetworkError::Invalid("duplicate R2 retirement proof"));}
                let slot=police.r2_retired.iter_mut().find(|s|s.is_none()).ok_or(NetworkError::Limit("R2 actual retirement notice"))?;*slot=Some(key);
            }
        }
        if let Some(contacts) = self.contacts.as_deref_mut() {
            contacts.reset();
        }
        if let Some(Retired::City(p)) = proof.as_ref()
            && p.vehicle().car.share.is_some()
        {
            police.retired_logical.push(proof.take().unwrap());
        } else if let Some(Retired::City(city))=proof.take(){
            if let Some(retirement)=self.retirement{(retirement.borrow_mut())(city.into_vehicle(),false)?;}
        } else {
            drop(proof.take());
        }
        Ok(())
    }
}
/// Police flight's render-only Source heightAt oracle. Tiles.terrainAt
/// explicitly returns0 for a known absent/outside tile; indexed missing data
/// still requires actual preparation. This never supplies a physical floor.
fn source_air_surface(world:&GroundView<'_>,coverage:&sop_world::streaming::Coverage,point:[f64;2])->Result<Option<f64>,NetworkError>{
    if !point.into_iter().all(f64::is_finite){return Err(NetworkError::Invalid("police air surface coordinates"));}
    if coverage.at(point).is_none(){return Ok(Some(0.));}
    if !world.ready(point[0],point[1]){return Ok(None);}
    let (_,height)=sop_core::support::guess(world,point[0],point[1]);
    if !height.is_finite(){return Err(NetworkError::Invalid("police air actual surface"));}Ok(Some(height))
}
impl<'a, 'b> native_police::Environment for Environment<'a, 'b> {
    type World = GroundView<'b>;
    fn world(&self) -> &Self::World {
        self.world
    }
    fn air_height(&self,point:[f64;2])->Result<Option<f64>,NetworkError>{source_air_surface(self.world,&self.stream.coverage,point)}
    fn track_near(&self,point:[f64;2],radius:f64)->Result<Option<bool>,NetworkError>{let Some(tracks)=self.tracks.filter(|t|t.owns(self.stream.index()))else{return Ok(None);};tracks.near(point,radius).map(Some)}
    fn offscreen(&self, p: [f64; 2]) -> bool {
        (p[0] - self.camera.eye[0]).hypot(p[1] + self.camera.eye[2]) > self.radius
    }
    fn foot_scope(&self, a: [f64; 2], b: [f64; 2]) -> Result<(), NetworkError> {
        let centre = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let radius = ((a[0] - b[0]).abs() * 0.5 + 30.).hypot((a[1] - b[1]).abs() * 0.5 + 30.);
        let mut nearby = self
            .nearby
            .ok_or(NetworkError::Invalid(
                "police local scope owner unavailable",
            ))?
            .borrow_mut();
        self.stream
            .coverage
            .around(centre, radius, &mut nearby)
            .map_err(|_| NetworkError::Limit("police local foot scope"))?;
        if nearby
            .entries()
            .iter()
            .any(|(_, id)| !self.stream.cache.playable(*id))
        {
            return Err(NetworkError::Invalid(
                "police foot collision coverage unavailable",
            ));
        }
        Ok(())
    }
    fn red_against(&self, p: [f64; 2], h: f64, far: f64) -> Result<bool, NetworkError> {
        self.signals
            .ok_or(NetworkError::Invalid(
                "actual police signal gathering unavailable",
            ))?
            .against(p, h, far, self.clock)
            .map_err(|_| NetworkError::Invalid("actual police signal gathering unavailable"))
    }
}
impl Environment<'_,'_>{
    /// Same actual foot-scope query, exposing the first missing indexed tile
    /// for a retained synchronous callback instead of mutating and then failing.
    pub(crate) fn callback_scope(&self,a:[f64;2],b:[f64;2])->Result<Option<[f64;2]>,NetworkError>{
        match native_police::Environment::foot_scope(self,a,b){
            Ok(())=>Ok(None),
            Err(NetworkError::Invalid("police foot collision coverage unavailable"))=>{
                let nearby=self.nearby.ok_or(NetworkError::Invalid("police callback scope owner"))?.borrow();
                let id=nearby.entries().iter().map(|(_,id)|*id).find(|id|!self.stream.cache.playable(*id)).ok_or(NetworkError::Invalid("police callback missing tile witness"))?;
                let index=self.stream.index();Ok(Some([(f64::from(id.0)+0.5)*index.tile-index.origin[0],(f64::from(id.1)+0.5)*index.tile-index.origin[1]]))
            }
            Err(error)=>Err(error),
        }
    }
}
impl App {
    /// Before fixed Scene/Game/Source credit: IO retries cannot replay Police
    /// timers, Wallet/mission actions, retirement proofs or shared RNG draws.
    pub(super) fn police_sight_ready(&mut self) -> Result<bool> {
        self.police.sight_target = None;
        if !self.options.police || self.game.paused || self.police.scripted() {
            return Ok(true);
        }
        let (Some(police), Some(traffic), Some(stream), Some(mvp), Some(crowd)) = (
            &self.police.owner,
            &self.city_traffic,
            &self.streaming,
            &self.mvp,
            &self.city_crowd,
        ) else {
            return Ok(true);
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let bodies = self.player_vehicle.bodies(&mut self.game);
        let game = bodies.game();
        let point = if let Some((_,s))=self.player_air.current(){s.point}else if game.driving {
            let body = bodies
                .body(bodies.controlled_key())
                .context("actual police sight target owner")?;
            [body.car.x, body.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        self.police.sight_target =
            police.sight_support(traffic, &world, &stream.coverage, point, crowd)?;
        #[cfg(feature = "rapier-physics")]
        if self.police.sight_target.is_some() && self.options.rapier_r2 {
            self.physics
                .r2_consumer_wait(Some("actual_police_sight_support"));
        }
        Ok(self.police.sight_target.is_none())
    }
    pub(super) fn police_arrest_ready(&self) -> bool {
        let Some(target) = self.police.demand() else {
            return true;
        };
        self.mvp.as_ref().is_some_and(|mvp| {
            GroundView::new(&mvp.world, self.streaming.as_ref()).ready(target[0], target[1])
        })
    }
    pub(super) fn step_police_arrest(&mut self, dt: f64, resume_arrival_only: bool) -> Result<()> {
        if self.game.paused || !self.police.active() {
            return Ok(());
        }
        let (
            Some(mvp),
            Some(stream),
            Some((motion, _)),
            Some(traffic),
            Some(owner),
            Some(scene),
            Some(nearby),
            Some(camera),
        ) = (
            &self.mvp,
            &self.streaming,
            &mut self.city_motion,
            &mut self.city_traffic,
            &mut self.police.owner,
            &mut self.police.arrest,
            &self.police.nearby,
            self.camera,
        )
        else {
            anyhow::bail!("actual arrest owner unavailable");
        };
        let world = GroundView::new(&mvp.world, Some(stream));
        let aspect = self
            .window
            .as_ref()
            .map(|w| {
                let s = w.inner_size();
                f64::from(s.width.max(1)) / f64::from(s.height.max(1))
            })
            .unwrap_or(1.);
        let environment = Environment {
            world: &world,
            stream,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            camera,
            radius: self.overhead_zoom.offscreen_radius(camera.fov, aspect)?,
            nearby: Some(nearby),
            tracks:self.police.tracks.as_ref(),
        };
        let retirement=std::cell::RefCell::new(|vehicle:sop_core::traffic::CityVehicle,driven:bool|{
            if let(Some(sources),Some(fires))=(&mut self.fire.sources,&mut self.fire.fires){let key=sop_core::fire::Key::City(vehicle.id());let referenced=self.fire.owner.as_deref().is_some_and(|f|f.references(key));sources.retire_actual(vehicle,fires,referenced,driven)}else{drop(vehicle);Ok(())}
        });
        let mut transition = Transitions {
            retirement:Some(&retirement),
            inspector: &mut self.police.inspector,
            recovery: &mut self.recovery,
            book: &mut self.shared_bikes,
            book_ui: &mut self.shared_bikes_ui,
            camera_shake: &mut self.camera_shake,
            renderer: self.gpu.as_mut().map(|g| &mut g.renderer),
            contacts: self.person_contacts.as_mut(),
            epoch: self.scene_epoch,
        };
        let mut bodies = self.player_vehicle.bodies(&mut self.game);
        if !resume_arrival_only { scene.step(
            owner,
            &mut bodies,
            traffic,
            motion,
            &environment,
            &mut self.progress,
            u64::from(self.scene_epoch),
            dt,
            &mut transition,
            &mut || self.random.draw(),
        )?; }
        self.police
            .fade
            .target(scene.fade, self.launched.elapsed().as_secs_f64());
        if scene.arrival.is_some() {
            let crowd = self
                .city_crowd
                .as_mut()
                .context("actual arrest arrival Crowd absent")?;
            scene.arrive(
                owner,
                bodies.game_mut(),
                &stream.navigation,
                &stream.coverage,
                &world,
                crowd,
                traffic,
                &mut || self.random.draw(),
            )?;
        }
        self.input = Default::default();
        self.controlled_appearance = None;
        self.foreground_bodies = None;
        Ok(())
    }
    pub(super) fn refresh_police_view(&mut self, dt: f64) -> Result<()> {
        if self.population_picture_held()? {
            if let (Some(owner),Some(view),Some(gpu),Some(camera))=(&self.police.owner,&self.police.view,&mut self.gpu,self.camera)
                && gpu.renderer.police_cars_ready(&owner.assets().bodies)
            {
                view.refresh_camera(owner.assets(),&mut gpu.renderer,camera,gpu.config.width.max(1) as f32/gpu.config.height.max(1) as f32)?;
            }
            return Ok(());
        }
        self.police.air_spot=None;
        self.police.fade.target(
            self.police.arrest.as_ref().is_some_and(|s| s.fade),
            self.launched.elapsed().as_secs_f64(),
        );
        let life_size = self.render_life_size();
        let (
            Some(owner),
            Some(view),
            Some(traffic),
            Some((motion, _)),
            Some(mvp),
            Some(gpu),
            Some(camera),
            Some(stream),
        ) = (
            &mut self.police.owner,
            &mut self.police.view,
            &self.city_traffic,
            &self.city_motion,
            &self.mvp,
            &mut self.gpu,
            self.camera,
            &self.streaming,
        )
        else {
            return Ok(());
        };
        if !gpu.renderer.police_cars_ready(&owner.assets().bodies)
            || !owner.assets().roles().iter().all(|role|gpu.renderer.police_people_ready_for(&role.source))
        {
            return Ok(());
        }
        let world = GroundView::new(&mvp.world, Some(stream));
        let night = self.progress.clock.night();
        let door_dt = if self.game.paused { 0. } else { dt };
        for c in owner.cars_mut() {
            let n = c.vehicle.car.swing_doors_with_crew(door_dt, c.crew);
            self.audio_events.doors_at(
                n,
                [c.vehicle.car.x, c.vehicle.car.y],
                &self.game,
                self.camera,
                self.sound.as_mut(),
            );
        }
        view.update(
            owner,
            traffic,
            motion,
            self.player_vehicle.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)).map(|id|(id,&self.game.car,&self.game.car_support,self.game.driving,self.game.view==View::Eye&&self.game.driving&&!self.game.boarding.active())),
            &world,
            &mut self.car_areas,
            &mut gpu.renderer,
            camera,
            gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32,
            dt,
            life_size,
            night,
            self.progress.clock.t,
        )?;
        let mut spot=None;
        if let Some(air)=owner.air()&&let Some(target)=air.target(){
            for entry in air.entries(){if let Some(point)=entry.aircraft.searchlight(target,self.weather.borrow().time)?{
                anyhow::ensure!(spot.is_none(),"Source HELIS watching count");
                let Some(height)=source_air_surface(&world,&stream.coverage,point)?else{continue;};
                anyhow::ensure!(height.is_finite(),"actual searchlight surface");
                let state=entry.aircraft.snapshot();let sky=self.sky_state.context("searchlight actual sky frame")?;
                spot=Some(sop_render::police_air::Spot{origin:[state.point[0],state.point[1],state.z+0.75],target:[point[0],point[1],height],night:sky.lighting.dark,murk:sky.atmosphere.murk});
            }}
        }
        if gpu.renderer.police_air_ready(&owner.assets().air,1){gpu.renderer.update_police_effects(&owner.assets().air,&owner.tracers,spot)?;}
        self.police.air_spot=spot;
        Ok(())
    }
    pub(super) fn prepare_police_air(&mut self){
        let source=self.police.assets.as_ref().map(|a|&a.air).or_else(||self.player_air.bank());
        let Some(source)=source else{if let Some(gpu)=&mut self.gpu{gpu.renderer.clear_police_air();}return;};
        let (Some(stream),Some(gpu))=(&self.streaming,&mut self.gpu)else{return;};
        let police=self.police.owner.as_ref().and_then(|p|p.air()).map_or(0,|a|a.draw_capacity().max(a.entries().len()));
        let player=self.player_air.owner.as_ref().map_or(0,|a|a.draw_capacity());
        let Some(capacity)=police.checked_add(player).map(|n|n.max(1))else{self.police.gpu_error=Some("shared air draw arithmetic".into());return;};
        if gpu.renderer.police_air_ready(source,capacity)||self.police.air_gpu_attempt.as_ref().is_some_and(|(owner,n)|*n==capacity&&owner.current(&gpu.renderer)){return;}
        let result=(||->Result<Option<(TemporaryCpu,Vec<sop_render::police_air::AircraftInstance>)>>{
            let coordinator=sop_render::police_air::coordinator_bytes(source,capacity)?;
            let inputs=capacity.checked_mul(std::mem::size_of::<sop_render::police_air::AircraftInstance>()).context("air input invoice")?;
            let retained=coordinator.checked_add(inputs).context("air retained invoice")?;
            // Old CPU/GPU owners stay live until synchronous replacement.
            // Charge the complete upload overlap before allocation.
            let staging=retained.checked_add(sop_render::police_air::gpu_bytes(source,capacity)? as usize).context("air staging invoice")?;
            let Some(mut permit)=stream.cache.reserve_temporary_cpu(staging)else{return Ok(None);};
            let mut input=Vec::new();input.try_reserve_exact(capacity)?;
            anyhow::ensure!(input.capacity()==capacity,"actual air input capacity");
            self.police.air_gpu_attempt=Some((gpu.renderer.owner_stamp(),capacity));
            let ready=self.runtime.block_on(gpu.renderer.prepare_police_air(source,capacity))?;
            anyhow::ensure!(ready.status().cpu_bytes<=coordinator,"actual air coordinator invoice");
            gpu.renderer.install_police_air(ready,source)?;
            permit.shrink_to(retained)?;Ok(Some((permit,input)))
        })();
        match result{Ok(Some((permit,input)))=>{self.police.air_cpu=Some(permit);self.police.air_inputs=input;self.police.air_capacity=capacity;self.police.gpu_error=None;},Ok(None)=>{},Err(error)=>self.police.gpu_error=Some(format!("police air: {error:#}"))}
    }
    pub(super) fn prepare_police_tracks(&mut self){
        if !self.options.police{return;}let Some(stream)=&self.streaming else{return;};
        if self.police.tracks.as_ref().is_some_and(|s|!s.owns(stream.index())){self.police.tracks=None;self.police.tracks_pending=None;self.police.tracks_error=None;}
        if let Some(owner)=&self.tram_service.owner&&owner.prepared.owns_map(stream.index()){
            if self.police.tracks.as_ref().is_some_and(|s|s.source_hash()!=owner.prepared.source_sha256){self.police.tracks_error=Some("actual Source track document changed".into());return;}
            if !matches!(self.police.tracks,Some(tracks::Source::Shared(_))){match tracks::Source::shared(owner.prepared.clone(),stream.index()){Ok(source)=>self.police.tracks=Some(source),Err(error)=>self.police.tracks_error=Some(format!("{error:#}"))}}
            return;
        }
        if self.police.tracks.as_ref().is_some_and(|s|s.owns(stream.index()))||self.police.tracks_pending.is_some()||self.police.tracks_error.is_some(){return;}
        if stream.index().retained_bytes().ok().is_none_or(|n|n>16*1024*1024){self.police.tracks_error=Some("Source track escaping map-pin envelope".into());return;}
        let Some(permit)=stream.cache.reserve_temporary_cpu(tracks::STAGING)else{return;};let Some(serial)=self.police.tracks_serial.checked_add(1)else{self.police.tracks_error=Some("Source track worker sequence exhausted".into());return;};self.police.tracks_serial=serial;self.police.tracks_pending=Some(serial);tracks::launch(self,permit,serial);
    }
    pub(super) fn prepare_police(&mut self) {
        if !self.options.police {
            return;
        }
        let Some(stream) = &self.streaming else {
            return;
        };
        if self.police.assets.is_none() && !self.police.loading && self.police.error.is_none() {
            let Some(permit) = stream
                .cache
                .reserve_temporary_cpu(native_police_assets::Assets::staging_bound())
            else {
                return;
            };
            self.police.loading = true;
            let source = self.options.assets.clone();
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            self.runtime.spawn_blocking(move || {
                let result = handle
                    .block_on(async {
                        let source = assets::Assets::new(&source)?;
                        native_police_assets::Assets::prepare(&source).await
                    })
                    .map(|assets| (assets, permit))
                    .map_err(|e| format!("{e:#}"));
                let _ = proxy.send_event(Event::PoliceAssetsReady(result));
            });
        }
        let Some(assets) = self.police.assets.as_ref() else {
            return;
        };
        if !self.police.cpu_compact
            && let Some(permit) = self.police.cpu.as_mut().and_then(Arc::get_mut)
        {
            let bytes = assets.retained_bytes()+sop_render::police_cars::cpu_preparation_bytes(&assets.bodies)
                + assets
                    .roles()
                    .iter()
                    .map(|role| sop_render::city_avatars::police_people_cpu_capacity_bytes(role))
                    .sum::<usize>();
            if let Err(error) = permit.shrink_to(bytes) {
                self.police.error = Some(format!(
                    "actual police retained/GPU-coordinator credit: {error}"
                ));
                return;
            }
            self.police.cpu_compact = true;
        }
        if let Some(gpu) = &mut self.gpu {
            let ready = gpu.renderer.police_cars_ready(&assets.bodies)
                && assets
                    .roles()
                    .iter()
                    .all(|role| gpu.renderer.police_people_ready_for(&role.source));
            if !ready
                && !self
                    .police
                    .gpu_attempt
                    .as_ref()
                    .is_some_and(|o| o.current(&gpu.renderer))
            {
                self.police.gpu_attempt = Some(gpu.renderer.owner_stamp());
                let result = self.runtime.block_on(async {
                    gpu.renderer.police_people_budget(assets.roles())?;
                    if !gpu.renderer.police_cars_ready(&assets.bodies) {
                        let cars = gpu.renderer.prepare_police_cars(&assets.bodies).await?;
                        gpu.renderer.install_police_cars(cars, &assets.bodies)?;
                    }
                    for role in assets.roles() {
                        if !gpu.renderer.police_people_ready_for(&role.source) {
                            let people = gpu.renderer.prepare_police_people(role).await?;
                            anyhow::ensure!(
                                people.retained_cpu_bytes()
                                    <= sop_render::city_avatars::police_people_cpu_capacity_bytes(
                                        role
                                    ),
                                "actual police GPU coordinator CPU invoice"
                            );
                            gpu.renderer.install_police_people(people, &role.source)?;
                        }
                    }
                    Ok::<(), anyhow::Error>(())
                });
                self.police.gpu_error = result.err().map(|e| format!("{e:#}"));
            }
        }
        if self.police.owner.is_none() {
            let (Some(traffic), Some((motion, _)), Some(prepared)) = (
                &self.city_traffic,
                &self.city_motion,
                &self.metro_trip.prepared,
            ) else {
                return;
            };
            let result = (|| -> Result<_> {
                let snapshot_capacity = traffic.police_ids().namespace_capacity();
                let snapshot_memory = stream.navigation.drive.budget().reserve_memory(
                    snapshot_capacity * std::mem::size_of::<native_traffic::PersonObstacle>(),
                )?;
                let mut people_snapshot = Vec::new();
                people_snapshot.try_reserve_exact(snapshot_capacity)?;
                anyhow::ensure!(
                    people_snapshot.capacity() == snapshot_capacity,
                    "actual City person snapshot allocation"
                );
                let owner = native_police::State::new(
                    &stream.navigation,
                    traffic,
                    motion,
                    assets.clone(),
                    self.police.heat,
                )?.with_r2_response(self.options.rapier_r2);
                let arrest = native_police::arrest::Scene::new(
                    stream.index().clone(),
                    prepared.footfall.clone(),
                    &stream.navigation,
                )?;
                let view = native_police_view::View::new(stream.navigation.drive.budget())?;
                let metadata = crate::native_police_metadata::Local::new(
                    stream.index().clone(),
                    &stream.navigation,
                )?;
                Ok((
                    owner,
                    arrest,
                    view,
                    metadata,
                    native_police::inspector::Inspector::new(
                        traffic.police_ids().clone(),
                        stream.navigation.drive.budget(),
                        u64::from(self.scene_epoch),
                    )?,
                    people_snapshot,
                    snapshot_memory,
                ))
            })();
            match result {
                Ok((
                    owner,
                    arrest,
                    view,
                    metadata,
                    inspector,
                    people_snapshot,
                    snapshot_memory,
                )) => {
                    self.police.inspector = Some(inspector);
                    self.police.owner = Some(owner);
                    self.police.wasted_seen = Some(self.recovery.wasted);
                    self.police.arrest = Some(arrest);
                    self.police.view = Some(view);
                    self.police.people_snapshot = people_snapshot;
                    self.police.people_snapshot_memory = Some(snapshot_memory);
                    self.police.metadata = Some(metadata);
                    self.police.nearby = Some(RefCell::new(
                        NearbyTiles::new(49).expect("bounded police scope"),
                    ));
                    self.police.epoch = Some(self.scene_epoch);
                    self.police.error = None;
                }
                Err(e) => self.police.error = Some(format!("{e:#}")),
            }
        }
    }
    pub(super) fn police_rotors(&mut self){
        let Some(sound)=&mut self.sound else{return;};
        let mut listener=traffic_listener(&self.game,self.camera,self.audio_events.car_key());
        let player=self.player_air.current();
        if let Some((_,s))=player{listener.x=s.point[0];listener.y=s.point[1];listener.occupied=None;}
        let Some(mvp)=&self.mvp else{return;};let world=GroundView::new(&mvp.world,self.streaming.as_ref());
        let z=if let Some((_,s))=player{s.z}else if self.game.driving{self.game.car_support.view(&world).height(self.game.car.x,self.game.car.y)}else{self.game.walker.flight.as_ref().map_or_else(||self.game.walker_support.view(&world).height(self.game.walker.x,self.game.walker.y),|f|f.height)};
        let mut selected:[Option<(f64,audio::RotorInput)>;2]=[None,None];
        if let Some(air)=self.police.owner.as_ref().and_then(|p|p.air()){
            // Source selects the nearest two audible rotors from the COMPLETE
            // actual list. This does not cap or retire departing aircraft.
            for entry in air.entries(){let p=entry.aircraft.snapshot();
                let distance=(p.point[0]-listener.x).hypot(p.point[1]-listener.y).hypot(p.z-z);
                let input=audio::RotorInput{key:(u128::from(entry.key.epoch)<<32)|u128::from(entry.key.serial),x:p.point[0],y:p.point[1],z:p.z,vx:p.velocity[0],vy:p.velocity[1],spin:1.,mine:false};
                if selected[0].is_none_or(|(d,_)|distance<d){selected[1]=selected[0];selected[0]=Some((distance,input));}
                else if selected[1].is_none_or(|(d,_)|distance<d){selected[1]=Some((distance,input));}
            }
        }
        if let Some(owner)=&self.player_air.owner{for entry in owner.entries(){let p=entry.aircraft.snapshot();
            if p.spin<=0.01||p.wrecked{continue;}
            let distance=(p.point[0]-listener.x).hypot(p.point[1]-listener.y).hypot(p.z-z);
            let input=audio::RotorInput{key:(1u128<<64)|(u128::from(entry.key.epoch())<<32)|u128::from(entry.key.serial()),x:p.point[0],y:p.point[1],z:p.z,vx:p.velocity[0],vy:p.velocity[1],spin:p.spin,mine:player.is_some_and(|(key,_)|key==entry.key)};
            if selected[0].is_none_or(|(d,_)|distance<d){selected[1]=selected[0];selected[0]=Some((distance,input));}
            else if selected[1].is_none_or(|(d,_)|distance<d){selected[1]=Some((distance,input));}
        }}
        let count=selected.iter().flatten().count();
        let input=selected.map(|s|s.map_or(audio::RotorInput{key:0,x:0.,y:0.,z:0.,vx:0.,vy:0.,spin:0.,mine:false},|(_,r)|r));
        sound.rotors(audio::RotorFrame{listener:audio::RotorListener{x:listener.x,y:listener.y,z,occupied_car_velocity:self.game.driving.then_some([self.game.car.vx,self.game.car.vy]),right:listener.right},sources:&input[..count]});
    }
    pub(super) fn police_sirens(&mut self) {
        if !self.options.police {
            return;
        }
        let Some(sound) = self.sound.as_mut() else {
            return;
        };
        let listener = traffic_listener(
            &self.game,
            self.camera,
            match self.player_vehicle.controlled_key() {
                native_motion::Key::City(id) => id.encoded(),
                _ => (u64::from(self.scene_epoch) << 32) | 2,
            },
        );
        let mut sources = [audio::SirenInput {
            key: 0,
            kind: audio::SirenKind::Police,
            x: 0.,
            y: 0.,
            vx: 0.,
            vy: 0.,
        }; native_police::MAX_CARS+sop_core::ambulance::RETAINED_RIGS+sop_core::brigade::RETAINED_ENGINES+1];
        let mut len = 0;
        if let Some(owner) = &self.police.owner {
            for c in owner.cars().iter().filter(|c| !c.calm && !c.wrecked) {
                let car = &c.vehicle.car;
                sources[len] = audio::SirenInput {
                    key: c.vehicle.id().encoded(),
                    kind: audio::SirenKind::Police,
                    x: car.x,
                    y: car.y,
                    vx: car.vx,
                    vy: car.vy,
                };
                len += 1;
            }
        }
        if let Some(medical)=&self.medical.owner{
            for r in medical.rigs().iter().filter(|r|!r.policy.wrecked&&r.policy.phase==sop_core::ambulance::Phase::Go){let c=&r.vehicle.car;sources[len]=audio::SirenInput{key:r.vehicle.id().encoded(),kind:audio::SirenKind::Ambulance,x:c.x,y:c.y,vx:c.vx,vy:c.vy};len+=1;}
        }
        if self.game.driving&&sop_core::traffic::CityVehicle::supported_ambulance_body(&self.game.car)&&self.game.car.beacon==Some(sop_core::driving::Beacon::Siren)&&let Some(id)=self.player_vehicle.city_id(){let c=&self.game.car;sources[len]=audio::SirenInput{key:id.encoded(),kind:audio::SirenKind::Ambulance,x:c.x,y:c.y,vx:c.vx,vy:c.vy};len+=1;}
        if let Some(fire)=&self.fire.owner{
            for r in fire.rigs().iter().filter(|r|!r.policy.wrecked&&r.policy.phase==sop_core::brigade::Phase::Go){let c=&r.vehicle.car;sources[len]=audio::SirenInput{key:r.vehicle.id().encoded(),kind:audio::SirenKind::Fire,x:c.x,y:c.y,vx:c.vx,vy:c.vy};len+=1;}
        }
        if self.game.driving&&sop_core::traffic::CityVehicle::supported_fire_body(&self.game.car)&&self.game.car.beacon==Some(sop_core::driving::Beacon::Siren)&&let Some(id)=self.player_vehicle.city_id(){let c=&self.game.car;sources[len]=audio::SirenInput{key:id.encoded(),kind:audio::SirenKind::Fire,x:c.x,y:c.y,vx:c.vx,vy:c.vy};len+=1;}
        if self.game.driving&&sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)&&self.game.car.beacon==Some(sop_core::driving::Beacon::Siren)&&let Some(id)=self.player_vehicle.city_id(){let c=&self.game.car;sources[len]=audio::SirenInput{key:id.encoded(),kind:audio::SirenKind::Police,x:c.x,y:c.y,vx:c.vx,vy:c.vy};len+=1;}
        sound.sirens(audio::SirenFrame {
            sources: &sources[..len],
            listener: audio::SirenListener {
                x: listener.x,
                y: listener.y,
                car_velocity: listener.occupied.map(|c| [c.vx, c.vy]),
                right: listener.right,
                aloft: 0.,
            },
        });
    }
    pub(super) fn police_status(&self) -> serde_json::Value {
        let mut status=serde_json::json!({"requested":self.options.police,"initialized":self.police.owner.is_some(),"air":self.police.owner.as_ref().and_then(|p|p.air()).map(|a|a.status()),"air_cpu_credit":self.police.air_cpu.as_ref().map(|p|p.bytes()),"air_render":self.gpu.as_ref().and_then(|g|g.renderer.police_air_status()),"tracks":self.police.tracks.as_ref().map(|t|t.status()),"tracks_loading":self.police.tracks_pending.is_some(),"tracks_error":self.police.tracks_error,"sight_target":self.police.sight_target,"heat":self.police.owner.as_ref().map_or(self.police.heat,|p|p.wanted.heat()),"inspector":self.police.inspector.as_ref().map(|i|i.status()),"body_presence":{"original":self.player_vehicle.original_present(),"current":self.player_vehicle.current_present()},"metadata":self.police.metadata.as_ref().map(|m|m.status()),"metadata_error":self.police.metadata_error,"assets_ready":self.police.assets.is_some(),"gpu_ready":self.police.assets.as_ref().zip(self.gpu.as_ref()).is_some_and(|(a,g)|g.renderer.police_cars_ready(&a.bodies)&&a.roles().iter().all(|role|g.renderer.police_people_ready_for(&role.source))&&g.renderer.near_city_drivers_ready()),"loading":self.police.loading,"error":self.police.error,"gpu_error":self.police.gpu_error,"cpu_bytes":self.police.assets.as_ref().map(|a|a.retained_bytes()),"runtime":self.police.owner.as_ref().zip(self.city_traffic.as_ref()).map(|(p,t)|p.status(t)),"arrest":self.police.arrest.as_ref().map(|a|a.status()),"render":self.gpu.as_ref().map(|g|serde_json::json!({"cars":g.renderer.police_car_status(),"officers":g.renderer.police_person_status(),"officer_roles":g.renderer.police_person_roles(),"cpu_bytes":g.renderer.retained_police_car_cpu_bytes()+g.renderer.retained_police_person_cpu_bytes(),"gpu_buffer_bytes":g.renderer.retained_police_car_buffer_bytes()+g.renderer.retained_police_person_buffer_bytes(),"gpu_texture_bytes":g.renderer.retained_police_car_texture_bytes()+g.renderer.retained_police_person_texture_bytes()}))});
        status["owned"]=self.player_vehicle.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)).map(|id|serde_json::json!({"id":id,"beacon":self.game.car.beacon.unwrap_or(sop_core::driving::Beacon::Lights),"source_taken":self.player_vehicle.source_police_taken()})).into();
        status
    }
}

pub fn target(
    host: &impl native_motion::HostBodies,
    world: &impl Ground,
) -> Result<sop_core::police::Target, NetworkError> {
    let game = host.game();
    let (point, support, velocity) = if game.driving {
        let body = host
            .body(host.controlled_key())
            .ok_or(NetworkError::Invalid("police actual controlled target"))?;
        (
            [body.car.x, body.car.y],
            body.support,
            [body.car.vx, body.car.vy],
        )
    } else {
        (
            [game.walker.x, game.walker.y],
            &game.walker_support,
            [game.walker.vx, game.walker.vy],
        )
    };
    if !world.ready(point[0], point[1]) {
        return Err(NetworkError::Invalid("police actual target World"));
    }
    let level = support
        .level
        .ok_or(NetworkError::Invalid("police actual target level"))?;
    let z = support.view(world).height(point[0], point[1]);
    let result = sop_core::police::Target {
        point,
        z,
        level,
        velocity,
        speed: velocity[0].hypot(velocity[1]),
        in_car: game.driving,
        air: game.walker.flight.is_some() || level == sop_core::support::ROOFTOP,
        riding: false,
        duty: game.driving && (sop_core::traffic::CityVehicle::supported_police_body(&game.car)||sop_core::traffic::CityVehicle::supported_ambulance_body(&game.car)||sop_core::traffic::CityVehicle::supported_fire_body(&game.car)),
    };
    result.validate()?;
    Ok(result)
}
