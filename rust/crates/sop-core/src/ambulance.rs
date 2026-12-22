//! Source ambulance.ts policy. The native owner retains the actual City leases,
//! patient, support, renderer and sole car mover. These helpers never step a car.
use crate::{
    city_identity::CityActorId,
    crowd::{Person, State as PersonState},
    driving::{Car, Controls},
    network::{NetworkError, Point, clamp},
    police::{self, Aim, Driver, Follower, Way},
};

pub const ACTIVE_RIGS: usize = 2;
pub const RETAINED_RIGS: usize = ACTIVE_RIGS + 2;
pub const CREW_PER_RIG: usize = 2;
pub const TREAT_SECONDS: f64 = 9.;
pub const PATIENT_REACH: f64 = 900.;
pub const CALL_GIVE_UP: f64 = 60.;
pub const WRECK_DAMAGE: f64 = 80.;

#[test]
fn patient_sight_requires_both_the_last_ten_metres_and_a_distant_patient() {
    // The full segment is eligible for projection even from station zero.
    let path = crate::network::Polyline::new(vec![[0., 0.], [100., 0.]]).unwrap();
    for (x, gap, expected) in [(0., 80., false), (90., 40., false), (91., 18., false), (91., 18.1, true)] {
        let c = Driver { point: [x, 0.], heading: 0., forward_speed: 4. };
        let mut f = Follower::default();
        let s = f.projection(&path, c.point).s;
        assert_eq!(needs_sight(path.length() - s, gap), expected);
        police::along(c, &mut f, &path, &[], 26., 14.).unwrap();
        assert_eq!(s, f.station);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Go,
    Work,
    Leave,
}
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub patient: CityActorId,
    pub waited: f64,
    pub roads: bool,
}

/// A read-only reference memo, not another person, lease or collision body.
/// Source Rig retains its patient reference after crowd.retire. Native refreshes
/// a live full ID from the same Crowd; after actual retirement this memo is only
/// the crew's former target for their ordinary walk-away policy.
#[derive(Clone, Copy, Debug)]
pub struct PatientTarget {
    pub id: CityActorId,
    pub point: Point,
    pub heading: f64,
    pub hurt: bool,
    pub grave: bool,
}
impl PatientTarget {
    pub fn from_person(id: CityActorId, p: &Person) -> Self {
        Self {
            id,
            point: [p.x, p.y],
            heading: p.heading,
            hurt: p.hurt.is_some(),
            grave: p.grave,
        }
    }
    pub fn needs_call(person: &Person, me: Point) -> bool {
        person.hurt.is_some()
            && person.state == PersonState::Down
            && distance([person.x, person.y], me) <= PATIENT_REACH
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PatientAction {
    Revive(CityActorId),
    Carry {
        patient: CityActorId,
        point: Option<Point>,
        heading: Option<f64>,
        take: bool,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct Bearer {
    pub id: CityActorId,
    pub point: Point,
    pub heading: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct CrewObservation {
    /// Source counts its actual rig members at their own reachable treatment
    /// spots (or the explicit7m/30m stuck fallback), before this frame's walk.
    pub treating: usize,
    pub outside: bool,
    pub bearers: [Option<Bearer>; CREW_PER_RIG],
}
pub struct Rig {
    pub vehicle: CityActorId,
    pub patient: CityActorId,
    pub phase: Phase,
    pub follower: Follower,
    pub path: Option<Way>,
    pub time: f64,
    pub wrecked: bool,
    pub crew_aboard: bool,
    pub goal: Point,
    pub mark: Point,
    pub astray: bool,
    pub direct: bool,
    pub roads: bool,
    pub treated: f64,
    pub done: f64,
    pub load: f64,
    pub carried: bool,
}
/// Routing/body queries borrow the actual prepared graph/Ground consumers.
/// Native preflights required data before granting this Source phase credit;
/// an implementation must not turn unavailable ground into empty cells.
pub enum Replan {
    NoRoadside,
    Path(Option<Way>),
}
pub trait Roads {
    fn sees(&mut self, from: Point, to: Point) -> Result<bool, NetworkError>;
    fn to_patient(
        &mut self,
        car: &Car,
        patient: Point,
        roads: bool,
    ) -> Result<Replan, NetworkError>;
    fn way_out(&mut self, car: &Car) -> Result<Option<Way>, NetworkError>;
    fn red_against(&mut self, point: Point, heading: f64, far: f64) -> Result<bool, NetworkError>;
}
pub struct RigStep {
    pub controls: Controls,
    pub get_out: bool,
    pub patient_action: Option<PatientAction>,
    pub carry: bool,
    pub dismiss_crew: bool,
    pub back_bearers: bool,
}
fn needs_sight(remaining: f64, gap: f64) -> bool {
    remaining < 10. && gap > 18.
}

impl Rig {
    /// Match the projection along() will accept before it considers a direct approach.
    pub fn needs_patient_sight(&self, point: Point, target: Point) -> bool {
        self.phase == Phase::Go && !self.wrecked && self.path.as_ref().is_some_and(|p| {
            let path = p.line();
            needs_sight(path.length() - self.follower.projection(path, point).s, distance(point, target))
        })
    }

    pub fn new(
        vehicle: CityActorId,
        patient: PatientTarget,
        car: &Car,
        path: Way,
        roads: bool,
    ) -> Self {
        Self {
            vehicle,
            patient: patient.id,
            phase: Phase::Go,
            follower: Follower {
                replan: 2.,
                ..Default::default()
            },
            path: Some(path),
            time: 0.,
            wrecked: false,
            crew_aboard: true,
            goal: patient.point,
            mark: [car.x, car.y],
            astray: false,
            direct: false,
            roads,
            treated: 0.,
            done: 0.,
            load: 0.,
            carried: false,
        }
    }
    pub fn leave(&mut self, car: &Car, roads: &mut impl Roads) -> Result<(), NetworkError> {
        self.phase = Phase::Leave;
        self.time = 0.;
        self.path = roads.way_out(car)?;
        self.follower.station = 0.;
        Ok(())
    }
    /// Exactly one Source policy phase. Controls are consumed by the existing
    /// next-intent/R2-or-legacy authority; this method publishes no pose.
    pub fn drive(
        &mut self,
        car: &Car,
        patient: PatientTarget,
        crew: CrewObservation,
        dt: f64,
        roads: &mut impl Roads,
    ) -> Result<RigStep, NetworkError> {
        check_dt(dt)?;
        if patient.id != self.patient
            || crew.treating > CREW_PER_RIG
            || !crate::traffic::CityVehicle::supported_ambulance_body(car)
            || !patient
                .point
                .into_iter()
                .chain([patient.heading])
                .all(f64::is_finite)
            || crate::driving::body_contact::validate(car).is_err()
        {
            return Err(NetworkError::Invalid("actual ambulance policy owners"));
        }
        for b in crew.bearers.iter().flatten() {
            if !b.point.into_iter().chain([b.heading]).all(f64::is_finite)
                || crew
                    .bearers
                    .iter()
                    .flatten()
                    .filter(|v| v.id == b.id)
                    .count()
                    != 1
            {
                return Err(NetworkError::Invalid("ambulance actual bearer snapshot"));
            }
        }
        self.follower.replan -= dt;
        let body = Driver {
            point: [car.x, car.y],
            heading: car.h,
            forward_speed: forward_speed(car),
        };
        let mut get_out = false;
        let mut patient_action = None;
        let mut carry = false;
        let mut dismiss_crew = false;
        let mut back_bearers = false;
        let mut aim;
        match self.phase {
            Phase::Go => {
                let was = self.follower.replan;
                aim = if let Some(path) = &self.path {
                    police::along(body, &mut self.follower, path.line(), path.foot(), 26., 14.)?
                } else {
                    Aim {
                        point: patient.point,
                        speed: 8.,
                    }
                };
                if self.follower.replan < was {
                    self.astray = true;
                }
                let gap = distance(body.point, patient.point);
                if self
                    .path
                    .as_ref()
                    .is_some_and(|p| needs_sight(p.line().length() - self.follower.station, gap))
                    && roads.sees(body.point, patient.point)?
                {
                    self.path = None;
                    self.direct = true;
                }
                if let Some(path) = &self.path {
                    aim.speed = aim.speed.min(clamp(
                        (path.line().length() - self.follower.station - 4.) * 0.9,
                        0.,
                        26.,
                    ));
                }
                if gap < 9. {
                    aim.speed = 0.;
                }
                if distance(body.point, self.mark) > 4. {
                    self.mark = body.point;
                    self.time = 0.;
                } else {
                    self.time += dt;
                }
                if self.time > 5.
                    && !self.roads
                    && self.path.as_ref().is_some_and(|p| !p.foot().is_empty())
                {
                    self.roads = true;
                    self.astray = true;
                    self.follower.replan = -1.;
                }
                if self.follower.replan < 0. {
                    if (self.path.is_none() && !self.direct
                        || self.astray
                        || distance(patient.point, self.goal) > 10.)
                        && let Replan::Path(path) =
                            roads.to_patient(car, patient.point, self.roads)?
                    {
                        self.path = path;
                        self.follower.station = 0.;
                        self.goal = patient.point;
                        self.direct = false;
                    }
                    self.astray = false;
                    self.follower.replan = 3.;
                }
                if !patient.hurt {
                    self.leave(car, roads)?;
                } else if forward_speed(car).abs() < 2.5
                    && (gap < 9.
                        || self
                            .path
                            .as_ref()
                            .is_some_and(|p| p.line().length() - self.follower.station < 8.)
                        || gap < 18. && self.time > 2.5
                        || gap < 70. && self.time > 6.)
                {
                    self.phase = Phase::Work;
                    self.time = 0.;
                    get_out = true;
                }
            }
            Phase::Work => {
                aim = Aim {
                    point: [car.x + car.h.cos(), car.y + car.h.sin()],
                    speed: 0.,
                };
                self.time += dt;
                if patient.hurt && !self.carried && self.load == 0. {
                    self.treated += dt * crew.treating as f64 / CREW_PER_RIG as f64;
                    if self.treated >= TREAT_SECONDS {
                        if patient.grave {
                            self.load = 1.;
                        } else {
                            patient_action = Some(PatientAction::Revive(patient.id));
                        }
                    }
                }
                carry = self.load != 0. && !self.carried;
                if carry {
                    self.load += dt;
                    let n = crew.bearers.iter().flatten().count();
                    let point = (n > 0).then(|| {
                        [0, 1].map(|axis| {
                            crew.bearers
                                .iter()
                                .flatten()
                                .map(|b| b.point[axis])
                                .sum::<f64>()
                                / n as f64
                        })
                    });
                    let heading = crew
                        .bearers
                        .iter()
                        .flatten()
                        .next()
                        .map(|b| b.heading + std::f64::consts::FRAC_PI_2);
                    let rear = self.rear(car);
                    let take = n == 0
                        || self.load > 50.
                        || crew
                            .bearers
                            .iter()
                            .flatten()
                            .all(|b| distance(b.point, rear) < 2.2);
                    if take {
                        self.carried = true;
                        self.load = 0.;
                        back_bearers = true;
                    }
                    patient_action = Some(PatientAction::Carry {
                        patient: patient.id,
                        point,
                        heading,
                        take,
                    });
                }
                if !patient.hurt
                    || self.carried
                    || matches!(patient_action, Some(PatientAction::Revive(_)))
                {
                    self.done += dt;
                    dismiss_crew = self.done > 20.;
                }
                if (!crew.outside || dismiss_crew) && !self.crew_aboard {
                    self.crew_aboard = true;
                    self.leave(car, roads)?;
                }
            }
            Phase::Leave => {
                aim = if let Some(path) = &self.path {
                    police::along(body, &mut self.follower, path.line(), path.foot(), 24., 14.)?
                } else {
                    Aim {
                        point: [car.x + car.h.cos() * 20., car.y + car.h.sin() * 20.],
                        speed: 10.,
                    }
                };
                if let Some(path) = &self.path {
                    aim.speed = aim.speed.min(clamp(
                        (path.line().length() - self.follower.station - 4.) * 0.9,
                        4.,
                        24.,
                    ));
                }
                self.time += dt;
            }
        }
        if !self.crew_aboard || get_out {
            aim.speed = 0.;
        }
        if self.phase == Phase::Go && roads.red_against(body.point, car.h, 22.)? {
            aim.speed = aim.speed.min(5.);
        }
        let mut controls = police::pedals(body, &mut self.follower, aim, dt)?;
        controls.handbrake = aim.speed == 0. && forward_speed(car).abs() < 3.;
        Ok(RigStep {
            controls,
            get_out,
            patient_action,
            carry,
            dismiss_crew,
            back_bearers,
        })
    }
    /// Commit only after the actual two lease/model/support consumers exist.
    pub fn crew_left(&mut self) {
        self.crew_aboard = false;
    }
    pub fn rear(&self, car: &Car) -> Point {
        let d = car.dimensions().length / 2. + 1.;
        [car.x - car.h.cos() * d, car.y - car.h.sin() * d]
    }
}
fn forward_speed(car: &Car) -> f64 {
    car.vx * car.h.cos() + car.vy * car.h.sin()
}
fn check_dt(dt: f64) -> Result<(), NetworkError> {
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
        return Err(NetworkError::Invalid("ambulance Source dt"));
    }
    Ok(())
}
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[path = "ambulance/medic.rs"]
mod medic;
pub use medic::{CrewPlacement, FootEnvironment, Medic, MedicFrame, MedicalCar, crew_placements};
