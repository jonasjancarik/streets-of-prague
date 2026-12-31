//! Do not join the back of a queue across a double tram track.
//! Read the current route, frozen road bodies and actual signal result.
//! A hold affects only the existing driver's target speed, before the
//! regular physical approach law and tyre solve.
use super::{Snapshot, parked_queries};
use sop_core::{
    network::NetworkError,
    play::Ground,
    routing::Route,
    traffic::{Agent, CarKey, Obstacle, ObstacleKind, SignalAhead, rail_crossing::{Corridor, entry}},
};

pub(super) fn return_gap(strip: Corridor, agent: &Agent) -> Option<f64> {
    let v = agent.vehicle();
    if v.support.level.or(v.support.road_level).unwrap_or(0) != 0 { return None; }
    strip.incoming_gap(&v.car)
}

// Use the controller's stop margin and service braking (2.5 m/s²),
// plus half a second before it acts on the newly committed strip.
#[cfg(any(test, feature = "rapier-physics"))]
fn can_yield(gap: f64, speed: f64) -> bool {
    gap >= 0.8 + 0.5 * speed + speed * speed / 5.
}

#[cfg(feature = "rapier-physics")]
impl super::NativeTraffic {
    pub(crate) fn room_to_return(&self, strip: Corridor) -> bool {
        self.agents().iter().all(|a| {
            return_gap(strip, a).is_none_or(|gap| can_yield(gap, a.vehicle().car.speed()))
        })
    }
}

// For a return to the lane or an oncoming tram, keep the nearer stop.
// A closed exit still takes priority. In particular,
// never replace a request to withdraw a nose from an occupied crossing.
pub(super) fn with_hold(
    gate: Option<entry::Entry>,
    gap: Option<f64>,
) -> Option<entry::Entry> {
    use entry::Entry::{NoseAcross, Occupied, Open};
    let Some(distance) = gap else { return gate };
    Some(match gate {
        Some(NoseAcross) => NoseAcross,
        Some(Open { line, .. } | Occupied(line)) => Occupied(line.min(distance)),
        None => Occupied(distance),
    })
}

/// Paired one-way busways sometimes inherit the same surveyed centre
/// between the kerbs. Keep the two opposing paths on their own tracks.
/// This is a steering request only, never a lane edit or a second solve.
pub(super) fn running_line(
    agent: &Agent,
    at: [f64; 2],
    tangent: [f64; 2],
    right: f64,
    world: &impl Ground,
) -> Option<f64> {
    if agent.route().head().raw().oneway && agent.route().head().raw().hw == "residential" {
        return sop_core::traffic::rail_crossing::paired_street(agent, at, tangent, right, world);
    }
    let edge = agent.route().legs().front()?.edge()?;
    if !edge.raw().oneway {
        return sop_core::traffic::rail_crossing::queue_line(agent, at, tangent, right, world);
    }
    let support = &agent.vehicle().support;
    let level = support.level.or(support.road_level).unwrap_or(0);
    busway(edge.raw(), Lane { at, tangent }, level, right, world)
}

fn busway(
    edge: &sop_core::network::RawStreetEdge,
    axis: Lane,
    level: i32,
    right: f64,
    world: &impl Ground,
) -> Option<f64> {
    use sop_core::network::ParkingOrientation;
    if edge.hw != "busway"
        || !edge.oneway
        || edge.lanes.is_some_and(|n| n != 1.)
        || edge
            .park
            .and_then(|k| k[0])
            .is_some_and(|p| p != ParkingOrientation::No)
    {
        return None;
    }
    let lane = edge.source_lane.as_ref()?;
    let [r, l] = lane.kerbs?;
    if r < 2.5 || l < 2.5 || lane.offset > -1. || (lane.offset - lane.middle).abs() > 0.1 {
        return None;
    }
    // Require two parallel rails on this deck. The probes are four
    // metres apart, wider than the full 3.30 m band of a single rail.
    let [fx, fy] = axis.tangent;
    let transverse = [fy, -fx];
    for d in [-2., 2.] {
        let x = axis.at[0] + d * fy;
        let y = axis.at[1] - d * fx;
        if !world.crossing_rail(x, y, level, transverse)
            || world.crossing_rail(x, y, level, axis.tangent)
        {
            return None;
        }
    }
    // Aim back towards the original directed way, leaving a 40 cm
    // margin beyond this particular vehicle's half-width.
    let shift = (-lane.offset).min(right - 0.4);
    (shift > 0.).then_some(shift)
}

#[derive(Clone, Copy)]
struct Lane {
    at: [f64; 2],
    tangent: [f64; 2],
}

// Sample the driver's own planned junction connector as well as both
// road legs. Never grow the route or draw a choice for the driver.
fn sample(route: &Route, mut d: f64) -> Option<Lane> {
    for (i, leg) in route.legs().iter().enumerate() {
        let base = if i == 0 { route.station() } else { leg.start() };
        let left = (leg.end() - base).max(0.);
        if d <= left {
            let p = leg.path().at(base + d);
            let (s, c) = p.ang.sin_cos();
            return Some(Lane {
                at: [p.x, p.y],
                tangent: [c, s],
            });
        }
        d -= left;
    }
    None
}

#[derive(Clone, Copy, Debug)]
struct Crossing {
    // All distances along the lane from the current route cursor.
    first: f64,
    exit: f64,
    nose: f64,
    speed: f64,
    length: f64,
    width: f64,
    left_turn: Option<[f64; 2]>,
}

// Only a left turn across opposing traffic needs the longer query.
const APPROACH: f64 = 18.;

impl Crossing {
    fn locate(
        at: &impl Fn(f64) -> Option<Lane>,
        world: &impl Ground,
        level: i32,
        nose: f64,
        speed: f64,
        length: f64,
        width: f64,
    ) -> Option<Self> {
        // Braking distance at 2.5 m/s² plus reaction and steering room.
        let look = nose + (speed * speed / 5. + speed * 0.5 + 5.).min(60.);
        let mut first = None;
        let mut last = 0.;
        // At a fan of points, two curved branches can extend a double
        // crossing beyond 17 m. Only grow the envelope for distinct
        // bands that the driver crosses on a through movement.
        const MAX_SPAN: f64 = 24.;
        let mut split = false;
        let mut d = 0.;
        while d <= look + MAX_SPAN + 4. {
            if first.is_none() && d > look || first.is_some() && d > last + 4. {
                break;
            }
            let Some(p) = at(d) else { break };
            if world.crossing_rail(p.at[0], p.at[1], level, p.tangent) {
                // Already committed? Do not stop a driver on the first
                // track just because there is a second one ahead.
                if d < nose - 0.35 {
                    return None;
                }
                split |= first.is_some() && d - last > 1.;
                if d - *first.get_or_insert(d) > MAX_SPAN {
                    return None;
                }
                last = d;
            }
            d += 1.;
        }
        let start = first?;
        if last - start > 17. {
            let entry = at(0.)?;
            let exit = at(last)?;
            let [fx, fy] = entry.tangent;
            if !split
                || exit.tangent[0] * fx + exit.tangent[1] * fy < 0.8
                || (exit.at[0] - entry.at[0]) * fx + (exit.at[1] - entry.at[1]) * fy < last * 0.8
            {
                return None;
            }
        }
        // A connector turning OUT of a shared tram lane changes heading
        // while it is still on the same rail. Its first transverse sample
        // is not a new entry. Hold only if the previous lane actually
        // had a gap outside the rail envelope in which to queue. Every
        // sample before 'start' already failed the transverse test above.
        let mut outside = false;
        for i in 0..start as usize {
            let p = at(i as f64)?;
            let [fx, fy] = p.tangent;
            if !world.crossing_rail(p.at[0], p.at[1], level, [-fy, fx]) {
                outside = true;
                break;
            }
        }
        if !outside {
            return None;
        }
        // A refuge between bands must fit this vehicle plus 1.5 m.
        // Check the corners as well as the centre on skew crossings.
        // A short refuge can still be blocked by the back of a queue
        // just entering the next band. Check one vehicle into that
        // entrance, but leave its far exit to the next approach.
        let mut far = last + 0.5;
        let mut probe = far + 0.5;
        while probe <= far + length + 3.5 && probe <= last + MAX_SPAN {
            let Some(p) = at(probe) else { break };
            let [fx, fy] = p.tangent;
            if [0., -width * 0.5, width * 0.5].into_iter().any(|side| {
                world.crossing_rail(p.at[0] - side * fy, p.at[1] + side * fx, level, p.tangent)
            }) {
                if probe - 0.25 - far >= length + 1.5 {
                    far = probe;
                    break;
                }
                far = probe + 0.25;
            }
            probe += 0.5;
        }
        let exit = far + length + 1.5;
        let [fx, fy] = at(0.)?.tangent;
        let left_turn = at(exit).and_then(|p| {
            (fx * p.tangent[1] - fy * p.tangent[0] > 0.5).then_some([fx, fy])
        });
        Some(Self {
            first: start - 0.5,
            exit,
            nose,
            speed,
            length,
            width,
            left_turn,
        })
    }

    fn line(self) -> f64 {
        (self.first - self.nose).max(0.)
    }

    // At an oblique crossing the inner bumper corner can reach a rail
    // before the middle of the nose. Only adjust an existing hold. The
    // actual crossing, signal and commitment tests stay on the lane.
    fn stop_before(self, at: &impl Fn(f64) -> Option<Lane>, world: &impl Ground, level: i32) -> f64 {
        let line = self.line();
        if line == 0. {
            return 0.;
        }
        for setback in [1.5, 1., 0.5] {
            let Some(p) = at((self.first - setback).max(0.)) else { continue };
            let [fx, fy] = p.tangent;
            for side in [-self.width * 0.5, self.width * 0.5] {
                if world.crossing_rail(p.at[0] - side * fy, p.at[1] + side * fx, level, p.tangent) {
                    // This sample is already inside. Stop at the previous one.
                    return (line - setback - 0.5).max(0.);
                }
            }
        }
        line
    }

    fn red_within(self, light: Option<SignalAhead>) -> bool {
        light.is_some_and(|s| s.distance >= self.line() && s.distance + self.nose < self.exit)
    }

    // A bend and a second set of points can hide an approaching tram
    // beyond the road controller's local steering preview. At the first
    // stop line compare arrival and clearance along the actual road
    // connector, using the three frozen sections of each tram.
    fn meets_tram(
        self,
        at: &impl Fn(f64) -> Option<Lane>,
        world: &impl Ground,
        level: i32,
        centre: [f64; 2],
        trams: &[Obstacle],
    ) -> bool {
        use sop_core::trams::{HALF, STEP};
        let reach = (self.exit - self.first) * 0.5 + APPROACH + HALF + self.width;
        for tram in trams.chunks_exact(21) {
            let mid = tram[10];
            if (mid.x - centre[0]).abs() > reach || (mid.y - centre[1]).abs() > reach {
                continue;
            }
            let speed = mid.vx.hypot(mid.vy);
            for (i, section) in tram.chunks_exact(7).enumerate().rev() {
                let (tail, nose) = (section[0], section[6]);
                let (x, y) = (nose.x - tail.x, nose.y - tail.y);
                let span = x.hypot(y);
                if span < 0.01 { continue; }
                let (fx, fy) = (x / span, y / span);
                let r = nose.r + self.width * 0.5 + 0.25;
                let look = if speed < 0.45 { 0. } else { (speed * 4.5).min(APPROACH) };
                let mut d = self.first;
                loop {
                    let Some(p) = at(d) else { break };
                    let (dx, dy) = (p.at[0] - nose.x, p.at[1] - nose.y);
                    let along = dx * fx + dy * fy;
                    if along >= -span - r && along <= look + r && (dy * fx - dx * fy).abs() <= r
                        && world.crossing_rail(p.at[0], p.at[1], level, p.tangent)
                    {
                        // A stationary section only occupies its actual
                        // footprint. For a moving one include the rear of
                        // the train. Allow 1.8 m/s² for a car starting off.
                        let to_front = (d - self.nose - r).max(0.);
                        let enters = ((self.speed.powi(2) + 3.6 * to_front).sqrt() - self.speed) / 1.8;
                        let clears = (d - self.nose + self.length + r) / self.speed.max(2.4) + 0.45;
                        if speed < 0.45 || (along - r <= speed * clears
                            && along + span + r + i as f64 * STEP >= speed * enters)
                        {
                            return true;
                        }
                    }
                    if d >= self.exit { break; }
                    d = (d + 0.75).min(self.exit);
                }
            }
        }
        false
    }

    fn contains(
        self,
        at: &impl Fn(f64) -> Option<Lane>,
        own: CarKey,
        world: &impl Ground,
        level: i32,
        o: Obstacle,
    ) -> bool {
        if !matches!(
            o.kind,
            ObstacleKind::Car | ObstacleKind::Player | ObstacleKind::Person
        ) || o.car_key == Some(own)
        {
            return false;
        }
        // A left-turning driver can enter an empty crossing and meet an
        // oncoming car nose to nose at the exit. Check its next two seconds
        // of travel before committing. Keep through traffic and pedestrians
        // on the ordinary slow-queue test.
        let speed2 = o.vx * o.vx + o.vy * o.vy;
        let approaching = o.kind != ObstacleKind::Person && speed2 > 1.
            && self.left_turn.is_some_and(|[x, y]| o.vx * x + o.vy * y < -0.85 * speed2.sqrt());
        let slow = speed2 <= 9.;
        if !slow && !approaching {
            return false;
        }
        // The snapshot already contains the full sequence of bumper
        // circles. A truck can block the lane even with its cab clear.
        // On a split crossing a pedestrian can also be waiting on the
        // road beyond the second rail. A bus cannot enter if yielding
        // there would leave its tail on the tracks. Test the same live
        // footprint and deck as for vehicles, excluding the pavement.
        let r = o.r + self.width * 0.5;
        let mut d = self.first.max(0.);
        loop {
            let Some(p) = at(d) else { return false };
            let dx = o.x - p.at[0];
            let dy = o.y - p.at[1];
            let arriving = approaching && {
                let t = -(dx * o.vx + dy * o.vy) / speed2;
                t > 0. && t <= 2. && speed2 * t * t <= APPROACH * APPROACH
                    && (dx + t * o.vx).powi(2) + (dy + t * o.vy).powi(2) <= r * r
            };
            if (slow && dx * dx + dy * dy <= r * r) || arriving {
                if o.kind == ObstacleKind::Person && world.road_at(o.x, o.y) == Some(false) {
                    return false;
                }
                // Compare against the lane there, not the height of the
                // driver's front axle some tens of metres up a slope.
                let Some(z) = o.z else { return true };
                let deck = world.level_height(p.at[0], p.at[1], level);
                return !deck.is_finite() || (z - deck).abs() <= 1.7;
            }
            if d >= self.exit {
                return false;
            }
            d = (d + 0.75).min(self.exit);
        }
    }
}

pub(super) fn wait_at(
    agent: &Agent,
    light: Option<SignalAhead>,
    world: &impl Ground,
    snapshot: &Snapshot,
    parked: &parked_queries::Frozen,
    trams: &[Obstacle],
) -> Result<Option<entry::Entry>, NetworkError> {
    let v = agent.vehicle();
    let c = &v.car;
    let shape = c.dimensions();
    let level = v.support.level.or(v.support.road_level).unwrap_or(0);
    let at = |d| sample(agent.route(), d);
    let Some(here) = at(0.) else { return Ok(None) };
    let along = (c.x - here.at[0]) * here.tangent[0] + (c.y - here.at[1]) * here.tangent[1];
    let nose = (shape.length * 0.5 + along).max(0.);
    if nose > shape.length + 2. {
        return Ok(None);
    }
    let Some(gate) = Crossing::locate(
        &at,
        world,
        level,
        nose,
        agent.speed(),
        shape.length,
        shape.width,
    ) else {
        return Ok(None);
    };
    if gate.red_within(light) {
        return Ok(Some(entry::Entry::Occupied(gate.stop_before(&at, world, level))));
    }
    let Some(centre) = at((gate.first + gate.exit) * 0.5) else {
        return Ok(None);
    };
    let radius = (gate.exit - gate.first) * 0.5 + 3.
        + if gate.left_turn.is_some() { APPROACH } else { 0. };
    let mut blocked = false;
    snapshot.visit_combined(parked, centre.at, radius, &mut |row| {
        blocked = blocked || gate.contains(&at, CarKey(v.id().encoded()), world, level, row.value);
        Ok(())
    })?;
    let line = gate.stop_before(&at, world, level);
    if blocked || gate.meets_tram(&at, world, level, centre.at, trams) {
        return Ok(Some(entry::Entry::occupied(line, c, world, level, trams)));
    }
    let mut path = entry::Path::default();
    let step = (gate.exit - gate.first) / (path.len() - 1) as f64;
    for (i, point) in path.iter_mut().enumerate() {
        // An incomplete route is not a request for priority.
        let Some(p) = at(gate.first + step * i as f64) else { return Ok(None) };
        *point = p.at;
    }
    Ok(Some(entry::Entry::Open { line, level, path }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::static_tram::Rail;

    #[test]
    fn forecast_matches_accepted_bodies_and_stays_inside_the_snapshot_budget() {
        use super::super::NativeTraffic;
        use sop_core::{city_identity::CityIds, network::DriveGraph, trams::{MAX_TRAMS, Ride}};
        use sop_core::traffic::rail_crossing::left_turn::Course;
        let g = DriveGraph::default();
        let ids = CityIds::new(g.budget(), 1024).unwrap();
        let mut traffic = NativeTraffic::new(&g, ids, Default::default()).unwrap();
        traffic.prepare_trams(g.budget()).unwrap();
        let bytes = traffic.tram_bytes();
        let before = g.budget().usage().bytes;
        let circle = Obstacle {
            x: 0., y: 1., z: None, vx: 5., vy: 0., r: 1.25, kind: ObstacleKind::Tram,
            car_key: None, piece_key: None,
        };
        let full = vec![circle; MAX_TRAMS * 21];
        let ride = Ride::default();
        traffic.set_trams(&full, &ride).unwrap();
        let mut seen = 0;
        traffic.set_tram_courses(|i| {
            assert_eq!(seen, i);
            seen += 1;
            Course::new(None, 5., |d| [d, 1.])
        });
        assert_eq!(seen, MAX_TRAMS);
        assert!(traffic.set_trams(&full[..20], &ride).is_err());
        assert_eq!(traffic.tram_courses.len(), MAX_TRAMS);
        assert_eq!(traffic.tram_obstacles.len(), full.len());
        traffic.set_trams(&full[..21], &ride).unwrap();
        assert!(traffic.tram_courses.is_empty());
        traffic.set_tram_courses(|i| {
            assert_eq!(i, 0);
            Course::new(None, 0., |d| [d, 1.])
        });
        assert_eq!(traffic.tram_courses.len(), 1);
        traffic.set_trams(&[], &ride).unwrap();
        traffic.set_tram_courses(|_| panic!("no stale courses"));
        assert!(traffic.tram_courses.is_empty());
        assert_eq!(traffic.tram_bytes(), bytes);
        assert_eq!(g.budget().usage().bytes, before);
    }

    #[test]
    fn accept_a_gap_only_if_approaching_traffic_can_still_stop() {
        assert!(can_yield(12., 6.));
        assert!(!can_yield(12., 10.));
        assert!(!can_yield(25., 10.));
        assert!(can_yield(26., 10.));
        assert!(!can_yield(0.5, 0.));
    }

    #[test]
    fn another_hold_cannot_cancel_an_earlier_stop_or_an_occupied_exit() {
        use entry::Entry::{NoseAcross, Occupied, Open};
        let open = || Open { line: 12., level: 0, path: [[0., 0.]; 9] };
        assert!(matches!(with_hold(None, Some(7.)), Some(Occupied(7.))));
        assert!(matches!(with_hold(Some(open()), None), Some(Open { .. })));
        assert!(matches!(with_hold(Some(open()), Some(7.)), Some(Occupied(7.))));
        assert!(matches!(with_hold(Some(Occupied(3.)), Some(7.)), Some(Occupied(3.))));
        assert!(matches!(with_hold(Some(NoseAcross), Some(7.)), Some(NoseAcross)));
    }

    struct Street(Vec<Rail>);
    impl Ground for Street {
        fn height(&self, _: f64, _: f64) -> f64 {
            62.4
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
        fn crossing_rail(&self, x: f64, y: f64, level: i32, along: [f64; 2]) -> bool {
            level == 0 && self.0.iter().any(|r| r.crosses_lane(x, y, along))
        }
    }

    // Olšanská, edge 29527227>29403188>0. These are parts of the
    // two real rails in 67_62, not an intersection bounding box.
    fn street() -> Street {
        let rail = |a, b| Rail {
            kind: "tram".to_owned(),
            pts: vec![a, b],
        };
        Street(vec![
            rail([-469.18, 2555.77], [-454.42, 2558.60]),
            rail([-456.45, 2561.47], [-470.98, 2558.68]),
        ])
    }
    #[test]
    fn zelivskeho_pair_keeps_its_side_before_the_oncoming_tram_arrives() {
        // Tile 70_65, just south of Biskupcova. Both preprocessed paths
        // share nearly the same centre despite two distinct directed ways.
        let rail = |a, b| Rail {
            kind: "tram".to_owned(),
            pts: vec![a, b],
        };
        let street = Street(vec![
            rail([231.79, 3210.99], [233.22, 3206.69]),
            rail([236.12, 3207.64], [206.14, 3298.15]),
        ]);
        let mut edge: sop_core::network::RawStreetEdge =
            serde_json::from_value(serde_json::json!({
                "id":"4142343072>4142343073>0", "u":"4142343072", "v":"4142343073",
                "hw":"busway", "oneway":true, "lanes":1, "width":6.,
                "pts":[[236.45,3207.75],[214.16,3274.95]],
                "sourceLane":{"offset":-1.877988, "middle":-1.877988, "width":5.666712,
                    "kerbs":[2.833356,2.833356], "speed":9.,
                    "path":[[234.673819,3207.160847],[233.435260,3210.894106]]}
            }))
            .unwrap();
        let angle = (3210.894106_f64 - 3207.160847).atan2(233.435260 - 234.673819);
        let (s, c) = angle.sin_cos();
        let axis = Lane {
            at: [233.435260, 3210.894106],
            tangent: [c, s],
        };
        let right = 2.833356 - 0.90;
        let shift = busway(&edge, axis, 0, right, &street).unwrap();
        assert!((shift - (right - 0.4)).abs() < 1e-8);
        let [x, y] = axis.at;
        let left = (3210.99 - y) * c - (231.79 - x) * s;
        assert!(left < 1.25 + 0.9 && left + shift > 1.25 + 0.9 + 0.46);
        assert!(busway(&edge, axis, 0, 0.3, &street).is_none());
        assert!(busway(&edge, axis, 1, right, &street).is_none());
        let single = Street(vec![
            rail([231.79, 3210.99], [233.22, 3206.69]),
            rail([0., 0.], [1., 0.]),
        ]);
        assert!(busway(&edge, axis, 0, right, &single).is_none());
        edge.oneway = false;
        assert!(busway(&edge, axis, 0, right, &street).is_none());
        edge.oneway = true;
        edge.source_lane.as_mut().unwrap().kerbs = None;
        assert!(busway(&edge, axis, 0, right, &street).is_none());
    }

    #[test]
    fn spalena_sedan_is_already_on_the_track_before_turning_into_ostrovni() {
        let street = Street(vec![
            Rail {
                kind: "tram".into(),
                pts: vec![
                    [-3291.05, 2395.33],
                    [-3289.56, 2389.51],
                    [-3281.23, 2352.68],
                ],
            },
            Rail {
                kind: "tram".into(),
                pts: vec![[-3288.23, 2397.3], [-3286.51, 2390.60], [-3279.59, 2361.93]],
            },
        ]);
        // Position and heading of the stopped sedan on 282761013>25657278.
        // Its connector turns right towards the second driver in Ostrovní.
        let at = |d: f64| {
            let (s, c) = (-1.346688947507924_f64).sin_cos();
            let turn = (d - 2.).clamp(0., 2.);
            let angle = -1.346688947507924 - turn * 0.68;
            let (v, u) = angle.sin_cos();
            Some(Lane {
                at: [
                    -3290.424 + c * d.min(2.) + u * (d - 2.).max(0.),
                    2393.375 + s * d.min(2.) + v * (d - 2.).max(0.),
                ],
                tangent: [u, v],
            })
        };
        let turn = at(3.).unwrap();
        assert!(street.crossing_rail(turn.at[0], turn.at[1], 0, turn.tangent));
        assert!(Crossing::locate(&at, &street, 0, 2.3, 0., 4.6, 1.8).is_none());
    }

    fn lane(d: f64) -> Option<Lane> {
        // Approach from ten metres before the recorded connector.
        let angle = 3.0550012347826_f64.atan2(-1.80000072753177);
        let (s, c) = angle.sin_cos();
        Some(Lane {
            at: [
                -456.9848459015368 + (d - 10.) * c,
                2554.6683559336284 + (d - 10.) * s,
            ],
            tangent: [c, s],
        })
    }
    fn obstruction() -> Obstacle {
        Obstacle {
            x: -463.76568,
            y: 2565.30443,
            z: Some(62.414),
            r: 0.895,
            vx: 0.,
            vy: 0.,
            kind: ObstacleKind::Car,
            car_key: Some(CarKey(201863462963)),
            piece_key: None,
        }
    }

    #[test]
    fn kinskych_queue_leaves_room_for_the_front_corner_of_the_suv() {
        // The curb-side rail and north-west approach observed before Ujezd.
        let world = Street(vec![Rail {
            kind: "tram".to_owned(),
            pts: vec![[-4398.43, 2119.95], [-4397.49, 2124.19],
                [-4396.87, 2126.45], [-4395.1, 2131.79]],
        }]);
        let (s, c) = 2.125114_f64.sin_cos();
        let at = |d: f64| Some(Lane {
            at: [-4394.58965 + (d - 8.) * c, 2122.67492 + (d - 8.) * s],
            tangent: [c, s],
        });
        let gate = Crossing::locate(&at, &world, 0, 2.325, 7., 4.65, 1.88).unwrap();
        let corner_on_track = |stop| {
            let p = at(stop + gate.nose).unwrap();
            world.crossing_rail(p.at[0] - 0.94 * s, p.at[1] + 0.94 * c, 0, p.tangent)
        };
        assert!(corner_on_track(gate.line()));
        let stop = gate.stop_before(&at, &world, 0);
        assert!(!corner_on_track(stop));
        assert!((0.5..=2.).contains(&(gate.line() - stop)));
        assert_eq!(gate.stop_before(&at, &world, 1), gate.line());
        assert!(!gate.red_within(Some(SignalAhead { distance: stop, held: true })));
    }

    fn junction(tile: &str, legs: &[&str], approach: f64) -> (Street, Route) {
        use sop_core::{
            network::{DriveGraph, RawStreetEdge},
            routing::{RouteChoice, RouteOptions, SearchLimits},
        };
        let base = std::env::var_os("SOP_PRAGUE_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public/data/praha_now")
            });
        let tile: serde_json::Value = serde_json::from_slice(
            &std::fs::read(base.join(format!("tiles/{tile}.json"))).unwrap(),
        )
        .unwrap();
        let world = Street(serde_json::from_value(tile["rails"].clone()).unwrap());
        let streets: Vec<RawStreetEdge> =
            serde_json::from_value(tile["drive"].clone()).unwrap();
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(streets.into_iter().filter(|e| legs.contains(&e.id.as_str())).collect())
            .unwrap();
        let edge = graph.edges().iter().find(|e| e.raw().id == legs[0]).unwrap();
        let route = Route::new(
            &graph,
            edge.clone(),
            edge.path().length() - approach,
            &mut RouteChoice { random: &mut || 0.5, pick: None },
            RouteOptions { main: false, lean: false },
            SearchLimits::default(),
        )
        .unwrap();
        (world, route)
    }

    #[test]
    fn biskupcova_connector_keeps_the_approach_to_the_rail_fan_clear() {
        let (world, route) = junction("69_65", &[
            "29527230>21673415>0", "21673415>29527232>0", "29527232>21673414>0",
        ], 17.);
        let at = |d| sample(&route, d);
        let car = Obstacle {
            x: 178.5, y: 3417.5, r: 0.91, z: None, ..obstruction()
        };
        let gate = Crossing::locate(&at, &world, 0, 2.3, 8., 4.6, 1.86).unwrap();
        assert!(gate.stop_before(&at, &world, 0) > 0.);
        assert!(gate.contains(&at, CarKey(28), &world, 0, car));
        let away = Obstacle { x: 175., y: 3429., ..car };
        assert!(!gate.contains(&at, CarKey(28), &world, 0, away));
        let committed = |d| at(d + 6.);
        assert!(Crossing::locate(&committed, &world, 0, 2.3, 8., 4.6, 1.86).is_none());
    }

    #[test]
    fn biskupcova_tram_reaches_the_far_connector_before_the_sedan_can_exit() {
        let (world, route) = junction("69_65", &[
            "29527230>21673415>0", "21673415>29527232>0", "29527232>21673414>0",
        ], 20.5);
        let at = |d| sample(&route, d);
        let gate = Crossing::locate(&at, &world, 0, 2.3, 4.36, 4.6, 1.86).unwrap();
        let centre = at((gate.first + gate.exit) * 0.5).unwrap().at;
        // The last full observation before entering the first track in
        // run 30268. The driver eventually stopped at (180.5, 3411.6)
        // facing the cab, 217 m before the platform.
        let make = |shift, side, speed| -> [Obstacle; 21] {
            let (s, c) = (-2.86671_f64).sin_cos();
            std::array::from_fn(|i| {
                let d = (i / 7) as f64 * sop_core::trams::STEP
                    + [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85][i % 7] + shift;
                Obstacle {
                    x: 215.75575 + d * c - side * s, y: 3427.13509 + d * s + side * c,
                    vx: speed * c, vy: speed * s, z: None, kind: ObstacleKind::Tram,
                    r: 1.25, car_key: None, ..obstruction()
                }
            })
        };
        let waits = |tram: &[Obstacle; 21]| gate.meets_tram(&at, &world, 0, centre, tram);
        let incoming = make(0., 0., 3.7545);
        assert!(gate.stop_before(&at, &world, 0) > 4.36_f64.powi(2) / 6.);
        // Keep yielding as the sedan brakes at 2.5 m/s². Moving the origin
        // changes which samples fall on the short islands between tracks.
        for step in 0..=23 {
            let time = f64::from(step) / 10.;
            let stop = time.min(4.36 / 2.5);
            let progress = 4.36 * stop - 1.25 * stop * stop;
            let speed = (4.36 - 2.5 * time).max(0.);
            let lane = |d| at(d + progress);
            let gate = Crossing::locate(&lane, &world, 0, 2.3, speed, 4.6, 1.86).unwrap();
            let centre = lane((gate.first + gate.exit) * 0.5).unwrap().at;
            let moving = make(time * 3.7545, 0., 3.7545);
            assert!(gate.meets_tram(&lane, &world, 0, centre, &moving), "{time}s: {gate:?}");
        }
        assert!(!gate.meets_tram(&at, &world, 1, centre, &incoming));
        assert!(!waits(&make(0., 0., 0.)));
        assert!(!waits(&make(-22., 0., 3.7545)));
        assert!(!waits(&make(0., -18., 3.7545)));
        assert!(waits(&make(17., 0., 0.)));
        assert!(!waits(&make(65., 0., 3.7545)));
    }

    #[test]
    fn vozovna_zizkov_left_turn_does_not_commit_across_the_tracks_into_an_oncoming_taxi() {
        let (world, route) = junction("72_66", &[
            "25973312>21673421>0", "21673421>25917319>0", "25917319>25973396>0",
        ], 9.);
        let at = |d| sample(&route, 5. + d);
        let gate = Crossing::locate(&at, &world, 0, 2.3, 5.24, 4.6, 1.88).unwrap();
        let taxi = Obstacle {
            x: 892.49, y: 3608.13, vx: 1.01, vy: -8.38, r: 0.93, z: None, ..obstruction()
        };
        let blocked = |o| gate.contains(&at, CarKey(41), &world, 0, o);
        assert!(gate.line() > 2.);
        assert!(blocked(taxi), "{gate:?}");
        assert!(!blocked(Obstacle { vx: -1.01, vy: 8.38, ..taxi }));
        assert!(!blocked(Obstacle { y: 3634., ..taxi }));
        assert!(!blocked(Obstacle { z: Some(84.), ..taxi }));
        assert!(!blocked(Obstacle { vx: 8., vy: 1., ..taxi }));
    }

    #[test]
    fn spalena_truck_can_turn_when_the_crossing_queue_steps_back_to_the_kerb() {
        let (world, route) = junction("55_62", &[
            "25657382>25657274>0", "25657274>282761013>0",
        ], 7.);
        // At the recorded cursor on the connector the truck's front
        // overhang has already swung out from the incoming lane.
        let at = |d| sample(&route, 0.82446 + d);
        let here = at(0.).unwrap();
        let nose = 4.8 + (-3327.109 - here.at[0]) * here.tangent[0]
            + (2523.245 - here.at[1]) * here.tangent[1];
        let gate = Crossing::locate(&at, &world, 0, nose.max(0.), 0., 9.6, 2.54).unwrap();
        let waiting = |x, y| gate.contains(&at, CarKey(79), &world, 0, Obstacle {
            x, y, z: None, kind: ObstacleKind::Person, r: 0.4, car_key: None, ..obstruction()
        });
        assert!(waiting(-3323.59, 2512.51), "{gate:?}");
        assert!(!waiting(-3327.82, 2511.55));
    }

    #[test]
    fn narodni_divadlo_wait_before_the_whole_fan_if_the_exit_is_occupied() {
        // From the embankment across the bridge approach, including both
        // rounded lane connectors. A coarse line between the three nodes
        // would miss the short gap beside the incoming shared track.
        let (world, route) = junction("54_61", &[
            "1548825601>1014526019>0", "1014526019>8810430>0", "8810430>1014526065>0",
        ], 7.6);
        let mut car = obstruction();
        car.x = -3757.27;
        car.y = 2421.90;
        car.z = None;
        let own = CarKey(28);
        for progress in [0., 4.5, 6., 8.5] {
            let at = |d| sample(&route, progress + d);
            let q = Crossing::locate(&at, &world, 0, 2.3, 5., 4.6, 1.82).unwrap();
            assert!((8.0..10.1).contains(&(progress + q.line())), "{progress} {q:?}");
            assert!(q.exit - q.first > 23.);
            assert!(q.contains(&at, own, &world, 0, car));
        }
        let inside = |d| sample(&route, 15. + d);
        assert!(Crossing::locate(&inside, &world, 0, 2.3, 2., 4.6, 1.82).is_none());
    }

    #[test]
    fn olsanska_leave_both_tracks_free_if_the_back_of_the_queue_would_not_clear() {
        let world = street();
        let q = Crossing::locate(&lane, &world, 0, 2.4, 5., 4.8, 1.9).unwrap();
        assert!((q.line() - 9.1).abs() < 0.1);
        assert!(q.exit > 24. && q.exit < 26.);
        let own = CarKey(154618822702);
        let hold = |o| q.contains(&lane, own, &world, 0, o);
        let mut car = obstruction();
        assert!(hold(car));
        assert!(!q.contains(&lane, car.car_key.unwrap(), &world, 0, car));
        car.z = Some(68.4);
        assert!(!hold(car));
        car.z = None;
        car.vx = 6.;
        assert!(!hold(car));
        car.vx = 0.;
        car.kind = ObstacleKind::Player;
        assert!(hold(car));
        car.x += 5.;
        assert!(!hold(car));
    }

    #[test]
    fn olsanska_bus_leaves_the_tracks_free_for_a_pedestrian_on_the_exit() {
        let world = street();
        let own = CarKey(90194313219);
        let gate = |length, width| {
            Crossing::locate(&lane, &world, 0, length / 2., 7., length, width).unwrap()
        };
        let bus = gate(12., 2.59);
        let car = gate(4.8, 1.9);
        // Walker 1185 on the first half of the split crossing. A shorter
        // car can wait clear of the tracks, the bus cannot.
        let person = Obstacle {
            x: -465.7997233486146,
            y: 2570.7559317064824,
            z: Some(62.390390614437905),
            kind: ObstacleKind::Person,
            r: 0.4,
            car_key: None,
            ..obstruction()
        };
        let blocked = |o| bus.contains(&lane, own, &world, 0, o);
        assert!(blocked(person));
        assert!(!car.contains(&lane, own, &world, 0, person));
        assert!(!blocked(Obstacle {
            z: Some(68.),
            ..person
        }));
        assert!(!blocked(Obstacle {
            x: person.x + 3.,
            ..person
        }));
        // No release while the second pedestrian is still in the lane.
        assert!(blocked(Obstacle {
            x: -468.02583643134284,
            y: 2572.8684919779867,
            ..person
        }));
    }

    #[test]
    fn account_for_the_whole_vehicle_and_only_the_actual_stop_line() {
        let world = street();
        let make =
            |length| Crossing::locate(&lane, &world, 0, length / 2., 7., length, 2.).unwrap();
        let (hatch, bus) = (make(4.), make(12.));
        let at = lane(30.).unwrap().at;
        let car = Obstacle {
            x: at[0],
            y: at[1],
            ..obstruction()
        };
        let own = CarKey(12839292);
        assert!(!hatch.contains(&lane, own, &world, 0, car));
        assert!(bus.contains(&lane, own, &world, 0, car));
        let stop = |distance| {
            Some(SignalAhead {
                distance,
                held: true,
            })
        };
        assert!(!hatch.red_within(None));
        assert!(!hatch.red_within(stop(6.)));
        assert!(hatch.red_within(stop(14.)));
        assert!(!hatch.red_within(stop(30.)));
        assert!(!hatch.red_within(stop(f64::INFINITY)));
    }

    #[test]
    fn a_gap_between_two_crossings_can_fit_a_car_but_not_a_bus() {
        let rail = |x| Rail { kind: "tram".into(), pts: vec![[x, -10.], [x, 10.]] };
        let street = Street(vec![rail(10.), rail(24.)]);
        let at = |d| Some(Lane { at: [d, 0.], tangent: [1., 0.] });
        let gate = |length, width| {
            Crossing::locate(&at, &street, 0, length * 0.5, 6., length, width).unwrap()
        };
        let car = gate(4.5, 1.8);
        let truck = gate(9.6, 2.54);
        let bus = gate(12., 2.6);
        let bike = gate(2., 0.8);
        let queue = Obstacle { x: 32., y: 0., z: None, ..obstruction() };
        let waits = |q: Crossing| q.contains(&at, CarKey(11), &street, 0, queue);
        assert!(waits(bus) && waits(truck));
        assert!(!waits(car) && !waits(bike));
        assert!(bus.exit > 38. && car.exit < 19.);
        let separate = Street(vec![rail(10.), rail(31.)]);
        let q = Crossing::locate(&at, &separate, 0, 6., 6., 12., 2.6).unwrap();
        assert!(q.exit < 27.);
    }

    #[test]
    fn no_new_hold_over_a_different_deck_or_inside_the_crossing() {
        let world = street();
        let at = |d| lane(d + 11.);
        assert!(Crossing::locate(&at, &world, 0, 2.4, 5., 4.8, 1.9).is_none());
        assert!(Crossing::locate(&lane, &world, 1, 2.4, 5., 4.8, 1.9).is_none());
        assert!(Crossing::locate(&lane, &world, 0, 2.4, 0., 4.8, 1.9).is_none());
    }
}
