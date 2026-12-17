//! Source main.ts wasted/comeRound coordinator. The host owns actor transitions,
//! effects and teleport readiness. Missing active dependencies fail admission.
use sop_core::{
    clock::Clock,
    health::{Health, damage_allowed},
};
use sop_world::MapIndex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecoveryState {
    pub frozen: f64,
    pub wasted_t: f64,
}
impl Default for RecoveryState {
    fn default() -> Self {
        Self {
            frozen: 0.0,
            wasted_t: 0.0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dependency {
    Mission,
    Funicular,
    Ferry,
    Bus,
    Boat,
    Helicopter,
    CarExit,
    Inspector,
    Police,
    Arrest,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Capabilities {
    pub mission: bool,
    pub funicular: bool,
    pub ferry: bool,
    pub bus: bool,
    pub boat: bool,
    pub helicopter: bool,
    pub car_exit: bool,
    pub inspector: bool,
    pub police: bool,
    pub arrest: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelicopterTransfer {
    pub east: f64,
    pub north: f64,
    pub level: Option<i32>,
    pub height: f64,
}
/// Explicit live activity, not inferred/defaulted. Absence must be qualified by
/// the owner; an inactive effect can then be acknowledged as genuinely absent.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub mission: bool,
    pub funicular: bool,
    pub ferry: bool,
    pub bus: bool,
    pub boat: bool,
    pub helicopter: Option<HelicopterTransfer>,
    pub car: bool,
    pub inspector: bool,
    pub police: bool,
    pub arrest: bool,
}
impl Context {
    pub fn qualify(self, c: Capabilities) -> Result<(), Dependency> {
        for (active, ready, dep) in [
            (self.mission, c.mission, Dependency::Mission),
            (self.funicular, c.funicular, Dependency::Funicular),
            (self.ferry, c.ferry, Dependency::Ferry),
            (self.bus, c.bus, Dependency::Bus),
            (self.boat, c.boat, Dependency::Boat),
            (
                self.helicopter.is_some(),
                c.helicopter,
                Dependency::Helicopter,
            ),
            (self.car, c.car_exit, Dependency::CarExit),
            (self.inspector, c.inspector, Dependency::Inspector),
            (self.police, c.police, Dependency::Police),
            (self.arrest, c.arrest, Dependency::Arrest),
        ] {
            if active && !ready {
                return Err(dep);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    MissionWasted { active: bool },
    LeaveFunicular,
    LeavePid,
    LeaveFerry,
    LeaveBus,
    ClearBoat { active: bool },
    HelicopterToWalker(HelicopterTransfer),
    ClearHelicopter,
    SyncWalker,
    ExitCar,
    ShowWalker,
    Knock { east: f64, north: f64 },
    Down(f64),
    ResetInspector { active: bool },
    ClearInspectorOwed,
    PoliceForgive { live: bool },
    IncrementWasted,
    TelemetryKilled,
    ShowWastedBanner,
    PlayIdle,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeleportOutcome {
    Pending,
    Completed,
    Failed,
}
pub trait RecoveryEffects {
    type Error;
    /// Same owned stream can be consumed by emit handlers, preserving source RNG
    /// order after mission/transport/exit effects and before knock/recovery.
    fn random(&mut self) -> f64;
    fn emit(&mut self, action: Action, state: RecoveryState) -> Result<(), Self::Error>;
    /// Source assigns the returned promise without awaiting it. Failed completion
    /// does not rewind reset Health/Clock; synchronous errors still abort here.
    fn teleport(
        &mut self,
        target: HospitalTarget,
        state: RecoveryState,
    ) -> Result<TeleportOutcome, Self::Error>;
}
#[derive(Debug)]
pub enum RecoveryError<E> {
    Unsupported(Dependency),
    Geography(String),
    Effect(E),
}
impl<E: std::fmt::Display> std::fmt::Display for RecoveryError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(dep) => write!(f, "recovery needs qualified {dep:?} handler"),
            Self::Geography(e) => write!(f, "recovery geography: {e}"),
            Self::Effect(e) => write!(f, "recovery effect: {e}"),
        }
    }
}
impl<E: std::fmt::Display + std::fmt::Debug + 'static> std::error::Error for RecoveryError<E> {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageOutcome {
    Ignored,
    Hurt,
    Wasted,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TickOutcome {
    None,
    Recovered {
        hospital: Option<HospitalTarget>,
        game_seconds: f64,
        teleport: Option<TeleportOutcome>,
    },
}

impl RecoveryState {
    pub fn hurt<E: RecoveryEffects>(
        &mut self,
        health: &mut Health,
        points: f64,
        unhurt: bool,
        context: Context,
        capabilities: Capabilities,
        effects: &mut E,
    ) -> Result<DamageOutcome, RecoveryError<E::Error>> {
        let outcome = self.apply_hit(health, points, unhurt, context, capabilities)?;
        self.finish_hit(outcome, context, effects)
    }

    /// The live host owns both Health and the synchronous callbacks. End the
    /// Health borrow before dispatch so MissionWasted observes the actual hit
    /// and may consume the same random stream before the two knock draws.
    pub fn hurt_owner<E: RecoveryEffects>(
        &mut self,
        owner: &mut E,
        health: fn(&mut E) -> &mut Health,
        points: f64,
        context: Context,
        capabilities: Capabilities,
    ) -> Result<DamageOutcome, RecoveryError<E::Error>> {
        let outcome = self.apply_hit(health(owner), points, false, context, capabilities)?;
        self.finish_hit(outcome, context, owner)
    }

    fn apply_hit<T>(
        &self,
        health: &mut Health,
        points: f64,
        unhurt: bool,
        context: Context,
        capabilities: Capabilities,
    ) -> Result<DamageOutcome, RecoveryError<T>> {
        if !damage_allowed(unhurt, self.wasted_t) || health.dead() || points <= 0.0 {
            return Ok(DamageOutcome::Ignored);
        }
        context
            .qualify(capabilities)
            .map_err(RecoveryError::Unsupported)?;
        Ok(if health.hurt(points) { DamageOutcome::Wasted } else { DamageOutcome::Hurt })
    }

    fn finish_hit<E: RecoveryEffects>(
        &mut self,
        outcome: DamageOutcome,
        context: Context,
        effects: &mut E,
    ) -> Result<DamageOutcome, RecoveryError<E::Error>> {
        if outcome != DamageOutcome::Wasted {
            return Ok(outcome);
        }
        let emit = |effects: &mut E, action, state| {
            effects.emit(action, state).map_err(RecoveryError::Effect)
        };
        emit(
            effects,
            Action::MissionWasted {
                active: context.mission,
            },
            *self,
        )?;
        if context.funicular {
            emit(effects, Action::LeaveFunicular, *self)?;
            emit(effects, Action::LeavePid, *self)?;
        }
        if context.ferry {
            emit(effects, Action::LeaveFerry, *self)?;
            emit(effects, Action::LeavePid, *self)?;
        }
        if context.bus {
            emit(effects, Action::LeaveBus, *self)?;
        }
        emit(
            effects,
            Action::ClearBoat {
                active: context.boat,
            },
            *self,
        )?;
        if let Some(helicopter) = context.helicopter {
            emit(effects, Action::HelicopterToWalker(helicopter), *self)?;
            emit(effects, Action::ClearHelicopter, *self)?;
            emit(effects, Action::SyncWalker, *self)?;
        }
        if context.car {
            emit(effects, Action::ExitCar, *self)?;
        }
        emit(effects, Action::ShowWalker, *self)?;
        let east = (effects.random() - 0.5) * 2.0;
        let north = (effects.random() - 0.5) * 2.0;
        emit(effects, Action::Knock { east, north }, *self)?;
        emit(effects, Action::Down(99.0), *self)?;
        emit(
            effects,
            Action::ResetInspector {
                active: context.inspector,
            },
            *self,
        )?;
        emit(effects, Action::ClearInspectorOwed, *self)?;
        emit(
            effects,
            Action::PoliceForgive {
                live: context.police,
            },
            *self,
        )?;
        emit(effects, Action::IncrementWasted, *self)?;
        emit(effects, Action::TelemetryKilled, *self)?;
        self.frozen = 3.2;
        self.wasted_t = 3.0;
        emit(effects, Action::ShowWastedBanner, *self)?;
        Ok(DamageOutcome::Wasted)
    }

    /// Source simulation prefix before stepArrest. True freezes the entire
    /// current step's controls, even when the decrement crosses below zero.
    pub fn before_arrest(&mut self, clock: &mut Clock, dt: f64) -> bool {
        clock.advance(dt);
        if self.frozen > 0.0 {
            self.frozen -= dt;
            true
        } else {
            false
        }
    }

    /// Host inserts its actual arrest step before this call. Do not separately
    /// advance Clock/Health as well. Projection occurs before reset and RNG, as
    /// source comeRound does. No fee is charged or Wallet accepted here.
    pub fn after_arrest<E: RecoveryEffects>(
        &mut self,
        health: &mut Health,
        clock: &mut Clock,
        dt: f64,
        position: [f64; 2],
        index: &MapIndex,
        effects: &mut E,
    ) -> Result<TickOutcome, RecoveryError<E::Error>> {
        health.update(dt);
        if self.wasted_t <= 0.0 || self.wasted_t.is_nan() {
            return Ok(TickOutcome::None);
        }
        self.wasted_t -= dt;
        if self.wasted_t > 0.0 || self.wasted_t.is_nan() {
            return Ok(TickOutcome::None);
        }
        let hospital = select_hospital(index, position).map_err(RecoveryError::Geography)?;
        health.reset();
        let game_seconds = (4.0 + effects.random() * 8.0) * 3_600.0;
        clock.advance(game_seconds);
        effects
            .emit(Action::Down(0.0), *self)
            .map_err(RecoveryError::Effect)?;
        effects
            .emit(Action::PlayIdle, *self)
            .map_err(RecoveryError::Effect)?;
        let teleport = hospital
            .map(|target| effects.teleport(target, *self))
            .transpose()
            .map_err(RecoveryError::Effect)?;
        Ok(TickOutcome::Recovered {
            hospital,
            game_seconds,
            teleport,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HospitalTarget {
    pub id: usize,
    pub name: &'static str,
    pub lon_lat: [f64; 2],
    pub local: [f64; 2],
}
// Source recovery.ts uses pavement origins in the city-landmarks placement data.
pub const STATION_EXIT: ([f64; 2], f64) = ([14.417856558,50.08313012], 315.);
pub const PRISON_EXIT: ([f64; 2], f64) = ([14.437401571,50.058131258], 229.6);
const HOSPITAL_BEARINGS: [f64; 8] = [354.34000000000003, 350., 337.43, 355.35, 178.4, 268., 350., 357.];
impl HospitalTarget {
    pub fn exit_heading(self) -> f64 {
        (90. - HOSPITAL_BEARINGS[self.id]) * std::f64::consts::PI / 180.
    }
}
pub const HOSPITALS: [([f64; 2], &str); 8] = [
    ([14.421149551,50.073487376], "Všeobecná fakultní nemocnice"),
    ([14.421392041,50.092814701], "Nemocnice Na Františku"),
    ([14.339882988,50.073649051], "Nemocnice Motol"),
    ([14.475431281,50.076264399], "Nemocnice Vinohrady"),
    ([14.461780891,50.115271972], "Nemocnice Bulovka"),
    ([14.456332334,50.030014227], "Thomayerova nemocnice"),
    ([14.354143667,50.075542354], "Nemocnice Na Homolce"),
    ([14.362571073,50.089051047], "Ústřední vojenská nemocnice"),
];
/// Strict bbox interior, geographic projection, nearest local distance. Ties
/// retain source catalogue order (Array.sort is stable); no epsilon is invented.
pub fn select_hospital(
    index: &MapIndex,
    position: [f64; 2],
) -> Result<Option<HospitalTarget>, String> {
    let projection = index.projection().map_err(|e| e.to_string())?;
    let [w, s, e, n] = index.bbox_wgs84.ok_or("map has no geographic reference")?;
    let mut nearest = None;
    let mut distance = f64::INFINITY;
    for (id, ([lon, lat], name)) in HOSPITALS.into_iter().enumerate() {
        if !(lon > w && lon < e && lat > s && lat < n) {
            continue;
        }
        let local = projection.to_local(lon, lat).map_err(|e| e.to_string())?;
        let d = (local[0] - position[0]).hypot(local[1] - position[1]);
        if nearest.is_none() || d < distance {
            distance = d;
            nearest = Some(HospitalTarget {
                id,
                name,
                lon_lat: [lon, lat],
                local,
            });
        }
    }
    Ok(nearest)
}

#[cfg(test)]
#[test]
fn releases_match_surveyed_doors() {
    let sites: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../assets/city-landmarks/placement.json"
    )).unwrap();
    let check = |id: &str, (point, bearing): ([f64; 2], f64)| {
        let site = sites.as_array().unwrap().iter().find(|x| x["name"] == id).unwrap();
        let coords: [f64; 2] = serde_json::from_value(site["origin"].clone()).unwrap();
        assert!(point.into_iter().zip(coords).all(|(a,b)| (a-b).abs() < 1e-12));
        assert!((site["exitHeading"].as_f64().unwrap() - bearing).abs() < 1e-12);
    };
    check("bartolomejska", STATION_EXIT);
    check("pankrac", PRISON_EXIT);
    for (i,id) in ["vfn","na-frantisku","motol","vinohrady-hospital","bulovka","thomayerova","na-homolce","uvn"].into_iter().enumerate() {
        check(id, (HOSPITALS[i].0, HOSPITAL_BEARINGS[i]));
    }
}
