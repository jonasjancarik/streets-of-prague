//! Source assist.ts lane choice/pure pursuit. Produces ordinary normalized input;
//! owns no car, solver, movement, clock, RNG, saved field or Satnav goal.
use crate::network::{
    DriveEdge, DriveGraph, DriveGraphIdentity, GraphMemory, NetworkError, PathPoint, Projection,
};
use std::{mem::size_of, sync::Arc};
pub type Error = NetworkError;
/// Source assist.ts tagged/default limit, also used by actual police eyes.
pub fn speed_limit(edge:Option<&crate::network::RawStreetEdge>)->f64 {
    edge.and_then(|e|e.maxspeed).filter(|n|*n!=0.).unwrap_or_else(||{
        if edge.is_some_and(|e|e.hw.starts_with("motorway")){80.}else if edge.is_some_and(|e|e.hw.starts_with("trunk")){70.}else{50.}
    })
}
pub const ACQUIRE_RADIUS: f64 = 40.;
const MAX_WORK: usize = 262_144;
const MAX_JUNCTION: usize = 4096;
const MAX_TRANSITIONS: usize = 64;
pub type Visitor<'a> = dyn FnMut(&Arc<DriveEdge>) -> Result<(), Error> + 'a;
#[derive(Clone, Copy, Debug)]
pub struct Driver {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub forward_speed: f64,
    pub steering: Steering,
}
#[derive(Clone, Copy, Debug)]
pub enum Steering {
    Chassis { wheelbase: f64, radius: f64 },
    Rider(crate::two_wheel::Kind),
}
impl Driver {
    pub fn from_car(car: &crate::driving::Car) -> Self {
        let steering = match car.kind() {
            crate::driving::VehicleKind::TwoWheel(kind) => Steering::Rider(kind),
            crate::driving::VehicleKind::FourWheel(_) => {
                let chassis = car.four_wheel().expect("four-wheel chassis");
                Steering::Chassis {
                    wheelbase: chassis.axles.front - chassis.axles.rear,
                    radius: chassis.physical_spec.radius,
                }
            }
        };
        Self {
            x: car.x,
            y: car.y,
            h: car.h,
            forward_speed: car.vx * car.h.cos() + car.vy * car.h.sin(),
            steering,
        }
    }
}
/// Source steerGuide.ts aimSteer, before lane-assist junction intent. This
/// retains only which direction an almost-behind stick was already turning.
#[derive(Default,Clone)]
pub struct AimSteer {
    off: f64,
}
impl AimSteer {
    pub fn steer(&mut self, h: f64, v: f64, aim: f64, throttle: f64) -> Result<f64, Error> {
        if ![h, v, aim, throttle].into_iter().all(f64::is_finite) {
            return Err(Error::Invalid("driving aim input"));
        }
        let back = v < -0.3 || throttle < 0. && v < 0.5;
        let mut off = turn(h + if back { std::f64::consts::PI } else { 0. }, aim);
        if off.abs() > 2.6 && self.off != 0. && off.signum() != self.off.signum() {
            off = -off;
        }
        self.off = off;
        Ok((off * 1.6).clamp(-1., 1.) * if back { -1. } else { 1. })
    }
}
/// Source PhysicalHandling247: same steering travel as ordinary player input.
/// Pure body-parameter math, also usable by a subsequent Rapier movement owner.
pub fn steer_for_curvature(
    curvature: f64,
    speed: f64,
    wheelbase: f64,
    radius: f64,
) -> Result<f64, Error> {
    if ![curvature, speed, wheelbase, radius]
        .into_iter()
        .all(f64::is_finite)
        || speed < 0.
        || wheelbase <= 0.
        || radius <= 0.
    {
        return Err(Error::Invalid("lane steering parameters"));
    }
    let range = (wheelbase / radius)
        .atan()
        .min(0.065 + (wheelbase * 12. / (speed * speed + 1.)).atan());
    let angle = (wheelbase * curvature).atan() + 0.0027 * speed * speed * curvature;
    let value = (angle / range).clamp(-1., 1.);
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error::Invalid("lane steering result"))
    }
}
#[derive(Clone, Default)]
struct Cursor {
    edge: Option<Arc<DriveEdge>>,
    next: Option<Arc<DriveEdge>>,
    station: f64,
    intent: f64,
    limit: Option<f64>,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Output {
    pub steer: f64,
    pub cap: f64,
    pub limit_kmh: f64,
    pub station: f64,
    pub intent: f64,
    pub target: PathPoint,
    pub work: usize,
    pub candidates: usize,
    pub transitions: usize,
}
pub struct State {
    owner: DriveGraphIdentity,
    cursor: Cursor,
    _memory: GraphMemory,
}
#[derive(Default)]
struct Work {
    points: usize,
    candidates: usize,
    transitions: usize,
}
impl Work {
    fn charge(&mut self, n: usize) -> Result<(), Error> {
        self.points = self
            .points
            .checked_add(n)
            .filter(|n| *n <= MAX_WORK)
            .ok_or(Error::Limit("lane assist work"))?;
        Ok(())
    }
    fn project(
        &mut self,
        e: &DriveEdge,
        car: Driver,
        s0: f64,
        s1: f64,
    ) -> Result<Projection, Error> {
        let window = e.path().window(s0, s1);
        self.charge(window.cost())?;
        Ok(window.project(car.x, car.y))
    }
}
fn turn(a: f64, b: f64) -> f64 {
    (b - a).sin().atan2((b - a).cos())
}
fn live(g: &DriveGraph, e: &Arc<DriveEdge>) -> bool {
    g.owns_edge(e) && g.get(&e.raw().id).is_some_and(|p| Arc::ptr_eq(p, e))
}
impl State {
    pub fn new(graph: &DriveGraph) -> Result<Self, Error> {
        let memory = graph
            .budget()
            .reserve_memory(size_of::<Self>() + 2 * size_of::<usize>())?;
        Ok(Self {
            owner: graph.identity(),
            cursor: Cursor::default(),
            _memory: memory,
        })
    }
    pub fn belongs_to(&self, graph: &DriveGraph) -> bool {
        graph.owns_identity(&self.owner)
    }
    pub fn reset(&mut self) {
        self.cursor = Cursor::default();
    }
    pub fn edge(&self) -> Option<&DriveEdge> {
        self.cursor.edge.as_deref()
    }
    pub fn next(&self) -> Option<&DriveEdge> {
        self.cursor.next.as_deref()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + 2 * size_of::<usize>()
    }
    /// Near visits the actual source-ordered loaded candidate references only
    /// when acquisition is needed. No per-step Vec/graph scan is required.
    /// Errors commit neither cursor nor partial input; bodies remain caller-owned.
    pub fn steer(
        &mut self,
        graph: &DriveGraph,
        car: Driver,
        player_steer: f64,
        near: &mut impl FnMut(&mut Visitor<'_>) -> Result<(), Error>,
    ) -> Result<Option<Output>, Error> {
        self.steer_with_preference(graph, car, player_steer, near, &mut |_| None)
    }
    pub fn steer_with_preference(
        &mut self,
        graph: &DriveGraph,
        car: Driver,
        player_steer: f64,
        near: &mut impl FnMut(&mut Visitor<'_>) -> Result<(), Error>,
        prefer: &mut impl FnMut(&DriveEdge) -> Option<Arc<DriveEdge>>,
    ) -> Result<Option<Output>, Error> {
        if !self.belongs_to(graph) {
            return Err(Error::Invalid("foreign lane assist graph"));
        }
        if ![car.x, car.y, car.h, car.forward_speed, player_steer]
            .into_iter()
            .all(f64::is_finite)
            || car.x.abs() > 1e7
            || car.y.abs() > 1e7
            || car.forward_speed.abs() > 1e4
            || player_steer.abs() > 1.
        {
            return Err(Error::Invalid("lane assist driver"));
        }
        if let Steering::Chassis { wheelbase, radius } = car.steering {
            steer_for_curvature(0., car.forward_speed.abs(), wheelbase, radius)?;
        }
        let mut cursor = self.cursor.clone();
        if cursor.edge.as_ref().is_some_and(|e| !live(graph, e)) {
            cursor = Cursor::default();
        }
        if cursor.next.as_ref().is_some_and(|e| !live(graph, e)) {
            cursor.next = None;
        }
        let mut work = Work::default();
        let out = steer(
            &mut cursor,
            graph,
            car,
            player_steer,
            near,
            &mut work,
            prefer,
        )?;
        self.cursor = cursor;
        Ok(out)
    }
}
fn acquire(
    cursor: &mut Cursor,
    graph: &DriveGraph,
    car: Driver,
    near: &mut impl FnMut(&mut Visitor<'_>) -> Result<(), Error>,
    work: &mut Work,
) -> Result<bool, Error> {
    let mut best = None;
    let mut score = f64::INFINITY;
    near(&mut |e| {
        work.candidates += 1;
        // Candidates are borrowed and projected immediately. The aggregate
        // work guard already charges at least one unit per occurrence.
        if !live(graph, e) {
            return Err(Error::Invalid("foreign/stale lane candidate"));
        }
        let p = work.project(e, car, 0., e.path().length())?;
        if p.d > 5. {
            return Ok(());
        }
        let off = turn(car.h, p.ang).abs();
        if off > 0.8 {
            return Ok(());
        }
        let sc = p.d + off * 4.;
        if sc < score {
            score = sc;
            best = Some((e.clone(), p.s));
        }
        Ok(())
    })?;
    let Some((e, s)) = best else {
        return Ok(false);
    };
    cursor.edge = Some(e);
    cursor.station = s;
    cursor.next = None;
    Ok(true)
}
fn choose(
    cursor: &Cursor,
    graph: &DriveGraph,
    work: &mut Work,
    prefer: &mut impl FnMut(&DriveEdge) -> Option<Arc<DriveEdge>>,
) -> Result<Option<Arc<DriveEdge>>, Error> {
    let Some(e) = &cursor.edge else {
        return Ok(None);
    };
    let all = graph.outgoing(&e.raw().v);
    work.charge(all.len())?;
    if all.len() > MAX_JUNCTION {
        return Err(Error::Limit("lane assist junction"));
    }
    if cursor.intent.abs() <= 0.3
        && let Some(wanted) = prefer(e)
        && all
            .iter()
            .any(|f| Some(f.serial()) != e.twin() && Arc::ptr_eq(f, &wanted))
        && live(graph, &wanted)
    {
        return Ok(Some(wanted));
    }
    let end = e.path().at(e.path().length()).ang;
    let mut best: Option<(&Arc<DriveEdge>, f64)> = None;
    for f in all {
        if Some(f.serial()) == e.twin() {
            continue;
        }
        if !live(graph, f) {
            return Err(Error::Invalid("stale lane junction"));
        }
        let t = turn(end, f.path().at(8f64.min(f.path().length())).ang);
        if best.is_none_or(|(_, old)| {
            if cursor.intent > 0.3 {
                t > old
            } else if cursor.intent < -0.3 {
                t < old
            } else {
                t.abs() < old.abs()
            }
        }) {
            best = Some((f, t));
        }
    }
    // Absent/foreign preference retains Source's null/normal turn choice.
    Ok(best.map(|(e, _)| e.clone()))
}
fn steer(
    cursor: &mut Cursor,
    graph: &DriveGraph,
    car: Driver,
    mut player_steer: f64,
    near: &mut impl FnMut(&mut Visitor<'_>) -> Result<(), Error>,
    work: &mut Work,
    prefer: &mut impl FnMut(&DriveEdge) -> Option<Arc<DriveEdge>>,
) -> Result<Option<Output>, Error> {
    loop {
        if cursor.edge.is_none() && !acquire(cursor, graph, car, near, work)? {
            return Ok(None);
        }
        let edge = cursor.edge.as_ref().unwrap();
        let mut p = work.project(edge, car, cursor.station - 15., cursor.station + 40.)?;
        if p.d > 7. {
            if !acquire(cursor, graph, car, near, work)? {
                return Ok(None);
            }
            let e = cursor.edge.as_ref().unwrap();
            p = work.project(e, car, 0., e.path().length())?;
        }
        cursor.station = p.s;
        let e = cursor.edge.as_ref().unwrap();
        let limit = speed_limit(Some(e.raw()));
        cursor.limit = Some(limit);
        let speed = car.forward_speed.abs();
        let look = 6. + speed * 0.8;
        let left = e.path().length() - cursor.station;
        if player_steer.abs() > 0.3 && player_steer.signum() != cursor.intent {
            cursor.intent = player_steer.signum();
            cursor.next = None;
        }
        if left < look + 15. && cursor.next.is_none() {
            cursor.next = choose(cursor, graph, work, prefer)?;
        }
        if left < 0.5 && cursor.next.is_some() {
            work.transitions += 1;
            if work.transitions > MAX_TRANSITIONS {
                return Err(Error::Limit("lane assist transitions"));
            }
            cursor.edge = cursor.next.take();
            cursor.intent = 0.;
            cursor.station = 0.;
            player_steer = 0.;
            continue;
        }
        let target = match cursor.next.as_ref() {
            Some(next) if left < look => next.path().at(look - left),
            _ => e.path().at(cursor.station + look),
        };
        let alpha = turn(car.h, (target.y - car.y).atan2(target.x - car.x));
        let dist = (target.x - car.x).hypot(target.y - car.y);
        let dist = if dist == 0. { 1. } else { dist };
        let wheel = match car.steering {
            Steering::Chassis { wheelbase, radius } => {
                steer_for_curvature(2. * alpha.sin() / dist, speed, wheelbase, radius)?
            }
            // Source assist.ts uses the original TYPES yaw limit on two wheels.
            // Only normalized input and a cap go to the physical controller.
            Steering::Rider(kind) => {
                let spec = crate::two_wheel::profile(kind).spec();
                let yaw = 2. * alpha.sin() * speed.max(1.) / dist;
                let fast = (speed / spec.vmax).clamp(0., 1.);
                let max_w = (speed / 3.6).min(spec.turn * (1. - 0.35 * fast));
                (yaw / if max_w == 0. { 1. } else { max_w }).clamp(-1., 1.)
            }
        };
        return Ok(Some(Output {
            steer: wheel
                * if car.forward_speed == 0. {
                    1.
                } else {
                    car.forward_speed.signum()
                },
            cap: limit / 3.6,
            limit_kmh: limit,
            station: cursor.station,
            intent: cursor.intent,
            target,
            work: work.points,
            candidates: work.candidates,
            transitions: work.transitions,
        }));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{GraphBudget, GraphLimits, RawStreetEdge};
    fn raw(id: &str, u: &str, v: &str, pts: [[f64; 2]; 2]) -> RawStreetEdge {
        serde_json::from_value(serde_json::json!({"id":id,"u":u,"v":v,"pts":pts,"hw":"residential","width":6,"lanes":2})).unwrap()
    }
    #[test]
    fn rider_source_steering_limits_and_turns() {
        use crate::two_wheel::Kind::{Bike, Moto};
        let mut graph = DriveGraph::with_budget(GraphBudget::new(GraphLimits::default()));
        let mut entry = raw("in", "a", "b", [[0., 0.], [100., 0.]]);
        entry.maxspeed = Some(30.);
        let batch = graph.add_batch(vec![
            entry,
            raw("left", "b", "c", [[100., 0.], [100., 100.]]),
            raw("right", "b", "d", [[100., 0.], [100., -100.]]),
        ]).unwrap();
        // Direct Source LaneAssist.steer using DriveGraph.add and TYPES.
        for (kind, fast) in [(Bike, -0.07187545943120378), (Moto, -0.06167730736500645)] {
            for (x, v, intent, expected, next) in [
                (20., 0., 0., -0.08298755186721991, None),
                (20., 5., 0., -0.11232449297971919, None),
                (20., -5., 0., 0.11232449297971919, None),
                (20., 11., 0., fast, None),
                (96., 5., 1., 0.6413301662707844, Some("left")),
                (96., 5., -1., -1., Some("right")),
            ] {
                let mut car = crate::driving::Car::from_two_wheel(kind, x, 0., 0.).unwrap();
                car.vx = v;
                let mut state = State::new(&graph).unwrap();
                let out = state.steer(&graph, Driver::from_car(&car), intent, &mut |visit| {
                    for edge in batch.edges() {
                        visit(edge)?;
                    }
                    Ok(())
                }).unwrap().unwrap();
                assert!((out.steer - expected).abs() < 1e-12, "{kind:?} {x} {v} {out:?}");
                assert_eq!(out.cap, 30. / 3.6);
                assert_eq!(state.next().map(|e| e.raw().id.as_str()), next);
            }
        }
    }
    #[test]
    fn source_intent_retained_input_and_owner_retirement_are_bounded() {
        let budget = GraphBudget::new(GraphLimits::default());
        let mut g = DriveGraph::with_budget(budget.clone());
        let batch = g
            .add_batch(vec![
                raw("in", "a", "b", [[0., 0.], [100., 0.]]),
                raw("straight", "b", "c", [[100., 0.], [200., 0.]]),
                raw("left", "b", "d", [[100., 0.], [100., 100.]]),
                raw("right", "b", "e", [[100., 0.], [100., -100.]]),
            ])
            .unwrap();
        let base = budget.usage().bytes;
        let mut s = State::new(&g).unwrap();
        let car = Driver {
            x: 96.,
            y: g.get("in").unwrap().path().at(96.).y,
            h: 0.,
            forward_speed: 5.,
            steering: Steering::Chassis { wheelbase: 2.42, radius: 5.28 },
        };
        let near = |visit: &mut Visitor<'_>| {
            for e in batch.edges() {
                visit(e)?;
            }
            Ok(())
        };
        let mut dense = State::new(&g).unwrap();
        let same = dense.steer(&g, car, 1., &mut |visit| {
            for e in batch.edges().iter().cycle().take(4097) { visit(e)?; }
            Ok(())
        }).unwrap().unwrap();
        assert_eq!(same.candidates, 4097);
        drop(dense);
        let out = s.steer(&g, car, 1., &mut { near }).unwrap().unwrap();
        assert_eq!(same.steer, out.steer);
        assert_eq!(s.next().unwrap().raw().id, "left");
        assert_eq!(out.intent, 1.);
        assert_eq!(out.limit_kmh, 50.);
        assert_eq!(out.cap, 50. / 3.6);
        assert!(out.steer > 0. && out.steer <= 1.);
        let before = budget.usage();
        let out = s
            .steer(&g, car, 0., &mut |_| {
                panic!("retained lane must not requery candidates")
            })
            .unwrap()
            .unwrap();
        assert_eq!(out.candidates, 0);
        assert_eq!(s.next().unwrap().raw().id, "left");
        assert_eq!(budget.usage().bytes, before.bytes);
        assert_eq!(budget.usage().edges, before.edges);
        assert_eq!(budget.usage().references, before.references);
        s.steer(&g, car, -1., &mut |_| panic!()).unwrap();
        assert_eq!(s.next().unwrap().raw().id, "right");
        s.reset();
        s.steer_with_preference(&g, car, 0., &mut { near }, &mut |_| g.get("right").cloned())
            .unwrap();
        assert_eq!(
            s.next().unwrap().raw().id,
            "right",
            "actual route supplies neutral junction preference"
        );
        s.steer_with_preference(&g, car, 1., &mut |_| panic!(), &mut |_| {
            g.get("right").cloned()
        })
        .unwrap();
        assert_eq!(
            s.next().unwrap().raw().id,
            "left",
            "ordinary player intent overrides route"
        );
        let foreign = DriveGraph::with_budget(budget.clone());
        assert!(s.steer(&foreign, car, 0., &mut |_| panic!()).is_err());
        assert_eq!(s.next().unwrap().raw().id, "left");
        s.reset();
        assert!(s.edge().is_none() && s.next().is_none());
        drop(s);
        assert_eq!(budget.usage().bytes, base);
        g.release(batch).unwrap();
        assert_eq!(budget.usage().edges, 0);
    }
    #[test]
    fn missing_provider_and_foreign_edges_do_not_commit_partial_cursor() {
        let mut g = DriveGraph::default();
        let b = g
            .add_batch(vec![raw("a", "0", "1", [[0., 0.], [10., 0.]])])
            .unwrap();
        let mut other = DriveGraph::default();
        let f = other
            .add_batch(vec![raw("foreign", "0", "1", [[0., 0.], [10., 0.]])])
            .unwrap();
        let mut s = State::new(&g).unwrap();
        let c = Driver {
            x: 1.,
            y: 0.,
            h: 0.,
            forward_speed: 0.,
            steering: Steering::Chassis { wheelbase: 2.42, radius: 5.28 },
        };
        assert!(
            s.steer(&g, c, 0., &mut |visit| {
                visit(&b.edges()[0])?;
                Err(Error::Invalid("missing actual receipt"))
            })
            .is_err()
        );
        assert!(s.edge().is_none());
        assert!(
            s.steer(&g, c, 0., &mut |visit| visit(&f.edges()[0]))
                .is_err()
        );
        assert!(s.edge().is_none());
        assert!(
            s.steer(&g, Driver { x: 200., ..c }, 0., &mut |visit| visit(
                &b.edges()[0]
            ))
            .unwrap()
            .is_none()
        );
        assert_eq!(steer_for_curvature(0., 5., 2.42, 5.28).unwrap(), 0.);
        assert!(steer_for_curvature(0.1, 10., 2.42, 5.28).unwrap() > 0.);
        assert!(steer_for_curvature(0., 1., 0., 5.).is_err());
    }
}
