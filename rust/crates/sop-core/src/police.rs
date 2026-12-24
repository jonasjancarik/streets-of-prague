//! Source police.ts rules and ordinary control policy. No movement, actors,
//! rendering, Clock or Wallet is created here. Native owns the real observers.
use crate::{
    driving::Controls,
    network::{GraphBudget, GraphMemory, NetworkError, Point, Polyline, clamp},
};
use serde::Serialize;
mod foot;
mod pit;
pub use pit::{PitPhase, PitPolicy, Response, TWO_STAR_HEAT_LIMIT, THREE_STAR_HEAT_LIMIT, response};
mod officer;
mod routes;
pub use foot::{FootRoute, Footway, foot_samples, footway, walkable};
pub use officer::{FootFrame, FootOutcome, FootScene, FootState, OtherOfficer, walk_officer, walk_officer_armed};
mod shots;
pub use shots::{GunDifficulty, Shot, ShotFrame, CarShotFrame, car_shot, shot, shot_pace, Tracers, TracePicture, TRACERS};
pub mod air;
pub mod roadblock;
pub use routes::{Look, Lookout, Nearby, Network, Search, Way};
/// The street and foot searches at both ends of a police or emergency route.
pub const ROUTE_ENDPOINT_RADIUS: f64 = 40.;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Livery {
    Silver,
    City,
}
impl Livery {
    pub fn paint(self) -> &'static str {
        match self {
            Self::Silver => "#c9ced2",
            Self::City => "#e9ebe7",
        }
    }
    pub fn style(self) -> crate::vehicle::BodyStyle {
        match self {
            Self::Silver => crate::vehicle::BodyStyle::Default,
            Self::City => crate::vehicle::BodyStyle::PoliceCity,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BodyKey {
    pub livery: Livery,
    pub ram: bool,
}
impl BodyKey {
    pub const ALL: [Self; 4] = [
        Self {
            livery: Livery::Silver,
            ram: false,
        },
        Self {
            livery: Livery::Silver,
            ram: true,
        },
        Self {
            livery: Livery::City,
            ram: false,
        },
        Self {
            livery: Livery::City,
            ram: true,
        },
    ];
    pub fn slot(self) -> usize {
        usize::from(self.livery == Livery::City) * 2 + usize::from(self.ram)
    }
    pub fn source_key(self) -> &'static str {
        match (self.livery, self.ram) {
            (Livery::Silver, false) => "police",
            (Livery::Silver, true) => "police_ram",
            (Livery::City, false) => "police_city",
            (Livery::City, true) => "police_city_ram",
        }
    }
}
const MAX_REPORTS: usize = 1024;
const STARS: [f64; 5] = [1., 4., 9., 16., 25.];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Crime {
    Knock,
    Carjack,
    Wreck,
    HitCop,
    StealCop,
    StealTram,
    BlowUp,
    BlowUpCop,
    FareDodge,
    Gunfire,
}
impl Crime {
    fn index(self) -> usize {
        self as usize
    }
    pub fn points(self) -> f64 {
        match self {
            Self::Knock | Self::Carjack | Self::Gunfire => 1.,
            Self::Wreck => 0.6,
            Self::HitCop | Self::FareDodge => 2.,
            Self::StealCop | Self::BlowUpCop => 3.,
            Self::StealTram | Self::BlowUp => 1.5,
        }
    }
    pub fn heard(self) -> bool {
        matches!(self, Self::Gunfire | Self::BlowUp | Self::BlowUpCop)
    }
    fn minor(self) -> bool {
        matches!(self, Self::Wreck | Self::FareDodge)
    }
    fn cooldown(self) -> f64 {
        match self {
            Self::HitCop | Self::Wreck => 1.,
            Self::Gunfire => 2.5,
            _ => 0.,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Target {
    pub point: Point,
    pub z: f64,
    pub level: i32,
    pub velocity: Point,
    pub speed: f64,
    pub in_car: bool,
    pub air: bool,
    pub riding: bool,
    pub duty: bool,
    pub armed:bool,
}
impl Target {
    pub fn validate(self) -> Result<(), NetworkError> {
        if self
            .point
            .into_iter()
            .chain(self.velocity)
            .chain([self.z, self.speed])
            .any(|v| !v.is_finite())
            || self.point.into_iter().any(|v| v.abs() > 1e7)
            || self.speed < 0.
        {
            return Err(NetworkError::Invalid("police actual target"));
        }
        Ok(())
    }
}
/// All results are complete actual observations. Missing support/visibility is
/// an error, never a fabricated unseen/zero-witness answer.
pub trait Observations {
    fn sees(&mut self, point: Point, far: f64, z: f64, level: i32) -> Result<bool, NetworkError>;
    fn witnesses(&mut self, crime: Crime, point: Point) -> Result<usize, NetworkError>;
    fn speed_limit(&mut self, point: Point) -> Result<f64, NetworkError>;
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Report {
    pub heat: f64,
    pub point: Point,
    pub left: f64,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Step {
    pub stars_before: u8,
    pub seen: bool,
    pub goal: Target,
    pub moved: f64,
    pub speeding_noticed: bool,
    pub star_lost: bool,
    pub delivered_reports: usize,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum CrimeResult {
    Cooldown,
    Unseen,
    Reported,
    Seen,
}
/// One charged source policy owner. Its clock fields are only stepped by the
/// actual shared simulation dt; Source weekly Clock never substitutes for dt.
pub struct Wanted {
    heat: f64,
    lose: f64,
    cool: [f64; 10],
    reports: Vec<Report>,
    known: Option<Point>,
    headed: Option<Point>,
    was: Option<Point>,
    duty: bool,
    seen: bool,
    check_left: f64,
    limit: f64,
    _memory: GraphMemory,
}
fn sample(r: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let v = r();
    if v.is_finite() && (0. ..1.).contains(&v) {
        Ok(v)
    } else {
        Err(NetworkError::Invalid("police shared random"))
    }
}
impl Wanted {
    pub fn new(budget: &GraphBudget, heat: f64) -> Result<Self, NetworkError> {
        if !heat.is_finite() {
            return Err(NetworkError::Invalid("saved police heat"));
        }
        let memory = budget.reserve_memory(
            std::mem::size_of::<Self>() + MAX_REPORTS * std::mem::size_of::<Report>(),
        )?;
        let mut reports = Vec::new();
        reports
            .try_reserve_exact(MAX_REPORTS)
            .map_err(|_| NetworkError::Limit("police report allocation"))?;
        Ok(Self {
            heat: heat.clamp(0., 40.),
            lose: 0.,
            cool: [0.; 10],
            reports,
            known: None,
            headed: None,
            was: None,
            duty: false,
            seen: false,
            check_left: 0.,
            limit: 50.,
            _memory: memory,
        })
    }
    pub fn heat(&self) -> f64 {
        self.heat
    }
    /// Source Missions.wanted: raise heat only; preserve live reports, tracking and decay.
    pub fn want_at_least(&mut self, stars:u8)->Result<(),NetworkError>{
        if stars==0||stars>5{return Err(NetworkError::Invalid("mission wanted stars"));}
        self.heat=self.heat.max(f64::from(stars).powi(2)+0.5); Ok(())
    }
    pub fn stars(&self) -> u8 {
        STARS.into_iter().filter(|v| self.heat >= *v).count() as u8
    }
    pub fn seen(&self) -> bool {
        self.seen
    }
    pub fn known(&self) -> Option<Point> {
        self.known
    }
    pub fn headed(&self) -> Option<Point> {
        self.headed
    }
    pub fn reports(&self) -> &[Report] {
        &self.reports
    }
    pub fn lose(&self) -> f64 {
        self.lose
    }
    pub fn speed_limit(&self) -> f64 {
        self.limit
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.reports.capacity() * std::mem::size_of::<Report>()
    }
    /// Native performs actual hit-police crew reaction BEFORE this call, exactly
    /// as Source crime(). This method never evicts or detaches an actor.
    pub fn crime(
        &mut self,
        kind: Crime,
        point: Point,
        z: f64,
        level: i32,
        eyes: &mut impl Observations,
        r: &mut impl FnMut() -> f64,
    ) -> Result<CrimeResult, NetworkError> {
        if point.into_iter().chain([z]).any(|v| !v.is_finite())
            || point.into_iter().any(|v| v.abs() > 1e7)
        {
            return Err(NetworkError::Invalid("actual crime point"));
        }
        if self.cool[kind.index()] > 0. {
            return Ok(CrimeResult::Cooldown);
        }
        self.cool[kind.index()] = kind.cooldown();
        let points = kind.points()
            * if self.duty && self.stars() == 0 && matches!(kind, Crime::Wreck | Crime::Knock) {
                0.35
            } else {
                1.
            };
        if eyes.sees(point, 110., z, level)? {
            self.heat = (self.heat + points * 1.5).clamp(if kind==Crime::Wreck{STARS[0]}else{0.},40.);
            self.lose = 0.;
            self.known = Some(point);
            return Ok(CrimeResult::Seen);
        }
        let n = eyes.witnesses(kind, point)?.min(9);
        if n == 0 {
            return Ok(CrimeResult::Unseen);
        }
        if self.reports.len() == MAX_REPORTS {
            return Err(NetworkError::Limit("police pending reports"));
        }
        let t = 4. + 6. * (1. + sample(r)?) / (n as f64).sqrt();
        self.reports.push(Report {
            heat: points * if kind.minor() { 0.5 } else { 1. },
            point,
            left: t,
        });
        Ok(CrimeResult::Reported)
    }
    pub fn update(
        &mut self,
        dt: f64,
        me: Target,
        eyes: &mut impl Observations,
        r: &mut impl FnMut() -> f64,
    ) -> Result<Step, NetworkError> {
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("police dt"));
        }
        me.validate()?;
        for v in &mut self.cool {
            *v -= dt;
        }
        let stars = self.stars();
        self.duty = me.duty;
        let moved = self
            .was
            .filter(|_| dt > 0.)
            .map_or(0., |p| (me.point[0] - p[0]).hypot(me.point[1] - p[1]) / dt);
        self.was = Some(me.point);
        let mut noticed = false;
        self.check_left -= dt;
        if self.check_left < 0. {
            self.check_left = 0.5;
            if me.in_car {
                let limit = eyes.speed_limit(me.point)?;
                if !limit.is_finite() || limit <= 0. {
                    return Err(NetworkError::Invalid("police actual speed limit"));
                }
                self.limit = limit;
            }
            let over = me.speed * 3.6 - self.limit;
            if me.in_car
                && !(me.duty && stars == 0)
                && over > 10.
                && sample(r)? < 0.5 * ((over - 10.) / 20.).powi(3)
                && eyes.sees(me.point, 60., me.z, me.level)?
            {
                self.heat = self.heat.max(1.);
                noticed = true;
            }
        }
        self.seen = stars > 0 && eyes.sees(me.point, 110., me.z, me.level)?;
        let mut lost = false;
        if stars == 0 || self.seen {
            self.lose = 0.;
        } else {
            self.lose += dt
                * if stars==1{1.}else if me.riding {
                    2.
                } else if me.duty {
                    3.
                } else {
                    1.
                };
            if self.lose > (if stars==1{40.}else{8. + 3. * f64::from(stars)}) {
                self.heat = if stars >= 2 {
                    STARS[stars as usize - 2]
                } else {
                    0.
                };
                self.lose = 0.;
                lost = true;
            }
        }
        let mut delivered = 0;
        for p in &mut self.reports {
            p.left -= dt;
            if p.left > 0. {
                continue;
            }
            self.heat = (self.heat + p.heat).clamp(STARS[0],40.);
            self.lose=0.;
            if !self.seen {
                let dx = me.point[0] - p.point[0];
                let dy = me.point[1] - p.point[1];
                let d = dx.hypot(dy);
                self.known = Some(p.point);
                self.headed = (d > 15.).then_some([dx / d, dy / d]);
            }
            delivered += 1;
        }
        self.reports.retain(|p| p.left > 0.);
        if me.duty && self.stars() == 0 {
            self.heat = (self.heat - 0.05 * dt).max(0.);
        }
        if self.heat <= 0. {
            self.known = None;
        }
        if self.seen || self.known.is_none() {
            self.known = Some(me.point);
        }
        if self.seen {
            self.headed =
                (me.speed > 2.).then_some([me.velocity[0] / me.speed, me.velocity[1] / me.speed]);
        }
        let goal = if self.seen {
            me
        } else {
            Target {
                point: self.known.unwrap(),
                velocity: [0.; 2],
                speed: 0.,
                ..me
            }
        };
        Ok(Step {
            stars_before: stars,
            seen: self.seen,
            goal,
            moved,
            speeding_noticed: noticed,
            star_lost: lost,
            delivered_reports: delivered,
        })
    }
    /// Source dev-teleport reset drops scene reports/search targets, not heat,
    /// cooldowns or the actual lose/check clocks. Native retires actors separately.
    pub fn reset_scene(&mut self) {
        self.reports.clear();
        self.known = None;
        self.headed = None;
    }
    /// main.ts onArrive runs both operations after teleportTo succeeds.
    /// Other forgiveness callers do not change the last sight observation.
    pub fn metro_arrival(&mut self) {
        self.forgive();
        self.seen = false;
    }
    pub fn forgive(&mut self) {
        self.heat = 0.;
        self.lose = 0.;
        self.reports.clear();
        self.known = None;
        self.headed = None;
    }
    pub fn import_heat(&mut self, value: f64) -> Result<(), NetworkError> {
        if !value.is_finite() {
            return Err(NetworkError::Invalid("saved police heat"));
        }
        self.heat = value.clamp(0., 40.);
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Follower {
    pub station: f64,
    pub replan: f64,
    pub stuck: f64,
    pub reverse: f64,
}
impl Follower {
    /// Query the very same whole segments for readiness and for driving.
    pub(crate) fn projection(&self, path: &Polyline, point: Point) -> crate::network::Projection {
        crate::network::project(path, point[0], point[1], self.station - 10., self.station + 40.)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Driver {
    pub point: Point,
    pub heading: f64,
    pub forward_speed: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub point: Point,
    pub speed: f64,
}
fn driver(c: Driver) -> Result<(), NetworkError> {
    if c.point
        .into_iter()
        .chain([c.heading, c.forward_speed])
        .all(f64::is_finite)
    {
        Ok(())
    } else {
        Err(NetworkError::Invalid("police driver"))
    }
}
fn turn(a: f64, b: f64) -> f64 {
    let d = b - a;
    d.sin().atan2(d.cos())
}
/// Source along/pedals produce normalized ordinary controls only. They never
/// advance a Car or reserve a second physical body.
pub fn along(
    c: Driver,
    p: &mut Follower,
    path: &Polyline,
    foot: &[(f64, f64)],
    top: f64,
    bendy: f64,
) -> Result<Aim, NetworkError> {
    driver(c)?;
    if path.pts().len() > 8192
        || foot.len() > 8192
        || !top.is_finite()
        || !bendy.is_finite()
        || top < 0.
        || bendy < 0.
    {
        return Err(NetworkError::Limit("police actual route"));
    }
    let q = p.projection(path, c.point);
    p.station = q.s;
    if q.d > 12. {
        p.replan = p.replan.min(0.3);
    }
    let walking = foot
        .iter()
        .any(|(a, b)| p.station + 15. > *a && p.station < *b);
    let top = if walking { top.min(10.) } else { top };
    let t = path.at(p.station
        + if walking {
            4. + c.forward_speed.abs() * 0.3
        } else {
            6. + c.forward_speed.abs() * 0.6
        });
    let mut bend = 0f64;
    for d in [8., 18., 30.] {
        bend = bend.max(turn(c.heading, path.at(p.station + d).ang).abs());
    }
    Ok(Aim {
        point: [t.x, t.y],
        speed: clamp(top - bend * bendy, if walking { 4. } else { 7. }, top),
    })
}
pub fn pedals(c: Driver, p: &mut Follower, aim: Aim, dt: f64) -> Result<Controls, NetworkError> {
    driver(c)?;
    if !dt.is_finite()
        || !(0. ..=0.05).contains(&dt)
        || aim
            .point
            .into_iter()
            .chain([aim.speed])
            .any(|v| !v.is_finite())
    {
        return Err(NetworkError::Invalid("police pedal input"));
    }
    let mut steer = clamp(
        turn(
            c.heading,
            (aim.point[1] - c.point[1]).atan2(aim.point[0] - c.point[0]),
        ) * 2.2,
        -1.,
        1.,
    );
    let mut throttle = if c.forward_speed < aim.speed - 1. {
        1.
    } else if c.forward_speed > aim.speed + 2. {
        -1.
    } else {
        0.
    };
    // Count the fraction of a slow step lost to lack of forward progress.
    // A heavy engine can spend more than 1.2 s accelerating uphill. A
    // stationary vehicle still backs out on the original timer, and the
    // time spent backing out cannot trigger another immediate reversal.
    const CRAWL_SPEED: f64 = 1.2;
    if p.reverse <= 0. && throttle > 0. && c.forward_speed.abs() < CRAWL_SPEED {
        p.stuck += dt * (1. - c.forward_speed.max(0.) / CRAWL_SPEED);
    } else {
        p.stuck = (p.stuck - dt).max(0.);
    }
    if p.stuck > 1.2 {
        p.reverse = 1.1;
        p.stuck = 0.;
    }
    if p.reverse > 0. {
        p.reverse -= dt;
        throttle = -1.;
        steer = -steer;
    }
    Ok(Controls {
        throttle,
        steer,
        ..Default::default()
    })
}
#[derive(Clone, Copy, Debug)]
pub struct Steering {
    pub heading: f64,
    pub velocity: Point,
    pub detour: f64,
}
/// Source steer chooses a velocity around actual bodies. World collision and
/// the single actor movement step remain with the existing person owner.
pub fn steer(
    point: Point,
    target: Point,
    speed: f64,
    detour: f64,
    clear: &mut impl FnMut(Point) -> Result<bool, NetworkError>,
    r: &mut impl FnMut() -> f64,
) -> Result<Steering, NetworkError> {
    if point
        .into_iter()
        .chain(target)
        .chain([speed, detour])
        .any(|v| !v.is_finite())
        || speed < 0.
    {
        return Err(NetworkError::Invalid("police person steer"));
    }
    let dx = target[0] - point[0];
    let dy = target[1] - point[1];
    let d = dx.hypot(dy);
    let mut angle = dy.atan2(dx);
    let step = if d == 0. { 1. } else { d }.min(0.9);
    let mut remembered = detour;
    let mut free = |a: f64| clear([point[0] + a.cos() * step, point[1] + a.sin() * step]);
    if !free(angle)? {
        let side = if detour == 0. {
            if sample(r)? < 0.5 { 1. } else { -1. }
        } else {
            detour
        };
        let mut found = false;
        for k in 1..=5 {
            for sign in [side, -side] {
                let a = angle + sign * f64::from(k) * 0.5;
                if !free(a)? {
                    continue;
                }
                angle = a;
                remembered = sign;
                found = true;
                break;
            }
            if found {
                break;
            }
        }
    } else {
        remembered = 0.;
    }
    Ok(Steering {
        heading: angle,
        velocity: [angle.cos() * speed, angle.sin() * speed],
        detour: remembered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Eyes {
        seen: bool,
        witnesses: usize,
        limit: f64,
    }
    impl Observations for Eyes {
        fn sees(&mut self, _: Point, _: f64, _: f64, _: i32) -> Result<bool, NetworkError> {
            Ok(self.seen)
        }
        fn witnesses(&mut self, _: Crime, _: Point) -> Result<usize, NetworkError> {
            Ok(self.witnesses)
        }
        fn speed_limit(&mut self, _: Point) -> Result<f64, NetworkError> {
            Ok(self.limit)
        }
    }
    fn me() -> Target {
        Target {
            point: [0., 0.],
            z: 12.,
            level: 0,
            velocity: [0.; 2],
            speed: 0.,
            in_car: false,
            air: false,
            riding: false,
            armed:false,duty: false,
        }
    }
    #[test]
    fn metro_arrival_clears_sight_before_the_next_street_step() {
        let budget = GraphBudget::new(Default::default());
        let mut wanted = Wanted::new(&budget, 4.).unwrap();
        let mut eyes = Eyes { seen: true, witnesses: 1, limit: 50. };
        wanted.update(1. / 60., me(), &mut eyes, &mut || panic!("stationary")).unwrap();
        assert!(wanted.seen());
        wanted.reset_scene();
        assert!(wanted.seen());
        wanted.metro_arrival();
        assert!(!wanted.seen());
        assert_eq!(wanted.heat(), 0.);
        assert_eq!(wanted.stars(), 0);
    }
    #[test]
    fn source_witness_heat_speeding_order_and_owned_retirement() {
        let budget = GraphBudget::new(Default::default());
        let base = budget.usage().bytes;
        let mut p = Wanted::new(&budget, 0.).unwrap();
        let mut eyes = Eyes {
            seen: false,
            witnesses: 0,
            limit: 50.,
        };
        assert!(budget.usage().bytes > base);
        let mut draws = 0;
        let mut r = || {
            draws += 1;
            0.
        };
        assert!(matches!(
            p.crime(Crime::Knock, [1., 0.], 12., 0, &mut eyes, &mut r)
                .unwrap(),
            CrimeResult::Unseen
        ));
        assert_eq!(p.heat(), 0.);
        eyes.witnesses = 1;
        p.crime(Crime::Wreck, [1., 0.], 12., 0, &mut eyes, &mut r)
            .unwrap();
        assert_eq!(p.reports()[0].left, 10.);
        assert_eq!(p.reports()[0].heat, 0.3);
        drop(r);
        assert_eq!(draws, 1);
        for _ in 0..601 {
            p.update(1. / 60., me(), &mut eyes, &mut || {
                panic!("stationary policy must not draw")
            })
            .unwrap();
        }
        assert_eq!(p.heat(), STARS[0]);
        for _ in 0..2398 {
            assert!(!p.update(1. / 60., Target { riding: true, ..me() }, &mut eyes, &mut || panic!()).unwrap().star_lost);
        }
        for _ in 0..3 {
            p.update(1. / 60., me(), &mut eyes, &mut || panic!()).unwrap();
        }
        assert_eq!(p.heat(), 0.);
        assert!(p.reports().is_empty());
        eyes.seen = true;
        let fast = Target {
            in_car: true,
            speed: 80. / 3.6,
            velocity: [80. / 3.6, 0.],
            ..me()
        };
        let mut noticed = None;
        for _ in 0..32 {
            let s = p.update(1. / 60., fast, &mut eyes, &mut || 0.).unwrap();
            if s.speeding_noticed {
                noticed = Some(s);
                break;
            }
        }
        let s = noticed.unwrap();
        assert_eq!(s.stars_before, 0);
        assert!(!s.seen, "Source seen uses stars captured BEFORE speeding");
        assert_eq!(p.stars(), 1);
        assert!(
            p.update(1. / 60., fast, &mut eyes, &mut || 0.)
                .unwrap()
                .seen
        );
        eyes.seen = false;
        let mut lost = false;
        for _ in 0..2402 {
            lost |= p
                .update(1. / 60., me(), &mut eyes, &mut || panic!())
                .unwrap()
                .star_lost;
        }
        assert!(lost);
        assert_eq!(p.heat(), 0.);
        p.import_heat(4.).unwrap();
        p.reset_scene();
        assert_eq!(p.heat(), 4., "Source teleport reset preserves heat");
        p.forgive();
        assert_eq!(p.heat(), 0.);
        drop(p);
        assert_eq!(budget.usage().bytes, base);
    }
    #[test]
    fn slow_departure_and_a_blocked_vehicle_get_different_pedals() {
        let dt = 1. / 60.;
        let aim = Aim { point: [25., 0.], speed: 10. };
        let mut c = Driver { point: [0., 0.], heading: 0., forward_speed: 0. };
        let mut p = Follower::default();
        for n in 0..180 {
            c.forward_speed = 0.85 * f64::from(n) * dt;
            c.point[0] += c.forward_speed * dt;
            assert_eq!(pedals(c, &mut p, aim, dt).unwrap().throttle, 1.);
        }
        assert_eq!(p.stuck, 0.);
        c.forward_speed = 0.;
        for _ in 0..71 {
            assert_eq!(pedals(c, &mut p, aim, dt).unwrap().throttle, 1.);
        }
        assert_eq!(pedals(c, &mut p, aim, dt).unwrap().throttle, -1.);
        while p.reverse > 0. {
            assert_eq!(pedals(c, &mut p, aim, dt).unwrap().throttle, -1.);
            assert_eq!(p.stuck, 0.);
        }
        assert_eq!(pedals(c, &mut p, aim, dt).unwrap().throttle, 1.);
    }

    #[test]
    fn ordinary_policy_controls_do_not_move_or_invent_people() {
        let c = Driver {
            point: [0., 0.],
            heading: 0.,
            forward_speed: 0.,
        };
        let mut p = Follower::default();
        for _ in 0..73 {
            let input = pedals(
                c,
                &mut p,
                Aim {
                    point: [10., 10.],
                    speed: 10.,
                },
                1. / 60.,
            )
            .unwrap();
            assert!(input.throttle.abs() <= 1. && input.steer.abs() <= 1.);
        }
        assert!(p.reverse > 0.);
        assert_eq!(c.point, [0., 0.]);
        let mut queries = 0;
        let s = steer(
            [0., 0.],
            [10., 0.],
            6.4,
            0.,
            &mut |_| {
                queries += 1;
                Ok(queries > 1)
            },
            &mut || 0.,
        )
        .unwrap();
        assert_eq!(s.detour, 1.);
        assert!((s.velocity[0].hypot(s.velocity[1]) - 6.4).abs() < 1e-12);
        assert_eq!(queries, 2);
        assert!(
            steer(
                [0., 0.],
                [1., 0.],
                6.,
                0.,
                &mut |_| Err(NetworkError::Invalid("missing actual body provider")),
                &mut || panic!()
            )
            .is_err()
        );
    }
}
