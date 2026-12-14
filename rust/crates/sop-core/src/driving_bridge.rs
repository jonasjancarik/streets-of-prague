//! Source Car.overSide only; world preparation and full movement remain host gates.
use super::{Car, Chassis};
use crate::{physical::Rim, support::Overboard};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fault {
    Unready,
    Invalid,
    Limit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    RequiresFourWheel,
    MissingPhysics,
    Unready,
    Invalid,
    Limit,
    Fatal(Fault),
}
impl Error {
    fn fault(self) -> Fault {
        match self {
            Self::Unready => Fault::Unready,
            Self::Limit => Fault::Limit,
            Self::Fatal(c) => c,
            _ => Fault::Invalid,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Surface {
    pub level: Option<i32>,
    pub gz: Option<f64>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Deck {
    pub level: i32,
    pub z: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Shore {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub level: i32,
    pub gz: f64,
}
impl Shore {
    /// Exact historical support, including source _tx/_ty. Do not resample gz.
    pub fn previous_xy(self) -> [f64; 2] {
        [self.x, self.y]
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub overboard: Option<Overboard>,
    pub fall_peak: f64,
    pub last_deck: Option<Deck>,
    pub ashore: Option<Shore>,
    pub splashed: bool,
    pub dropped: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    #[serde(flatten)]
    snapshot: Snapshot,
    fatal: Option<Fault>,
}
impl State {
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot
    }
    pub fn fatal(&self) -> Option<Fault> {
        self.fatal
    }
    pub fn is_default(&self) -> bool {
        let s = self.snapshot;
        s.overboard.is_none()
            && s.fall_peak == 0.
            && s.last_deck.is_none()
            && s.ashore.is_none()
            && !s.splashed
            && s.dropped == 0.
            && self.fatal.is_none()
    }
    pub(super) fn valid(&self) -> bool {
        let s = self.snapshot;
        s.fall_peak.is_finite()
            && s.dropped.is_finite()
            && s.dropped >= 0.
            && s.overboard.is_none_or(|v| v.level > 0 && v.z.is_finite())
            && s.last_deck.is_none_or(|v| v.level > 0 && v.z.is_finite())
            && s.ashore
                .is_none_or(|v| [v.x, v.y, v.h, v.gz].into_iter().all(f64::is_finite))
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Outcomes {
    pub splashed: bool,
    pub dropped: f64,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    /// Exact source return, including -1 for splash (caller preserves move impact).
    pub impact: f64,
    pub shore: Option<Shore>,
}
/// Required live actor providers. None is a known absent source callback, never
/// an unavailable tile. Present dry water is Some(NaN); clear rim Some(Clear).
/// After prepare succeeds, a callback error fatally stops this Car owner.
pub trait World {
    fn prepare(&mut self, car: &Car) -> Result<(), Error>;
    fn surface(&mut self, car: &Car) -> Result<Surface, Error>;
    fn height(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, Error>;
    fn rim(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<Rim>, Error>;
    fn water(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, Error>;
}
#[derive(Clone, Copy, Debug, Deserialize)]
struct Sample {
    z: f64,
    planted: bool,
    contacts: [bool; 4],
    speed: f64,
}
impl Car {
    pub fn bridge(&self) -> Option<&State> {
        self.four_wheel().map(|c| &c.bridge)
    }
    pub(super) fn bridge_ready(&self) -> Result<(), Error> {
        if let Some(c) = self.bridge().and_then(State::fatal) {
            return Err(Error::Fatal(c));
        }
        Ok(())
    }
    pub(super) fn bridge_motion_ready(&self) -> Result<(), Error> {
        self.bridge_ready()?;
        if self
            .bridge()
            .is_some_and(|b| b.snapshot.overboard.is_some())
        {
            return Err(Error::Unready);
        }
        Ok(())
    }
    pub(super) fn mark_bridge_fatal(&mut self, cause: Fault) {
        self.bridge_mut().fatal = Some(cause);
    }
    pub(super) fn clear_bridge_overboard(&mut self) {
        self.bridge_mut().snapshot.overboard = None;
    }
    fn bridge_mut(&mut self) -> &mut State {
        match &mut self.chassis {
            Chassis::FourWheel(c) => &mut c.bridge,
            _ => unreachable!("validated ordinary bridge owner"),
        }
    }
    pub fn take_bridge_outcomes(&mut self) -> Result<Outcomes, Error> {
        self.bridge_ready()?;
        if self.four_wheel().is_none() {
            return Err(Error::RequiresFourWheel);
        }
        let s = &mut self.bridge_mut().snapshot;
        let out = Outcomes {
            splashed: s.splashed,
            dropped: s.dropped,
        };
        s.splashed = false;
        s.dropped = 0.;
        Ok(out)
    }
    /// Actual owned Physics getter snapshot, after the same Car.move owner.
    /// This does not run movement, invent a landing, or apply external Support.
    pub fn over_side(
        &mut self,
        world: &mut impl World,
        touch_driving: bool,
    ) -> Result<Step, Error> {
        self.bridge_ready()?;
        if self.four_wheel().is_none() {
            return Err(Error::RequiresFourWheel);
        }
        let ph = self.physical.as_ref().ok_or(Error::MissingPhysics)?;
        let sample = Sample {
            z: self.origin[2],
            planted: ph.planted(),
            contacts: ph.contacts(),
            speed: ph.speed(),
        };
        self.over_side_sample(world, touch_driving, sample)
    }
    /// Source landing consequences for an externally solved four-wheeler.
    /// The caller owns pose, velocity, contact generation and any recovery.
    /// A negative impact reports the water crossing with the last shore only.
    pub fn external_over_side(&mut self, world:&mut impl World, touch:bool)->Result<Step,Error>{
        self.external_over_side_with_rest(world,touch,0.)
    }
    pub fn external_over_side_with_rest(&mut self,world:&mut impl World,touch:bool,tipped_still:f64)->Result<Step,Error>{
        let read=self.external_motion.ok_or(Error::MissingPhysics)?;
        if self.physical.is_some() || !read.valid_wheels() || read.wheel_count!=4
            || !read.up.is_finite() || !read.linear_velocity.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        let [x,y,z]=read.linear_velocity;
        // car.ts ends overSide before the landing query when a rollover
        // settles on the roof or side. Rapier keeps the same dynamic body.
        if tipped_still>0.6 && read.up<0.5 && crate::damage::length3(x,y,z)<0.35 {
            let [a,b,c]=read.angular_velocity;
            if crate::damage::length3(a,b,c)<0.35 {
                self.bridge_ready()?;
                if self.four_wheel().is_none(){return Err(Error::RequiresFourWheel);}
                self.clear_bridge_overboard();
                return Ok(Step::default());
            }
        }
        self.over_side_sample(world,touch,Sample{
            z:self.origin[2],
            planted:read.up>0.9 && read.wheel_contact.into_iter().all(|v|v),
            contacts:read.wheel_contact,
            speed:crate::damage::length3(x,y,z),
        })
    }
    fn over_side_sample(
        &mut self,
        world: &mut impl World,
        touch: bool,
        ph: Sample,
    ) -> Result<Step, Error> {
        self.bridge_ready()?;
        if self.four_wheel().is_none() {
            return Err(Error::RequiresFourWheel);
        }
        if ![self.x, self.y, self.h, self.damage, ph.z, ph.speed]
            .into_iter()
            .all(f64::is_finite)
            || ph.speed < 0.
        {
            return Err(Error::Invalid);
        }
        world.prepare(self)?;
        let result = self.over_side_prepared(world, touch, ph);
        if let Err(error) = result {
            let cause = error.fault();
            self.bridge_mut().fatal = Some(cause);
            return Err(Error::Fatal(cause));
        }
        result
    }
    fn over_side_prepared(
        &mut self,
        world: &mut impl World,
        touch: bool,
        ph: Sample,
    ) -> Result<Step, Error> {
        let surface = world.surface(self)?;
        if surface.gz.is_some_and(|z| !z.is_finite()) {
            return Err(Error::Invalid);
        }
        let level = surface.level.unwrap_or(0);
        let ground = world.height(self, self.x, self.y)?.unwrap_or(0.);
        if !ground.is_finite() {
            return Err(Error::Invalid);
        }
        if self.bridge().unwrap().snapshot.overboard.is_none() {
            let edge = if level > 0 {
                world.rim(self, self.x, self.y)?
            } else {
                None
            };
            if let Some(Rim::Wall { top, foot, nx, ny }) = edge
                && (![top, foot, nx, ny].into_iter().all(f64::is_finite)
                    || top < foot
                    || (crate::interaction::distance(nx, ny) - 1.).abs() > 1e-6)
            {
                return Err(Error::Invalid);
            }
            let edge = edge.is_some_and(|r| r != Rim::Clear);
            let (x, y, h) = (self.x, self.y, self.h);
            let state = &mut self.bridge_mut().snapshot;
            if edge && state.last_deck.is_some_and(|d| d.level == level) {
                let d = state.last_deck.unwrap();
                state.overboard = Some(Overboard {
                    level: d.level,
                    z: d.z,
                    down: false,
                });
                state.fall_peak = ph.z;
                return Ok(Step::default());
            }
            state.last_deck = (level > 0 && !edge).then_some(Deck {
                level,
                z: surface.gz.unwrap_or(0.),
            });
            if ph.planted && !edge {
                state.ashore = Some(Shore {
                    x,
                    y,
                    h,
                    level,
                    gz: surface.gz.unwrap_or(0.),
                });
            }
            return Ok(Step::default());
        }
        let state = &mut self.bridge_mut().snapshot;
        let over = state.overboard.as_mut().unwrap();
        if !over.down && ph.z < over.z - 1.2 {
            over.down = true;
        }
        state.fall_peak = state.fall_peak.max(ph.z);
        let water = world.water(self, self.x, self.y)?.unwrap_or(f64::NAN);
        if water.is_infinite() {
            return Err(Error::Invalid);
        }
        if water.is_finite() && ph.z < water + 0.3 {
            let state = &mut self.bridge_mut().snapshot;
            let shore = state.ashore;
            state.overboard = None;
            state.last_deck = None;
            if self.external_motion.is_some() {
                // Source directly resets its own body. That operation cannot
                // write through a Rapier readback or claim a completed rescue.
                return Ok(Step { impact:-1., shore });
            }
            self.physical = None;
            self.vx = 0.;
            self.vy = 0.;
            self.w = 0.;
            if let Some(at) = shore {
                self.x = at.x;
                self.y = at.y;
                self.h = at.h;
            }
            self.bridge_mut().snapshot.splashed = true;
            return Ok(Step { impact: -1., shore });
        }
        if ph.z - ground > 1. || (!ph.contacts.into_iter().any(|v| v) && ph.speed > 1.) {
            return Ok(Step::default());
        }
        // car.ts overSide can clear lastDeck while crossing the inner
        // parapet strip: wheels are still on the same deck. Retain the
        // crossing only while real R2 support and the rim agree. The
        // lower surface, damage and water tests keep their Source order.
        if self.external_motion.is_some()
            && ph.contacts.into_iter().any(|v| v)
            && self.bridge().unwrap().snapshot.overboard.is_some_and(|p|
                !p.down && level == p.level && (ground-p.z).abs() < 1.2)
            && matches!(world.rim(self,self.x,self.y)?,Some(Rim::Wall{..}))
        {
            return Ok(Step::default());
        }
        let drop = self.bridge().unwrap().snapshot.fall_peak - ph.z;
        let speed = (2. * 9.81 * drop.max(0.)).sqrt();
        let damage = self.damage
            + if speed > 5. {
                (speed - 5.) * 3. * if touch { 0.7 } else { 0.85 }
            } else {
                0.
            };
        if ![drop, speed, damage].into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        let state = &mut self.bridge_mut().snapshot;
        state.overboard = None;
        state.last_deck = None;
        state.dropped = drop;
        self.damage = damage;
        Ok(Step {
            impact: speed,
            shore: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        driving::{
            Controls, VelocityError,
            motion::{Contact, Impact, ImpactKind, Limits, MotionError, MotionWorld},
        },
        physical::Physics,
        play::Ground,
        vehicle::{self, FourWheelClass},
    };
    use serde_json::Value;
    use std::io::Read;
    #[derive(Deserialize)]
    struct Golden {
        runs: Vec<Run>,
    }
    #[derive(Deserialize)]
    struct Run {
        kind: FourWheelClass,
        name: String,
        touch: bool,
        initial: Snapshot,
        frames: Vec<Frame>,
    }
    #[derive(Deserialize)]
    struct Frame {
        input: Input,
        consumed: Option<OutcomeWire>,
        impact: f64,
        shore: Option<Shore>,
        state: Snapshot,
        body: [f64; 7],
        physical: bool,
        surface: Surface,
        previous: Option<[f64; 2]>,
        queries: Vec<Query>,
    }
    #[derive(Deserialize)]
    struct Input {
        surface: Surface,
        body: [f64; 6],
        ph: Sample,
        height: Option<f64>,
        rim: Option<Rim>,
        water: Value,
        #[serde(default)]
        consume: bool,
    }
    #[derive(Deserialize)]
    struct Query {
        kind: String,
        x: f64,
        y: f64,
        state: Snapshot,
    }
    #[derive(Deserialize)]
    struct OutcomeWire {
        splashed: bool,
        dropped: f64,
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-7, "{a}!={b}");
    }
    fn same(a: &Value, b: &Value) {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
            (Value::Array(a), Value::Array(b)) => {
                assert_eq!(a.len(), b.len());
                for (a, b) in a.iter().zip(b) {
                    same(a, b);
                }
            }
            (Value::Object(a), Value::Object(b)) => {
                assert_eq!(a.len(), b.len());
                for (k, a) in a {
                    same(a, &b[k]);
                }
            }
            _ => assert_eq!(a, b),
        }
    }
    fn snapshot(car: &Car, expected: Snapshot) {
        same(
            &serde_json::to_value(car.bridge().unwrap().snapshot()).unwrap(),
            &serde_json::to_value(expected).unwrap(),
        );
    }
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    struct Oracle<'a> {
        input: &'a Input,
        expected: &'a [Query],
        at: usize,
        surface_calls: usize,
    }
    impl Oracle<'_> {
        fn record(&mut self, car: &Car, kind: &str, x: f64, y: f64) {
            let q = &self.expected[self.at];
            self.at += 1;
            assert_eq!(kind, q.kind);
            close(x, q.x);
            close(y, q.y);
            snapshot(car, q.state);
        }
    }
    impl World for Oracle<'_> {
        fn prepare(&mut self, _: &Car) -> Result<(), Error> {
            Ok(())
        }
        fn surface(&mut self, _: &Car) -> Result<Surface, Error> {
            self.surface_calls += 1;
            Ok(self.input.surface)
        }
        fn height(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, Error> {
            if self.input.height.is_some() {
                self.record(car, "height", x, y);
            }
            Ok(self.input.height)
        }
        fn rim(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<Rim>, Error> {
            if self.input.rim.is_some() {
                self.record(car, "rim", x, y);
            }
            Ok(self.input.rim)
        }
        fn water(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, Error> {
            if !self.input.water.is_null() {
                self.record(car, "water", x, y);
            }
            Ok(match &self.input.water {
                Value::Null => None,
                Value::String(s) if s == "dry" => Some(f64::NAN),
                v => Some(v.as_f64().unwrap()),
            })
        }
    }
    #[test]
    fn actual_source_over_side_snapshot_thresholds_mutation_queries_damage_and_shore() {
        const CAP: usize = 2 * 1024 * 1024;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(
            &include_bytes!("../../../tests/fixtures/car-bridge.json.gz")[..],
        )
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
        assert!(bytes.len() <= CAP);
        let golden: Golden = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(golden.runs.len(), 162);
        let (mut frames, mut queries, mut splashes, mut drops) = (0, 0, 0, 0);
        for run in golden.runs {
            let mut car =
                Car::from_profile(vehicle::profile(run.kind, None).unwrap(), 0., 0., 0.).unwrap();
            car.physical = Some(Box::new(Physics::new(&mut car, &Flat).unwrap()));
            car.damage = 2.;
            car.bridge_mut().snapshot = run.initial;
            for (frame, f) in run.frames.into_iter().enumerate() {
                frames += 1;
                if f.input.consume {
                    let actual = car.take_bridge_outcomes().unwrap();
                    let b = f.consumed.as_ref().unwrap();
                    assert_eq!(actual.splashed, b.splashed);
                    close(actual.dropped, b.dropped);
                }
                [car.x, car.y, car.h, car.vx, car.vy, car.w] = f.input.body;
                let mut world = Oracle {
                    input: &f.input,
                    expected: &f.queries,
                    at: 0,
                    surface_calls: 0,
                };
                // Replay the same Source callbacks from a four-wheel readback.
                // Some synthetic Source snapshots explicitly set planted despite
                // a missing wheel, which no physical readback can represent.
                let ph=f.input.ph;
                if !ph.planted || ph.contacts.iter().all(|v|*v) {
                    let mut external=Car::from_profile(vehicle::profile(run.kind,None).unwrap(),car.x,car.y,car.h).unwrap();
                    external.bridge_mut().snapshot=car.bridge().unwrap().snapshot();
                    external.damage=car.damage;
                    [external.vx,external.vy,external.w]=[car.vx,car.vy,car.w];
                    external.origin=[car.x,car.y,ph.z];
                    external.external_motion=Some(crate::driving::ExternalMotion{
                        wheel_count:4,owner:7,sequence:frame as u64+1,linear_velocity:[0.,0.,ph.speed],
                        angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],
                        wheel_contact:ph.contacts,suspension_length:[0.;4],up:if ph.planted{1.}else{0.9},sleeping:false,
                    });
                    let mut callbacks=Oracle{input:&f.input,expected:&f.queries,at:0,surface_calls:0};
                    let result=external.external_over_side(&mut callbacks,run.touch).unwrap();
                    close(result.impact,f.impact);
                    close(external.damage,f.body[6]);
                    assert_eq!(callbacks.at,f.queries.len());
                    assert_eq!([external.x,external.y,external.h,external.vx,external.vy,external.w],f.input.body);
                    assert_eq!(external.origin,[car.x,car.y,ph.z]);
                    assert!(external.physical.is_none() && external.external_motion.is_some());
                    if result.impact>=0. {snapshot(&external,f.state);}
                    else {same(&serde_json::to_value(result.shore).unwrap(),&serde_json::to_value(f.shore).unwrap());}
                }
                let actual = car
                    .over_side_sample(&mut world, run.touch, f.input.ph)
                    .unwrap_or_else(|e| panic!("{:?}/{} frame{frame}: {e:?}", run.kind, run.name));
                assert_eq!(world.at, f.queries.len());
                assert_eq!(world.surface_calls, 1);
                queries += world.at;
                close(actual.impact, f.impact);
                snapshot(&car, f.state);
                for (a, b) in [car.x, car.y, car.h, car.vx, car.vy, car.w, car.damage]
                    .into_iter()
                    .zip(f.body)
                {
                    close(a, b);
                }
                assert_eq!(car.physical.is_some(), f.physical);
                same(
                    &serde_json::to_value(actual.shore).unwrap(),
                    &serde_json::to_value(f.shore).unwrap(),
                );
                if let Some(shore) = actual.shore {
                    assert_eq!(Some(shore.previous_xy()), f.previous);
                    assert_eq!(Some(shore.level), f.surface.level);
                    close(shore.gz, f.surface.gz.unwrap());
                } else {
                    assert_eq!(f.input.surface.level, f.surface.level);
                    assert_eq!(f.input.surface.gz, f.surface.gz);
                }
                splashes += usize::from(actual.impact < 0.);
                drops += usize::from(actual.impact > 0.);
                // Copied bridge state, including historical support, survives restore.
                let restored: State =
                    serde_json::from_slice(&serde_json::to_vec(car.bridge().unwrap()).unwrap())
                        .unwrap();
                assert!(restored.valid());
                car.bridge_mut().clone_from(&restored);
            }
        }
        assert_eq!((frames, queries, splashes, drops), (630, 1080, 36, 90));
    }
    struct FaultWorld {
        preflight: bool,
        calls: usize,
        error: Error,
        water: bool,
    }
    impl World for FaultWorld {
        fn prepare(&mut self, _: &Car) -> Result<(), Error> {
            self.calls += 1;
            if self.preflight {
                Err(self.error)
            } else {
                Ok(())
            }
        }
        fn surface(&mut self, _: &Car) -> Result<Surface, Error> {
            self.calls += 1;
            Ok(Surface {
                level: Some(2),
                gz: Some(8.),
            })
        }
        fn height(&mut self, _: &Car, _: f64, _: f64) -> Result<Option<f64>, Error> {
            self.calls += 1;
            if self.water {
                Ok(Some(0.))
            } else {
                Err(self.error)
            }
        }
        fn rim(&mut self, _: &Car, _: f64, _: f64) -> Result<Option<Rim>, Error> {
            panic!("unexpected rim")
        }
        fn water(&mut self, car: &Car, _: f64, _: f64) -> Result<Option<f64>, Error> {
            self.calls += 1;
            assert!(car.bridge().unwrap().snapshot.overboard.unwrap().down);
            Err(self.error)
        }
    }
    impl Ground for FaultWorld {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("fatal owner must not query terrain")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    impl MotionWorld for FaultWorld {
        fn prepare(&mut self, _: &Car, _: f64) -> Result<(), MotionError> {
            panic!("fatal owner must not prepare movement")
        }
        fn has_height(&self) -> bool {
            true
        }
        fn at(&self, _: &Car, _: f64, _: f64) -> u8 {
            0
        }
        fn furniture(&mut self, _: &mut Car) {}
        fn glass(&mut self, _: &mut Car) {}
        fn posts(&mut self, _: &mut Car) -> f64 {
            0.
        }
        fn fences(&mut self, _: &mut Car) -> (f64, ImpactKind) {
            (0., ImpactKind::Fence)
        }
        fn tree_begin(&mut self, _: &mut Car, _: f64) {}
        fn tree_end(&mut self, _: &mut Car, _: f64) {}
        fn knock(&mut self, _: &mut Car, _: Contact) {}
        fn crash(&mut self, _: &Car, _: Impact) {}
    }
    #[test]
    fn bridge_preflight_is_clean_and_fatal_actor_gate_survives_physics_replacement_and_restore() {
        let ph = Sample {
            z: 0.,
            planted: false,
            contacts: [false; 4],
            speed: 0.,
        };
        let mut car = Car::new(0., 0., 0.);
        let before = serde_json::to_value(&car).unwrap();
        let mut world = FaultWorld {
            preflight: true,
            calls: 0,
            error: Error::Unready,
            water: false,
        };
        assert_eq!(
            car.over_side_sample(&mut world, false, ph).unwrap_err(),
            Error::Unready
        );
        assert_eq!(serde_json::to_value(&car).unwrap(), before);
        assert_eq!(world.calls, 1);
        for error in [Error::Unready, Error::Invalid, Error::Limit] {
            let mut car = Car::new(0., 0., 0.);
            car.bridge_mut().snapshot.overboard = Some(Overboard {
                level: 2,
                z: 8.,
                down: false,
            });
            let mut world = FaultWorld {
                preflight: false,
                calls: 0,
                error,
                water: true,
            };
            let expected = Error::Fatal(error.fault());
            assert_eq!(
                car.over_side_sample(&mut world, false, ph).unwrap_err(),
                expected
            );
            assert!(
                car.bridge().unwrap().snapshot.overboard.unwrap().down,
                "source mutation precedes water query failure"
            );
            let calls = world.calls;
            car.physical = None;
            assert_eq!(car.over_side(&mut world, false).unwrap_err(), expected);
            assert_eq!(world.calls, calls);
            car.physical = Some(Box::new(Physics::new(&mut car, &Flat).unwrap()));
            assert_eq!(
                car.velocity(Controls::default(), &Flat, 1. / 60.),
                Err(VelocityError::Bridge(expected))
            );
            assert_eq!(
                car.move_body(&mut world, 1. / 60., Limits::default(), false),
                Err(MotionError::Bridge(expected))
            );
            assert_eq!(
                car.update_player(&mut world, Default::default())
                    .unwrap_err(),
                MotionError::Bridge(expected)
            );
            assert_eq!(world.calls, calls);
            let mut restored: Car =
                serde_json::from_slice(&serde_json::to_vec(&car).unwrap()).unwrap();
            assert_eq!(restored.over_side(&mut world, false).unwrap_err(), expected);
            assert!(restored.admit_profile(vehicle::profile(Default::default(), None).unwrap()));
            assert!(restored.bridge().unwrap().is_default());
        }
        let mut car = Car::new(0., 0., 0.);
        car.bridge_mut().snapshot.overboard = Some(Overboard {
            level: 2,
            z: 8.,
            down: false,
        });
        assert_eq!(
            car.velocity(Controls::default(), &Flat, 1. / 60.),
            Err(VelocityError::Bridge(Error::Unready))
        );
        assert_eq!(
            car.move_body(&mut world, 1. / 60., Limits::default(), false),
            Err(MotionError::Bridge(Error::Unready))
        );
        assert_eq!(
            car.update_player(&mut world, Default::default())
                .unwrap_err(),
            MotionError::Bridge(Error::Unready)
        );
        car.bridge_mut().snapshot.overboard = None;
        assert_eq!(
            car.over_side(&mut world, false).unwrap_err(),
            Error::MissingPhysics
        );
        let mut bike = Car::from_two_wheel(crate::two_wheel::Kind::Bike, 0., 0., 0.).unwrap();
        assert_eq!(
            bike.over_side(&mut world, false).unwrap_err(),
            Error::RequiresFourWheel
        );
        let mut value = serde_json::to_value(&car).unwrap();
        value["bridge"] = serde_json::json!({"overboard":{"level":0,"z":8.},"dropped":-1.});
        assert!(serde_json::from_value::<Car>(value).is_err());
        assert!(car.admit_profile(vehicle::profile(Default::default(), None).unwrap()));
        assert!(car.bridge().unwrap().is_default());
    }
    #[test]
    fn public_helper_reads_owned_physics_and_leaves_external_support_to_the_host() {
        struct Prepared;
        impl World for Prepared {
            fn prepare(&mut self, _: &Car) -> Result<(), Error> {
                Ok(())
            }
            fn surface(&mut self, _: &Car) -> Result<Surface, Error> {
                Ok(Surface {
                    level: Some(2),
                    gz: Some(8.123456789),
                })
            }
            fn height(&mut self, _: &Car, _: f64, _: f64) -> Result<Option<f64>, Error> {
                Ok(Some(0.))
            }
            fn rim(&mut self, _: &Car, _: f64, _: f64) -> Result<Option<Rim>, Error> {
                Ok(Some(Rim::Clear))
            }
            fn water(&mut self, _: &Car, _: f64, _: f64) -> Result<Option<f64>, Error> {
                panic!("no overboard water query")
            }
        }
        let mut car = Car::new(1., 2., 0.3);
        car.physical = Some(Box::new(Physics::new(&mut car, &Flat).unwrap()));
        assert!(car.physical.as_ref().unwrap().planted());
        let step = car.over_side(&mut Prepared, false).unwrap();
        assert_eq!(step.impact, 0.);
        assert!(step.shore.is_none());
        let state = car.bridge().unwrap().snapshot();
        let shore = state.ashore.unwrap();
        assert_eq!(
            (shore.x, shore.y, shore.h, shore.level, shore.gz),
            (1., 2., 0.3, 2, 8.123456789)
        );
        assert_eq!(shore.previous_xy(), [1., 2.]);
        assert!(state.overboard.is_none());
    }
}
