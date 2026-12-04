//! Actual missions.ts pickUp/dropOff over the existing native Crowd owner.
//! NativeKnown collision/streaming profile; no independent movement or seat.
use crate::{
    native_crowd::{NativeCrowd, mission::MissionToken},
    native_motion::Key,
};
use sop_core::{
    city_identity::CityActorId,
    crowd::{Person, State, Wardrobe},
    driving::Car,
    interaction::distance,
    network::{NetworkError, WalkGraph},
    play::Ground,
    taxi_mission::{Error, Failure, Outcome, PassengerStep, Plan},
};
const MAX_WORK: usize = 100_000;
// Conservative regular native support/pose callback allowance (cohort <=8),
// separate from exact source spawn/stand query counts; no extra host budget.
const NATIVE_OVERHEAD: usize = 4096;
/// Must inspect the actual retained all-Look figure/wardrobe resources. No
/// optional/default implementation or cycle-gameplay flag authorizes admission.
pub trait RenderReady {
    fn preflight(&mut self) -> Result<(), Error>;
    /// Actual aggregate people pictures, including mounted/retained/pending
    /// obligations. Legacy single-passenger proofs do not authorize two contacts.
    fn preflight_people(&mut self, _required: usize) -> Result<(), Error> {
        Err(Error::Unready("aggregate people renderer capacity"))
    }
    /// Opaque CPU asset identity, captured privately by the accepted handoff
    /// owner ONLY after successful real GPU/aggregate admission.
    fn admission_owner(&self) -> Option<sop_world::models::ModelIdentity> {
        None
    }
    /// Accepted handoff continuity only. General passengers and new admission
    /// retain the strict ordinary person/preflight path.
    fn retained_person(
        &mut self,
        _owner: &sop_world::models::ModelIdentity,
        _person: &Person,
    ) -> bool {
        false
    }
    fn person(&mut self, person: &Person) -> bool;
}
pub struct ActualCar<'a> {
    pub key: Key,
    pub car: &'a Car,
}
pub struct Context<'a, G> {
    pub graph: &'a WalkGraph,
    pub ground: &'a G,
    pub crowd: &'a mut NativeCrowd,
    pub me: [f64; 2],
    pub car: Option<ActualCar<'a>>,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub render: &'a mut dyn RenderReady,
}
#[derive(Clone, Copy)]
struct Pending {
    point: [f64; 2],
    depart: Option<[f64; 2]>,
}
#[derive(Clone, Copy, serde::Serialize)]
struct SourceRelease {
    run: u64,
    person: CityActorId,
    exists: bool,
    state: Option<State>,
    time: Option<f64>,
    point: Option<[f64; 2]>,
}
pub struct NativeMissionPassenger {
    token: Option<MissionToken>,
    run: Option<u64>,
    pickup: Option<CityActorId>,
    stand: Option<[f64; 2]>,
    boarding: f64,
    pending: Option<Pending>,
    fault: Option<Error>,
    last_work: usize,
    hold: Option<&'static str>,
    spawned: usize,
    retired: usize,
    last_release: Option<SourceRelease>,
}
impl Default for NativeMissionPassenger {
    fn default() -> Self {
        Self::new()
    }
}
fn net(e: NetworkError) -> Error {
    match e {
        NetworkError::Invalid(s) => Error::Invalid(s),
        NetworkError::Limit(s) => Error::Limit(s),
    }
}
impl NativeMissionPassenger {
    pub fn new() -> Self {
        Self {
            token: None,
            run: None,
            pickup: None,
            stand: None,
            boarding: 0.,
            pending: None,
            fault: None,
            last_work: 0,
            hold: None,
            spawned: 0,
            retired: 0,
            last_release: None,
        }
    }
    /// Call LAST in actual accept preflight. protected_ejections is the host's
    /// genuine mounted NPC obligations, never zero for unavailable owners.
    pub fn reserve(
        &mut self,
        crowd: &mut NativeCrowd,
        graph: &WalkGraph,
        protected_ejections: usize,
        render: &mut dyn RenderReady,
    ) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if self.token.is_some() {
            return Err(Error::Invalid("mission already reserved"));
        }
        render.preflight()?;
        self.token = Some(crowd.reserve_mission(graph, protected_ejections).map_err(
            |e| match e {
                NetworkError::Limit(s) => Error::Unready(s),
                _ => net(e),
            },
        )?);
        self.spawned = 0;
        self.retired = 0;
        self.last_release = None;
        Ok(())
    }
    fn token(&self) -> Result<&MissionToken, Error> {
        self.token
            .as_ref()
            .ok_or(Error::Unready("mission capacity reservation"))
    }
    fn bind(&mut self, run: u64) -> Result<(), Error> {
        if run == 0 || self.run.is_some_and(|r| r != run) {
            return Err(Error::Invalid("foreign mission run"));
        }
        self.token()?;
        self.run = Some(run);
        Ok(())
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    pub fn reserved(&self) -> bool {
        self.token.is_some()
    }
    /// Actual source step.at. The scheduler/host must suppress this during its
    /// briefing/offer/idle states, whose source steps have no world target.
    pub fn step_at(
        &self,
        step: PassengerStep,
        plan: &Plan,
        crowd: &NativeCrowd,
    ) -> Result<Option<[f64; 2]>, Error> {
        self.step_at_point(
            step,
            match step {
                PassengerStep::Pickup => [plan.from().x, plan.from().y],
                PassengerStep::Dropoff => [plan.to().x, plan.to().y],
            },
            crowd,
        )
    }
    /// Same Source actor/role, with an authenticated Source meeting callback's
    /// current point. Legacy static Taxi wrappers remain unchanged.
    pub fn step_at_point(
        &self,
        step: PassengerStep,
        at: [f64; 2],
        crowd: &NativeCrowd,
    ) -> Result<Option<[f64; 2]>, Error> {
        let Some(token) = &self.token else {
            return Ok(None);
        };
        if step == PassengerStep::Pickup {
            if let Some(person) = crowd
                .mission_person(token)
                .map_err(net)?
                .filter(|p| Some(p.id) == self.pickup)
            {
                return Ok(Some([person.x, person.y]));
            }
            return Ok(Some(at));
        }
        Ok(Some(at))
    }
    pub fn demand(&self, step: PassengerStep, plan: &Plan) -> [f64; 2] {
        self.demand_at(
            step,
            match step {
                PassengerStep::Pickup => [plan.from().x, plan.from().y],
                PassengerStep::Dropoff => [plan.to().x, plan.to().y],
            },
        )
    }
    pub fn demand_at(&self, step: PassengerStep, at: [f64; 2]) -> [f64; 2] {
        self.pending.map(|p| p.point).unwrap_or_else(|| match step {
            PassengerStep::Pickup => self.stand.unwrap_or(at),
            PassengerStep::Dropoff => at,
        })
    }
    pub fn tick<G: Ground>(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
        cargo: Option<Key>,
        dt: f64,
        c: &mut Context<'_, G>,
    ) -> Result<Outcome<Key>, Error> {
        self.tick_at_with_radius(
            run,
            step,
            (match step {
                PassengerStep::Pickup => [plan.from().x, plan.from().y],
                PassengerStep::Dropoff => [plan.to().x, plan.to().y],
            },plan.dropoff_radius()),
            cargo,
            dt,
            c,
        )
    }
    pub fn tick_at<G: Ground>(
        &mut self,
        run: u64,
        step: PassengerStep,
        at: [f64; 2],
        cargo: Option<Key>,
        dt: f64,
        c: &mut Context<'_, G>,
    ) -> Result<Outcome<Key>, Error> {
        self.tick_at_with_radius(run,step,(at,14.),cargo,dt,c)
    }
    fn tick_at_with_radius<G:Ground>(&mut self,run:u64,step:PassengerStep,(at,dropoff_radius):([f64;2],f64),cargo:Option<Key>,dt:f64,c:&mut Context<'_,G>)->Result<Outcome<Key>,Error>{
        if !matches!(dropoff_radius,14.|30.){return Err(Error::Invalid("actual mission dropoff radius"));}
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        if !dt.is_finite() || dt < 0. || dt > 0.1 || !c.me.into_iter().chain(at).all(f64::is_finite)
        {
            return Err(Error::Invalid("native mission frame"));
        }
        if c.car.as_ref().is_some_and(|a| {
            [
                a.car.x,
                a.car.y,
                a.car.h,
                a.car.vx,
                a.car.vy,
                a.car.dimensions().width,
            ]
            .into_iter()
            .any(|v| !v.is_finite())
                || a.car.dimensions().width <= 0.
        }) {
            return Err(Error::Invalid("native mission actual car"));
        }
        self.bind(run)?;
        self.last_work = NATIVE_OVERHEAD;
        self.hold = None;
        let out = self.tick_inner(step, at, cargo, dt, c,dropoff_radius);
        if let Err(e) = out {
            self.fault = Some(e)
        }
        out
    }
    fn spawn<G: Ground>(
        &mut self,
        p: Pending,
        c: &mut Context<'_, G>,
    ) -> Result<Option<CityActorId>, Error> {
        let t = self.token()?;
        let was_pending = c.crowd.mission_pending(t).map_err(net)?;
        if self.last_work >= MAX_WORK {
            return Err(Error::Limit("native mission work"));
        }
        let id = c
            .crowd
            .spawn_mission(
                t,
                c.graph,
                c.ground,
                p.point,
                c.wardrobe,
                c.random,
                &mut |who| c.render.person(who),
                MAX_WORK - self.last_work,
            )
            .map_err(net)?;
        if !was_pending {
            self.last_work = self
                .last_work
                .checked_add(c.crowd.mission_work())
                .ok_or(Error::Limit("native mission work"))?
        }
        if let Some(id) = id {
            self.spawned += 1;
            self.pending = None;
            Ok(Some(id))
        } else {
            self.pending = Some(p);
            self.hold = Some("actual appearance/support unavailable");
            Ok(None)
        }
    }
    fn tick_inner<G: Ground>(
        &mut self,
        step: PassengerStep,
        at: [f64; 2],
        cargo: Option<Key>,
        dt: f64,
        c: &mut Context<'_, G>,
        dropoff_radius:f64,
    ) -> Result<Outcome<Key>, Error> {
        // A retained actual constructor is never rerolled or retargeted while
        // its required model/support readiness is resolved.
        if let Some(p) = self.pending {
            let Some(id) = self.spawn(p, c)? else {
                return Ok(Outcome::Pending);
            };
            if let Some(v) = p.depart {
                c.crowd.depart_mission(self.token()?, v).map_err(net)?;
                return Ok(Outcome::Done { cargo: None });
            }
            self.pickup = Some(id);
        }
        match step {
            PassengerStep::Pickup => {
                let d0 = distance(c.me[0] - at[0], c.me[1] - at[1]);
                let mut p = c
                    .crowd
                    .mission_person(self.token()?)
                    .map_err(net)?
                    .filter(|p| Some(p.id) == self.pickup);
                if p.is_none() {
                    self.pickup = None
                }
                if d0 > 110. || !c.ground.ready(at[0], at[1]) {
                    if p.is_some() && d0 > 140. {
                        c.crowd.retire_mission(self.token()?).map_err(net)?;
                        self.pickup = None;
                        self.retired += 1;
                    }
                    self.hold = Some("source distant/unloaded pickup");
                    return Ok(Outcome::Pending);
                }
                if self.stand.is_none() {
                    let mut unavailable = false;
                    let mut queries = 0usize;
                    let point = sop_world::placement::nearest_walkable(
                        |x, y| {
                            queries += 1;
                            if queries > MAX_WORK {
                                anyhow::bail!("mission stand work")
                            }
                            if !c.ground.ready(x, y) {
                                unavailable = true;
                                anyhow::bail!("mission stand support unavailable")
                            }
                            Ok(c.ground.base_cell(x, y))
                        },
                        at[0],
                        at[1],
                        20.,
                    );
                    self.last_work = NATIVE_OVERHEAD + queries;
                    if unavailable {
                        self.hold = Some("native stand search coverage unavailable");
                        return Ok(Outcome::Pending);
                    }
                    self.stand = Some(point.map_err(|_| Error::Invalid("source stand query"))?);
                }
                if p.is_none() {
                    let Some(id) = self.spawn(
                        Pending {
                            point: self.stand.expect("stand"),
                            depart: None,
                        },
                        c,
                    )?
                    else {
                        return Ok(Outcome::Pending);
                    };
                    self.pickup = Some(id);
                    p = c.crowd.mission_person(self.token()?).map_err(net)?;
                }
                let p = p.ok_or(Error::Invalid("admitted mission person absent"))?;
                if p.state == State::Down {
                    return Ok(
                        if self.boarding > 0. || distance(c.me[0] - p.x, c.me[1] - p.y) < 8. {
                            Outcome::Failed(Failure::PassengerKnocked)
                        } else {
                            Outcome::Pending
                        },
                    );
                }
                if p.held {
                    self.hold = Some("native mission person support held");
                    return Ok(Outcome::Pending);
                }
                let d = c
                    .car
                    .as_ref()
                    .map_or(f64::INFINITY, |a| distance(a.car.x - p.x, a.car.y - p.y));
                if self.boarding == 0. {
                    c.crowd
                        .wait_mission(self.token()?, self.stand.expect("stand"), c.me, c.ground)
                        .map_err(net)?;
                    if c.car.as_ref().is_some_and(|a| a.car.speed() < 1.2) && d < 10. {
                        self.boarding = dt
                    }
                    return Ok(Outcome::Pending);
                }
                self.boarding += dt;
                if c.car.as_ref().is_none_or(|a| a.car.speed() > 2.5) || d > 16. {
                    self.boarding = 0.;
                    return Ok(Outcome::Pending);
                }
                let a = c.car.as_ref().expect("car");
                if d < a.car.dimensions().width / 2. + 0.9 || self.boarding > 6. {
                    c.crowd.retire_mission(self.token()?).map_err(net)?;
                    self.retired += 1;
                    self.pickup = None;
                    return Ok(Outcome::Done { cargo: Some(a.key) });
                }
                c.crowd
                    .approach_mission(self.token()?, [a.car.x, a.car.y])
                    .map_err(net)?;
                Ok(Outcome::Pending)
            }
            PassengerStep::Dropoff => {
                let Some(a) = &c.car else {
                    return Ok(Outcome::Pending);
                };
                if Some(a.key) != cargo
                    || a.car.speed() > 1.2
                    || distance(a.car.x - at[0], a.car.y - at[1]) > dropoff_radius
                {
                    return Ok(Outcome::Pending);
                }
                let lx = -a.car.h.sin();
                let ly = a.car.h.cos();
                let off = a.car.dimensions().width / 2. + 0.8;
                for side in [-1., 1.] {
                    let point = [a.car.x + lx * side * off, a.car.y + ly * side * off];
                    self.last_work += 1;
                    if !c.ground.ready(point[0], point[1]) {
                        self.hold = Some("native dropoff side coverage unavailable");
                        return Ok(Outcome::Pending);
                    }
                    if c.ground.base_cell(point[0], point[1]) != 0 {
                        continue;
                    }
                    let v = [lx * side * 1.6, ly * side * 1.6];
                    if self
                        .spawn(
                            Pending {
                                point,
                                depart: Some(v),
                            },
                            c,
                        )?
                        .is_none()
                    {
                        return Ok(Outcome::Pending);
                    }
                    c.crowd.depart_mission(self.token()?, v).map_err(net)?;
                    break;
                }
                Ok(Outcome::Done { cargo: None })
            }
        }
    }
    /// Called by the source scheduler for every begun passenger step on stop.
    /// No implicit reservation release here: the source stop can call both.
    pub fn end_step<G: Ground>(
        &mut self,
        run: u64,
        step: PassengerStep,
        c: &mut Context<'_, G>,
    ) -> Result<(), Error> {
        if self.fault.is_some() {
            return Err(Error::Faulted);
        }
        let out = self.end_step_inner(run, step, c);
        if let Err(e) = out
            && !matches!(e, Error::Unready(_))
        {
            self.fault = Some(e)
        }
        out
    }
    fn end_step_inner<G: Ground>(
        &mut self,
        run: u64,
        step: PassengerStep,
        c: &mut Context<'_, G>,
    ) -> Result<(), Error> {
        self.last_work = NATIVE_OVERHEAD;
        self.bind(run)?;
        if let Some(p) = self.pending {
            let Some(id) = self.spawn(p, c)? else {
                return Err(Error::Unready(
                    "pending passenger release needs actual appearance/support",
                ));
            };
            if let Some(v) = p.depart {
                c.crowd.depart_mission(self.token()?, v).map_err(net)?
            } else {
                self.pickup = Some(id);
                c.crowd
                    .wait_mission(
                        self.token()?,
                        self.stand.ok_or(Error::Invalid("pending pickup stand"))?,
                        c.me,
                        c.ground,
                    )
                    .map_err(net)?;
            }
        }
        if step == PassengerStep::Pickup && self.pickup.is_some() {
            let id = self.pickup.expect("source pickup reference");
            c.crowd
                .release_waiting_mission(self.token()?)
                .map_err(net)?;
            let actual = c
                .crowd
                .contact_people()
                .find(|(key, _, _)| *key == id)
                .map(|(_, p, _)| (p.state, p.time, [p.x, p.y]));
            self.last_release = Some(SourceRelease {
                run,
                person: id,
                exists: actual.is_some(),
                state: actual.map(|v| v.0),
                time: actual.map(|v| v.1),
                point: actual.map(|v| v.2),
            });
            self.pickup = None;
        }
        Ok(())
    }
    /// After source stop has called every begun step's end. An actual waiting
    /// or departed person stays in Crowd; a vacant future lease is dropped.
    pub fn release(&mut self, crowd: &mut NativeCrowd) -> Result<(), Error> {
        if self.pending.is_some() || self.pickup.is_some() {
            return Err(Error::Unready("source passenger cleanup required"));
        }
        if let Some(t) = &self.token {
            crowd.finish_mission(t).map_err(net)?
        }
        let last_release = self.last_release;
        let spawned = self.spawned;
        let retired = self.retired;
        *self = Self::new();
        self.last_release = last_release;
        self.spawned = spawned;
        self.retired = retired;
        Ok(())
    }
    pub fn reset_epoch(&mut self, crowd: &mut NativeCrowd) -> Result<(), Error> {
        if let Some(t) = &self.token {
            crowd.abandon_mission_epoch(t).map_err(net)?
        }
        *self = Self::new();
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_source_mission_passenger","reserved":self.token.is_some(),"run":self.run,"pickup_person":self.pickup,"stand":self.stand,"boarding":self.boarding,"pending":self.pending.map(|p|p.point),"hold":self.hold,"spawned":self.spawned,"retired":self.retired,"last_release":self.last_release,"work":self.last_work,"fault":self.fault.map(|e|e.to_string()),"logical_bytes":std::mem::size_of::<Self>()})
    }
}
