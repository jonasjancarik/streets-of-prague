//! Installed bounded police profile. Main retains the shared clock, actor,
//! Wallet, mission, input and scene transactions.
use crate::*;
use sop_app::progress::Progress;
use sop_core::{network::NetworkError, play::Ground};
use sop_world::streaming::{NearbyTiles, TemporaryCpu};
use std::cell::RefCell;
#[path="native_police_tracks.rs"]mod tracks;
#[path="native_police_main/immutable_roles.rs"]mod immutable_roles;
pub use tracks::Completed as TrackCompleted;
pub(crate) use tracks::Source as TrackSource;

use sop_app::police_presentation::Fade;
#[derive(Default)]
pub struct State {
    sirens:Option<Box<Sirens>>,
    pub(crate) navigation_scope:Option<(u64,u64)>,
    pub(crate) phase_view:Option<PhaseView>,
    pub(crate) pending_take:Option<Box<PendingTake>>,
    pub(crate) take_support:Option<[[f64;2];2]>,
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
    ordinary_rows: [String; 20],
    pub people_snapshot: Vec<native_traffic::PersonObstacle>,
    // Detached service crew remain genuine global City actors. This read-only
    // Traffic bridge is separately charged; it does not enlarge finite people.
    people_snapshot_memory: Option<sop_core::network::GraphMemory>,
    pub wasted_seen: Option<u64>,
    fade: Fade,
    pub sight_target: Option<[f64;2]>,
}
#[derive(Clone,Copy)]
pub(crate) struct PhaseView{pub epoch:u32,pub dt:f64,pub source:u64,pub centre:[f64;2],pub radius:f64,pub clock:f64,pub dim:f64,pub guns:sop_core::police::GunDifficulty,pub conditions:sop_core::vehicle::RoadConditions}
pub(crate) struct PendingTake{pub choice:native_police::TakeChoice,_memory:sop_core::network::GraphMemory}
impl PendingTake{pub fn new(budget:&sop_core::network::GraphBudget,choice:native_police::TakeChoice)->Result<Box<Self>>{let memory=budget.reserve_memory(std::mem::size_of::<Self>())?;Ok(Box::new(Self{choice,_memory:memory}))}}
fn arrest_rows(rows: &mut [String; 4], cs: bool, preparing: bool, fare: Option<f64>) {
    use std::fmt::Write;
    rows[0].push_str(match (cs, fare.is_some()) {
        (true, true) => "ZATČENÍ",
        (true, false) => "DOSTALI TĚ",
        (false, _) => "BUSTED",
    });
    rows[1].push_str(match (cs, preparing) {
        (true, true) => "Připravujeme příjezd...",
        (false, true) => "Preparing your arrival...",
        (true, false) => "Policie tě odvádí na stanici.",
        (false, false) => "The police are taking you to the station.",
    });
    if let Some(paid) = fare {
        let label = if cs { "Pokuta za jízdu bez jízdenky" } else { "Fine for riding without a ticket" };
        write!(rows[2], "{label}: {}", sop_core::money::kc(paid, cs)).unwrap();
    }
}

fn pursuit(line: &mut String, cs: bool, stars: u8, seen: Option<bool>) {
    line.push_str(if cs { "HLEDÁN " } else { "WANTED " });
    for _ in 0..stars { line.push('*'); }
    line.push_str(match (cs, seen) {
        (true, Some(true)) => "  POLICIE TĚ VIDÍ",
        (true, Some(false)) => "  POLICIE TĚ HLEDÁ",
        (false, Some(true)) => "  POLICE",
        (false, Some(false)) => "  SEARCH",
        (_, None) => "",
    });
}

fn own_siren(car:&sop_core::driving::Car)->Option<audio::SirenKind>{
    use sop_core::vehicle::FourWheelClass as Class;
    if car.burnt==Some(true) || car.beacon!=Some(sop_core::driving::Beacon::Siren){return None;}
    Some(match car.four_wheel()?.class {
        Class::Police=>audio::SirenKind::Police,
        Class::Fire=>audio::SirenKind::Fire,
        Class::Ambulance=>audio::SirenKind::Ambulance,
        _=>return None,
    })
}

fn offer_rotor(selected:&mut [Option<(f64,audio::RotorInput)>;2],ear:[f64;3],input:audio::RotorInput){
    let Some(distance)=input.audible_distance(ear) else{return;};
    if selected[0].is_none_or(|(d,_)|distance<d){
        selected[1]=selected[0];
        selected[0]=Some((distance,input));
    }else if selected[1].is_none_or(|(d,_)|distance<d){
        selected[1]=Some((distance,input));
    }
}

struct Sirens{rows:Vec<audio::SirenInput>,_memory:sop_core::network::GraphMemory}
impl Sirens{fn new(budget:&sop_core::network::GraphBudget)->Result<Box<Self>>{let capacity=sop_render::police_cars::MAX_INSTANCES;let memory=budget.reserve_memory(std::mem::size_of::<Self>()+capacity*std::mem::size_of::<audio::SirenInput>())?;let mut rows=Vec::new();rows.try_reserve_exact(capacity)?;anyhow::ensure!(rows.capacity()==capacity,"actual Police siren union allocation");Ok(Box::new(Self{rows,_memory:memory}))}}
impl State {
    pub(crate) fn scripted_error(&self)->Option<&str>{self.error.as_deref()}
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
            arrest_rows(&mut self.rows, cs,
                self.arrest.as_ref().is_some_and(|a| a.arrival.is_some()),
                self.inspector.as_ref().and_then(|i| i.arrest_fare_paid()));
        } else {
            pursuit(&mut self.rows[0], cs, stars, None);
            self.rows[1].push_str(match (cs, seen) {
                (true, true) => "Policie tě vidí.",
                (true, false) => "Policie tě hledá.",
                (false, true) => "The police can see you.",
                (false, false) => "The police are searching for you.",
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
        if stars == 0 || rows.is_empty() || rows.len() >= self.ordinary_rows.len() {
            return rows;
        }
        for (out, row) in self.ordinary_rows.iter_mut().zip(rows) {
            out.clear();
            out.push_str(row);
        }
        // Empty satnav fields are reserved for the next street and remaining distance.
        let index = rows.len();
        let line = &mut self.ordinary_rows[index];
        line.clear();
        pursuit(line, language == sop_app::persistence::preferences::Lang::Cs, stars,
            Some(self.owner.as_ref().is_some_and(|p| p.wanted.seen())));
        if let Some(owed) = self.inspector.as_ref().map(|i|i.core.owed).filter(|v|*v>0.) {
            let cs = language == sop_app::persistence::preferences::Lang::Cs;
            line.push_str(if cs { "  Dlužná pokuta " } else { "  Fine owed " });
            use std::fmt::Write;
            write!(line,"{}",sop_core::money::kc(owed,cs)).unwrap();
        }
        &self.ordinary_rows[..index + 1]
    }
    pub fn inspector_rows(
        &mut self,
        language: sop_app::persistence::preferences::Lang,
        wallet: &sop_core::money::Wallet,
        touch: bool,
    ) -> Option<&[String]> {
        let i = self.inspector.as_ref()?;
        i.notice.rows(&mut self.rows, &i.core, language, wallet.balance, touch)
            .then_some(&self.rows)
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
        self.cancel_take();self.navigation_scope=None;self.phase_view=None;
        self.epoch = Some(epoch);
        if let Some(inspector) = &mut self.inspector {
            inspector.rebind(u64::from(epoch));
        }
    }

    pub fn fade_at(&self, now: f64) -> f32 {
        self.fade.value(now)
    }
    pub(crate) fn cancel_take(&mut self)->bool{let was=self.pending_take.take().is_some();self.take_support=None;was}
    pub fn reset_scene(&mut self, heat: f64) {
        self.cancel_take();self.navigation_scope=None;self.sirens=None;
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
    pub centre: [f64;2],
    pub radius: f64,
    pub nearby: Option<&'a RefCell<NearbyTiles>>,
    pub(crate) tracks:Option<&'a tracks::Source>,
}
/// Native phase adapter adds only the current sealed query to the established
/// World/signal/visibility provider. Other Native users keep Environment unchanged.
pub struct FullEnvironment<'a,'b,'s>{
    pub base:Environment<'a,'b>,
    #[cfg(feature="rapier-physics")]pub physics:&'a RefCell<&'s mut crate::native_physics_main::State>,
    #[cfg(feature="rapier-physics")]pub ids:&'a sop_core::city_identity::CityIds,
    #[cfg(feature="rapier-physics")]pub scope:(u32,u64),
    pub lifetime:std::marker::PhantomData<&'s ()>,
}
impl FullEnvironment<'_,'_,'_>{pub(crate) fn callback_scope(&self,a:[f64;2],b:[f64;2])->Result<Option<[f64;2]>,NetworkError>{self.base.callback_scope(a,b)}}
impl<'b> native_police::Environment for FullEnvironment<'_,'b,'_>{
    type World=GroundView<'b>;
    fn world(&self)->&Self::World{self.base.world}
    fn air_height(&self,p:[f64;2])->Result<Option<f64>,NetworkError>{native_police::Environment::air_height(&self.base,p)}
    fn offscreen(&self,p:[f64;2])->bool{native_police::Environment::offscreen(&self.base,p)}
    fn track_near(&self,p:[f64;2],r:f64)->Result<Option<bool>,NetworkError>{native_police::Environment::track_near(&self.base,p,r)}
    fn foot_scope(&self,a:[f64;2],b:[f64;2])->Result<(),NetworkError>{native_police::Environment::foot_scope(&self.base,a,b)}
    fn red_against(&self,p:[f64;2],h:f64,f:f64)->Result<bool,NetworkError>{native_police::Environment::red_against(&self.base,p,h,f)}
    #[cfg(feature="rapier-physics")]
    fn birth_frame(&self,source:(u32,u64))->Result<native_police::BirthFrame,NetworkError>{
        let state=self.physics.try_borrow().map_err(|_|NetworkError::Invalid("Native Police sealed birth borrow"))?;
        let scene=state.police_scene().ok_or(NetworkError::Invalid("Native Police actual Scene absent"))?;
        native_police::source_birth_clearance::frame(scene,self.base.stream.index(),Some(self.scope),source)
    }
    #[cfg(feature="rapier-physics")]
    fn source_birth<H:native_motion::HostBodies>(&self,car:&sop_core::driving::Car,support:&sop_core::support::Support,id:Option<sop_core::city_identity::CityActorId>,scope:(u32,u64),peers:native_police::BirthPeers<'_,H>)->Result<native_police::BirthReady,NetworkError>{
        let state=self.physics.try_borrow().map_err(|_|NetworkError::Invalid("Native Police reentrant sealed Scene"))?;
        let scene=state.police_scene().ok_or(NetworkError::Invalid("Native Police actual Scene absent"))?;
        native_police::source_birth_clearance::clear(self.base.world,self.base.stream.index(),&self.base.stream.coverage,self.ids,scene,Some(self.scope),car,support,id,scope,peers)
    }
}
pub struct Transitions<'a> {
    pub pictures: Option<&'a mut crate::native_motion_bridge::NativeMotionBridge>,
    pub retirement:Option<&'a native_traffic::SourceRetirement<'a>>,
    pub inspector: &'a mut Option<native_police::inspector::Inspector>,
    pub recovery: &'a mut recovery::Recovery,
    pub book: &'a mut Option<Box<native_shared_bikes::NativeSharedBikes>>,
    pub book_ui: &'a mut native_ticket_notice::TicketNotice,
    pub book_lang: sop_app::persistence::preferences::Lang,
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
        _police: &mut native_police::State,
    ) -> Result<(), NetworkError> {
        if let native_motion::Key::City(id) = receipt.key {
            native_shared_bikes_host::left(
                self.book,
                self.book_ui,
                id,
                motion,
                progress.clock.t,
                self.book_lang,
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
            if self.recovery.wasted != wasted {
                if let Some(i) = self.inspector { i.wasted(); }
                self.book_ui.wasted(self.book_lang);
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
                if p.epoch() != u64::from(self.epoch) {
                    return Err(NetworkError::Limit("actual retired rental table/epoch"));
                }
                if p.vehicle().car.share.is_some(){police.reserve_retirement_room(1)?;}
                self.pictures.as_deref_mut()
                    .ok_or(NetworkError::Invalid("arrest picture owner absent"))?
                    .retire_taken_picture(p.vehicle())
                    .map_err(|_|NetworkError::Invalid("arrest picture ownership"))?;
            }
            Retired::None => {}
        }
        #[cfg(feature="rapier-physics")]
        if police.r2_people_prepared(){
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
        (p[0] - self.centre[0]).hypot(p[1] - self.centre[1]) > self.radius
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
                self.stream.index().tile_interior(id).map(Some).ok_or(NetworkError::Invalid("police tile bounds"))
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
        // Cover the full 55m query, including the offset from a vehicle
        // window and player travel before the city publishes its live poses.
        if self.pistol.armed && self.pistol.wants(self.keys.contains(&winit::keyboard::KeyCode::KeyF)||self.street_touch.shoot(),game.driving)
            && !stream.service_scope([[point[0]-65.,point[1]-65.],[point[0]+65.,point[1]+65.]],128,&mut self.police.sight_target)? {
            return Ok(false);
        }
        if !police.strict_sight_required() { return Ok(true); }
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
            Some((motion, pictures)),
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
        let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,self.overhead_zoom.offscreen_radius(camera.fov,aspect)?);
        let environment = Environment {
            world: &world,
            stream,
            signals: self.signal_head_placement.as_ref(),
            clock: self.progress.clock.t,
            centre,
            radius,
            nearby: Some(nearby),
            tracks:self.police.tracks.as_ref(),
        };
        let retirement=std::cell::RefCell::new(|vehicle:sop_core::traffic::CityVehicle,driven:bool|{
            if let(Some(sources),Some(fires))=(&mut self.fire.sources,&mut self.fire.fires){let key=sop_core::fire::Key::City(vehicle.id());let referenced=self.fire.owner.as_deref().is_some_and(|f|f.references(key));sources.retire_actual(vehicle,fires,referenced,driven)}else{drop(vehicle);Ok(())}
        });
        let mut transition = Transitions {
            pictures: Some(pictures),
            retirement:Some(&retirement),
            inspector: &mut self.police.inspector,
            recovery: &mut self.recovery,
            book: &mut self.shared_bikes,
            book_ui: &mut self.ticket_notice,
            book_lang: self.pause_menu.status().language,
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
        if let Some(arrival) = scene.arrival.as_ref() {
            if !native_restore_readiness::teleport_ready(&stream.cache,&stream.coverage,arrival.target,&mut self.city_nearby)? {
                scene.hold=Some("station destination tiles");
                self.input=Default::default();
                self.controlled_appearance=None;
                self.foreground_bodies=None;
                return Ok(());
            }
            let crowd = self
                .city_crowd
                .as_mut()
                .context("actual arrest arrival Crowd absent")?;
            let arrived = scene.arrive_with_services(
                owner,
                &mut self.game,
                &stream.navigation,
                &stream.coverage,
                &world,
                crowd,
                traffic,
                &mut || self.random.draw(),
                Some(stream),
                &mut |traffic,police,game| {
                    let mut base = self.player_vehicle.bodies(game);
                    crate::native_loose_life::release_arrival(traffic,&mut self.fire,Some(police),
                        &mut self.medical,&mut self.refuse,self.missions.as_ref(),motion,&mut base)
                },
            )?;
            if arrived {
                if self.overhead_zoom.viewpoint(self.scene_epoch).is_some() {
                    let w=&self.game.walker;
                    let z=self.game.walker_support.view(&world).height(w.x,w.y);
                    self.overhead_zoom.cut_centre(self.scene_epoch,[w.x,w.y],Some(z))?;
                    if self.game.view==View::Overhead {
                        self.camera=Some(self.overhead_zoom.scene_frame()?);
                    }
                }
                self.native_follow.reset().map_err(|e|anyhow::anyhow!("station camera: {e:?}"))?;
                self.eye_camera=Default::default();
                self.street.clear();
            }
        }
        self.input = Default::default();
        self.controlled_appearance = None;
        self.foreground_bodies = None;
        Ok(())
    }
    pub(super) fn refresh_police_view(&mut self, dt: f64) -> Result<()> {
        let claims=self.current_service_claims().or_else(||self.options.stream.then_some(sop_core::presentation::avatar_claims::Selection{keys:[None;48],foreground:false}));
        // Patrol admission precedes Traffic extraction. Any authenticated held
        // city prefix still owns the preceding accepted picture, not just its
        // Population tail. Never join a new roster to that older pose bank.
        if self.light_picture_held()? {
            if let (Some(owner),Some(view),Some(gpu),Some(camera),Some(mvp))=(&self.police.owner,&self.police.view,&mut self.gpu,self.camera,&self.mvp)
                && gpu.renderer.police_cars_ready(&owner.assets().bodies)
            {
                view.refresh_camera(owner.assets(),&mut gpu.renderer,camera,gpu.config.width.max(1) as f32/gpu.config.height.max(1) as f32,&mvp.avatar,&mvp.world.index,self.scene_epoch)?;
            }
            return Ok(());
        }
        let peers = self.street_lamps.peer_view(self.scene_epoch, self.source_cutaway_picture().cut_option());
        let ear = self.source_listener();
        self.police.air_spot=None;
        self.police.fade.target(
            self.police.arrest.as_ref().is_some_and(|s| s.fade),
            self.launched.elapsed().as_secs_f64(),
        );
        let life_size = self.render_life_size();
        let street_reach=self.render_models().then(||self.model_quality().car_reach);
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
                ear,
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
            street_reach,
            night,
            self.weather.borrow().time,
            &mvp.avatar,
            claims.as_ref(),
            &mvp.world.index,self.scene_epoch,
            &|v| peers.vehicle(v),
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
            let retained=coordinator.checked_add(inputs).and_then(|b|b.checked_add(std::mem::size_of::<crate::native_police_gpu::AirCredit>())).context("air retained invoice")?;
            // Old CPU/GPU owners stay live until synchronous replacement.
            // Charge the complete upload overlap before allocation.
            let staging=retained.checked_add(sop_render::police_air::gpu_bytes(source,capacity)? as usize).context("air staging invoice")?;
            let Some(mut permit)=stream.cache.reserve_temporary_cpu(staging)else{return Ok(None);};
            if self.options.rapier_r2&&self.options.police{gpu.police_air_failed_credit=Some(crate::native_police_gpu::AirCredit::reserve(&stream.cache,&gpu.renderer,source,capacity)?);}
            let mut input=Vec::new();input.try_reserve_exact(capacity)?;
            anyhow::ensure!(input.capacity()==capacity,"actual air input capacity");
            self.police.air_gpu_attempt=Some((gpu.renderer.owner_stamp(),capacity));
            let prepared=self.runtime.block_on(gpu.renderer.prepare_police_air(source,capacity));
            self.runtime.block_on(gpu.renderer.wait_source_preparation())?;
            let ready=prepared?;
            anyhow::ensure!(ready.status().cpu_bytes<=coordinator,"actual air coordinator invoice");
            gpu.renderer.install_police_air(ready,source)?;
            if let Some(mut credit)=gpu.police_air_failed_credit.take(){credit.failed_upload=None;gpu.police_air_credit=Some(credit);}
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
        let Some(stream) = &mut self.streaming else {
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
            let bytes = assets.retained_bytes()+if self.options.rapier_r2{0}else{sop_render::police_cars::cpu_preparation_bytes(&assets.bodies)
                + assets
                    .roles()
                    .iter()
                    .map(|role| sop_render::city_avatars::police_people_cpu_capacity_bytes(role))
                    .sum::<usize>()};
            if let Err(error) = permit.shrink_to(bytes) {
                self.police.error = Some(format!(
                    "actual police retained/GPU-coordinator credit: {error}"
                ));
                return;
            }
            self.police.cpu_compact = true;
        }
        if self.options.rapier_r2 {
            let Some(gpu)=&mut self.gpu else{return;};
            let result=(||->Result<bool>{
                let mut funding=stream.actor_funding();let cache=funding.cache;
                let roles=assets.roles();
                // Installed exact-source banks retain their immutable mesh/image
                // loans. Keep Credit::prepare below: body/role currentness and
                // failed-upload guards still run on every admission attempt.
                let current=roles.map(|role|gpu.renderer.source_police_people_ready_for(&role.source,sop_render::police_cars::MAX_INSTANCES));
                let ready=self.runtime.block_on(immutable_roles::prepare(roles,current,async |role|gpu.renderer.prepare_source_avatar_immutable(cache,role,&mut|bytes|funding.reserve(bytes)).await))?;
                if !ready{return Ok(false);}
                if gpu.police_credit.is_none(){let Some(credit)=crate::native_police_gpu::Credit::reserve(&mut funding,&gpu.renderer,assets)?else{return Ok(false);};gpu.police_credit=Some(credit);}
                self.runtime.block_on(gpu.police_credit.as_mut().expect("paid Police owner").prepare(&mut funding,&mut gpu.renderer,assets))
            })();
            match result{Ok(true)=>{},Ok(false)=>return,Err(error)=>{self.police.gpu_error=Some(format!("full Native Police admission: {error:#}"));return;}}
            self.police.gpu_error=None;
        }else{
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

        }
        if self.police.owner.is_none() {
            #[cfg(feature="rapier-physics")]
            if self.options.rapier_r2&&self.physics.police_scene().is_none_or(|s|!s.r2_acknowledged(u64::from(self.scene_epoch)).unwrap_or(false)){return;}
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
                    std::mem::size_of::<State>()+snapshot_capacity * std::mem::size_of::<native_traffic::PersonObstacle>(),
                )?;
                let mut people_snapshot = Vec::new();
                people_snapshot.try_reserve_exact(snapshot_capacity)?;
                anyhow::ensure!(
                    people_snapshot.capacity() == snapshot_capacity,
                    "actual City person snapshot allocation"
                );
                let arrest = native_police::arrest::Scene::new(
                    stream.index().clone(),
                    prepared.footfall.clone(),
                    &stream.navigation,
                )?;
                let view = if self.options.rapier_r2 {
                    #[cfg(feature="rapier-physics")]{native_police_view::View::new_source(stream.navigation.drive.budget(),traffic.police_ids().capacity())?}
                    #[cfg(not(feature="rapier-physics"))]{anyhow::bail!("full Police requires Physical Native")}
                }else{native_police_view::View::new(stream.navigation.drive.budget())?};
                let metadata=if self.options.rapier_r2{
                    #[cfg(feature="rapier-physics")]{crate::native_police_metadata::Local::new_source(stream.index().clone(),&stream.navigation,traffic.police_ids().capacity())?}
                    #[cfg(not(feature="rapier-physics"))]{anyhow::bail!("full Police actual metadata requires Physical Native")}
                }else{crate::native_police_metadata::Local::new(stream.index().clone(),&stream.navigation)?};
                let inspector=native_police::inspector::Inspector::new(traffic.police_ids().clone(),stream.navigation.drive.budget(),u64::from(self.scene_epoch))?;
                let sirens=Sirens::new(stream.navigation.drive.budget())?;
                let owner=if self.options.rapier_r2{
                    #[cfg(feature="rapier-physics")]{
                        let scene=self.physics.police_scene().context("full Police awaits actual cold Scene")?;
                        anyhow::ensure!(scene.r2_acknowledged(u64::from(self.scene_epoch)).unwrap_or(false),"full Police awaits acknowledged cold Scene");
                        let gpu=self.gpu.as_ref().context("full Police funded renderer")?;
                        let pictures=native_police_view::SourceReady{renderer:&gpu.renderer,view:&view,ids:traffic.police_ids(),bodies:0,scene:native_police_view::SourceScene::Cold(scene),epoch:u64::from(self.scene_epoch),sequence:None,map:stream.index()};
                        let mut wanted=Some(sop_core::police::Wanted::new(stream.navigation.drive.budget(),self.police.heat)?);
                        let seed=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0x9e3779b9,|d|d.subsec_nanos().wrapping_add(0x9e3779b9));
                        native_police::State::new_source(&stream.navigation,traffic,motion,assets.clone(),&mut wanted,seed,&pictures)?
                    }
                    #[cfg(not(feature="rapier-physics"))]{anyhow::bail!("full Police requires Physical Native")}
                }else{ native_police::State::new(
                    &stream.navigation,
                    traffic,
                    motion,
                    assets.clone(),
                    self.police.heat,
                )?.with_r2_response(self.options.rapier_r2)};
                Ok((
                    owner,
                    arrest,
                    view,
                    metadata,
                    inspector,
                    sirens,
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
                    sirens,
                    people_snapshot,
                    snapshot_memory,
                )) => {
                    self.police.sirens=Some(sirens);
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
    pub(super) fn police_rotors(&mut self,listener:audio::PassingListener){
        let Some(sound)=&mut self.sound else{return;};
        let player=self.player_air.current();
        let Some(mvp)=&self.mvp else{return;};let world=GroundView::new(&mvp.world,self.streaming.as_ref());
        let z=if let Some((_,s))=player{s.z}else if self.game.driving{self.game.car_support.view(&world).height(self.game.car.x,self.game.car.y)}else{self.game.walker.flight.as_ref().map_or_else(||self.game.walker_support.view(&world).height(self.game.walker.x,self.game.walker.y),|f|f.height)};
        let mut selected:[Option<(f64,audio::RotorInput)>;2]=[None,None];
        let mut offer=|input|offer_rotor(&mut selected,[listener.x,listener.y,z],input);
        // main.ts publishes civilian aircraft before the police list. Keep
        // this order on equal distances and use the audio model's own norm.
        if let Some(owner)=&self.player_air.owner{for entry in owner.entries(){let p=entry.aircraft.snapshot();
            if p.spin<=0.01||p.wrecked{continue;}
            let input=audio::RotorInput{key:(1u128<<64)|(u128::from(entry.key.epoch())<<32)|u128::from(entry.key.serial()),x:p.point[0],y:p.point[1],z:p.z,vx:p.velocity[0],vy:p.velocity[1],spin:p.spin,mine:player.is_some_and(|(key,_)|key==entry.key)};
            offer(input);
        }}
        if let Some(air)=self.police.owner.as_ref().and_then(|p|p.air()){
            // Source selects the nearest two audible rotors from the COMPLETE
            // actual list. This does not cap or retire departing aircraft.
            for entry in air.entries(){let p=entry.aircraft.snapshot();
                let input=audio::RotorInput{key:(u128::from(entry.key.epoch)<<32)|u128::from(entry.key.serial),x:p.point[0],y:p.point[1],z:p.z,vx:p.velocity[0],vy:p.velocity[1],spin:1.,mine:false};
                if !p.gone {offer(input);}
            }
        }
        let count=selected.iter().flatten().count();
        let input=selected.map(|s|s.map_or(audio::RotorInput{key:0,x:0.,y:0.,z:0.,vx:0.,vy:0.,spin:0.,mine:false},|(_,r)|r));
        sound.rotors(audio::RotorFrame{listener:audio::RotorListener{x:listener.x,y:listener.y,z,occupied_car_velocity:self.game.driving.then_some([self.game.car.vx,self.game.car.vy]),right:listener.right},sources:&input[..count]});
    }
    pub(super) fn police_sirens(&mut self,listener:audio::PassingListener,aloft:f64) {
        let Some(sound) = self.sound.as_mut() else { return; };
        let Some(bank)=&mut self.police.sirens else{return;};
        let sources=&mut bank.rows;
        sources.clear();
        if let Some(owner) = &self.police.owner {
            for c in owner.cars().iter().filter(|c| c.chasing()) {
                let car = &c.vehicle.car;
                sources.push(audio::SirenInput {
                    key: c.vehicle.id().encoded(),
                    kind: audio::SirenKind::Police,
                    x: car.x,
                    y: car.y,
                    vx: car.vx,
                    vy: car.vy,
                });
            }
        }
        // Stable input order is significant when more than three sirens
        // tie at the edge of the audible cohort.
        if let Some(fire)=&self.fire.owner{
            for r in fire.rigs().iter().filter(|r|!r.policy.wrecked&&r.policy.phase==sop_core::brigade::Phase::Go){let c=&r.vehicle.car;sources.push(audio::SirenInput{key:r.vehicle.id().encoded(),kind:audio::SirenKind::Fire,x:c.x,y:c.y,vx:c.vx,vy:c.vy});}
        }
        if let Some(medical)=&self.medical.owner{
            for r in medical.rigs().iter().filter(|r|!r.policy.wrecked&&r.policy.phase==sop_core::ambulance::Phase::Go){let c=&r.vehicle.car;sources.push(audio::SirenInput{key:r.vehicle.id().encoded(),kind:audio::SirenKind::Ambulance,x:c.x,y:c.y,vx:c.vx,vy:c.vy});}
        }
        if let Some(occupied)=listener.occupied
            && let Some(kind)=own_siren(&self.game.car)
        {
            sources.push(audio::SirenInput{key:occupied.key,kind,x:listener.x,y:listener.y,vx:occupied.vx,vy:occupied.vy});
        }
        sound.sirens(audio::SirenFrame {
            sources,
            listener: audio::SirenListener {
                x: listener.x,
                y: listener.y,
                car_velocity: listener.occupied.map(|c| [c.vx, c.vy]),
                right: listener.right,
                aloft,
            },
        });
    }
    pub(super) fn police_status(&self) -> serde_json::Value {
        let mut status=serde_json::json!({"requested":self.options.police,"initialized":self.police.owner.is_some(),"air":self.police.owner.as_ref().and_then(|p|p.air()).map(|a|a.status()),"air_cpu_credit":self.police.air_cpu.as_ref().map(|p|p.bytes()),"air_render":self.gpu.as_ref().and_then(|g|g.renderer.police_air_status()),"tracks":self.police.tracks.as_ref().map(|t|t.status()),"tracks_loading":self.police.tracks_pending.is_some(),"tracks_error":self.police.tracks_error,"sight_target":self.police.sight_target,"heat":self.police.owner.as_ref().map_or(self.police.heat,|p|p.wanted.heat()),"inspector":self.police.inspector.as_ref().map(|i|i.status()),"body_presence":{"original":self.player_vehicle.original_present(),"current":self.player_vehicle.current_present()},"metadata":self.police.metadata.as_ref().map(|m|m.status()),"metadata_error":self.police.metadata_error,"assets_ready":self.police.assets.is_some(),"gpu_ready":self.police.assets.as_ref().zip(self.gpu.as_ref()).is_some_and(|(a,g)|g.renderer.police_cars_ready(&a.bodies)&&a.roles().iter().all(|role|g.renderer.police_people_ready_for(&role.source))&&g.renderer.near_city_drivers_ready()),"loading":self.police.loading,"error":self.police.error,"gpu_error":self.police.gpu_error,"cpu_bytes":self.police.assets.as_ref().map(|a|a.retained_bytes()),"role_lod":self.police.view.as_ref().map(|v|v.role_status()),"runtime":self.police.owner.as_ref().zip(self.city_traffic.as_ref()).map(|(p,t)|p.status(t)),"arrest":self.police.arrest.as_ref().map(|a|a.status()),"render":self.gpu.as_ref().map(|g|serde_json::json!({"cars":g.renderer.police_car_status(),"officers":g.renderer.police_person_status(),"officer_roles":g.renderer.police_person_roles(),"cpu_bytes":g.renderer.retained_police_car_cpu_bytes()+g.renderer.retained_police_person_cpu_bytes(),"gpu_buffer_bytes":g.renderer.retained_police_car_buffer_bytes()+g.renderer.retained_police_person_buffer_bytes(),"gpu_texture_bytes":g.renderer.retained_police_car_texture_bytes()+g.renderer.retained_police_person_texture_bytes()}))});
        status["full_source_credits"]=self.gpu.as_ref().map(|g|serde_json::json!({"cars_officers":g.police_credit.as_ref().map(|c|c.bytes()),"air":g.police_air_credit.as_ref().map(|c|c.bytes()),"air_candidate":g.police_air_failed_credit.as_ref().map(|c|c.bytes())})).into();
        status["full_source_officers"]=self.gpu.as_ref().and_then(|g|g.renderer.source_police_people_status()).map(|s|serde_json::to_value(s).expect("typed Police picture status")).into();
        status["developer_pistol"]=serde_json::json!({"enabled":self.options.developer_pistol,"armed":self.pistol.armed});
        // During scene replacement there may be no police owner yet.
        // Mutable indexing would turn a null runtime into a partial object.
        if let Some(missing) = status.get_mut("runtime")
            .and_then(|runtime| runtime.get_mut("missing"))
            .and_then(serde_json::Value::as_array_mut)
        {
            missing.retain(|v|v!="developer_pistol_compatibility");
        }
        status["take_support"]=self.police.take_support.into();
        status["pending_take"]=self.police.pending_take.as_ref().map(|p|serde_json::json!({"epoch":p.choice.epoch,"id":p.choice.id,"car":p.choice.car,"walker":p.choice.walker})).into();
        status["owned"]=self.player_vehicle.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)).map(|id|serde_json::json!({"id":id,"beacon":self.game.car.beacon.unwrap_or(sop_core::driving::Beacon::Lights),"source_taken":self.player_vehicle.source_police_taken()})).into();
        status
    }
}

pub fn target(host:&impl native_motion::HostBodies,world:&impl Ground,tram:bool,bus:bool,taxi:bool)->Result<sop_core::police::Target,NetworkError>{
    let body=if host.game().driving{Some(host.body(host.controlled_key()).ok_or(NetworkError::Invalid("police actual controlled target"))?)}else{None};
    let me=native_police::target_body(host.game(),body.map(|b|(b.car,b.support)),world)?;
    Ok(transit_target(me, tram, bus, taxi))
}

// main.ts police.update treats both roles on a tram and bus/taxi passengers
// as riding for pursuit decay and out of reach for officer contact.
fn transit_target(mut me: sop_core::police::Target, tram: bool, bus: bool, taxi: bool) -> sop_core::police::Target {
    me.riding = tram || bus || taxi;
    me.air |= me.riding;
    me
}

#[cfg(test)]
mod transit_tests {
    use super::{transit_target,own_siren,offer_rotor,audio};
    #[test]
    fn arrest_and_search_keep_actual_fine_and_locale() {
        for cs in [false, true] {
            for paid in [None, Some(0.), Some(127.5), Some(1500.)] {
                let mut rows = Default::default();
                super::arrest_rows(&mut rows, cs, true, paid);
                assert_eq!(rows[2].is_empty(), paid.is_none());
                if cs {
                    assert_eq!(rows[0], if paid.is_some() { "ZATČENÍ" } else { "DOSTALI TĚ" });
                    assert!(rows[1].contains("příjezd"));
                }
                if let Some(value) = paid {
                    assert!(rows[2].ends_with(&sop_core::money::kc(value, cs).to_string()));
                }
                assert!(rows.iter().all(|l| l.chars().count() <= 64));
            }
            for seen in [true, false] {
                let mut line = String::new();
                super::pursuit(&mut line, cs, 3, Some(seen));
                assert_eq!(line.matches('*').count(), 3);
                assert!(line.ends_with(match (cs, seen) {
                    (true, true) => "VIDÍ", (true, false) => "HLEDÁ",
                    (false, true) => "POLICE", (false, false) => "SEARCH",
                }));
            }
        }
    }

    #[test]
    fn responder_audio_uses_player_mode_and_stable_rotor_ties() {
        use sop_core::driving::Beacon;
        for (class,want) in [(FourWheelClass::Hatch,None),
            (FourWheelClass::Ambulance,Some(audio::SirenKind::Ambulance)),
            (FourWheelClass::Fire,Some(audio::SirenKind::Fire)),
            (FourWheelClass::Police,Some(audio::SirenKind::Police))] {
            let mut car=Car::from_profile(profile(class,None).unwrap(),1.,2.,0.).unwrap();
            assert_eq!(own_siren(&car),None);
            car.beacon=Some(Beacon::Siren);
            assert_eq!(own_siren(&car),want);
            car.burnt=Some(true);
            assert_eq!(own_siren(&car),None);
        }
        let mut heard=[None;2];
        for (key,z,spin,mine) in [(1,0.,0.01,false),(2,450.,1.,false),
            (3,10.,0.5,false),(4,10.,1.,false),(5,30.,1.,true)] {
            offer_rotor(&mut heard,[8.,9.,0.],audio::RotorInput{key,x:8.,y:9.,z,vx:0.,vy:0.,spin,mine});
        }
        assert_eq!(heard.map(|v|v.map(|(d,r)|(d,r.key))),[Some((0.,5)),Some((10.,3))]);
    }
    use sop_core::{arrest::Officer, city_identity::{CityActorId, CityIds}, driving::Car,
        network::{GraphBudget, GraphLimits, NetworkError}, player::AnimationState,
        police::{FootFrame, FootScene, FootState, OtherOfficer, Target, walk_officer},
        vehicle::{FourWheelClass, profile}};
    type Point = [f64; 2];
    struct Street;
    impl FootScene for Street {
        fn blocked(&mut self, _: Point) -> Result<bool, NetworkError> { Ok(false) }
        fn clear(&mut self, _: Point, _: Point) -> Result<bool, NetworkError> { Ok(true) }
        fn body_at(&mut self, _: Point, _: f64, _: Option<CityActorId>) -> Result<bool, NetworkError> { Ok(false) }
        fn officers(&self, _: &mut dyn FnMut(OtherOfficer)) {}
        fn offscreen(&self, _: Point) -> bool { false }
    }

    #[test]
    fn officer_cannot_grip_riders_and_must_regain_hold_after_exit() {
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 2).unwrap();
        let lease = ids.allocate().unwrap();
        let car = Car::from_profile(profile(FourWheelClass::Police, None).unwrap(), 5., 0., 0.).unwrap();
        let foot = Target { point: [0.; 2], z: 0., level: 0, velocity: [0.; 2], speed: 0.,
            in_car: false, air: false, riding: false, armed:false, duty: false };
        let roof = transit_target(Target { air: true, ..foot }, false, false, false);
        assert!(roof.air && !roof.riding);
        for (tram, bus, taxi) in [(true,false,false), (false,true,false), (false,false,true)] {
            let mut actor = Officer { point: [1.2,0.], heading: 0., velocity: [0.;2], led: false,
                animation: AnimationState::default() };
            let mut state = FootState::new(0,1).unwrap();
            let mut caught = None;
            for step in 0..360 {
                let aboard = (78..240).contains(&step);
                let me = transit_target(foot, tram && aboard, bus && aboard, taxi && aboard);
                assert_eq!((me.riding,me.air),(aboard,aboard));
                if step == 78 { assert!(state.grip() > 0.); }
                let frame = FootFrame { me, goal: me.point, live: true, target_car: None,
                    own_car: &car, own_key: lease.id(), own_ride: true, height: 0.,
                    heat: 2.25, moved: 0., arresting: false };
                let result = walk_officer(&mut state, &mut actor, &budget, frame,
                    1./60., &mut Street, &mut || 0.5).unwrap();
                if aboard { assert_eq!(state.grip(),0.); }
                if let Some(tackle) = result.busted { caught = Some((step,tackle)); break; }
            }
            assert!(matches!(caught,Some((323..=324,false))), "{caught:?}");
        }
    }
}
