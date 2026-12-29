//! Do not join the back of a queue across a double tram track.
//! Read the current route, frozen road bodies and actual signal result.
//! A hold affects only the existing driver's target speed, before the
//! regular physical approach law and tyre solve.
use super::{Snapshot, parked_queries};
use sop_core::{
    network::NetworkError,
    play::Ground,
    routing::Route,
    traffic::{Agent, CarKey, Obstacle, ObstacleKind, SignalAhead},
};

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
    width: f64,
}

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
        Some(Self {
            first: start - 0.5,
            exit: last + 0.5 + length + 1.5,
            nose,
            width,
        })
    }

    fn line(self) -> f64 {
        (self.first - self.nose).max(0.)
    }

    fn red_within(self, light: Option<SignalAhead>) -> bool {
        light.is_some_and(|s| s.distance >= self.line() && s.distance + self.nose < self.exit)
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
            || o.vx * o.vx + o.vy * o.vy > 3. * 3.
        {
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
            if dx * dx + dy * dy <= r * r {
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
) -> Result<Option<f64>, NetworkError> {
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
        return Ok(Some(gate.line()));
    }
    let Some(centre) = at((gate.first + gate.exit) * 0.5) else {
        return Ok(None);
    };
    let radius = (gate.exit - gate.first) * 0.5 + 3.;
    let mut blocked = false;
    snapshot.visit_combined(parked, centre.at, radius, &mut |row| {
        blocked = blocked || gate.contains(&at, CarKey(v.id().encoded()), world, level, row.value);
        Ok(())
    })?;
    Ok(blocked.then_some(gate.line()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::static_tram::Rail;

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
    fn narodni_divadlo_wait_before_the_whole_fan_if_the_exit_is_occupied() {
        use sop_core::{
            network::{DriveGraph, RawStreetEdge},
            routing::{RouteChoice, RouteOptions, SearchLimits},
        };
        // From the embankment across the bridge approach, including both
        // rounded lane connectors. A coarse line between the three nodes
        // would miss the short gap beside the incoming shared track.
        let base = std::env::var_os("SOP_PRAGUE_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public/data/praha_now")
            });
        let tile: serde_json::Value = serde_json::from_slice(
            &std::fs::read(base.join("tiles/54_61.json")).unwrap(),
        )
        .unwrap();
        let world = Street(serde_json::from_value(tile["rails"].clone()).unwrap());
        let streets: Vec<RawStreetEdge> =
            serde_json::from_value(tile["drive"].clone()).unwrap();
        let legs = ["1548825601>1014526019>0", "1014526019>8810430>0", "8810430>1014526065>0"];
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(streets.into_iter().filter(|e| legs.contains(&e.id.as_str())).collect())
            .unwrap();
        let edge = graph.edges().iter().find(|e| e.raw().id == legs[0]).unwrap();
        let route = Route::new(
            &graph,
            edge.clone(),
            edge.path().length() - 7.6,
            &mut RouteChoice { random: &mut || 0.5, pick: None },
            RouteOptions { main: false, lean: false },
            SearchLimits::default(),
        )
        .unwrap();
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
    fn no_new_hold_over_a_different_deck_or_inside_the_crossing() {
        let world = street();
        let at = |d| lane(d + 11.);
        assert!(Crossing::locate(&at, &world, 0, 2.4, 5., 4.8, 1.9).is_none());
        assert!(Crossing::locate(&lane, &world, 1, 2.4, 5., 4.8, 1.9).is_none());
        assert!(Crossing::locate(&lane, &world, 0, 2.4, 0., 4.8, 1.9).is_none());
    }
}
