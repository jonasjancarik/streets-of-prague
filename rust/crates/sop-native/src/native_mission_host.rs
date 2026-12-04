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
    pub epoch: u64,
    pub ground: &'a G,
    pub graph: &'a WalkGraph,
    pub crowd: &'a mut NativeCrowd,
    pub bodies: &'a mut B,
    pub traffic: &'a NativeTraffic,
    pub motion: &'a mut NativeMotion,
    pub placement: Option<&'a dyn native_mission_fetch::PlacementQueries>,
    pub model: &'a Model,
    pub figures: &'a PreparedFigureParts,
    pub renderer: Option<&'a Renderer>,
    pub places: &'a Arc<Places>,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub busy: bool,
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

struct Cargo<'a, G, B> {
    epoch: u64,
    ground: &'a G,
    budget: &'a sop_core::network::GraphBudget,
    queries: Option<&'a dyn native_mission_fetch::PlacementQueries>,
    pictures: bool,
    fetch_enabled: bool,
    pending_wanted: Option<u8>,
    bodies: &'a B,
    traffic: &'a NativeTraffic,
    motion: &'a mut NativeMotion,
}
impl<G: Ground, B: HostBodies> CargoLookup for Cargo<'_, G, B> {
    fn wanted_ready(&self)->bool{self.bodies.mission_stars().is_some()}
    fn police_lost(&self)->Result<bool,mission::Error>{self.bodies.mission_stars().map(|s|s==0).ok_or(mission::Error::Unready("actual wanted owner"))}
    fn request_wanted(&mut self,stars:u8)->Result<(),mission::Error>{
        if !self.wanted_ready(){return Err(mission::Error::Unready("actual wanted owner"));}
        if stars!=2||self.pending_wanted.is_some(){return Err(mission::Error::Invalid("Getaway wanted commit phase"));}
        self.pending_wanted=Some(stars); Ok(())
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
            &native_mission_fetch::Actual::new(self.bodies, self.motion),
        )?;
        if let (Some(at), Some(queries)) = (fetch.preflight_spawn()?, self.queries) {
            let resources = native_mission_fetch::Placement {
                queries,
                epoch: self.epoch,
                budget: self.budget,
                ids: self.traffic.police_ids(),
                pictures: self.pictures,
            };
            if let Some(found) = native_mission_fetch::place_car(
                at,
                if plan.family() == mission::Family::Wreck { FourWheelClass::Suv } else { FourWheelClass::Sedan },
                None,
                self.ground,
                self.bodies,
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
            .or_else(|| match key {
                Key::City(id) => self
                    .traffic
                    .vehicle(id)
                    .or_else(|| self.motion.vehicle(id))
                    .map(|v| &v.car),
                Key::Foreground => None,
            })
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
    frame: Frame<'_, G, B>,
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
    let game = frame.bodies.game();
    let air=frame.bodies.player_air();
    if air.is_some_and(|(key,p)|u64::from(key.epoch())!=frame.epoch||!p.into_iter().all(f64::is_finite)||game.driving||game.boarding.active()){return Err(Error::Mission(mission::Error::Invalid("foreign actual aircraft mission context")));}
    let foot = navigation.map(|n| runtime::Foot {
        navigation: n.navigation,
        coverage: n.coverage,
        game,
    });
    let me = if let Some((_,point))=air{point}else if game.driving {
        [game.car.x, game.car.y]
    } else {
        [game.walker.x, game.walker.y]
    };
    let car = game.driving.then_some(ActualCar {
        key: frame.bodies.controlled_key(),
        car: &game.car,
    });
    let vehicle = game
        .driving
        .then(|| game.car.four_wheel())
        .flatten()
        .and_then(|c|match c.class{
            FourWheelClass::Taxi=>Some(mission::Vehicle::Taxi),
            FourWheelClass::Ambulance if sop_core::traffic::CityVehicle::supported_ambulance_body(&game.car)&&matches!(frame.bodies.controlled_key(),Key::City(_))=>Some(mission::Vehicle::Ambulance),
            FourWheelClass::Fire=>Some(mission::Vehicle::Fire),
            _=>None,
        });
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
    let busy = frame.busy || runtime.dialog_active() || air.is_some();
    let mut pictures = Pictures {
        renderer: frame.renderer,
        model: frame.model,
        figures: frame.figures,
    };
    let mut cargo = Cargo {
        epoch: frame.epoch,
        ground: frame.ground,
        budget: frame.graph.budget(),
        queries: frame.placement,
        pictures: frame.renderer.is_some_and(|r| {
            r.near_city_cars_ready() && r.formed_sedan_ready() && r.formed_coupe_ready()
        }),
        fetch_enabled: existing_fetch,
        pending_wanted: None,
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
        busy,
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
    if let Some(stars)=cargo.pending_wanted { frame.bodies.mission_wanted(stars).map_err(|_|Error::Mission(mission::Error::Invalid("actual Getaway wanted commit")))?; }
    observe(runtime, progress)?;
    result.map_err(Error::Mission)
}
