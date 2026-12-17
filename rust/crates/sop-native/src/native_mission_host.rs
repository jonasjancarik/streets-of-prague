//! Application wiring over genuine existing owners. No independent actor map,
//! clock, RNG, movement, boarding or money implementation lives here.
use crate::{
    native_crowd::NativeCrowd,
    native_mission_fetch,
    native_mission_passenger::ActualCar,
    native_mission_progress,
    native_mission_ready::Pictures,
    native_mission_runtime::{self as runtime, CargoLookup, NativeMissionRuntime},
    native_motion::{HostBodies, Key, NativeMotion},
    native_traffic::NativeTraffic,
};
use sop_core::{
    crowd::Wardrobe,
    money::Wallet,
    network::WalkGraph,
    play::Ground,
    taxi_mission::{self as mission, Places},
    vehicle::FourWheelClass,
};
use sop_render::Renderer;
use sop_world::models::{Model, figure_parts::PreparedFigureParts};
use std::{fmt, sync::Arc};

// main.ts MissionWorld.busy and onFootForHandoff intentionally differ.
// Snapshot before borrowing the host bodies for either city callback.
#[derive(Clone, Copy, Default)]
pub(crate) struct Access {
    pub other_busy: bool,
    pub taxi_waiting: bool,
    pub tram_driver: bool,
    pub frozen: f64,
    pub wasted: f64,
    pub tram_passenger: bool,
    pub bus: bool,
    pub ferry: bool,
    pub deciding: bool,
}
impl Access {
    pub fn busy(self, body_busy: bool) -> bool {
        self.shared_block(body_busy) || self.taxi_waiting || self.frozen > 0.
    }
    fn shared_block(self, body_busy: bool) -> bool {
        body_busy || self.other_busy || self.tram_passenger || self.wasted > 0.
    }
    pub fn handoff_blocked(self, body_busy: bool) -> bool {
        self.shared_block(body_busy) || self.tram_driver || self.bus || self.ferry || self.deciding
    }
}

#[cfg(test)]
#[test]
fn offer_time_and_pedestrian_access_differ_on_transit_and_recovery() {
    for bits in 0..1024 {
        let has = |mask| bits & mask != 0;
        let access = Access {
            bus: has(1), ferry: has(2), deciding: has(4), tram_passenger: has(8),
            frozen: if has(16) {0.3} else {0.},
            wasted: if has(32) {3.} else {0.},
            other_busy: has(64), taxi_waiting: has(256), tram_driver: has(512),
        };
        let busy = access.busy(has(128));
        assert_eq!(busy, bits & 504 != 0);
        assert_eq!(access.handoff_blocked(has(128)), bits & !(16 | 256) != 0);
    }
}

pub enum Action {
    Update(f64),
    Key(mission::Key),
    Stop,
    Interrupted(bool),
}
#[derive(Clone, Copy)]
pub struct FootNavigation<'a> {
    pub navigation: &'a crate::navigation::Navigation,
    pub coverage: &'a sop_world::streaming::Coverage,
}
enum Request<'a> {
    Run(Action, &'a mut Wallet),
    Exchange,
}
pub struct Frame<'a, G, B> {
    pub(crate) parked: Option<&'a mut crate::native_parking_registry::Registry>,
    pub(crate) retired_parked:Option<&'a crate::native_fire_sources::Sources>,
    pub tram:Option<sop_core::tram_mission::Observation<'a>>,
    pub epoch: u64,
    pub ground: &'a G,
    pub graph: &'a WalkGraph,
    pub crowd: &'a mut NativeCrowd,
    pub bodies: &'a mut B,
    pub traffic: &'a mut NativeTraffic,
    pub motion: &'a mut NativeMotion,
    pub fire:Option<&'a mut dyn crate::native_mission_fire::FireJobs>,
    pub retired: &'a [sop_core::traffic::CityVehicle],
    pub placement: Option<&'a dyn native_mission_fetch::PlacementQueries>,
    pub model: &'a Model,
    pub figures: &'a PreparedFigureParts,
    pub renderer: Option<&'a Renderer>,
    pub places: &'a Arc<Places>,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub busy: bool,
    pub handoff_blocked: bool,
    pub allowed: bool,
}
#[derive(Debug)]
pub enum Error {
    Mission(mission::Error),
    Progress(native_mission_progress::Error),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mission(e) => write!(f, "mission host: {e}"),
            Self::Progress(e) => write!(f, "mission progress: {e}"),
        }
    }
}
impl std::error::Error for Error {}

struct Cargo<'a,'j, G, B> {
    offer_busy: bool,
    parked: Option<&'a crate::native_parking_registry::Registry>,
    retired_parked:Option<&'a crate::native_fire_sources::Sources>,
    tram:Option<sop_core::tram_mission::Observation<'a>>,
    epoch: u64,
    ground: &'a G,
    budget: &'a sop_core::network::GraphBudget,
    queries: Option<&'a dyn native_mission_fetch::PlacementQueries>,
    pictures: bool,
    fetch_enabled: bool,
    pending_wanted: Option<u8>,
    fire:Option<&'j mut dyn crate::native_mission_fire::FireJobs>,
    retired: &'a [sop_core::traffic::CityVehicle],
    pending_ignition:Option<crate::native_mission_fire::Ignition>,
    pending_cleanup:Option<Key>,
    bodies: &'a B,
    traffic: &'a NativeTraffic,
    motion: &'a mut NativeMotion,
}
impl<G: Ground, B: HostBodies> CargoLookup for Cargo<'_,'_, G, B> {
    fn offer_busy(&self) -> Option<bool> { Some(self.offer_busy) }
    fn tram(&self)->Option<sop_core::tram_mission::Observation<'_>>{self.tram}
    fn wanted_ready(&self)->bool{self.bodies.mission_stars().is_some()}
    fn police_lost(&self)->Result<bool,mission::Error>{self.bodies.mission_stars().map(|s|s==0).ok_or(mission::Error::Unready("actual wanted owner"))}
    fn request_wanted(&mut self,stars:u8)->Result<(),mission::Error>{
        if !self.wanted_ready(){return Err(mission::Error::Unready("actual wanted owner"));}
        if stars!=2||self.pending_wanted.is_some(){return Err(mission::Error::Invalid("Getaway wanted commit phase"));}
        self.pending_wanted=Some(stars); Ok(())
    }
    fn fire_ready(&self)->bool{self.fire.as_ref().is_some_and(|f|f.ready(self.epoch).is_ok())&&self.fetch_enabled&&self.pictures}
    fn fire_tick(&mut self,fire:&mut crate::native_mission_fire::NativeMissionFire,run:u64,plan:&mission::Plan,me:[f64;2],random:&mut dyn FnMut()->f64)->Result<mission::FireOutcome,mission::Error>{
        use native_mission_fetch::Cars;
        if plan.family()!=mission::Family::Fire||!self.fire_ready(){return Err(mission::Error::Unready("actual Fire call provider"));}
        let jobs=self.fire.as_deref_mut().ok_or(mission::Error::Unready("actual Fire effects"))?;jobs.prepare_source_union(self.traffic.police_ids())?;fire.bind(run)?;
        if fire.mark.is_none(){
            let at=[plan.from().x,plan.from().y];fire.at=Some(at);
            if (me[0]-at[0]).hypot(me[1]-at[1])>170.{return Ok(mission::FireOutcome::Pending);}
            if !self.ground.ready(at[0],at[1])||self.ground.grid_at(at[0],at[1])==255{fire.hold=Some("loading");return Ok(mission::FireOutcome::Pending);}
            let actual=native_mission_fetch::Actual::new(self.bodies,self.motion).with_traffic(self.traffic).with_source_union(self.traffic.police_ids(),self.epoch,self.parked)?;
            let found=actual.existing_fire(me,at,&mut|key|jobs.contains(key))?;
            let (found,made)=if let Some(found)=found{(Some(found),false)}else{
                let Some(queries)=self.queries else{fire.hold=Some("spawn_posts_unavailable");return Ok(mission::FireOutcome::Pending);};
                // Capacity/effects are authenticated before any constructor/RNG.
                jobs.spawn_ready(self.epoch)?;
                let bounds=sop_core::mission_car::bounds(at)?;
                if !self.ground.placement_region_ready(bounds)||!queries.region(self.epoch,bounds)?{fire.hold=Some("placement_loading");return Ok(mission::FireOutcome::Pending);}
                let found=native_mission_fetch::place_car_with_parked(at,FourWheelClass::Hatch,None,self.ground,self.bodies,self.parked,self.motion,native_mission_fetch::Placement{queries,epoch:self.epoch,budget:self.budget,ids:self.traffic.police_ids(),pictures:self.pictures},random)?;
                (found,true)
            };
            let Some(found)=found else{return Ok(if (me[0]-at[0]).hypot(me[1]-at[1])<25.{mission::FireOutcome::Done}else{fire.hold=Some("spawn_posts_unavailable");mission::FireOutcome::Pending});};
            let (car,support)=actual_fire_body_retired(self.bodies,self.motion,self.traffic,found.key,jobs,self.retired_parked,self.parked).ok_or(mission::Error::Unready("actual Fire selected body"))?;
            jobs.preflight(self.epoch,found.key,car,support)?;
            if self.pending_ignition.is_some(){return Err(mission::Error::Invalid("duplicate Fire ignition callback"));}
            self.pending_ignition=Some(crate::native_mission_fire::Ignition::new(found.key,car));
            fire.mark=Some(found.key);fire.made=made;fire.at=Some(found.at);
            return Ok(mission::FireOutcome::Arrived);
        }
        let key=fire.mark.expect("actual Fire mark");
        let (car,support)=actual_fire_body_retired(self.bodies,self.motion,self.traffic,key,jobs,self.retired_parked,self.parked).ok_or(mission::Error::Unready("actual marked Fire body"))?;
        fire.at=Some([car.x,car.y]);
        if car.burnt==Some(true){return Ok(mission::FireOutcome::Failed(mission::Failure::FireExploded));}
        if car.damage<sop_core::fire::BURNING{return Ok(mission::FireOutcome::Done);}
        if !jobs.contains(key){jobs.preflight(self.epoch,key,car,support)?;let mut proof=crate::native_mission_fire::Ignition::new(key,car);proof.raise=false;self.pending_ignition=Some(proof);}
        Ok(mission::FireOutcome::Pending)
    }
    fn fire_end(&mut self,fire:&mut crate::native_mission_fire::NativeMissionFire,run:u64)->Result<(),mission::Error>{
        if fire.run.is_some_and(|r|r!=run){return Err(mission::Error::Invalid("foreign Fire cleanup run"));}
        if let Some(key)=fire.mark&&fire.made{
            let jobs=self.fire.as_deref_mut().ok_or(mission::Error::Unready("actual Fire cleanup effects"))?;
            let (car,_)=actual_fire_body_retired(self.bodies,self.motion,self.traffic,key,jobs,self.retired_parked,self.parked).ok_or(mission::Error::Unready("actual Fire cleanup body"))?;
            if car.burnt!=Some(true)&&jobs.offscreen([car.x,car.y]){jobs.preflight_remove(self.epoch,key,self.motion,self.traffic)?;self.pending_cleanup=Some(key);}
        }
        fire.reset();Ok(())
    }
    fn fetch_ready(&self) -> bool {
        self.fetch_enabled
    }
    fn fetch_tick(
        &mut self,
        fetch: &mut native_mission_fetch::NativeMissionFetch,
        run: u64,
        step: mission::FetchStep,
        plan: &mission::Plan,
        me: [f64; 2],
        random: &mut dyn FnMut() -> f64,
    ) -> Result<mission::FetchOutcome<Key>, mission::Error> {
        let result = fetch.tick(
            run,
            step,
            plan,
            me,
            self.ground,
            &native_mission_fetch::Actual::new(self.bodies, self.motion).with_traffic(self.traffic).with_source_union(self.traffic.police_ids(),self.epoch,self.parked)?.with_parked_retained(self.retired_parked).with_retained_provider(self.fire.as_deref()).with_retired(self.fire.as_ref().map_or(self.retired,|f|f.retired_cars())),
        )?;
        if let (Some(at), Some(queries)) = (fetch.preflight_spawn()?, self.queries) {
            let resources = native_mission_fetch::Placement {
                queries,
                epoch: self.epoch,
                budget: self.budget,
                ids: self.traffic.police_ids(),
                pictures: self.pictures,
            };
            if let Some(found) = native_mission_fetch::place_car_with_parked(
                at,
                if plan.family() == mission::Family::Wreck { FourWheelClass::Suv } else { FourWheelClass::Sedan },
                None,
                self.ground,
                self.bodies,
                self.parked,
                self.motion,
                resources,
                random,
            )? {
                fetch.accept_spawn(found)?;
            }
        }
        Ok(result)
    }
    fn burnt(&mut self, key: Key) -> Result<bool, mission::Error> {
        let car = self
            .bodies
            .body(key)
            .map(|body| body.car)
            .or_else(||self.bodies.source_storage(key).map(|b|b.0))
            .or_else(|| match key {
                Key::City(id) => self
                    .traffic
                    .vehicle(id)
                    .or_else(|| self.motion.vehicle(id))
                    .or_else(||self.fire.as_ref().map_or(self.retired,|f|f.retired_cars()).iter().find(|v|v.id()==id))
                    .map(|v| &v.car),
                Key::Foreground => None,
            })
            .or_else(||match key{Key::City(id)=>self.parked.and_then(|p|p.mission_body(id)).map(|b|b.car),Key::Foreground=>None})
            .or_else(||self.fire.as_ref().and_then(|f|f.retained_body(key)).map(|b|b.0)).or_else(||match key{Key::City(id)=>self.retired_parked.and_then(|s|s.retained_body(id)).map(|b|b.0),_=>None})
            .ok_or(mission::Error::Unready("actual mission cargo body"))?;
        Ok(car.burnt.unwrap_or(false))
    }
}

/// Always project/ack a produced receipt, even if a Source callback failed after
/// making real changes. A true preflight refusal produces nothing to acknowledge.
pub fn observe(
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
) -> Result<(), Error> {
    if let Some(receipt) = runtime.receipt() {
        progress.observe(&receipt).map_err(Error::Progress)?;
        let scope = receipt.scope().clone();
        let sequence = receipt.sequence();
        runtime
            .acknowledge(&scope, sequence)
            .map_err(Error::Mission)?;
    }
    Ok(())
}

/// Ordinary body/presentation reset, NOT a saved-progress import. Call source
/// Stop through run()/observe first, while all original actor owners exist.
/// Both leaves are preflighted before mutation; no wallet/event is replayed.
#[allow(
    dead_code,
    reason = "Application reset call sites are wired by the integration owner"
)]
pub fn rebind_after_stop(
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    epoch: u64,
    next_epoch: u64,
) -> Result<(), Error> {
    runtime
        .preflight_rebind_after_stop(epoch, next_epoch)
        .map_err(Error::Mission)?;
    let prepared = progress.prepare_rebind(runtime).map_err(Error::Progress)?;
    let scope = runtime
        .rebind_after_stop(epoch, next_epoch)
        .map_err(Error::Mission)?;
    prepared.commit(scope);
    Ok(())
}

pub fn run<G: Ground, B: HostBodies>(
    action: Action,
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    frame: Frame<'_, G, B>,
    wallet: &mut Wallet,
) -> Result<bool, Error> {
    run_impl(
        Request::Run(action, wallet),
        runtime,
        progress,
        frame,
        None,
        None,
        None,
        false,
    )
}
#[derive(Clone, Copy)]
pub struct TourResources<'a> {
    pub sights: Option<&'a Arc<Places>>,
    pub navigation: FootNavigation<'a>,
}
pub struct CourierResources<'a> {
    pub carried: &'a mut sop_core::driving::cycle::bags::Carried,
    pub ready: &'a mut dyn runtime::CarryReady,
    pub mode: runtime::CourierMode,
}
pub fn run_with_courier<G: Ground, B: HostBodies>(
    action: Action,
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    frame: Frame<'_, G, B>,
    wallet: &mut Wallet,
    resources: CourierResources<'_>,
) -> Result<bool, Error> {
    let mut courier = runtime::Courier {
        carried: resources.carried,
        ready: resources.ready,
        mode: resources.mode,
        pubs_standing: progress.standing().of(crate::saves::mission::Faction::Pubs),
    };
    run_impl(
        Request::Run(action, wallet),
        runtime,
        progress,
        frame,
        Some(&mut courier),
        None,
        None,
        false,
    )
}
pub fn run_with_foot_courier<G: Ground, B: HostBodies>(
    action: Action,
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    frame: Frame<'_, G, B>,
    wallet: &mut Wallet,
    resources: CourierResources<'_>,
    navigation: FootNavigation<'_>,
) -> Result<bool, Error> {
    let mut courier = runtime::Courier {
        carried: resources.carried,
        ready: resources.ready,
        mode: resources.mode,
        pubs_standing: progress.standing().of(crate::saves::mission::Faction::Pubs),
    };
    run_impl(
        Request::Run(action, wallet),
        runtime,
        progress,
        frame,
        Some(&mut courier),
        Some(navigation),
        None,
        false,
    )
}
pub fn run_with_activities<G: Ground, B: HostBodies>(
    action: Action,
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    frame: Frame<'_, G, B>,
    wallet: &mut Wallet,
    resources: CourierResources<'_>,
    tour: TourResources<'_>,
) -> Result<bool, Error> {
    let mut courier = runtime::Courier {
        carried: resources.carried,
        ready: resources.ready,
        mode: resources.mode,
        pubs_standing: progress.standing().of(crate::saves::mission::Faction::Pubs),
    };
    run_impl(
        Request::Run(action, wallet),
        runtime,
        progress,
        frame,
        Some(&mut courier),
        Some(tour.navigation),
        tour.sights.map(|sights| runtime::TourResources { sights }),
        false,
    )
}
/// Same established Source activity owners plus genuine borrowed loose-car lookup.
/// Legacy wrappers do not open Fetch; this does not create or move a car.
pub fn run_with_work<G: Ground, B: HostBodies>(
    action: Action,
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    frame: Frame<'_, G, B>,
    wallet: &mut Wallet,
    resources: CourierResources<'_>,
    tour: TourResources<'_>,
) -> Result<bool, Error> {
    let mut courier = runtime::Courier {
        carried: resources.carried,
        ready: resources.ready,
        mode: resources.mode,
        pubs_standing: progress.standing().of(crate::saves::mission::Faction::Pubs),
    };
    run_impl(
        Request::Run(action, wallet),
        runtime,
        progress,
        frame,
        Some(&mut courier),
        Some(tour.navigation),
        tour.sights.map(|sights| runtime::TourResources { sights }),
        true,
    )
}
pub fn exchange_with_courier<G: Ground, B: HostBodies>(
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    frame: Frame<'_, G, B>,
    resources: CourierResources<'_>,
    navigation: FootNavigation<'_>,
) -> Result<bool, Error> {
    let mut courier = runtime::Courier {
        carried: resources.carried,
        ready: resources.ready,
        mode: resources.mode,
        pubs_standing: progress.standing().of(crate::saves::mission::Faction::Pubs),
    };
    run_impl(
        Request::Exchange,
        runtime,
        progress,
        frame,
        Some(&mut courier),
        Some(navigation),
        None,
        false,
    )
}
#[allow(clippy::too_many_arguments)] // shared actual frame/resources; legacy wrappers remain unchanged
fn run_impl<G: Ground, B: HostBodies>(
    request: Request<'_>,
    runtime: &mut NativeMissionRuntime,
    progress: &mut native_mission_progress::State,
    mut frame: Frame<'_, G, B>,
    courier: Option<&mut runtime::Courier<'_>>,
    navigation: Option<FootNavigation<'_>>,
    tour: Option<runtime::TourResources<'_>>,
    existing_fetch: bool,
) -> Result<bool, Error> {
    if navigation.is_some_and(|n| !std::ptr::eq(frame.graph, &n.navigation.walk)) {
        return Err(Error::Mission(mission::Error::Invalid(
            "foreign foot navigation graph",
        )));
    }
    let fetch_cars = existing_fetch.then_some(());
    let(result,wanted,ignition,cleanup,mut jobs)={
    let game = frame.bodies.game();
    let air=frame.bodies.player_air();
    if let Some(tram)=frame.tram{tram.validate().map_err(Error::Mission)?;if tram.epoch!=frame.epoch||air.is_some()||game.driving||game.boarding.active(){return Err(Error::Mission(mission::Error::Invalid("foreign actual tram mission context")));}}
    if air.is_some_and(|(key,p)|u64::from(key.epoch())!=frame.epoch||!p.into_iter().all(f64::is_finite)||game.driving||game.boarding.active()){return Err(Error::Mission(mission::Error::Invalid("foreign actual aircraft mission context")));}
    let foot = navigation.map(|n| runtime::Foot {
        navigation: n.navigation,
        coverage: n.coverage,
        game,
    });
    let me = if let Some(tram)=frame.tram{tram.point}else if let Some((_,point))=air{point}else if game.driving {
        [game.car.x, game.car.y]
    } else {
        [game.walker.x, game.walker.y]
    };
    let car = game.driving.then_some(ActualCar {
        key: frame.bodies.controlled_key(),
        car: &game.car,
    });
    let vehicle = frame.tram.map(|_|mission::Vehicle::Tram).or_else(||game
        .driving
        .then(|| game.car.four_wheel())
        .flatten()
        .and_then(|c|match c.class{
            FourWheelClass::Taxi=>Some(mission::Vehicle::Taxi),
            FourWheelClass::Ambulance if sop_core::traffic::CityVehicle::supported_ambulance_body(&game.car)&&matches!(frame.bodies.controlled_key(),Key::City(_))=>Some(mission::Vehicle::Ambulance),
            FourWheelClass::Fire if sop_core::traffic::CityVehicle::supported_fire_body(&game.car)&&matches!(frame.bodies.controlled_key(),Key::City(_))=>Some(mission::Vehicle::Fire),
            _=>None,
        }));
    let protected_ejections = if frame.traffic.initialized()
        && frame.traffic.fault().is_none()
        && frame.motion.fatal().is_none()
    {
        frame
            .traffic
            .mounted_riders()
            .checked_add(frame.motion.mounted_riders())
            .ok_or(mission::Error::Limit("actual mounted NPC obligations"))
    } else {
        Err(mission::Error::Unready("actual mounted NPC owners"))
    };
    let unavailable = runtime.dialog_active() || air.is_some();
    let busy = frame.busy || unavailable;
    runtime.set_free_job_context(
        (frame.bodies.mission_stars() == Some(0) && courier.is_some()).then(|| progress.first_job())
    );
    let mut pictures = Pictures {
        renderer: frame.renderer,
        model: frame.model,
        figures: frame.figures,
    };
    let mut cargo = Cargo {
        offer_busy: busy,
        parked:frame.parked.as_deref(),retired_parked:frame.retired_parked,
        tram:frame.tram,
        epoch: frame.epoch,
        ground: frame.ground,
        budget: frame.graph.budget(),
        queries: frame.placement,
        pictures: frame.renderer.is_some_and(|r| {
            r.near_city_cars_ready() && r.formed_sedan_ready() && r.formed_coupe_ready()
        }),
        fetch_enabled: existing_fetch,
        pending_wanted: None,
        fire:frame.fire, retired:frame.retired, pending_ignition:None,pending_cleanup:None,
        bodies: frame.bodies,
        traffic: frame.traffic,
        motion: frame.motion,
    };
    let mut context = runtime::Context {
        epoch: frame.epoch,
        ground: frame.ground,
        graph: frame.graph,
        crowd: frame.crowd,
        me,
        car,
        vehicle,
        busy: unavailable || frame.handoff_blocked,
        allowed: frame.allowed,
        wardrobe: frame.wardrobe,
        random: frame.random,
        render: &mut pictures,
        protected_ejections,
        places: frame.places,
        cargo: &mut cargo,
    };
    let result = match request {
        Request::Exchange => match (courier, foot) {
            (Some(c), Some(f)) => runtime.exchange_with_courier(&mut context, c, f),
            _ => Err(mission::Error::Unready("actual foot exchange resources")),
        },
        Request::Run(action, wallet) => match (action, courier, foot, tour, fetch_cars) {
            (Action::Update(dt), Some(c), Some(f), t, Some(())) => runtime
                .update_with_owned_work(dt, &mut context, wallet, c, f, t)
                .map(|()| false),
            (Action::Key(key), Some(c), Some(f), t, Some(())) => {
                runtime.key_with_owned_work(key, &mut context, c, f, t)
            }
            (Action::Stop, Some(c), Some(f), t, Some(())) => runtime
                .stop_with_owned_work(&mut context, c, f, t)
                .map(|()| false),
            (Action::Interrupted(wasted), Some(c), Some(f), t, Some(())) => runtime
                .interrupted_with_owned_work(&mut context, wasted, c, f, t)
                .map(|()| false),
            (Action::Update(dt), Some(c), Some(f), Some(t), _) => runtime
                .update_with_activities(dt, &mut context, wallet, c, f, t)
                .map(|()| false),
            (Action::Key(key), Some(c), Some(f), Some(t), _) => {
                runtime.key_with_activities(key, &mut context, c, f, t)
            }
            (Action::Stop, Some(c), Some(f), Some(t), _) => runtime
                .stop_with_activities(&mut context, c, f, t)
                .map(|()| false),
            (Action::Interrupted(wasted), Some(c), Some(f), Some(t), _) => runtime
                .interrupted_with_activities(&mut context, wasted, c, f, t)
                .map(|()| false),
            (Action::Update(dt), Some(c), Some(f), _, _) => runtime
                .update_with_foot_courier(dt, &mut context, wallet, c, f)
                .map(|()| false),
            (Action::Key(key), Some(c), Some(f), _, _) => {
                runtime.key_with_foot_courier(key, &mut context, c, f)
            }
            (Action::Stop, Some(c), Some(f), _, _) => runtime
                .stop_with_foot_courier(&mut context, c, f)
                .map(|()| false),
            (Action::Interrupted(wasted), Some(c), Some(f), _, _) => runtime
                .interrupted_with_foot_courier(&mut context, wasted, c, f)
                .map(|()| false),
            (Action::Update(dt), Some(c), None, _, _) => runtime
                .update_with_courier(dt, &mut context, wallet, c)
                .map(|()| false),
            (Action::Key(key), Some(c), None, _, _) => {
                runtime.key_with_courier(key, &mut context, c)
            }
            (Action::Stop, Some(c), None, _, _) => {
                runtime.stop_with_courier(&mut context, c).map(|()| false)
            }
            (Action::Interrupted(wasted), Some(c), None, _, _) => runtime
                .interrupted_with_courier(&mut context, wasted, c)
                .map(|()| false),
            (Action::Update(dt), None, _, _, _) => {
                runtime.update(dt, &mut context, wallet).map(|()| false)
            }
            (Action::Key(key), None, _, _, _) => runtime.key(key, &mut context),
            (Action::Stop, None, _, _, _) => runtime.stop(&mut context).map(|()| false),
            (Action::Interrupted(wasted), None, _, _, _) => {
                runtime.interrupted(&mut context, wasted).map(|()| false)
            }
        },
    };
    // Commit the authenticated begin() effect after the immutable actual-car
    // frame borrow ends, still before this host returns to body contacts.
    let wanted=cargo.pending_wanted;
    let ignition=cargo.pending_ignition.take();let cleanup=cargo.pending_cleanup.take();let jobs=cargo.fire.take();
    (result,wanted,ignition,cleanup,jobs)
    };
    // All immutable car borrows have ended before effects on the SAME owner.
    if let Some(stars)=wanted {frame.bodies.mission_wanted(stars).map_err(|_|Error::Mission(mission::Error::Invalid("actual Getaway wanted commit")))?;}
    if let Some(proof)=ignition{
        let jobs=jobs.as_deref_mut().ok_or(Error::Mission(mission::Error::Unready("actual Fire ignition owner")))?;
        commit_ignition(frame.epoch,frame.bodies,frame.motion,Some(frame.traffic),frame.parked.as_deref_mut(),jobs,proof)?;
    }
    if let Some(key)=cleanup{jobs.ok_or(Error::Mission(mission::Error::Unready("actual Fire cleanup owner")))?.remove(frame.epoch,key,frame.motion,frame.traffic).map_err(Error::Mission)?;}
    observe(runtime, progress)?;
    result.map_err(Error::Mission)
}

fn actual_fire_body_retired<'a>(bodies:&'a impl HostBodies,motion:&'a NativeMotion,traffic:&'a NativeTraffic,key:Key,jobs:&'a dyn crate::native_mission_fire::FireJobs,retired:Option<&'a crate::native_fire_sources::Sources>,parked:Option<&'a crate::native_parking_registry::Registry>)->Option<(&'a sop_core::driving::Car,&'a sop_core::support::Support)>{actual_fire_body(bodies,motion,key).or_else(||match key{Key::City(id)=>traffic.vehicle(id).map(|v|(&v.car,&v.support)).or_else(||jobs.retained_body(key).or_else(||retired.and_then(|s|s.retained_body(id)))),Key::Foreground=>None}).or_else(||match key{Key::City(id)=>parked.and_then(|p|p.mission_body(id)).map(|b|(b.car,b.support)),Key::Foreground=>None})}

fn actual_fire_body<'a>(bodies:&'a impl HostBodies,motion:&'a NativeMotion,key:Key)->Option<(&'a sop_core::driving::Car,&'a sop_core::support::Support)>{bodies.body(key).map(|b|(b.car,b.support)).or_else(||bodies.source_storage(key)).or_else(||match key{Key::City(id)=>motion.vehicle(id).map(|v|(&v.car,&v.support)),Key::Foreground=>None})}

fn commit_ignition(epoch:u64,bodies:&mut impl HostBodies,motion:&mut NativeMotion,mut traffic:Option<&mut NativeTraffic>,parked:Option<&mut crate::native_parking_registry::Registry>,jobs:&mut dyn crate::native_mission_fire::FireJobs,proof:crate::native_mission_fire::Ignition)->Result<(),Error>{
        if jobs.ignite_retired(epoch,&proof).map_err(Error::Mission)?{return Ok(());}
        let (_,support)=actual_fire_body(bodies,motion,proof.key).or_else(||match proof.key{Key::City(id)=>traffic.as_deref().and_then(|t|t.vehicle(id)).map(|v|(&v.car,&v.support)),Key::Foreground=>None}).or_else(||match proof.key{Key::City(id)=>parked.as_deref().and_then(|p|p.mission_body(id)).map(|b|(b.car,b.support)),Key::Foreground=>None}).ok_or(Error::Mission(mission::Error::Unready("actual Fire ignition body")))?;let support=support.clone();
        let car=if bodies.body(proof.key).is_some(){bodies.car_mut(proof.key)}else{match proof.key{Key::City(id)=>if let Some(v)=motion.vehicle_mut(id){Some(&mut v.car)}else if let Some(v)=traffic.as_mut().and_then(|t|t.vehicle_mut(id)){Some(&mut v.car)}else{parked.and_then(|p|p.mission_car_mut(id))},Key::Foreground=>bodies.source_storage_car_mut(proof.key)}}.ok_or(Error::Mission(mission::Error::Unready("actual Fire mutable target")))?;
        proof.validate(car).map_err(Error::Mission)?;jobs.preflight(epoch,proof.key,car,&support).map_err(Error::Mission)?;
        if proof.raise{car.damage=car.damage.max(95.);}jobs.check(epoch,proof.key,car,&support).map_err(Error::Mission)?;
Ok(())
}
#[cfg(test)]
#[path="native_mission_fire_tests.rs"]
mod fire_tests;
