//! One Source ambulance service. Actual CityVehicle/ActorLease owners survive
//! local Scene admission and theft. A held Source prefix retains its cursor:
//! timers, random draws, patient callbacks and movers are never replayed.
use crate::{
    native_crowd::NativeCrowd,
    native_medical_assets::Assets,
    native_medical_people::{Medic, Memo, Prepared},
    native_medical_pose::{self, Scratch},
    native_motion::{self, HostBodies},
    native_police_routes,
    native_traffic::{NativeTraffic, WheelPicture},
    navigation::Navigation,
};
use sop_core::{
    ambulance::{
        self, Bearer, Call, CrewObservation, MedicalCar, PatientAction, PatientTarget, Phase,
        RigStep,
    },
    city_identity::{CityActorId, CityIds},
    driving::{Car, Controls},
    network::{DriveGraphIdentity, GraphMemory, NetworkError, Point},
    play::{Ground, native_car},
    presentation::{self, Transform},
    support::Support,
    traffic::{AmbulanceConstructor, CityVehicle},
    vehicle::RoadConditions,
};
use sop_world::streaming::Coverage;
use std::sync::Arc;

const RUNTIME_BYTES: usize = 16 * 1024 * 1024;
/// A Source queue may contain references to patients whose leases have already
/// retired. It therefore has byte admission, not a false global actor ceiling.
const CALL_BYTES: usize = 1024 * 1024;
#[path = "native_medical_dispatch.rs"]
mod dispatch;
#[path = "native_medical_environment.rs"]
mod environment;
#[path = "native_medical_takeover.rs"]
mod takeover;
#[cfg(feature = "rapier-physics")]
pub(crate) struct R2Skin {
    pub id: CityActorId,
    pub cache: Option<Box<crate::native_police::r2_bounds::Cache>>,
}
pub(crate) use environment::Environment;

impl Rig {
    pub(crate) fn driven(&self) -> bool {
        self.vehicle.car.service_driven(self.policy.wrecked)
    }
}
pub(crate) struct Rig {
    pub vehicle: CityVehicle,
    crew_authority: sop_core::traffic::AmbulanceCrew,
    // Future crew reserve capacity without drawing early actor IDs. A member
    // returning to this same rig releases its lease before renewing this slot.
    crew_capacity: [Option<sop_core::city_identity::ActorCapacity>; 2],
    pub policy: ambulance::Rig,
    pub patient: PatientTarget,
    pub controls: Option<Controls>,
    pub transform: Transform,
}
#[derive(Clone, Copy)]
struct Waiting {
    call: Call,
    patient: PatientTarget,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Event {
    Dispatched {
        car: CityActorId,
        patient: CityActorId,
    },
    CrewOut {
        car: CityActorId,
        people: [CityActorId; 2],
    },
    Revived {
        patient: CityActorId,
    },
    Loaded {
        patient: CityActorId,
    },
    Returned {
        person: CityActorId,
    },
    Retired {
        car: CityActorId,
    },
    Taken {
        car: CityActorId,
    },
}
enum Stage {
    Scan,
    Dispatch,
    Policy(usize),
    Effects(usize, RigStep),
    Motion(usize),
    Retire(usize),
    Walk(usize),
    Finish,
}
#[derive(Clone, Copy)]
struct Credit {
    stamp: u64,
    dt: f64,
    me: Point,
    view_radius: f64,
    conditions: RoadConditions,
}
pub(crate) struct Frame<'a, E: Environment> {
    pub retirement:Option<&'a crate::native_traffic::SourceRetirement<'a>>,
    pub environment: &'a E,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub traffic: &'a NativeTraffic,
    pub motion: &'a native_motion::NativeMotion,
    /// The SAME Police-owned emergency Network, not a second route graph.
    pub routes: &'a mut native_police_routes::State,
    pub crowd: &'a mut NativeCrowd,
    pub me: Point,
    pub view_radius: f64,
    pub dt: f64,
    pub stamp: u64,
    pub conditions: RoadConditions,
    pub protected_ids: usize,
}
pub(crate) struct State {
    owner: DriveGraphIdentity,
    ids: CityIds,
    pub(crate) assets: Arc<Assets>,
    pub(crate) rigs: Vec<Rig>,
    pub(crate) crew: Vec<Medic>,
    calls: Vec<Waiting>,
    pub(crate) scratch: Scratch,
    events: Vec<Event>,
    totals: [u64; 7],
    last_case: Option<(CityActorId, CityActorId)>,
    scan_t: f64,
    spawn_t: f64,
    dispatch: Option<dispatch::Pending>,
    credit: Option<Credit>,
    stage: Stage,
    completed: Option<u64>,
    fault: Option<NetworkError>,
    hold: Option<&'static str>,
    r2_movers: Option<(u64, u64, [Option<CityActorId>; ambulance::RETAINED_RIGS])>,
    pub(crate) retired: [Option<CityActorId>; ambulance::RETAINED_RIGS],
    #[cfg(feature = "rapier-physics")]
    pub(crate) r2_people: crate::native_crowd::rigid_contacts::Frame<16>,
    #[cfg(feature = "rapier-physics")]
    pub(crate) local_skins: Vec<R2Skin>,
    impacts: [Option<(native_motion::Key, native_car::Impacts)>; ambulance::RETAINED_RIGS],
    charged_bytes:usize,
    _memory: GraphMemory,
}
impl State {
    pub(crate) fn scripted_faulted(&self)->bool{self.fault.is_some()}
    /// Complete global owner payload, with independently charged escaping
    /// routes/candidates and pose scratch excluded exactly once.
    pub const fn capacity_bytes(population:usize)->usize{
        let bytes = std::mem::size_of::<Self>()
            + population
                * (std::mem::size_of::<Medic>()
)
            + ambulance::RETAINED_RIGS * std::mem::size_of::<Rig>()
            + (population * 2 + 32) * std::mem::size_of::<Event>()
            + CALL_BYTES;
        #[cfg(feature = "rapier-physics")]
        let bytes = bytes
            + 16 * (std::mem::size_of::<R2Skin>()
                + std::mem::size_of::<crate::native_police::r2_bounds::Cache>()
                + 2 * std::mem::size_of::<usize>());
        bytes
    }
    pub fn new(
        nav: &Navigation,
        traffic: &NativeTraffic,
        assets: Arc<Assets>,
    ) -> Result<Self, NetworkError> {
        let ids = traffic.police_ids().clone();
        let population = ids.capacity();
        if population == 0 || population > 1024 {
            return Err(NetworkError::Limit("medical actual Native City pool"));
        }
        // Every detached Source crew remains a real City actor. The global
        // owner and drawing arrays use the real host pool, never local16.
        let bytes=Self::capacity_bytes(population);
        if bytes > RUNTIME_BYTES - native_medical_pose::SCRATCH_BYTES {
            return Err(NetworkError::Limit("medical actual global owner invoice"));
        }
        // Complete reserved capacities, transient candidate vectors and local
        // skin caches are admitted BEFORE their first allocation. Each car
        // constructor and route owns its separate existing Graph reservation.
        let memory=nav.drive.budget().reserve_memory(bytes)?;
        let scratch = Scratch::new(&assets, nav.drive.budget())
            .map_err(|_| NetworkError::Invalid("medical shared actual pose evaluator"))?;
        Ok(Self {
            owner: nav.drive.identity(),
            ids,
            assets,
            rigs: Vec::with_capacity(ambulance::RETAINED_RIGS),
            crew: Vec::with_capacity(population),
            calls: Vec::with_capacity(CALL_BYTES / std::mem::size_of::<Waiting>()),
            events: Vec::with_capacity(population * 2 + 32),
            totals: [0; 7],
            last_case: None,
            scratch,
            scan_t: 0.,
            spawn_t: 0.,
            dispatch: None,
            credit: None,
            stage: Stage::Scan,
            completed: None,
            fault: None,
            hold: None,
            r2_movers: None,
            retired: [None; ambulance::RETAINED_RIGS],
            #[cfg(feature = "rapier-physics")]
            r2_people: Default::default(),
            #[cfg(feature = "rapier-physics")]
            local_skins: Vec::with_capacity(16),
            impacts: [None; ambulance::RETAINED_RIGS],
            charged_bytes:bytes,
            _memory: memory,
        })
    }
    pub(crate) fn preflight_arrival(&self) -> Result<(), NetworkError> {
        if let Some(e) = self.fault { return Err(e); }
        if !self.can_rebind_physics() || self.dispatch.is_some() {
            return Err(NetworkError::Invalid("ambulance unfinished arrival prefix"));
        }
        let count = self.rigs.len();
        if count > self.retired.iter().filter(|id| id.is_none()).count()
            || count > self.events.capacity() - self.events.len()
            || self.totals[5].checked_add(count as u64).is_none()
        {
            return Err(NetworkError::Limit("ambulance arrival retirements"));
        }
        Ok(())
    }
    /// Source ambulance.reset dismisses the crew and removes service-owned
    /// cars. The next R2 census consumes the same full IDs as normal exits.
    pub(crate) fn reset_for_arrival(&mut self, mut retire: impl FnMut(CityVehicle) -> Result<(), NetworkError>) -> Result<(), NetworkError> {
        self.preflight_arrival()?;
        while let Some(person) = self.crew.pop() {
            self.retire_person(person.id());
        }
        #[cfg(feature="rapier-physics")]
        self.local_skins.clear();
        self.calls.clear();
        self.hold = None;
        self.r2_movers = None;
        self.stage = Stage::Scan;
        self.last_case = None;
        while !self.rigs.is_empty() {
            let id = self.rigs[0].vehicle.id();
            *self.retired.iter_mut().find(|s| s.is_none()).expect("preflighted arrival") = Some(id);
            self.event(Event::Retired { car: id })?;
            retire(self.rigs.remove(0).vehicle)?;
        }
        Ok(())
    }
    // A dispatch owns the full patient ID until that call or rig retires.
    // Moving the patient in ambient maintenance invalidates the response.
    pub(crate) fn attending(&self, id: CityActorId) -> bool {
        self.calls.iter().any(|c| c.patient.id == id)
            || self.rigs.iter().any(|r| r.patient.id == id)
    }
    pub fn rigs(&self) -> &[Rig] {
        &self.rigs
    }
    pub fn pending(&self) -> bool {
        self.credit.is_some()
    }
    pub fn rigs_mut(&mut self) -> &mut [Rig] {
        &mut self.rigs
    }
    pub fn crew(&self) -> &[Medic] {
        &self.crew
    }
    pub fn crew_mut(&mut self) -> &mut [Medic] {
        &mut self.crew
    }
    pub fn assets(&self) -> &Arc<Assets> {
        &self.assets
    }
    pub(crate) fn references_source_car(&self,id:CityActorId)->bool{self.crew.iter().any(|m|m.memo.car.id==id)}
    pub fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
        self.rigs
            .iter()
            .find(|r| r.vehicle.id() == id)
            .map(|r| &r.vehicle)
    }
    pub fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        self.rigs
            .iter_mut()
            .find(|r| r.vehicle.id() == id)
            .map(|r| &mut r.vehicle)
    }
    pub fn can_rebind_physics(&self)->bool{self.credit.is_none()&&self.impacts.iter().all(Option::is_none)}
    pub fn rebind_physics(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.credit.is_none() && self.impacts.iter().all(Option::is_none),
            "medical Source effects remain before presentation reset"
        );
        self.r2_movers = None;
        self.retired.fill(None);
        #[cfg(feature = "rapier-physics")]
        {
            self.r2_people = Default::default();
        }
        Ok(())
    }
    pub fn completed_stamp(&self) -> Option<u64> {
        self.completed
    }
    pub fn actor_obligations(&self) -> usize {
        self.crew.len()
            + self
                .rigs
                .iter()
                .flat_map(|r| &r.crew_capacity)
                .flatten()
                .map(|p| p.remaining())
                .sum::<usize>()
    }
    fn event(&mut self, event: Event) -> Result<(), NetworkError> {
        if self.events.len() == self.events.capacity() {
            return Err(NetworkError::Limit("medical per-prefix events"));
        }
        let i = match event {
            Event::Dispatched { car, patient } => {
                self.last_case = Some((car, patient));
                0
            }
            Event::CrewOut { .. } => 1,
            Event::Revived { .. } => 2,
            Event::Loaded { .. } => 3,
            Event::Returned { .. } => 4,
            Event::Retired { .. } => 5,
            Event::Taken { .. } => 6,
        };
        self.totals[i] = self.totals[i]
            .checked_add(1)
            .ok_or(NetworkError::Limit("medical event counter"))?;
        self.events.push(event);
        Ok(())
    }
    fn enqueue(&mut self, patient: PatientTarget, roads: bool) -> Result<(), NetworkError> {
        if self.calls.len() == self.calls.capacity() {
            return Err(NetworkError::Limit("medical Source call byte budget"));
        }
        self.calls.push(Waiting {
            call: Call {
                patient: patient.id,
                waited: 0.,
                roads,
            },
            patient,
        });
        Ok(())
    }
    fn memo(&self, index: usize) -> Result<Memo, NetworkError> {
        let r = &self.rigs[index];
        Ok(Memo {
            car: MedicalCar::from_car(r.vehicle.id(), &r.vehicle.car)?,
            patient: r.patient,
            phase: r.policy.phase,
            wrecked: r.policy.wrecked,
            treated: r.policy.treated,
            load: r.policy.load,
        })
    }
    fn observation(&self, index: usize) -> Result<CrewObservation, NetworkError> {
        let r = &self.rigs[index];
        let id = r.vehicle.id();
        let mut out = CrewObservation {
            treating: 0,
            outside: false,
            bearers: [None; 2],
        };
        let mut n = 0;
        for m in self.crew.iter().filter(|m| m.memo.car.id == id) {
            out.outside = true;
            out.treating += usize::from(m.policy.treating(r.patient));
            if !m.policy.back && m.policy.down <= 0. {
                if n == 2 {
                    return Err(NetworkError::Invalid("medical actual crew membership"));
                }
                out.bearers[n] = Some(Bearer {
                    id: m.id(),
                    point: m.policy.point,
                    heading: m.policy.heading,
                });
                n += 1;
            }
        }
        Ok(out)
    }
    /// Returns false only with retained Source phase credit. The caller must
    /// hold the enclosing Game/Scene prefix and retry with exactly this stamp.
    pub fn update<E: Environment>(
        &mut self,
        frame: &mut Frame<'_, E>,
        random: &mut sop_core::random::SessionRandom,
        bodies: &impl HostBodies,
    ) -> Result<bool, NetworkError> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        let previous = self.hold;
        let result = self.advance(frame, random, bodies);
        if let Some(reason) = self.hold && previous != self.hold {
            tracing::debug!(target:"sop_native::residency", stamp=frame.stamp, reason,
                rigs=self.rigs.len(), crew=self.crew.len(), "medical support wait");
        }
        if let Err(error) = result {
            self.fault = Some(error);
        }
        result
    }
    fn advance<E: Environment>(
        &mut self,
        f: &mut Frame<'_, E>,
        random: &mut sop_core::random::SessionRandom,
        bodies: &impl HostBodies,
    ) -> Result<bool, NetworkError> {
        if !f.navigation.drive.owns_identity(&self.owner)
            || f.stamp == 0
            || !f.dt.is_finite()
            || !(0. ..=0.05).contains(&f.dt)
            || !f.me.into_iter().chain([f.view_radius]).all(f64::is_finite)
            || f.view_radius < 0.
        {
            return Err(NetworkError::Invalid("medical actual Source frame"));
        }
        if !f
            .environment
            .models_ready(&self.assets, self.crew.len())?
        {
            return self.wait("medical_actual_model_owner");
        }
        if self.completed.is_some_and(|s| s >= f.stamp) {
            return Err(NetworkError::Invalid("medical prefix already consumed"));
        }
        if let Some(c) = self.credit {
            if c.stamp != f.stamp
                || c.dt != f.dt
                || c.me != f.me
                || c.view_radius != f.view_radius
                || [
                    c.conditions.wet,
                    c.conditions.snow,
                    c.conditions.street_snow,
                ] != [
                    f.conditions.wet,
                    f.conditions.snow,
                    f.conditions.street_snow,
                ]
                || c.conditions.driven != f.conditions.driven
            {
                return Err(NetworkError::Invalid("medical retained Source prefix"));
            }
        } else {
            self.credit = Some(Credit {
                stamp: f.stamp,
                dt: f.dt,
                me: f.me,
                view_radius: f.view_radius,
                conditions: f.conditions,
            });
            self.events.clear();
            self.retired.fill(None);
            self.impacts.fill(None);
            self.stage = Stage::Scan;
        }
        self.hold = None;
        loop {
            match self.stage {
                Stage::Scan => {
                    self.scan_t -= f.dt;
                    if self.scan_t < 0. {
                        self.scan_t = 1.;
                        for p in f.crowd.medical_patients(f.me) {
                            if !self.calls.iter().any(|c| c.call.patient == p.id)
                                && !self.rigs.iter().any(|r| r.patient.id == p.id)
                            {
                                self.enqueue(p, false)?;
                            }
                        }
                    }
                    self.spawn_t -= f.dt;
                    self.stage = Stage::Dispatch;
                }
                Stage::Dispatch => {
                    if self.spawn_t < 0. && !self.calls.is_empty() || self.dispatch.is_some() {
                        if let Some(p) = f.crowd.medical_patient(self.calls[0].patient.id) {
                            self.calls[0].patient = p;
                        }
                        if !self.calls[0].patient.hurt {
                            self.calls.remove(0);
                            self.spawn_t = 1.;
                        } else if self.rigs.len() < ambulance::RETAINED_RIGS
                            && self
                                .rigs
                                .iter()
                                .filter(|r| r.policy.phase != Phase::Leave)
                                .count()
                                < ambulance::ACTIVE_RIGS
                        {
                            let dispatched=match self.dispatch_call(f, &mut || random.draw()){
                                Err(NetworkError::Limit("retained graph budget"))=>return self.wait("medical_dispatch_graph_credit"),
                                result=>result?,
                            };
                            if !dispatched {
                                return self.wait("medical_dispatch_source_or_model");
                            }
                            self.spawn_t = 1.;
                        } else {
                            self.spawn_t = 1.;
                        }
                    }
                    self.stage = Stage::Policy(0);
                }
                Stage::Policy(i) => {
                    if i == self.rigs.len() {
                        self.stage = Stage::Walk(0);
                        continue;
                    }
                    if let Some(p) = f.crowd.medical_patient(self.rigs[i].patient.id) {
                        self.rigs[i].patient = p;
                    }
                    if !self.rigs[i].policy_ready(f.environment)? {
                        return self.wait("medical_policy_source");
                    }
                    let observation = self.observation(i)?;
                    let r = &self.rigs[i];
                    let wrecked = r.policy.wrecked || r.vehicle.car.damage > ambulance::WRECK_DAMAGE
                        || r.vehicle.car.rollover().is_some() || r.vehicle.car.overturned();
                    if !wrecked && r.policy.phase == Phase::Go && !f.environment.signals_ready() {
                        return self.wait("medical_actual_signal_gathering");
                    }
                    let may_leave = match r.policy.phase {
                        Phase::Go => !r.patient.hurt,
                        Phase::Work => !r.policy.crew_aboard
                            && (!observation.outside || r.policy.done + f.dt > 20.),
                        Phase::Leave => false,
                    };
                    let exit_candidates = if !wrecked && may_leave {
                        let Some(edges) = environment::departure_candidates(
                            f.routes, f.navigation, f.coverage,
                            [r.vehicle.car.x, r.vehicle.car.y],
                            (r.policy.phase == Phase::Work).then_some(r.vehicle.car.h), *random,
                            |at, radius| f.environment.navigation_scope(at, radius),
                        )? else {
                            return self.wait("medical_actual_departure_endpoint_support");
                        };
                        Some(edges)
                    } else {
                        None
                    };
                    let r = &mut self.rigs[i];
                    r.policy.wrecked = wrecked;
                    let step = if r.policy.wrecked {
                        None
                    } else {
                        let mut roads = environment::Roads {
                            environment: f.environment,
                            routes: f.routes,
                            navigation: f.navigation,
                            coverage: f.coverage,
                            exit_candidates,
                            random: &mut || random.draw(),
                        };
                        Some(r.policy.drive(
                            &r.vehicle.car,
                            r.patient,
                            observation,
                            f.dt,
                            &mut roads,
                        )?)
                    };
                    if r.policy.crew_aboard {
                        r.crew_authority.board(&mut r.vehicle)?;
                    }
                    if let Some(step) = step {
                        self.stage = Stage::Effects(i, step);
                    } else {
                        r.controls = None;
                        self.stage = Stage::Motion(i);
                    }
                }
                Stage::Effects(i, _) => {
                    let Stage::Effects(_, step) = std::mem::replace(&mut self.stage, Stage::Finish)
                    else {
                        unreachable!()
                    };
                    if !self.effects_ready(i, &step, f)? {
                        self.stage = Stage::Effects(i, step);
                        return self.wait("medical_patient_or_crew_source");
                    }
                    self.effects(i, &step, f)?;
                    self.rigs[i].controls = Some(step.controls);
                    self.stage = Stage::Motion(i);
                }
                Stage::Motion(i) => {
                    let r = &mut self.rigs[i];
                    if let Some(m) = r.vehicle.car.external_motion {
                        if r.vehicle.car.physical.is_some()
                            || !m.valid_wheels()
                            || m.wheel_count != 4
                            || self.r2_movers.as_ref().is_none_or(|(e, s, ids)| {
                                *e != m.owner
                                    || *s != m.sequence
                                    || !ids.contains(&Some(r.vehicle.id()))
                            })
                        {
                            return Err(NetworkError::Invalid("medical sole finite mover"));
                        }
                        r.vehicle.support.track(
                            f.environment.world(),
                            r.vehicle.car.x,
                            r.vehicle.car.y,
                        );
                    } else {
                        if !native_car::ready(&r.vehicle.car, f.environment.world(), f.dt) {
                            return self.wait("medical_actual_car_support");
                        }
                        let moved = native_car::advance_on(
                            &mut r.vehicle.car,
                            &mut r.vehicle.support,
                            f.environment.world(),
                            r.controls,
                            f.dt,
                            f.conditions,
                            Default::default(),
                        )
                        .map_err(|_| NetworkError::Invalid("medical existing car motion"))?;
                        if !moved.impacts.is_empty() {
                            let slot = self
                                .impacts
                                .iter_mut()
                                .find(|r| r.is_none())
                                .ok_or(NetworkError::Limit("medical car impact phase"))?;
                            *slot = Some((native_motion::Key::City(r.vehicle.id()), moved.impacts));
                        }
                    }
                    r.transform = presentation::car_transform(
                        &r.vehicle.car,
                        &r.vehicle.support,
                        f.environment.world(),
                    )
                    .map_err(|_| NetworkError::Invalid("medical actual car transform"))?;
                    self.stage = Stage::Retire(i);
                }
                Stage::Retire(i) => {
                    let r = &self.rigs[i];
                    let p = [r.vehicle.car.x, r.vehicle.car.y];
                    let waiting = self.crew.iter().any(|m| m.memo.car.id == r.vehicle.id());
                    let mut gone = !waiting
                        && f.environment.offscreen(p)
                        && if r.policy.wrecked {
                            distance(p, f.me) > 120.
                        } else {
                            distance(p, f.me) > 250. && r.policy.phase == Phase::Leave
                        };
                    if !r.policy.wrecked
                        && r.policy.phase == Phase::Go
                        && r.policy.time > 8.
                        && f.environment.offscreen(p)
                        && r.patient.hurt
                    {
                        let (patient, roads) = (
                            r.patient,
                            r.policy.roads
                                || r.policy.path.as_ref().is_some_and(|p| !p.foot().is_empty()),
                        );
                        self.enqueue(patient, roads)?;
                        gone = true;
                    }
                    if gone {
                        let id = self.rigs[i].vehicle.id();
                        let memo = self.memo(i)?;
                        for person in self.crew.iter_mut().filter(|m| m.memo.car.id == id) {
                            person.memo = memo;
                        }
                        let slot = self
                            .retired
                            .iter_mut()
                            .find(|k| k.is_none())
                            .ok_or(NetworkError::Limit("medical fixed-prefix retirements"))?;
                        *slot = Some(id);
                        self.event(Event::Retired { car: id })?;
                        let rig=self.rigs.remove(i);
                        if let Some(retirement) = f.retirement {
                            let driven = rig.driven();
                            (retirement.borrow_mut())(rig.vehicle, driven)?;
                        }
                        self.stage = Stage::Policy(i);
                    } else {
                        self.stage = Stage::Policy(i + 1);
                    }
                }
                Stage::Walk(i) => {
                    if i == self.crew.len() {
                        self.stage = Stage::Finish;
                        continue;
                    }
                    let at = self.crew[i].policy.point;
                    if !f.environment.scope(at, at, 36.)? {
                        return self.wait("medical_actual_foot_scope");
                    }
                    let car = self.crew[i].memo.car.id;
                    let index = self.rigs.iter().position(|r| r.vehicle.id() == car);
                    let mut memo = match index {
                        Some(j) => self.memo(j)?,
                        None => self.crew[i].memo,
                    };
                    if let Some(p) = f.crowd.medical_patient(memo.patient.id) {
                        memo.patient = p;
                    }
                    if let Some(body) = bodies
                        .logical_car(native_motion::Key::City(car))
                        .or_else(|| f.motion.vehicle(car).map(|v| &v.car))
                    {
                        memo.car = MedicalCar::from_car(car, body)?;
                    }
                    let mut feet = environment::Feet {
                        environment: f.environment,
                        traffic: f.traffic,
                    };
                    self.crew[i].step(
                        memo,
                        index.is_some(),
                        f.me,
                        f.dt,
                        f.navigation.drive.budget(),
                        &mut feet,
                        f.environment.world(),
                        &mut || random.draw(),
                    )?;
                    if self.crew[i].policy.gone {
                        let id = self.crew[i].id();
                        let member = usize::from(self.crew[i].policy.member);
                        self.retire_person(id);
                        self.crew.remove(i);
                        if let Some(j) = index.filter(|&j| !self.rigs[j].policy.wrecked) {
                            self.rigs[j].crew_capacity[member] =
                                Some(self.ids.reserve_capacity(1)?);
                        }
                        self.event(Event::Returned { person: id })?;
                        self.stage = Stage::Walk(i);
                    } else {
                        self.stage = Stage::Walk(i + 1);
                    }
                }
                Stage::Finish => {
                    self.completed = Some(f.stamp);
                    self.credit = None;
                    self.stage = Stage::Scan;
                    return Ok(true);
                }
            }
        }
    }
    fn wait(&mut self, reason: &'static str) -> Result<bool, NetworkError> {
        tracing::debug!(target:"sop_native::residency", reason, "medical support wait");
        self.hold = Some(reason);
        Ok(false)
    }
    fn effects_ready<E: Environment>(
        &self,
        i: usize,
        step: &RigStep,
        f: &Frame<'_, E>,
    ) -> Result<bool, NetworkError> {
        let memo = self.memo(i)?;
        if step.get_out
            && (!f.environment.scope(memo.car.point, memo.car.point, 5.)?
                || !f
                    .environment
                    .scope(memo.patient.point, memo.patient.point, 2.)?)
        {
            return Ok(false);
        }
        if step.get_out
            && (self.crew.len() + 2 > self.crew.capacity()
                || self.rigs[i].crew_capacity.iter().any(|p| {
                    p.as_ref()
                        .is_none_or(|p| !self.ids.owns_capacity(p) || p.remaining() != 1)
                }))
        {
            return Ok(false);
        }
        if let Some(PatientAction::Carry { point: Some(p), .. }) = step.patient_action
            && !f.environment.scope(p, p, 1.)?
        {
            return Ok(false);
        }
        Ok(true)
    }
    fn effects<E: Environment>(
        &mut self,
        i: usize,
        step: &RigStep,
        f: &mut Frame<'_, E>,
    ) -> Result<(), NetworkError> {
        if step.get_out {
            self.get_out(i, f)?;
        }
        if let Some(action) = step.patient_action {
            match action {
                PatientAction::Revive(id) => {
                    f.crowd.medical_revive(id)?;
                    self.rigs[i].patient.hurt = false;
                    self.rigs[i].patient.grave = false;
                    self.event(Event::Revived { patient: id })?;
                }
                PatientAction::Carry {
                    patient,
                    point,
                    heading,
                    take,
                } => {
                    f.crowd
                        .medical_carry(patient, point, heading, f.environment.world())?;
                    if let Some(p) = point {
                        self.rigs[i].patient.point = p;
                    }
                    if let Some(h) = heading {
                        self.rigs[i].patient.heading = h;
                    }
                    if take {
                        f.crowd.retire(patient);
                        self.rigs[i].patient.hurt = false;
                        self.rigs[i].patient.grave = false;
                        self.event(Event::Loaded { patient })?;
                    }
                }
            }
        }
        let id = self.rigs[i].vehicle.id();
        if step.back_bearers {
            for m in self
                .crew
                .iter_mut()
                .filter(|m| m.memo.car.id == id && !m.policy.back && m.policy.down <= 0.)
            {
                m.policy.back = true;
            }
        }
        if step.dismiss_crew {
            let mut j = 0;
            while j < self.crew.len() {
                if self.crew[j].memo.car.id == id {
                    let person = self.crew[j].id();
                    let member = usize::from(self.crew[j].policy.member);
                    self.retire_person(person);
                    self.crew.remove(j);
                    // This is actual freed capacity, after the old actor's
                    // lease has dropped, not hypothetical future retirement.
                    self.rigs[i].crew_capacity[member] = Some(self.ids.reserve_capacity(1)?);
                    self.event(Event::Returned { person })?;
                } else {
                    j += 1;
                }
            }
        }
        Ok(())
    }
    fn get_out<E: Environment>(&mut self, i: usize, f: &Frame<'_, E>) -> Result<(), NetworkError> {
        if !self.rigs[i].policy.crew_aboard {
            return Err(NetworkError::Invalid("medical duplicate crew exit"));
        }
        if self.crew.len() + 2 > self.crew.capacity()
            || self.rigs[i].crew_capacity.iter().any(|p| {
                p.as_ref()
                    .is_none_or(|p| !self.ids.owns_capacity(p) || p.remaining() != 1)
            })
        {
            return Err(NetworkError::Limit("medical actual global crew capacity"));
        }
        let memo = self.memo(i)?;
        let mut feet = environment::Feet {
            environment: f.environment,
            traffic: f.traffic,
        };
        let placements = ambulance::crew_placements(memo.car, memo.patient, &mut feet)?;
        let mut prepared = [None, None];
        for (member, p) in placements.iter().enumerate() {
            let mut support = self.rigs[i].vehicle.support.clone();
            support.track(f.environment.world(), p.point[0], p.point[1]);
            prepared[member] = Some(Prepared::new(
                &self.assets,
                member as u8,
                p.point,
                p.spot,
                support,
                memo,
            )?);
        }
        let a = prepared[0]
            .take()
            .unwrap()
            .adopt(&self.ids, self.rigs[i].crew_capacity[0].as_mut().unwrap())?;
        let b = prepared[1]
            .take()
            .unwrap()
            .adopt(&self.ids, self.rigs[i].crew_capacity[1].as_mut().unwrap())?;
        {
            let r = &mut self.rigs[i];
            r.crew_authority
                .release(&mut r.vehicle, [a.lease(), b.lease()])?;
        }
        let people = [a.id(), b.id()];
        self.crew.push(a);
        self.crew.push(b);
        self.rigs[i].policy.crew_left();
        self.event(Event::CrewOut {
            car: memo.car.id,
            people,
        })
    }
    fn retire_person(&mut self, id: CityActorId) {
        #[cfg(feature = "rapier-physics")]
        self.r2_people.retired(id);
        #[cfg(not(feature = "rapier-physics"))]
        let _ = id;
    }
    pub fn retired_before_contacts(&self, id: CityActorId) -> bool {
        self.retired.contains(&Some(id))
    }
    pub fn take_impacts(
        &mut self,
    ) -> impl Iterator<Item = (native_motion::Key, native_car::Impacts)> {
        self.impacts.iter_mut().filter_map(Option::take)
    }
    pub fn install_r2_movers(
        &mut self,
        epoch: u64,
        sequence: u64,
        ids: impl Iterator<Item = CityActorId>,
    ) -> Result<(), NetworkError> {
        if epoch == 0 || sequence == 0 {
            return Err(NetworkError::Invalid("medical R2 owner stamp"));
        }
        let mut keys = [None; ambulance::RETAINED_RIGS];
        for (i, id) in ids.enumerate() {
            if i == keys.len() || keys[..i].contains(&Some(id)) || self.vehicle(id).is_none() {
                return Err(NetworkError::Invalid("medical R2 actual full-ID mover set"));
            }
            keys[i] = Some(id);
        }
        for r in &self.rigs {
            if let Some(m) = r.vehicle.car.external_motion
                && (m.owner != epoch
                    || m.sequence != sequence
                    || m.wheel_count != 4
                    || !m.valid_wheels()
                    || !keys.contains(&Some(r.vehicle.id()))
                    || r.vehicle.car.physical.is_some())
            {
                return Err(NetworkError::Invalid("medical R2 actual readback"));
            }
        }
        self.r2_movers = Some((epoch, sequence, keys));
        Ok(())
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub fn pictures_into(&mut self,member:usize,life_size:bool,visible:impl Fn(&Medic)->bool,packets:&mut crate::native_service_packets::Packets)->Result<(),NetworkError>{
        if member>=2{return Err(NetworkError::Invalid("actual medical role"));}packets.clear();
        for medic in self.crew.iter().filter(|m|usize::from(m.policy.member)==member){if !visible(medic){continue;}let packet=self.scratch.packet(&self.assets,medic,life_size).map_err(|_|NetworkError::Invalid("medical actual Source picture"))?;packets.push(medic.id(),packet)?;}Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_ambulance","retained_invoice":self.charged_bytes,"retained_ceiling":RUNTIME_BYTES,"stamp":self.completed,"totals":{"dispatched":self.totals[0],"crew_out":self.totals[1],"revived":self.totals[2],"loaded":self.totals[3],"returned":self.totals[4],"retired":self.totals[5],"taken":self.totals[6]},"last_case":self.last_case,"held_prefix":self.credit.map(|c|c.stamp),
            "hold":self.hold,"fault":self.fault.map(|e|format!("{e:?}")),"calls":self.calls.iter().map(|c|serde_json::json!({"patient":c.call.patient,"waited":c.call.waited,"roads":c.call.roads})).collect::<Vec<_>>(),
            "rigs":self.rigs.iter().map(|r|serde_json::json!({"id":r.vehicle.id(),"patient":r.patient.id,"point":[r.vehicle.car.x,r.vehicle.car.y],"h":r.vehicle.car.h,"height":r.vehicle.support.height,"level":r.vehicle.support.level,"speed":r.vehicle.car.speed(),"entry_points":r.vehicle.car.interaction_vehicle().geometry.doors.iter().map(|d|{let v=r.vehicle.car.interaction_vehicle();v.beside(*d,0.8)}).collect::<Vec<_>>(),"phase":r.policy.phase,"crew":r.policy.crew_aboard,"wrecked":r.policy.wrecked,"treated":r.policy.treated,"load":r.policy.load,"controls":r.controls,"wheel_picture":WheelPicture::from_car(&r.vehicle.car)})).collect::<Vec<_>>(),
            "crew":self.crew.iter().map(|m|serde_json::json!({"id":m.id(),"car":m.memo.car.id,"member":m.policy.member,"point":m.policy.point,"animation":m.policy.animation,"revision":m.revision,"down":m.policy.down,"back":m.policy.back,"chase":m.policy.chase})).collect::<Vec<_>>(),"events":self.events})
    }
}
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Presentation/continuation of an actual sealed same-body Source burn only.
/// Constructors and player admission retain their strict unburnt whitelist.
pub(crate) fn source_body(id:CityActorId,car:&Car)->bool{CityVehicle::supported_ambulance_body(car)||car.source_burn_owner().is_some_and(|(_,key)|key==sop_core::fire::Key::City(id))&&car.four_wheel().is_some_and(|p|p.class==sop_core::vehicle::FourWheelClass::Ambulance)&&sop_core::vehicle::matches_car(car)}
