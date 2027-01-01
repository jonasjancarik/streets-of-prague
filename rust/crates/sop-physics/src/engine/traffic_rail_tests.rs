//! Real road geometry, R2 control and fixed traffic obstacles from line 9.
use super::*;

#[path = "traffic_rail_tests/corners.rs"]
mod corners;
#[path = "traffic_rail_tests/crossings.rs"]
mod crossings;

struct StreetDriver {
    scene: Box<Scene>,
    graph: DriveGraph,
    _roads: sop_core::network::DriveBatch,
    traffic: Traffic,
    world: Arc<sop_world::bounded::World>,
    actor: sop_core::city_identity::CityActorId,
    input: actors::Inputs,
}

fn street_driver(id: TileId, entry: &str, kind: &str, sample: f64) -> StreetDriver {
    spawn_driver(id, entry, sop_core::traffic::SpawnKind::Explicit(kind.into()), sample)
}

fn spawn_driver(
    id: TileId, entry: &str, kind: sop_core::traffic::SpawnKind, sample: f64,
) -> StreetDriver {
    spawn_driver_by(id, entry, kind, &mut || sample)
}

fn spawn_driver_by(
    id: TileId, entry: &str, kind: sop_core::traffic::SpawnKind, random: &mut dyn FnMut() -> f64,
) -> StreetDriver {
    spawn_on_street(id, entry, kind, random, false)
}

fn spawn_on_street(
    id: TileId, entry: &str, kind: sop_core::traffic::SpawnKind, random: &mut dyn FnMut() -> f64,
    tracks_loaded: bool,
) -> StreetDriver {
    spawn_with_neighbours(id, &[], entry, kind, random, tracks_loaded)
}

// Load the lane graph beyond the junction before either driver chooses
// a turn. A missing continuation at the tile boundary forces a U-turn.
fn spawn_with_neighbours(
    id: TileId, neighbours: &[TileId], entry: &str, kind: sop_core::traffic::SpawnKind,
    random: &mut dyn FnMut() -> f64, tracks_loaded: bool,
) -> StreetDriver {
    spawn_with_tile(id, neighbours, entry, kind, random, tracks_loaded).0
}

fn spawn_with_tile(
    id: TileId, neighbours: &[TileId], entry: &str, kind: sop_core::traffic::SpawnKind,
    mut random: &mut dyn FnMut() -> f64, tracks_loaded: bool,
) -> (StreetDriver, sop_world::tile_job::PreparedTile) {
    use sop_core::traffic::{SpawnOutcome, SpawnSampler};
    let files = bus_files();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let mut roads = Vec::new();
    for tile in std::iter::once(&id).chain(neighbours) {
        let path = format!("tiles/{}_{}.json", tile.0, tile.1);
        let raw: serde_json::Value =
            serde_json::from_slice(&ready(files.read(&path)).unwrap()).unwrap();
        roads.extend(serde_json::from_value::<Vec<sop_core::network::RawStreetEdge>>(
            raw["drive"].clone(),
        ).unwrap());
    }
    let mut graph = DriveGraph::default();
    let _roads = graph.add_batch(roads).unwrap();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let world = tile.world.as_ref();
    if tracks_loaded {
        _roads.record_shared_lanes(world);
    }
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let cooked = Cooked::prepare(source, CookLimits::for_source(source), || false).unwrap();
    let mut scene = bus_scene(index, id, cooked);
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    traffic
        .prepare_controller(&graph, ControllerLimits::default())
        .unwrap();
    let edge = graph
        .edges()
        .iter()
        .find(|e| e.raw().id == entry)
        .unwrap()
        .clone();
    let sampler = SpawnSampler::new(&graph, vec![edge], kind).unwrap();
    let candidate = traffic
        .prepare_candidate(&graph, &sampler, &mut random, &mut |_, _, _| true)
        .unwrap()
        .unwrap();
    let outcome = if candidate.kind() == "police" {
        traffic.admit_police(&graph, candidate, &mut || true, &mut random)
    } else {
        traffic.admit_vehicle(&graph, candidate, &mut |_| true, &mut random, Default::default())
    };
    let SpawnOutcome::Spawned(actor) = outcome.unwrap() else {
        panic!("road constructor {:?}", sampler.kind())
    };
    traffic.track_support(world).unwrap();
    assert!(ridden::admitted(&traffic.vehicle_mut(actor).unwrap().car));
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    (StreetDriver {
        scene,
        graph,
        _roads,
        traffic,
        world: tile.world.clone(),
        actor,
        input,
    }, tile)
}

// Let the real driver update its route and aim from the latest R2 readback.
fn update_lone_driver(
    traffic: &mut Traffic,
    graph: &DriveGraph,
    actor: sop_core::city_identity::CityActorId,
    world: &impl Ground,
    random: &mut dyn FnMut() -> f64,
) {
    update_beside_tram(traffic, graph, Some(actor), world, random, None);
}

fn update_beside_tram(
    traffic: &mut Traffic,
    graph: &DriveGraph,
    physical: Option<sop_core::city_identity::CityActorId>,
    world: &impl Ground,
    random: &mut dyn FnMut() -> f64,
    tram: Option<&TestTram>,
) {
    update_beside_tram_and_lights(traffic, graph, physical, world, random, tram, None);
}

fn update_beside_tram_and_lights(
    traffic: &mut Traffic,
    graph: &DriveGraph,
    physical: Option<sop_core::city_identity::CityActorId>,
    world: &impl Ground,
    random: &mut dyn FnMut() -> f64,
    tram: Option<&TestTram>,
    signals: Option<(&sop_core::signals::Catalogue, f64)>,
) {
    use sop_core::traffic::rail_crossing::passage;
    let mut near = |_, _, buffer: &mut ObstacleBuffer| {
        if let Some(t) = tram {
            for (i, o) in t.circles.iter().enumerate() {
                let h = t.sections[i / 7].2;
                buffer.push_rail(*o, [h.cos(), h.sin()])?;
            }
        }
        Ok(())
    };
    let mut light = |route: &sop_core::routing::Route, front, speed, reckless| {
        let (source, time) = signals.unwrap();
        source.ahead(graph, route, front, speed, time, reckless)
    };
    let mut source = ControllerInputs {
        near: &mut near,
        parked_cars: None,
        external_cars: &[],
        emergencies: &[],
        signals: SignalProvider::Street {
            lights: if signals.is_some() { Some(&mut light) } else { None },
            rail_queue: &mut |a, light| {
                let Some(t) = tram else { return Ok(None) };
                passage::wait_at(a, light, world, &t.circles, t.course.as_slice(), |_, _, _| Ok(()))
            },
            rail_aim: &|a, at, tangent, right| {
                if a.route().head().raw().oneway || signals.is_none() {
                    sop_core::traffic::rail_crossing::paired_street(a, at, tangent, right, world)
                } else {
                    sop_core::traffic::rail_crossing::queue_line(a, at, tangent, right, world)
                }
            },
        },
    };
    traffic.update_guarded_with_external(
        graph, DT, &mut source, random, &mut |_| true,
        &mut |a| Some(a.vehicle().id()) == physical,
    ).unwrap();
}

// On the western approach the Source path follower still owns the
// sedan. Use the actual upstream tile and keep the three opposing
// sections at the observed Senovážné stop beyond the next seam.
#[test]
fn actual_senovazne_approach_takes_its_track_before_rigid_contact() {
    let StreetDriver { graph, _roads, mut traffic, world, actor, .. } =
        street_driver(TileId(59, 63), "25655163>25655180>0", "sedan", 0.26);
    let world = world.as_ref();
    let tram = [
        (-2280.51002, 2942.73679, -2.80568542_f64),
        (-2290.37599, 2939.29220, -2.80568542),
        (-2300.24195, 2935.84761, -2.80568542),
    ];
    let sensed = TestTram::pose(tram, 0.);
    let mut random = || 0.26;
    let mut previous = None::<f64>;
    for _ in 0..780 {
        update_beside_tram(&mut traffic, &graph, None, world, &mut random, Some(&sensed));
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        assert_eq!(a.vehicle().id(), actor);
        assert!(c.external_motion.is_none());
        let p = a.route().lookahead(0.).p;
        let side = (c.x - p.x) * p.ang.sin() - (c.y - p.y) * p.ang.cos();
        if let Some(old) = previous {
            assert!((side - old).abs() <= 1.61 * DT);
        }
        previous = Some(side);
        if c.x > -2318. {
            let (x, y, h) = tram[2];
            let across = ((c.y - y) * h.cos() - (c.x - x) * h.sin()).abs();
            assert!(side > 0.8 && side < 1.35 && across > 2.85,
                "approach {} {} side {side} track {across}", c.x, c.y);
            return;
        }
    }
    let c = &traffic.vehicle_mut(actor).unwrap().car;
    panic!("approach held {} {} {previous:?}", c.x, c.y);
}

struct TestTram {
    local_cells: bool,
    sections: [(f64, f64, f64); 3],
    circles: [sop_core::traffic::Obstacle; 21],
    course: Option<sop_core::traffic::rail_crossing::left_turn::Course>,
}

impl TestTram {
    // All 21 circles use the velocity of the middle section, as in
    // NativeTramService::freeze_bodies, even on a tight curve.
    fn pose(sections: [(f64, f64, f64); 3], speed: f64) -> Self {
        use sop_core::traffic::{Obstacle, ObstacleKind};
        let (s, c) = sections[1].2.sin_cos();
        let circles = std::array::from_fn(|i| {
            let (x, y, h) = sections[i / 7];
            let d = [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85][i % 7];
            Obstacle {
                x: x + d * h.cos(), y: y + d * h.sin(), z: None, r: 1.25,
                vx: speed * c, vy: speed * s,
                kind: ObstacleKind::Tram, car_key: None, piece_key: None,
            }
        });
        Self { local_cells: false, sections, circles, course: None }
    }

    fn along(track: &sop_core::network::Polyline, front: f64, speed: f64, z: Option<f64>) -> Self {
        use sop_core::{traffic::rail_crossing::left_turn::Course, trams::STEP};
        let sections = std::array::from_fn(|i| {
            let s = front - 5.1 - (2 - i) as f64 * STEP;
            let (a, b) = (track.at(s - 3.5), track.at(s + 3.5));
            (0.5 * (a.x + b.x), 0.5 * (a.y + b.y), (b.y - a.y).atan2(b.x - a.x))
        });
        let mut tram = Self::pose(sections, speed);
        tram.course = Some(Course::new(z, speed, |d| {
            let p = track.at(front + d);
            [p.x, p.y]
        }));
        tram
    }
}

fn senovazne_track() -> sop_core::network::Polyline {
    sop_core::network::Polyline::new(vec![
        [-2121.03, 2905.71], [-2195.54, 2945.30], [-2205.59, 2949.43],
        [-2212.70, 2951.43], [-2225.17, 2953.27], [-2236.76, 2953.15],
        [-2244.85, 2952.34], [-2252.38, 2951.21], [-2260.43, 2949.41],
        [-2266.81, 2947.52], [-2329.40, 2925.68],
    ]).unwrap()
}

// The road bends towards the opposing track. The recorded hatchback
// stopped with its left corner a few centimetres from the cab. Replaying
// only the final tram pose makes the car brake much too early.
#[test]
fn actual_senovazne_hatch_moves_right_before_the_braking_tram() {
    for wet in [0., 1.] {
        for takeover in [2.8, 3.6, 4.2] {
            senovazne_meeting(takeover, wet);
        }
    }
}

fn senovazne_meeting(takeover: f64, wet: f64) {
    use sop_core::vehicle::RoadConditions;
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        street_driver(TileId(60, 64), "25655163>25655180>0", "hatch", 0.65);
    let south = install_neighbour(&mut scene, TileId(60, 63));
    let world = &RoadTiles([&world, &south]);
    let road = RoadConditions { wet, ..Default::default() };
    // Elapsed seconds, front station on this track and speed in duty
    // 1798704385623-3648, starting when the car reached x = -2298.13.
    let track = senovazne_track();
    let path = [
        (0., 144.808, 7.30), (1.8, 158.377, 7.76), (2.8, 165.468, 6.38),
        (3.2, 167.757, 5.12), (3.7, 169.906, 3.53), (4.1, 171.054, 2.26),
        (4.4, 171.582, 1.31), (4.9, 171.968, 0.40), (5.2, 172.018, 0.),
    ];
    let mut start = None;
    let mut minimum = f64::INFINITY;
    for frame in 0..1080 {
        traffic.track_support(world).unwrap();
        let car = &traffic.agents()[0].vehicle().car;
        if car.x >= -2298.13 {
            start.get_or_insert(frame);
        }
        let t = (frame - start.unwrap_or(frame)) as f64 * DT;
        let i = path.partition_point(|p| p.0 < t).clamp(1, path.len() - 1);
        let (p0, p1) = (&path[i - 1], &path[i]);
        let k = ((t - p0.0) / (p1.0 - p0.0)).clamp(0., 1.);
        let interp = |a: f64, b: f64| a + (b - a) * k;
        let tram = TestTram::along(&track, interp(p0.1, p1.1), interp(p0.2, p1.2), None);
        let physical = (t >= takeover).then_some(actor);
        if physical.is_some() {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        update_beside_tram(
            &mut traffic, &graph, physical, world, &mut || 0.69, Some(&tram),
        );
        let c = &traffic.agents()[0].vehicle().car;
        for section in tram.sections {
            minimum = minimum.min(gap_to_section(c, section));
        }
        assert_eq!(c.damage, 0.);
        if c.x > -2253. {
            assert!(physical.is_some() && c.external_motion.is_some());
            eprintln!("Senovazne hatch {wet} {takeover} passed in {t:.2}s gap {minimum:.3}");
            assert!(minimum > 0.25, "wet {wet} handoff {takeover} clearance {minimum}");
            return;
        }
    }
    let c = &traffic.agents()[0].vehicle().car;
    panic!("wet {wet} handoff {takeover} stopped at {}, {} gap {minimum}", c.x, c.y);
}

// The stopped 15T at Senovážné náměstí. Follow its actual three
// section axes and present the same seven circles per section to the driver.
#[test]
fn actual_sedan_passes_the_opposing_tram_on_senovazne() {
    let driver = street_driver(TileId(60, 64), "25655163>25655180>0", "sedan", 0.69);
    let tram = [
        (-2226.84470, 2953.10933, 3.11088837_f64),
        (-2237.27446, 2952.96494, -3.07981603),
        (-2247.66045, 2951.90194, -2.99724416),
    ];
    let mut east = false;
    drive_near_tram(driver, tram, 0.69, usize::MAX, |a| {
        east |= a.route().head().raw().id == "8346382207>25655177>0";
        a.vehicle().car.x > -2219.
    });
    assert!(east);
}

#[test]
fn actual_angled_estate_backs_into_its_lane_beside_the_stopped_tram() {
    use sop_core::{
        driving::Car,
        traffic::rail_crossing::reposition::PullAside,
        vehicle::{FourWheelClass, profile},
    };
    let tram = [
        (-2260.32666, 2949.31387, -2.88833762),
        (-2270.32212, 2946.29378, -2.80568542),
        (-2280.18809, 2942.84919, -2.80568542_f64),
    ];
    let (x, y, h) = tram[2];
    let track = |s: f64| [x + (5.1 + s) * h.cos(), y + (5.1 + s) * h.sin()];
    let edge = "25655163>25655180>0";
    for wet in [0., 1.] {
        let mut driver = street_driver(TileId(60, 64), edge, "estate", 0.79);
        let StreetDriver {
            graph,
            traffic,
            world,
            actor,
            ..
        } = &mut driver;
        let world = world.as_ref();
        let v = traffic.vehicle_mut(*actor).unwrap();
        v.support = Default::default();
        let c = &mut v.car;
        (c.x, c.y, c.h, c.damage) = (-2290.21314, 2940.17104, 0.779595, 12.);
        (c.vx, c.vy, c.w) = (0., 0., 0.);
        let turn = PullAside::return_to_lane(c, track, graph, world).expect("paired street");
        let s = turn.swept();
        // The sedan following the refuse truck subsequently occupied the gap.
        let sedan = Car::from_profile(
            profile(FourWheelClass::Sedan, None).unwrap(),
            -2290.8,
            2934.6,
            0.35,
        )
        .unwrap();
        assert!(s.car(0., &sedan));
        assert!(s.incoming_gap(&sedan).is_none());
        let mut following = Car::from_profile(
            profile(FourWheelClass::Sedan, None).unwrap(),
            -2314.,
            2927.,
            0.35,
        )
        .unwrap();
        let stop = s.incoming_gap(&following).unwrap();
        assert!(stop > 6.);
        following.x += following.h.cos() * (stop - 0.8);
        following.y += following.h.sin() * (stop - 0.8);
        assert!(!s.car(0., &following));
        assert!(PullAside::return_to_lane(c, |d| track(d + 3.), graph, world).is_none());
        reverse_and_pass(driver, tram, wet, turn, edge, -2253.);
    }
}

#[test]
fn actual_seifertova_driver_backs_onto_the_opposite_track_and_resumes() {
    use sop_core::{
        driving::Car,
        traffic::rail_crossing::reposition::PullAside,
        vehicle::{FourWheelClass, profile},
    };
    // Tram 321 displaced the sedan between Lipanská and Viktoria Žižkov.
    // These are the three sections of the waiting line 9, not the impact.
    let tram = [
        (-916.85937, 2720.91708, 2.949943266),
        (-927.11804, 2722.90758, 2.949943266),
        (-937.37672, 2724.89808, 2.949943266_f64),
    ];
    let (x, y, h) = tram[2];
    let track = |s: f64| [x + (5.1 + s) * h.cos(), y + (5.1 + s) * h.sin()];
    let edge = "29403192>29403191>0";
    for wet in [0., 1.] {
        let mut d = street_driver(TileId(65, 63), edge, "sedan", 0.46);
        let StreetDriver {
            graph,
            traffic,
            world,
            actor,
            ..
        } = &mut d;
        let world = world.as_ref();
        let v = traffic.vehicle_mut(*actor).unwrap();
        v.support = Default::default();
        let c = &mut v.car;
        (c.x, c.y, c.h, c.damage) = (-955.65239, 2728.18136, 0.09986328, 12.);
        (c.vx, c.vy, c.w) = (0., 0., 0.);
        let turn = PullAside::return_to_lane(c, track, graph, world).expect("two surveyed lanes");
        assert!(turn.rejoining() && turn.swept().reversing());
        let vehicle = Car::from_profile(
            profile(FourWheelClass::Sedan, None).unwrap(),
            -967.4,
            2727.3,
            -0.19,
        )
        .unwrap();
        assert!(turn.swept().car(0., &vehicle));
        assert!(PullAside::return_to_lane(c, |s| track(s + 10.), graph, world).is_none());
        // The return requires two actual lanes. Neither a car facing
        // away from its own lane, nor an empty graph can authorize it.
        assert!(PullAside::return_to_lane(c, track, &DriveGraph::default(), world).is_none());
        let h = c.h;
        c.h = -0.3;
        assert!(PullAside::return_to_lane(c, track, graph, world).is_none());
        c.h = h;
        reverse_and_pass(d, tram, wet, turn, edge, -910.);
    }
}

fn reverse_and_pass(
    mut driver: StreetDriver,
    tram: [(f64, f64, f64); 3],
    wet: f64,
    turn: sop_core::traffic::rail_crossing::reposition::PullAside,
    edge: &str,
    clear_x: f64,
) {
    use sop_core::traffic::MotionIntent;
    let StreetDriver {
        scene,
        graph,
        traffic,
        world,
        actor,
        input,
        ..
    } = &mut driver;
    let world = world.as_ref();
    let road = sop_core::vehicle::RoadConditions {
        wet,
        ..Default::default()
    };
    let (x, y, h) = tram[2];
    let damage = traffic.agents()[0].vehicle().car.damage;
    let mut held = 0;
    for frame in 0..1800 {
        traffic.track_support(world).unwrap();
        let c = &traffic.agents()[0].vehicle().car;
        let intent = if frame >= 120 {
            turn.pedal(c, world)
        } else {
            None
        };
        if intent.is_none() && frame >= 120 {
            held += 1;
        }
        let request = intent.unwrap_or(MotionIntent {
            speed: 0.,
            heading: c.h,
            target: [c.x, c.y],
            braking: true,
        });
        assert!(request.speed <= 0.);
        step_driver_on(scene, traffic, *actor, world, input, request, road);
        drain(scene);
        let car = &traffic.agents()[0].vehicle().car;
        let along = (car.x - x) * h.cos() + (car.y - y) * h.sin();
        assert!(along > 9.9 && gap_to_section(car, tram[2]) > 0.25);
        assert!(car.speed() < 1.4 && car.w.abs() < 0.12);
        if held >= 80 {
            break;
        }
    }
    let mut v = traffic.detach_after_body_contact(*actor).unwrap();
    assert!(v.complete_source_contact_release());
    v.publish_source_loose().unwrap();
    let c = &v.car;
    eprintln!("{edge} wet={wet} stopped {:.3} {:.3} {:.3}", c.x, c.y, c.h);
    assert!(held >= 80 && c.speed() < 0.08 && turn.arrived(c));
    assert_eq!(c.damage, damage);
    let before = (c.x, c.y, c.h, c.damage, c.external_motion.unwrap().sequence);
    assert!(traffic.rejoin_shared_lane(graph, v, &mut || 0.5).is_ok());
    let a = &traffic.agents()[0];
    let c = &a.vehicle().car;
    assert_eq!(a.vehicle().id(), *actor);
    assert_eq!(a.route().head().raw().id, edge);
    assert_eq!(
        (c.x, c.y, c.h, c.damage, c.external_motion.unwrap().sequence),
        before
    );
    drive_near_tram_on(
        driver,
        tram,
        0.5,
        usize::MAX,
        road,
        sop_core::traffic::Agent::motion_intent,
        |a| {
            assert_eq!(a.vehicle().car.damage, damage);
            a.vehicle().car.x > clear_x
        },
    );
}

#[test]
fn actual_bus_does_not_squeeze_through_a_closed_gap_on_senovazne() {
    bus_at_senovazne(true, 0., false);
}

#[test]
fn actual_bus_restarts_beside_the_stopped_tram_from_the_side() {
    for wet in [0., 1.] {
        for queue in [false, true] {
            bus_at_senovazne(false, wet, queue);
        }
    }
}

// Use the full-size service bus and recorded road approach, independent
// of the route number. In the closed-gap case start at the later halt.
fn bus_at_senovazne(stopped: bool, wet: f64, queue: bool) {
    let (entry, station) = if stopped {
        ("25655163>25655180>0", 7.72)
    } else {
        ("25655140>25655163>0", 29.)
    };
    let BusApproach { mut scene, graph, _roads, traffic, world, bus } = bus_on_lane(
        TileId(59, 63), "AE", "Náměstí Republiky", |graph, line| {
            let edge = graph.edges().iter().find(|e| e.raw().id == entry).unwrap().clone();
            sop_core::buses::Start { line, edge, station, along: 390. }
        },
    );
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut driver = StreetDriver { scene, graph, _roads, traffic, world, actor: bus, input };
    let tram = [
        (-2349.75251, 2918.56157, -2.80568542),
        (-2359.61848, 2915.11698, -2.80568542),
        (-2369.48444, 2911.67239, -2.80568542),
    ];
    let c = &mut driver.traffic.vehicle_mut(driver.actor).unwrap().car;
    if stopped {
        (c.x, c.y, c.h) = (-2380.71979, 2905.81918, 0.24617846);
    }
    c.vx = 0.;
    c.vy = 0.;
    driver.traffic.track_support(driver.world.as_ref()).unwrap();
    let ground = driver.world.clone();
    let mut kerb = f64::INFINITY;
    let mut frames = 0;
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let mut held = 0;
    let present = if stopped { 600 } else { usize::MAX };
    drive_near_tram_on(driver, tram, 0.5, present, road, |a| {
        let mut request = a.motion_intent();
        let c = &a.vehicle().car;
        if queue && c.x >= -2391.5 && held < 150 {
            held += 1;
            request.braking = true;
            request.speed = 0.;
            if held == 150 {
                assert!(c.speed() < 0.05 && (c.x + 2390.).abs() < 1.);
            }
        }
        request
    }, |a| {
        frames += 1;
        let c = &a.vehicle().car;
        if stopped && frames <= present {
            assert!(c.speed() < 0.1 && (c.x + 2380.72).abs() < 0.1);
        } else if c.x > -2389. && !stopped {
            let d = c.dimensions();
            let (s, f) = c.h.sin_cos();
            let x = c.x + f * d.length * 0.5 + s * d.width * 0.5;
            let y = c.y + s * d.length * 0.5 - f * d.width * 0.5;
            // A corner going over the kerb can look like extra clearance.
            for step in 0..=40 {
                let gap = f64::from(step) / 40.;
                if ground.road_at(x + s * gap, y - f * gap) != Some(true) {
                    kerb = kerb.min(gap - 0.025);
                    break;
                }
            }
        }
        c.x > -2336.
    });
    if !stopped {
        eprintln!("Senovazne wet {wet} queue {queue} kerb {kerb:.2}");
        assert!(kerb >= 0.15, "corner at kerb {kerb}");
    }
    assert_eq!(held == 150, queue);
}

// Recreate a minor contact from the recorded pose. The same seated
// driver must keep the actual physics readback on returning to Traffic.
fn rejoin_after_contact(driver: &mut StreetDriver, [x, y, h]: [f64; 3], sample: f64, displaced: bool) {
    use sop_core::traffic::MotionIntent;
    let StreetDriver { scene, graph, traffic, world, actor, input, .. } = driver;
    let world = world.as_ref();
    let v = traffic.vehicle_mut(*actor).unwrap();
    // Keep the admitted traffic variant and its actual wheel configuration.
    v.car.x = x;
    v.car.y = y;
    v.car.h = h;
    v.car.vx = 0.;
    v.car.vy = 0.;
    v.car.damage = 2.;
    assert!(ridden::admitted(&v.car));
    let held = MotionIntent {
        speed: 0., heading: h, target: [x + h.cos() * 3., y + h.sin() * 3.], braking: true,
    };
    for _ in 0..120 {
        traffic.track_support(world).unwrap();
        step_driver(scene, traffic, *actor, world, input, held);
        drain(scene);
    }
    let mut vehicle = traffic.detach_after_body_contact(*actor).unwrap();
    assert!(vehicle.complete_source_contact_release());
    vehicle.publish_source_loose().unwrap();
    let before = &vehicle.car;
    let stamp = before.external_motion.unwrap();
    let pose = (before.x, before.y, before.h, before.damage);
    assert_eq!(vehicle.can_return_right(graph), displaced);
    if vehicle.support.level == Some(1) {
        assert!(vehicle.can_resume_on_bridge(graph));
        vehicle.support.level = Some(2);
        assert!(!vehicle.can_resume_on_bridge(graph));
        vehicle = match traffic.rejoin_shared_lane(graph, vehicle, &mut || panic!("wrong deck")) {
            Ok(()) => panic!("a neighbouring deck must never take this driver"),
            Err(v) => v,
        };
        vehicle.support.level = Some(1);
        vehicle.support.road_level = Some(0);
        assert!(!vehicle.can_resume_on_bridge(graph));
        vehicle.support.road_level = None;
        vehicle.car.h += 0.2;
        assert!(!vehicle.can_resume_on_bridge(graph));
        vehicle.car.h = pose.2;
    }
    assert!(traffic.rejoin_shared_lane(graph, vehicle, &mut || sample).is_ok());
    let a = &traffic.agents()[0];
    assert_eq!(a.vehicle().id(), *actor);
    let c = &a.vehicle().car;
    let m = c.external_motion.unwrap();
    assert_eq!((m.owner, m.sequence), (stamp.owner, stamp.sequence));
    assert_eq!((c.x, c.y, c.h, c.damage), pose);
}

#[test]
fn actual_legii_bridge_turn_from_janackovo_nabrezi() {
    // At the western end of most Legií a van had missed the short right
    // turn. Its target was ten metres behind it, back at the junction.
    // Reconstruct that route from the preceding two links with no queue.
    for wet in [0., 1.] {
        for (kind, start) in [("van", 0.05), ("van", 0.95), ("pickup", 0.95), ("sedan", 0.95)] {
            let mut draws = [0.35, start].into_iter();
            let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
                spawn_driver_by(TileId(52, 61), "298867576>1014525934>0",
                    sop_core::traffic::SpawnKind::Explicit(kind.into()),
                    &mut || draws.next().unwrap_or(0.25));
            let world = world.as_ref();
            _roads.record_shared_lanes(world);
            let legs = traffic.agents()[0].route().legs();
            assert_eq!(legs[4].edge().unwrap().raw().id, "25674704>1225419809>0");
            assert!((legs[3].turn().unwrap() - 1.5959442556660979).abs() < 1e-6);
            let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
            for _ in 0..900 {
                traffic.track_support(world).unwrap();
                let cmd = traffic.agents()[0].motion_intent();
                step_driver_on(&mut scene, &mut traffic, actor, world, &input, cmd, road);
                update_lone_driver(&mut traffic, &graph, actor, world, &mut || 0.25);
                drain(&mut scene);
                let c = &traffic.agents()[0].vehicle().car;
                assert_eq!(c.damage, 0.);
                assert!(c.external_motion.unwrap().up > 0.98);
                if c.x > -4095. { break; }
            }
            let a = &traffic.agents()[0];
            let c = &a.vehicle().car;
            eprintln!("Legii {kind} {start} wet {wet} {:.2} {:.2} h{:.2} level {:?} {:.1} m/s",
                c.x, c.y, c.h, a.vehicle().support.level, c.speed());
            assert_eq!(a.route().head().raw().id, "1225419809>299059749>0");
            assert!(c.x > -4095. && c.speed() > 5. && (c.h - 0.04).abs() < 0.1);
        }
    }
}

#[test]
fn actual_held_mini_follows_the_rails_again_on_the_legii_deck() {
    let edge = "1225419809>299059749>0";
    let tram = [
        (-3823.55430, 2416.33131, 0.040855),
        (-3813.11302, 2416.75813, 0.040855),
        (-3802.67174, 2417.18494, 0.040855),
    ];
    let sample = 0.94;
    for wet in [0., 1.] {
        let mut driver = street_driver(TileId(54, 61), edge, "mini", sample);
        rejoin_after_contact(&mut driver, [-3792.49067, 2417.30227, 0.058572], sample, false);
        let a = &driver.traffic.agents()[0];
        assert_eq!(a.route().head().raw().id, edge);
        let id = a.vehicle().id();
        let support = &a.vehicle().support;
        assert_eq!(support.level, Some(1));
        assert_eq!(support.hint, Some(sop_core::support::Hint::Number(1)));
        let z = support.height.unwrap();
        assert!((z - 14.61).abs() < 0.2);
        // Keep the tram immediately behind the car throughout departure.
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        drive_near_tram_on(driver, tram, sample, usize::MAX, road, |a| {
            assert_eq!(a.vehicle().id(), id);
            assert_eq!(a.vehicle().support.level, Some(1));
            assert!((a.vehicle().support.height.unwrap() - z).abs() < 0.35);
            a.motion_intent()
        }, |a| a.vehicle().car.x > -3779.);
    }
}

#[test]
fn actual_vodickova_sedan_returns_right_before_the_next_opposing_tram() {
    // At rest 13.37 m from the nose, heading along the opposing
    // tram track. Keep that tram in place throughout the manoeuvre.
    let edge = "415004424>415004426>0";
    let tram = [
        (-3002.53917, 2298.05940, -2.223397),
        (-3008.88498, 2289.75680, -2.223397),
        (-3015.24650, 2281.46633, -2.229066),
    ];
    let sample = 0.52;
    for wet in [0., 1.] {
        let mut driver = street_driver(TileId(57, 61), edge, "sedan", sample);
        let c = driver.traffic.vehicle_mut(driver.actor).unwrap();
        let lane = driver.graph.edges().iter().find(|e| e.raw().id == edge).unwrap();
        let at = lane.path().at(89.);
        for (shift, angle) in [(0., 0.), (1., 0.), (-1.74, 0.), (1.74, 0.4)] {
            c.car.x = at.x - shift * at.ang.sin();
            c.car.y = at.y + shift * at.ang.cos();
            c.car.h = at.ang + angle;
            assert!(!c.can_return_right(&driver.graph));
        }
        rejoin_after_contact(&mut driver, [-3025.65042, 2266.15750, 0.912835], sample, true);
        assert_eq!(driver.traffic.agents()[0].route().head().raw().id, edge);
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        drive_near_tram_on(driver, tram, sample, usize::MAX, road, |a| a.motion_intent(),
            |a| a.vehicle().car.y > 2307.);
    }
}

#[test]
fn actual_lazarska_mpv_returns_to_its_own_side_before_passing_the_stopped_tram() {
    let sample = 0.85;
    let mut driver = street_driver(TileId(56, 60), "4704962006>25656667>0", "mpv", sample);
    rejoin_after_contact(&mut driver, [-3167.56697, 2166.13135, -3.115013], sample, true);
    let a = &driver.traffic.agents()[0];
    assert_eq!(a.route().head().raw().id, "4704962006>25656667>0");
    let tram = [
        (-3206.97869, 2166.78999, -0.041071),
        (-3196.53750, 2166.36092, -0.041071),
        (-3186.09632, 2165.93185, -0.041071),
    ];
    drive_near_tram(driver, tram, sample, usize::MAX, |a| a.vehicle().car.x < -3215.);
}

#[test]
fn actual_spojovaci_sedan_waits_outside_the_sweep_then_crosses() {
    let sample = 0.72;
    let driver = street_driver(TileId(78, 66), "21262875>30727076>0", "sedan", sample);
    let tram = [
        (2350.85822, 3580.49940, 2.96939),
        (2340.53399, 3582.10283, 3.00107),
        (2330.15697, 3583.31448, 3.04641),
    ];
    let mut frames = 0;
    let mut stopped = 0;
    let mut entered = false;
    drive_near_tram(driver, tram, sample, 600, |a| {
        frames += 1;
        let c = &a.vehicle().car;
        entered |= a.route().head().raw().id == "30727076>6436144743>0";
        if frames <= 600 {
            // Clearance from the track projected ahead of the cab,
            // including the nearest bumper corner of the turning car.
            let (x, y, h) = tram[2];
            let (s, f) = (c.h - h).sin_cos();
            let d = c.dimensions();
            let side = (c.x - x) * h.sin() - (c.y - y) * h.cos();
            let clear = side - 1.25 - (s.abs() * d.length + f.abs() * d.width) * 0.5;
            assert!(clear > 0.25, "corner {clear:.3} m at {},{}, h={}",c.x,c.y,c.h);
            if c.speed() < 0.1 && clear < 3. {
                stopped += 1;
            }
        }
        c.y < 3582.
    });
    assert!(entered && stopped > 120, "entered={entered}, stopped={stopped}");
}

fn drive_near_tram(
    driver: StreetDriver,
    tram: [(f64, f64, f64); 3],
    sample: f64,
    present_frames: usize,
    passed: impl FnMut(&sop_core::traffic::Agent) -> bool,
) {
    drive_near_tram_on(
        driver, tram, sample, present_frames, Default::default(),
        sop_core::traffic::Agent::motion_intent, passed,
    );
}

fn drive_near_tram_on(
    driver: StreetDriver,
    tram: [(f64, f64, f64); 3],
    sample: f64,
    present_frames: usize,
    road: sop_core::vehicle::RoadConditions,
    mut command: impl FnMut(&sop_core::traffic::Agent) -> sop_core::traffic::MotionIntent,
    mut passed: impl FnMut(&sop_core::traffic::Agent) -> bool,
) {
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } = driver;
    let world = world.as_ref();
    let sensed = TestTram::pose(tram, 0.);
    let mut random = || sample;
    let mut minimum = f64::INFINITY;
    for frame in 0..3600 {
        let request = command(&traffic.agents()[0]);
        step_driver_on(&mut scene, &mut traffic, actor, world, &input, request, road);
        let sections = if frame < present_frames { &tram[..] } else { &[] };
        update_beside_tram(&mut traffic, &graph, Some(actor), world, &mut random,
            (frame < present_frames).then_some(&sensed),
        );
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        drain(&mut scene);
        for &(x, y, h) in sections {
            let gap = gap_to_section(c, (x, y, h));
            minimum = minimum.min(gap);
        }
        if passed(a) {
            eprintln!("Passed in {frame} steps with clearance={minimum:.3}");
            assert!(minimum > 0.25, "side clearance {minimum}");
            return;
        }
    }
    let c = &traffic.agents()[0].vehicle().car;
    panic!("did not pass the tram at {}, {}, h={}, minimum clearance {minimum}", c.x, c.y, c.h);
}

fn gap_to_section(c: &sop_core::driving::Car, (x, y, h): (f64, f64, f64)) -> f64 {
    let (s, f) = h.sin_cos();
    let (sin, cos) = (c.h - h).sin_cos();
    let d = c.dimensions();
    let along = ((c.x - x) * f + (c.y - y) * s).abs()
        - 5.1
        - 0.5 * (cos.abs() * d.length + sin.abs() * d.width);
    let across = ((c.y - y) * f - (c.x - x) * s).abs()
        - 1.25
        - 0.5 * (sin.abs() * d.length + cos.abs() * d.width);
    // A corner can have its nose beside the tram and its
    // tail across the track. Test the axes of both rectangles.
    let bu = ((c.x-x) * c.h.cos() + (c.y-y) * c.h.sin()).abs()
        - d.length * 0.5 - 5.1 * cos.abs() - 1.25 * sin.abs();
    let bv = ((c.y-y) * c.h.cos() - (c.x-x) * c.h.sin()).abs()
        - d.width * 0.5 - 5.1 * sin.abs() - 1.25 * cos.abs();
    along.max(across).max(bu).max(bv)
}

#[test]
fn actual_opletalova_short_link_avoids_the_backwards_connector() {
    // At the bottom of Opletalova the approach ends nearly five metres
    // past the beginning of the turning lane on Senovážné náměstí.
    // The van used to loop across the rails and strand the AE bus.
    for wet in [0., 1.] {
        for (kind, body) in [("van", 0.62), ("sedan", 0.3)] {
            let mut draws = [0.35, body, 0.08].into_iter();
            let StreetDriver { mut scene, mut graph, _roads, mut traffic, world, actor, input } =
                spawn_driver_by(TileId(60, 64), "12534792700>5066391877>0",
                    sop_core::traffic::SpawnKind::Ordinary, &mut || draws.next().unwrap_or(0.05));
            let next = install_neighbour(&mut scene, TileId(60, 63));
            let bytes = ready(bus_files().read("tiles/60_63.json")).unwrap();
            let raw: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let _south = graph.add_batch(serde_json::from_value(raw["drive"].clone()).unwrap()).unwrap();
            let world = world.as_ref();
            _roads.record_shared_lanes(world);
            assert_eq!(traffic.agents()[0].vehicle().car.four_wheel().unwrap().class.body_key(), kind);
            let legs = traffic.agents()[0].route().legs();
            let link = legs[4].edge().unwrap();
            assert_eq!(link.raw().id, "4704898275>25655177>0");
            // Keep the full graph available to explicit routes.
            let turn = graph.next_edge(link, 0.05, false, false).unwrap().unwrap();
            assert_eq!(turn.raw().id, "25655177>8346382207>0");
            let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
            for _ in 0..1800 {
                let world = &RoadTiles([world, &next]);
                traffic.track_support(world).unwrap();
                let cmd = traffic.agents()[0].motion_intent();
                step_driver_on(&mut scene, &mut traffic, actor, world, &input, cmd, road);
                update_lone_driver(&mut traffic, &graph, actor, world, &mut || 0.05);
                drain(&mut scene);
                let c = &traffic.agents()[0].vehicle().car;
                assert_eq!(c.damage, 0., "{kind} wet={wet} x={} y={}", c.x,c.y);
                assert!(c.external_motion.unwrap().up > 0.98);
                if c.y < 2905. { break; }
            }
            let a = &traffic.agents()[0];
            let c = &a.vehicle().car;
            eprintln!("Opletalova {kind} wet={wet} x={:.2} y={:.2} v={:.1}", c.x,c.y,c.speed());
            assert_eq!(a.route().head().raw().id, "9335809676>1166042444>0");
            assert!(c.y < 2905. && c.speed() > 2.);
        }
    }
}

#[test]
fn actual_ae_avoids_the_crossing_post_when_turning_into_opletalova() {
    for wet in [0., 1.] {
        for limit in [9., 2., 1., 0.6] {
            ae_opletalova(wet, limit, &[]);
            ae_opletalova(wet, limit, &[2951., 2953., 2955.]);
        }
    }
}

// Same AE approach as the opposite tram test. Here the road is
// clear. The bus can turn at once or restart with its rear still on
// the two-metre connector. Follow it beyond both crossing posts.
fn ae_opletalova(wet: f64, limit: f64, holds: &[f64]) {
    let speed = 6.2;
    let BusApproach { mut scene, graph, _roads, mut traffic, world, bus } = bus_on_lane(
        TileId(60, 64), "AE", "Náměstí Republiky", |graph, line| {
            let edge = graph.edges().iter().find(|e| e.raw().id == "25655180>8346382207>0").unwrap();
            sop_core::buses::Start { line, edge: edge.clone(), station: 6.5, along: 464.5 }
        },
    );
    let world = world.as_ref();
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let c = &mut traffic.vehicle_mut(bus).unwrap().car;
    (c.vx, c.vy) = (speed * c.h.cos(), speed * c.h.sin());
    traffic.track_support(world).unwrap();
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut closest = f64::INFINITY;
    let mut kerb = f64::INFINITY;
    let mut done = 0;
    let mut brake_until = 0;
    for frame in 0..4800 {
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        if frame > brake_until && holds.get(done).is_some_and(|&y| c.y >= y) {
            brake_until = frame + 100;
            done += 1;
        }
        let mut request = a.motion_intent();
        if c.x > -2226. && request.speed > limit {
            request.speed = limit;
            request.braking = true;
        }
        if frame < brake_until {
            request.speed = 0.;
            request.braking = true;
        }
        step_driver_on(&mut scene, &mut traffic, bus, world, &input, request, road);
        let mut source = ControllerInputs {
            near: &mut |_, _, _| Ok(()), parked_cars: None, external_cars: &[],
            emergencies: &[], signals: SignalProvider::Street {
                lights: None, rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::paired_street(a, at, tangent, right, world)
                },
            },
        };
        traffic.update_guarded_with_external(
            &graph, DT, &mut source, &mut || 0.5, &mut |_| true,
            &mut |a| a.vehicle().id() == bus,
        ).unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        let (s, f) = c.h.sin_cos();
        let d = c.dimensions();
        for (x, y) in [(-2201.60673, 2959.89399), (-2211.43919, 2967.15089)] {
            let (dx, dy) = (x - c.x, y - c.y);
            let along = (dx * f + dy * s).abs() - d.length * 0.5;
            let side = (dy * f - dx * s).abs() - d.width * 0.5;
            closest = closest.min(along.max(0.).hypot(side.max(0.)) - 0.5);
        }
        // Check the outer corners, axles and centre as the bus leaves
        // the junction. Passing a sign on the pavement is not an exit.
        let axles = c.four_wheel().unwrap().axles;
        let half = d.length * 0.5;
        for part in [-half, axles.rear, 0., axles.front, half] {
            let x = c.x + f * part + s * d.width * 0.5;
            let y = c.y + s * part - f * d.width * 0.5;
            if y > 2955. {
                for step in 0..=20 {
                    let gap = f64::from(step) / 40.;
                    if world.road_at(x + s * gap, y - f * gap) != Some(true) {
                        kerb = kerb.min(gap - 0.025);
                        break;
                    }
                }
            }
        }
        drain(&mut scene);
        if c.y > 2977. {
            eprintln!("Opletalova wet {wet} limit {limit} stops {done} post {closest:.3} kerb {kerb:.3}");
            assert_eq!(done, holds.len());
            assert!(closest > 0.80 && kerb >= 0.);
            assert_eq!(a.route().head().raw().id, "5066391877>12534792700>0");
            return;
        }
        traffic.track_support(world).unwrap();
    }
    panic!("AE did not finish turning into Opletalova");
}

// The last sample of the connector used to point back up the ramp.
// A rear axle arriving just outside the end circle kept aiming 24 m
// behind the moving bus and drove over both tracks at Motol.
#[test]
fn actual_motol_ramp_bus_turns_right_before_the_tracks() {
    for wet in [0., 1.] {
        for takeover in [936., 930., 929., 928., 925.] {
            motol_ramp(takeover, wet);
        }
    }
}

fn motol_ramp(takeover: f64, wet: f64) {
    let mut lower = None;
    let BusApproach { mut scene, graph, _roads, mut traffic, world, bus } = bus_on_lane(
        TileId(31, 56), "174", "Šafránecká", |graph, line| {
            let raw: serde_json::Value = serde_json::from_slice(
                &ready(bus_files().read("tiles/31_55.json")).unwrap(),
            ).unwrap();
            lower = Some(graph.add_batch(serde_json::from_value(raw["drive"].clone()).unwrap()).unwrap());
            let starts = Starts::prepare(graph, std::slice::from_ref(&line), graph.edges()).unwrap();
            let start = starts.at(graph, line, 1913., 1914., &mut |_, _| true).unwrap().unwrap();
            assert_eq!(start.edge.raw().id, "12296602705>1616804808>0");
            start
        },
    );
    let south = install_neighbour(&mut scene, TileId(31, 55));
    let world = &RoadTiles([&world, &south]);
    let c = &mut traffic.vehicle_mut(bus).unwrap().car;
    (c.vx, c.vy) = (9. * c.h.cos(), 9. * c.h.sin());
    let input = actors::Inputs::default();
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut physical = false;
    let mut closest = f64::INFINITY;
    for frame in 0..1200 {
        traffic.track_support(world).unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        physical |= c.y < takeover;
        if physical {
            // Project the whole body on the normal of the nearer track.
            let (dx, dy) = (75.05_f64, 3.95_f64);
            let d = c.dimensions();
            let (s, f) = c.h.sin_cos();
            let side = (c.y - 902.49) * dx - (c.x + 9315.5) * dy;
            let reach = 0.5 * (d.length * (s * dx - f * dy).abs()
                + d.width * (f * dx + s * dy).abs());
            closest = closest.min((side - reach) / dx.hypot(dy));
            assert_eq!(c.damage, 0.);
            if c.x < -9355. {
                eprintln!("Motol {takeover} wet {wet} passed after {frame} steps, gap {closest:.3}");
                assert!(closest > 1.65, "track clearance {closest}");
                assert_eq!(a.route().head().raw().id, "1616804700>21712141>0");
                assert!(c.external_motion.is_some());
                return;
            }
            let intent = a.motion_intent();
            step_driver_on(&mut scene, &mut traffic, bus, world, &input, intent, road);
            drain(&mut scene);
        }
        update_beside_tram(
            &mut traffic, &graph, physical.then_some(bus), world, &mut || 0.5, None,
        );
    }
    panic!("Motol ramp handoff {takeover} wet {wet} clearance {closest}");
}

// The inside corner of the mini reaches Vodičkova even though its
// reference point stays outside the rail band. Follow all three tram
// sections across the tile seam and let the car finish its right turn.
#[test]
fn actual_jungmannova_mini_waits_for_the_tram_before_joining_its_track() {
    use sop_core::{network::Polyline, traffic::SpawnKind};
    let track = Polyline::new(vec![
        [-3051.67, 2235.49], [-3057.77, 2228.83], [-3064.53, 2222.01],
        [-3077.60, 2210.07], [-3112.15, 2179.32], [-3116.92, 2175.72],
        [-3122.64, 2172.39], [-3129.31, 2169.80], [-3135.48, 2168.40],
        [-3142.95, 2167.83], [-3151.63, 2168.08],
    ]).unwrap();
    for wet in [0., 1.] {
        for start in [54., 58., 62.] {
            for takeover in [0., 0.6, 1.2] {
                let mut draws = [0.35, 0.60].into_iter();
                let mut driver = spawn_driver_by(TileId(56, 61), "9062547253>290034580>0",
                    SpawnKind::Explicit("mini".into()), &mut || draws.next().unwrap_or(0.85));
                let south = install_neighbour(&mut driver.scene, TileId(56, 60));
                let world = driver.world.clone();
                wait_then_turn(driver, &RoadTiles([&world, &south]), &track,
                    (start, 7.3), wet, takeover, 0.85, |x| x < -3112.);
            }
        }
    }
}

// The nose turns across the taxi before its present tangent would
// reach the exit of Spálená. The wait must end after the last section.
#[test]
fn actual_narodni_taxi_waits_before_the_oncoming_tram_bends_across_its_lane() {
    use sop_core::network::Polyline;
    let track = Polyline::new(vec![
        [-3302.08, 2451.24], [-3316.09, 2503.76], [-3317.99, 2508.88],
        [-3319.40, 2511.41], [-3321.07, 2513.70], [-3323.11, 2515.89],
        [-3325.41, 2517.80], [-3328.97, 2519.96], [-3332.22, 2521.27],
        [-3335.63, 2522.09], [-3339.12, 2522.41], [-3343.04, 2522.15],
        [-3346.87, 2521.26], [-3349.64, 2520.23], [-3425.18, 2487.60],
    ]).unwrap();
    for wet in [0., 1.] {
        for start in [51., 54., 56., 58., 60., 62.] {
            let driver = street_driver(TileId(55, 62), "25657382>25657274>0", "taxi", 0.60);
            let world = driver.world.clone();
            wait_then_turn(driver, world.as_ref(), &track, (start, 3.5), wet, 0., 0.6, |x| x > -3327.);
        }
    }
}

fn wait_then_turn(
    driver: StreetDriver, world: &impl Ground, track: &sop_core::network::Polyline,
    (start, speed): (f64, f64), wet: f64, takeover: f64, draw: f64, cleared: impl Fn(f64) -> bool,
) {
    let StreetDriver { mut scene, graph, _roads, mut traffic, actor, input, .. } = driver;
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let c = &mut traffic.vehicle_mut(actor).unwrap().car;
    (c.vx, c.vy) = (7.7 * c.h.cos(), 7.7 * c.h.sin());
    let mut min_gap = f64::INFINITY;
    let mut hold = 0;
    for frame in 0..1800 {
        let t = frame as f64 * DT;
        let tram = TestTram::along(track, start + t * speed, speed, None);
        traffic.track_support(world).unwrap();
        let physical = (t >= takeover).then_some(actor);
        if physical.is_some() {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        update_beside_tram(&mut traffic, &graph, physical, world, &mut || draw, Some(&tram));
        let car = &traffic.agents()[0].vehicle().car;
        hold += usize::from(car.speed() < 0.2);
        for section in tram.sections {
            min_gap = min_gap.min(gap_to_section(car, section));
        }
        assert_eq!(car.damage, 0.);
        if cleared(car.x) { break; }
    }
    let car = &traffic.agents()[0].vehicle().car;
    eprintln!("TURN t{takeover} start {start} wet={wet} x{:.2} gap{min_gap:.3} hold{hold}", car.x);
    assert!(min_gap > 0.25 && hold > 60 && cleared(car.x),
        "start {start} wet={wet} takeover {takeover} x={} gap {min_gap} held {hold}", car.x);
}

// Let the original lane controller reach each handoff position. From
// there the same physical body has to steer, brake and climb the ramp.
fn legii_drive(
    tile: TileId, origin: &str, kind: &str, (start, draw): (f64, f64), wet: f64,
    takeover: impl Fn(f64, f64) -> bool, done: impl Fn(f64, f64) -> bool, exit: &str,
) {
    use sop_core::{traffic::SpawnKind, vehicle::RoadConditions};
    let mut draws = [0.35, start].into_iter();
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        spawn_on_street(tile, origin, SpawnKind::Explicit(kind.into()),
            &mut || draws.next().unwrap_or(draw), true);
    let world = world.as_ref();
    let road = RoadConditions { wet, ..Default::default() };
    let mut started = false;
    for _ in 0..1100 {
        traffic.track_support(world).unwrap();
        let a = &traffic.agents()[0];
        let car = &a.vehicle().car;
        started |= takeover(car.x, car.y);
        if started {
            let intent = a.motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        update_beside_tram(&mut traffic, &graph, started.then_some(actor), world, &mut || draw, None);
        let c = &traffic.agents()[0].vehicle().car;
        assert_eq!(c.damage, 0., "{kind} draw={draw} wet={wet} at {},{}", c.x, c.y);
        if done(c.x, c.y) { break; }
    }
    let a = &traffic.agents()[0];
    let c = &a.vehicle().car;
    assert!(started && done(c.x, c.y) && c.speed() > 1., "{kind} at {},{}", c.x, c.y);
    assert_eq!(a.route().head().raw().id, exit);
}

// A refuse truck and two sedans queued in the left turn from
// Masarykovo nábřeží onto most Legií. The tram on Národní later
// met both sedans at the same spot in the middle of the junction.
#[test]
fn actual_masarykovo_turn_reserves_the_far_side_of_the_switches() {
    use sop_core::{
        driving::Car, traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind, SpawnKind},
        vehicle::{FourWheelClass, RoadConditions, profile},
    };
    for (kind, obstacle, x, y, h) in [
        ("garbage", FourWheelClass::Mini, -3769.62, 2426.30, -1.12),
        ("sedan", FourWheelClass::Garbage, -3765.40, 2425.20, 2.44),
        ("sedan", FourWheelClass::Sedan, -3760.4, 2422.84, 2.18),
    ] {
        let other = Car::from_profile(profile(obstacle, None).unwrap(), x, y, h).unwrap();
        let vehicle = ExternalCar {
            key: CarKey((1_u64 << 32) + 709), mode: CarMode::Traffic, h,
            length: other.dimensions().length, working: false, bin_round: false,
        };
        let cars: Vec<_> = other.collision_offsets().map(|u| Obstacle {
            x: x + u * h.cos(), y: y + u * h.sin(), z: Some(13.45),
            r: other.collision_radius(), vx: 0., vy: 0., kind: ObstacleKind::Car,
            car_key: Some(vehicle.key), piece_key: None,
        }).collect();
        for wet in [0., 1.] {
            for handoff in [2390., 2398., 2401.] {
                let mut draws = [0.35, 0.73].into_iter();
                let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
                    spawn_on_street(TileId(54, 61), "1548825601>1014526019>0",
                        SpawnKind::Explicit(kind.into()), &mut || draws.next().unwrap_or(0.02), true);
                let world = world.as_ref();
                let conditions = RoadConditions { wet, ..Default::default() };
                let mut started = false;
                let mut stopped = 0;
                let mut farthest = f64::NEG_INFINITY;
                let mut closest = f64::INFINITY;
                for frame in 0..1800 {
                    traffic.track_support(world).unwrap();
                    let a = &traffic.agents()[0];
                    started |= a.vehicle().car.y >= handoff;
                    if started {
                        let intent = a.motion_intent();
                        step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, conditions);
                        drain(&mut scene);
                    }
                    let queue = if frame < 900 { &cars[..] } else { &[] };
                    let others = if frame < 900 { std::slice::from_ref(&vehicle) } else { &[] };
                    update_with_queue(&mut traffic, &graph, world, &mut || 0.02, queue, others, started);
                    let c = &traffic.agents()[0].vehicle().car;
                    if frame < 900 {
                        let dims = c.dimensions();
                        farthest = farthest.max(c.y + 0.5 * (dims.length * c.h.sin().abs() + dims.width * c.h.cos().abs()));
                        closest = closest.min(body_gap(c, &other));
                        stopped += usize::from(c.speed() < 0.15 && frame > 240);
                    }
                    if c.x < -3786. { break; }
                }
                let a = &traffic.agents()[0];
                let c = &a.vehicle().car;
                // The front stays south of the first transverse rail
                // sample at y=2412.16 while the exit is occupied.
                assert!(started && stopped > 120 && farthest < 2412.16,
                    "{kind} behind {obstacle:?}, wet={wet}, handoff={handoff}, y={farthest}");
                assert!(closest > 0.25, "gap {closest}");
                assert_eq!(c.damage, 0.);
                assert!(c.x < -3786. && c.speed() > 1., "{}, {}", c.x, c.y);
                assert_eq!(a.route().head().raw().id, "299059749>1225419809>0");
            }
        }
    }
}

#[test]
fn actual_janackovo_van_transfers_through_the_right_turn() {
    // At (-4122.29, 2401.06) the old turn pointed back into the junction.
    for wet in [0., 1.] {
        for y in [2399., 2399.4, 2400., 2400.6, 2401., 2401.2, 2401.8, 2402.4] {
            legii_drive(TileId(52, 61), "298867576>1014525934>0", "van", (0.06, 0.25), wet,
                |_, v| v >= y, |x, _| x > -4095., "1225419809>299059749>0");
        }
    }
}

#[test]
fn actual_narodni_taxi_follows_the_near_bridge_lane_without_hitting_the_ramp() {
    for wet in [0., 1.] {
        for x in [-3725., -3740., -3750., -3760., -3765., -3768., -3769.5, -3770., -3770.5, -3771.5, -3774.] {
            legii_drive(TileId(54, 61), "1265637966>1014525982>0", "taxi", (0.943, 0.30), wet,
                |u, _| u <= x, |u, _| u < -3785., "299059749>1225419809>0");
        }
    }
}

#[test]
fn actual_legii_suv_turns_right_onto_masarykovo_nabrezi() {
    for wet in [0., 1.] {
        for x in [-3800., -3794., -3787., -3782., -3776.] {
            for draw in [0.80, 0.95] {
                legii_drive(TileId(54, 61), "1225419809>299059749>0", "suv", (0.965, draw), wet,
                    |u, _| u >= x, |_, y| y < 2400., "1014526019>1548825601>0");
            }
        }
    }
}

// Sample the collision triangles themselves. The rendered rails
// and point sampler were smooth even when RoadDrape ended 36 cm
// below BridgeDeck at the eastern end of most Legií.
#[test]
fn actual_legii_road_and_deck_meet_at_both_rails() {
    use sop_world::physics_source::Provenance::{RoadDrape, BridgeDeck};
    let files = bus_files();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, TileId(54, 61))).unwrap()
        .with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .build_r1(index, Some(context), None, || false).unwrap();
    let world = tile.world.as_ref();
    let ir = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let surface = |kind, x: f64, y: f64| {
        let mut height = f64::NEG_INFINITY;
        for layer in ir.layers().iter().filter(|l| l.provenance() == kind) {
            let origin = layer.origin();
            for tri in layer.triangles() {
                let [a, b, c] = tri.map(|i| {
                    let v = layer.positions()[i as usize];
                    [v[0] + origin[0], v[1] + origin[1], v[2] + origin[2]]
                });
                let (u, v) = (b[0] - a[0], b[1] - a[1]);
                let (l, k) = (c[0] - a[0], c[1] - a[1]);
                let det = u * k - v * l;
                if det.abs() < 1e-6 { continue; }
                let t = ((x - a[0]) * k - (y - a[1]) * l) / det;
                let s = (u * (y - a[1]) - v * (x - a[0])) / det;
                if t >= 0. && s >= 0. && t + s <= 1. {
                    height = height.max(a[2] + (b[2] - a[2]) * t + (c[2] - a[2]) * s);
                }
            }
        }
        assert!(height.is_finite(), "missing {kind:?} at {x},{y}");
        height
    };
    for (x, y) in [(-3773.05, 2414.44), (-3773.35, 2418.4),
        (-3773.35, 2421.43), (-3773.50, 2425.798)] {
        let road = surface(RoadDrape, x, y);
        let deck = surface(BridgeDeck, x, y);
        assert!((road - deck).abs() < 0.025, "y={y} road={road} deck={deck}");
        assert!((road - world.level_height(x, y, 0)).abs() < 0.025);
        if (2418. ..2422.).contains(&y) {
            assert!(world.level_height(-3775., y, 0) < deck - 5.);
        }
    }
}

#[test]
fn actual_vitezna_truck_keeps_to_the_wider_bridge_instead_of_blocking_both_tracks() {
    // At the recorded stop the rear of the truck still covered the
    // tracks and its cab could not turn into Malostranské nábřeží.
    for draw in [0.1, 0.55, 0.95] {
        let mut draws = [0.35, 0.65].into_iter();
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            spawn_driver_by(TileId(52, 61), "25674495>25674704>0",
                sop_core::traffic::SpawnKind::Explicit("garbage".into()),
                &mut || draws.next().unwrap_or(draw));
        let world = world.as_ref();
        let _round = traffic.configure_refuse(actor).unwrap();
        let mut stood = 0;
        for _ in 0..1320 {
            let a = &traffic.agents()[0];
            let mut request = a.motion_intent();
            if stood < 150 && a.vehicle().car.x > -4133.5 {
                request.speed = 0.;
                request.braking = true;
                stood += 1;
            }
            step_driver(&mut scene, &mut traffic, actor, world, &input, request);
            update_lone_driver(&mut traffic, &graph, actor, world, &mut || draw);
            drain(&mut scene);
            let a = &traffic.agents()[0];
            assert_ne!(a.route().head().raw().id, "25674704>26269789>0");
            assert_eq!(a.vehicle().car.damage, 0.);
            if a.vehicle().car.x > -4113. { break; }
        }
        let a = &traffic.agents()[0];
        assert_eq!(stood, 150);
        assert!(a.vehicle().car.x > -4113.);
        assert_eq!(a.route().head().raw().id, "1225419809>299059749>0");
    }
}

// The stationary refuse truck in duty 17736 blocked a queue all the
// way to the tram lane on Seifertova. Reproduce the hill without any
// other traffic, then brake to a complete stop on it a second time.
#[test]
fn actual_sladkovskeho_refuse_clears_the_uphill_exit() {
    for wet in [0., 1.] {
        for start in [0.10, 0.15, 0.20, 0.25] {
            let mut draws = [0.35, start].into_iter();
            let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
                spawn_on_street(TileId(65, 63), "29403192>332148431>0",
                    sop_core::traffic::SpawnKind::Explicit("garbage".into()),
                    &mut || draws.next().unwrap_or(0.25), true);
            let world = world.as_ref();
            let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
            let _round = traffic.configure_refuse(actor).unwrap();
            let mut hold = 0;
            let mut stopped = false;
            for _ in 0..960 {
                traffic.track_support(world).unwrap();
                let a = &traffic.agents()[0];
                let c = &a.vehicle().car;
                let mut intent = a.motion_intent();
                if c.y < 2725. && hold < 100 {
                    intent.speed = 0.;
                    intent.braking = true;
                    hold += 1;
                    stopped |= c.speed() < 0.08 && c.axes[0][2] > 0.07;
                }
                step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
                update_lone_driver(&mut traffic, &graph, actor, world, &mut || 0.25);
                drain(&mut scene);
                let c = &traffic.agents()[0].vehicle().car;
                assert_eq!(c.damage, 0.);
                if c.y < 2717. { break; }
            }
            let c = &traffic.agents()[0].vehicle().car;
            assert!(stopped && hold == 100);
            assert!(c.y < 2717. && c.speed() > 1., "start {start} wet={wet} stopped at {}", c.y);
        }
    }
}

// Approach the Hartigova crossing from the preceding bend, several
// metres before the static decision test. The nose and the far track
// must stay clear both when yielding and when driving straight through.
#[test]
fn actual_hartigova_sedan_times_the_far_track_at_biskupcova() {
    use sop_core::{traffic::{SpawnKind, rail_crossing::left_turn::Course}, trams::STEP};
    for shift in [0., -22., -30.] {
        let mut draws = [0.3, 0.05, 0.95, 0.01, 0.95].into_iter();
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            spawn_on_street(TileId(69, 65), "306266916>29527230>0", SpawnKind::Explicit("sedan".into()),
                &mut || draws.next().unwrap_or(0.01), true);
        let world = world.as_ref();
        let mut first = None;
        let mut min_gap = f64::INFINITY;
        let mut stopped = 0;
        for frame in 0..1800 {
            traffic.track_support(world).unwrap();
            let c = &mut traffic.vehicle_mut(actor).unwrap().car;
            if c.x >= 156. && first.is_none() {
                first = Some(frame);
                (c.vx, c.vy) = (4.36 * c.h.cos(), 4.36 * c.h.sin());
            }
            let Some(from) = first else {
                update_beside_tram(&mut traffic, &graph, None, world, &mut || 0.01, None);
                continue;
            };
            let t = (frame - from) as f64 * DT;
            let h = -2.86671_f64;
            let (s, f) = h.sin_cos();
            let speed = 3.7545;
            let at = |d| {
                let d = shift + speed * t + d;
                [215.75575 + d * f, 3427.13509 + d * s]
            };
            let mut tram = TestTram::pose(std::array::from_fn(|i| {
                let [x, y] = at(i as f64 * STEP);
                (x, y, h)
            }), speed);
            tram.course = Some(Course::new(None, speed, |d| at(2. * STEP + 5.1 + d)));
            let mut intent = traffic.agents()[0].motion_intent();
            if frame == from { intent.speed = 4.36; }
            step_driver(&mut scene, &mut traffic, actor, world, &input, intent);
            drain(&mut scene);
            update_beside_tram(&mut traffic, &graph, Some(actor), world, &mut || 0.01, Some(&tram));
            let c = &traffic.agents()[0].vehicle().car;
            stopped += usize::from(c.speed() < 0.2);
            for section in tram.sections {
                min_gap = min_gap.min(gap_to_section(c, section));
            }
            assert_eq!(c.damage, 0.);
            if c.y > 3426. { break; }
        }
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        eprintln!("Biskupcova shift {shift}, gap {min_gap:.3}, stopped {stopped} ticks");
        assert!(c.y > 3426. && min_gap > 0.25, "shift {shift}, gap {min_gap}");
        assert_eq!(a.route().head().raw().id, "29527232>21673414>0");
        if shift == -30. {
            assert_eq!(stopped, 0, "clear gap");
        } else {
            assert!((60..720).contains(&stopped), "shift {shift}, stopped {stopped}");
        }
    }
}

#[test]
fn actual_ae_stops_before_turning_across_the_oncoming_15t() {
    use sop_core::traffic::rail_crossing::left_turn;
    // The front reached 23189.10 m at 4.93 m/s when first observed
    // opposite the eastbound bus. Let the tram continue through the bend.
    let track = senovazne_track();
    for (wet, starting) in [(0., false), (1., false), (0., true), (1., true)] {
        let BusApproach { mut scene, graph, _roads, mut traffic, world, bus } = bus_on_lane(
            TileId(60, 64), "AE", "Náměstí Republiky", |graph, line| {
                let edge = graph.edges().iter().find(|e| e.raw().id == "25655180>8346382207>0").unwrap();
                sop_core::buses::Start { line, edge: edge.clone(), station: 6.5, along: 464.5 }
            },
        );
        let world = world.as_ref();
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        let c = &mut traffic.vehicle_mut(bus).unwrap().car;
        (c.vx, c.vy) = (6.2 * c.h.cos(), 6.2 * c.h.sin());
        traffic.track_support(world).unwrap();
        let input = actors::Inputs::default();
        scene.prepare_r2_original(1, None, &input).unwrap();
        let mut min_gap = f64::INFINITY;
        let mut held = 0;
        let mut passed = false;
        let mut checked = false;
        for frame in 0..1800 {
            let t = frame as f64 * DT;
            let (front, speed) = if starting {
                // Departure from the preceding stop, including the
                // measured acceleration before the two drivers meet.
                let seconds = t + 1.94;
                let rolling = (seconds - 3.85).max(0.);
                (71.84 + 0.64 * seconds.min(3.85).powi(2) + rolling * 4.93, (1.28 * seconds).min(4.93))
            } else {
                (72. + t * 5., 5.)
            };
            let tram = TestTram::along(&track, front, speed, Some(16.1));
            let current = traffic.bus_agent(bus).unwrap();
            let check = |t| {
                use sop_core::traffic::rail_crossing::{entry::Entry, passage};
                let gate = passage::wait_at(current, None, world, &tram.circles,
                    std::slice::from_ref(&t), |_, _, _| Ok(())).unwrap();
                match gate {
                    Some(Entry::Occupied(line)) => Some(line),
                    Some(Entry::NoseAcross) => Some(0.),
                    _ => None,
                }
            };
            if frame == 110 {
                // A stopped tram short of the intersection, a tram on
                // another deck and one turning away present no conflict.
                let at = |d| { let p = track.at(front + d); [p.x, p.y] };
                assert!(check(left_turn::Course::new(Some(16.1), 0., at)).is_none());
                assert!(check(left_turn::Course::new(Some(22.1), speed, at)).is_none());
                assert!(check(left_turn::Course::new(Some(16.1), speed, |d| {
                    let [x, y] = at(0.);
                    [x, y - d]
                })).is_none());
                assert!(check(left_turn::Course::new(Some(16.1), speed, at)).is_some());
                checked = true;
            }
            let request = current.motion_intent();
            step_driver_on(&mut scene, &mut traffic, bus, world, &input, request, road);
            update_beside_tram(&mut traffic, &graph, Some(bus), world, &mut || 0.5, Some(&tram));
            drain(&mut scene);
            let a = traffic.bus_agent(bus).unwrap();
            let c = &a.vehicle().car;
            if c.speed() < 0.2 { held += 1; }
            let g = tram.sections.iter().map(|&p| gap_to_section(c, p)).fold(f64::INFINITY, f64::min);
            min_gap = min_gap.min(g);
            if c.y > 2962. { passed = true; break; }
        }
        eprintln!("AE wet {wet} starting {starting} held {held} min_gap {min_gap:.3}");
        assert!(checked && passed && held > 60 && held < 900 && min_gap > 0.25);
    }
}

// The crossing straddles the boundary. Both drivers must start on
// the correct tile and see the other road and rails in their preview.
struct RoadTiles<'a, const N: usize>([&'a sop_world::bounded::World; N]);

impl<const N: usize> RoadTiles<'_, N> {
    fn contains(world: &sop_world::bounded::World, x: f64, y: f64) -> bool {
        world.ready_region([[x, y]; 2])
    }

    fn at(&self, x: f64, y: f64) -> &sop_world::bounded::World {
        self.0.iter().copied().find(|w| Self::contains(w, x, y)).unwrap_or(self.0[N - 1])
    }
}

impl<const N: usize> Ground for RoadTiles<'_, N> {
    fn ready(&self, x: f64, y: f64) -> bool { self.0.iter().any(|w| Self::contains(w, x, y)) }
    fn height(&self, x: f64, y: f64) -> f64 { self.at(x, y).height(x, y) }
    fn solid(&self, x: f64, y: f64) -> bool { self.at(x, y).solid(x, y) }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> { self.at(x, y).road_at(x, y) }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 { self.at(x, y).level_height(x, y, l) }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        self.at(x, y).each_level(x, y, visit)
    }
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        sop_world::bounded::World::walking_track(x, y, level, |u, v| {
            self.0.iter().copied().find(|w| Self::contains(w, u, v))
        })
    }
    fn crossing_rail(&self, x: f64, y: f64, level: i32, along: [f64; 2]) -> bool {
        self.at(x, y).crossing_rail(x, y, level, along)
    }
}

impl StreetDriver {
    fn add_driver(&mut self, kind: &str, entry: &str, start: f64, draw: f64) {
        use sop_core::traffic::{SpawnKind, SpawnSampler, SpawnOutcome};
        let edge = self.graph.get(entry).unwrap();
        let sampler = SpawnSampler::new(
            &self.graph, vec![edge.clone()], SpawnKind::Explicit(kind.into()),
        ).unwrap();
        let mut choices = [0.35, start, draw].into_iter();
        let SpawnOutcome::Spawned(_) = self.traffic.spawn(
            &self.graph, &sampler, &mut || choices.next().unwrap_or(draw),
            &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("no second driver on {entry}") };
    }

    fn assert_exits(&self, exits: [&str; 2]) {
        assert_eq!(self.traffic.agents().len(), exits.len());
        for (driver, exit) in self.traffic.agents().iter().zip(exits) {
            assert_eq!(driver.route().legs()[2].edge().unwrap().raw().id, exit);
        }
    }

    fn drive_pair(
        &mut self, world: &impl Ground, wet: f64, physical: bool,
        lights: Option<(&sop_core::signals::Catalogue, f64)>,
    ) -> [&sop_core::driving::Car; 2] {
        self.drive_queue(world, wet, physical, lights, None)
    }
    fn drive_queue<const N: usize>(
        &mut self, world: &impl Ground, wet: f64, physical: bool,
        lights: Option<(&sop_core::signals::Catalogue, f64)>, tram: Option<&TestTram>,
    ) -> [&sop_core::driving::Car; N] {
        let traffic = &mut self.traffic;
        traffic.track_support(world).unwrap();
        if physical {
            let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
            let requests = std::array::from_fn::<_, N, _>(|i| {
                let a = &traffic.agents()[i];
                (a.vehicle().id(), Some(driver::Intent::Traffic(a.motion_intent())))
            });
            step_pair(&mut self.scene, traffic, world, &self.input, &requests, road);
        }
        let cars = pair_obstacles(traffic);
        update_with_signals(traffic, &self.graph, world, &mut || 0.5, &cars, &[], physical, lights, tram);
        std::array::from_fn(|i| &traffic.agents()[i].vehicle().car)
    }
}

#[test]
fn actual_narodni_divided_road_keeps_the_oncoming_tram_clear() {
    for wet in [0., 1.] {
        for takeover in [0, 60, 120, 180] {
            narodni_red_light(takeover, wet);
        }
    }
}

fn narodni_red_light(takeover: usize, wet: f64) {
    use sop_core::{network::Polyline, traffic::SpawnKind, vehicle::RoadConditions};
    let mut draws = [0.35, 0.75].into_iter();
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        spawn_on_street(TileId(54, 61), "1265637966>1014525982>0",
            SpawnKind::Explicit("suv".into()), &mut || draws.next().unwrap_or(0.5), true);
    let world = world.as_ref();
    let data = ready(bus_files().read("signals.json")).unwrap();
    let signals = sop_world::signals::Source::decode(
        scene.map.clone(), &data, graph.budget(),
    ).unwrap();
    // Eastbound 15T passing the actual red signal queue. Before
    // splitting both directions the SUV's nose at x=-3731.15
    // protruded into its path by 8.5 cm.
    let track = Polyline::new(vec![
        [-3842.43330, 2415.55958], [-3774.66, 2418.33], [-3745.63, 2419.33],
        [-3740.60, 2419.32], [-3731.30, 2419.87], [-3682.54628, 2421.36445],
    ]).unwrap();
    let road = RoadConditions { wet, ..Default::default() };
    let mut held = 0;
    let mut closest = f64::INFINITY;
    for frame in 0..2100 {
        let t = frame as f64 * DT;
        let tram = TestTram::along(&track, 54.8 + t * 3.5, 3.5, None);
        traffic.track_support(world).unwrap();
        let physical = (frame >= takeover).then_some(actor);
        if physical.is_some() {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        let lights = (signals.catalogue(), 341700. + t);
        update_beside_tram_and_lights(&mut traffic, &graph, physical, world, &mut || 0.5, Some(&tram), Some(lights));
        let c = &traffic.agents()[0].vehicle().car;
        for section in tram.sections { closest = closest.min(gap_to_section(c, section)); }
        assert_eq!(c.damage, 0.);
        assert!(closest > 1., "handoff={takeover} wet={wet} t={t} gap={closest}");
        if frame < 1260 {
            assert!(c.x > -3721.8);
            held += usize::from(c.speed() < 0.2 && c.x < -3720.5);
        }
        if c.x < -3746. {
            assert!(held > 60);
            return;
        }
    }
    panic!("SUV did not leave on green, handoff={takeover} wet={wet}");
}

#[test]
fn actual_narodni_divided_road_keeps_both_directions_apart() {
    // The survey for the eastbound lane of Národní crosses the queue
    // for the westbound light. Both MPVs used to meet bumper to bumper.
    for wet in [0., 1.] {
        for start in [0.65, 0.73, 0.83, 0.95] {
            narodni_pair(start, 0, wet);
        }
        for takeover in [1, 40, 90, 165, 200] {
            narodni_pair(0.75, takeover, wet);
        }
    }
}

fn narodni_pair(start: f64, takeover: usize, wet: f64) {
    use sop_core::traffic::SpawnKind;
    let mut draws = [0.35, 0.20, 0.01].into_iter();
    let mut pair = spawn_driver_by(
        TileId(54, 61), "8810430>1014525982>0", SpawnKind::Explicit("mpv".into()),
        &mut || draws.next().unwrap_or(0.5),
    );
    let tile = pair.world.clone();
    let north = install_neighbour(&mut pair.scene, TileId(54, 62));
    let world = &RoadTiles([&tile, &north]);
    let data = ready(bus_files().read("signals.json")).unwrap();
    let signals = sop_world::signals::Source::decode(
        pair.scene.map.clone(), &data, pair.graph.budget(),
    ).unwrap();
    pair._roads.record_shared_lanes(world);
    pair.add_driver("mpv", "1265637966>1014525982>0", start, 0.5);
    pair.assert_exits(["1014525982>1265637966>0", "1014525982>8810430>0"]);
    let mut closest = f64::INFINITY;
    for frame in 0..1080 {
        let lights = (signals.catalogue(), 320161. + frame as f64 * DT);
        let [one, two] = pair.drive_pair(world, wet, frame >= takeover, Some(lights));
        closest = closest.min(body_gap(one, two));
        assert_eq!((one.damage, two.damage), (0., 0.));
        assert!(closest > 1., "Národní start {start} handoff {takeover} wet {wet} gap {closest}");
        // At t = 320171 the light releases the queue. The farthest
        // start now reaches it just before green. Check the actual
        // stop on the final red step as well as the entire approach.
        if frame < 600 {
            assert!(two.x > -3721.8, "over the new stop line, start={start}, x={}", two.x);
            if frame == 599 {
                assert!(two.speed() < 0.1 && two.x < -3720.5,
                    "red, start={start} handoff={takeover} wet={wet} x={} v={}", two.x, two.speed());
            }
        }
        if one.x > -3719. && two.x < -3746. {
            assert!(frame >= 600);
            return;
        }
    }
    panic!("Národní start {start} handoff {takeover} wet {wet} did not clear");
}

#[test]
fn actual_narodni_divided_east_approaches() {
    // At the eastern end of the same divided section the approaches
    // and exits lie on four different physics tiles.
    for wet in [0., 1.] {
        for (start, takeover) in [(0.75, 0), (0.90, 0), (0.74, 10), (0.74, 150)] {
            let mut draws = [0.35, 0.45, 0.01].into_iter();
            let mut pair = spawn_driver_by(
                TileId(54, 62), "25657389>1265637966>0",
                sop_core::traffic::SpawnKind::Explicit("mpv".into()),
                &mut || draws.next().unwrap_or(0.5),
            );
            let tile = pair.world.clone();
            let south = install_neighbour(&mut pair.scene, TileId(54, 61));
            let east = install_neighbour(&mut pair.scene, TileId(55, 62));
            let southeast = install_neighbour(&mut pair.scene, TileId(55, 61));
            let world = &RoadTiles([&tile, &south, &east, &southeast]);
            pair._roads.record_shared_lanes(world);
            pair.add_driver("mpv", "1014525982>1265637966>0", start, 0.5);
            pair.assert_exits(["1265637966>1014525982>0", "1265637966>25657389>0"]);
            let mut clear = false;
            for frame in 0..1080 {
                let [one, two] = pair.drive_pair(world, wet, frame >= takeover, None);
                assert_eq!((one.damage, two.damage), (0., 0.));
                assert!(body_gap(one, two) > 0.3, "Národní start {start} handoff {takeover} wet {wet} step {frame}");
                if one.x < -3594. && two.x > -3559. {
                    clear = true;
                    break;
                }
            }
            assert!(clear, "Národní start {start} handoff {takeover} wet {wet}");
        }
    }
}

#[test]
fn actual_opletalova_cars_pass_the_approaching_airport_bus() {
    // At the split the older fitted lane pointed straight at the AE.
    // Reproduce the two waiting bus poses and the three approaches
    // observed during the afternoon services in both directions.
    for wet in [0., 1.] {
        for kind in ["taxi", "hatch", "sedan"] {
            for start in [0.15, 0.87] {
                opletalova_pass(kind, start, wet);
            }
        }
    }
}

fn opletalova_pass(kind: &str, start: f64, wet: f64) {
    let BusApproach { mut scene, mut graph, _roads, mut traffic, world, bus } = bus_approach(
        TileId(60, 64), "AE", "Náměstí Republiky", 187., "1166042420>5066391878>0",
    );
    let south = install_neighbour(&mut scene, TileId(60, 63));
    let bytes = ready(bus_files().read("tiles/60_63.json")).unwrap();
    let raw: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let _south = graph.add_batch(serde_json::from_value(raw["drive"].clone()).unwrap()).unwrap();
    let ground = &RoadTiles([world.as_ref(), &south]);
    _roads.record_shared_lanes(ground);
    let c = &mut traffic.vehicle_mut(bus).unwrap().car;
    (c.x, c.y, c.h) = if kind == "sedan" {
        (-2213.7577, 2939.8995, 1.16626)
    } else {
        (-2213.71, 2940.07, 1.24077)
    };
    (c.vx, c.vy) = (0., 0.);
    let input = actors::Inputs::default();
    let mut pair = StreetDriver { scene, graph, _roads, traffic, world: world.clone(), actor: bus, input };
    let route = if kind == "taxi" { "8346382207>25655177>0" } else { "5066391877>4704898275>0" };
    pair.add_driver(kind, route, start, 0.8);
    let car = &pair.traffic.agents()[1];
    let exit = if kind == "taxi" { 2 } else { 4 };
    assert_eq!(car.route().legs()[exit].edge().unwrap().raw().id, "25655177>1166042422>0");
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let traffic = &mut pair.traffic;
    for _ in 0..1800 {
        traffic.track_support(ground).unwrap();
        let requests = [0, 1].map(|i| {
            let a = &traffic.agents()[i];
            let mut r = a.motion_intent();
            if a.vehicle().id() == bus {
                r.speed = 0.;
                r.braking = true;
            }
            (a.vehicle().id(), Some(driver::Intent::Traffic(r)))
        });
        step_pair(&mut pair.scene, traffic, ground, &pair.input, &requests, road);
        update_pair(traffic, &pair.graph, ground, &mut || 0.8);
        let b = &traffic.agents()[0].vehicle().car;
        let c = &traffic.agents()[1].vehicle().car;
        assert_eq!((b.damage, c.damage), (0., 0.));
        assert!(body_gap(c, b) > 0.6, "{kind} start={start} wet={wet}");
        if c.y < 2933. {
            assert!(c.x < b.x, "{kind} passed on the wrong side");
            return;
        }
    }
    panic!("{kind} still waiting at the split, start={start} wet={wet}");
}

fn drive_past_merge(
    pair: &mut StreetDriver, ground: &impl Ground, wet: f64, takeover: usize,
    clear: impl Fn(&sop_core::driving::Car, &sop_core::driving::Car) -> bool,
) {
    for frame in 0..1200 {
        let [a, b] = pair.drive_pair(ground, wet, frame >= takeover, None);
        let gap = body_gap(a, b);
        assert!(gap > 0.25 && a.damage == 0. && b.damage == 0.,
            "frame={frame} takeover={takeover} wet={wet} gap={gap} first=({}, {}) second=({}, {})",
            a.x, a.y, b.x, b.y);
        if clear(a, b) { return; }
    }
    panic!("blocked at merge, takeover={takeover} wet={wet}");
}

#[test]
fn actual_jungmannova_merge_with_vodickova() {
    // At the rail junction by Lazarská both drivers join the same lane.
    // The mini is already following the rails, so only the hatchback
    // had a new rail entry. Their front corners used to meet here.
    use sop_core::traffic::SpawnKind;
    for wet in [0., 1.] {
        for (start, takeover) in [(0.10, 0), (0.20, 60), (0.25, 120)] {
            let mut draws = [0.35, start, 0.02].into_iter();
            let south = TileId(56, 60);
            let mut pair = spawn_with_neighbours(
                TileId(56, 61), &[south], "9062547253>290034580>0",
                SpawnKind::Explicit("hatch".into()), &mut || draws.next().unwrap_or(0.5), false,
            );
            let tile = pair.world.clone();
            let next = install_neighbour(&mut pair.scene, south);
            let ground = &RoadTiles([&tile, &next]);
            pair._roads.record_shared_lanes(ground);
            pair.add_driver("mini", "415004426>415004424>0", 0.99, 0.5);
            pair.assert_exits(["290034580>9062547291>0", "415004424>9062547291>0"]);
            for a in pair.traffic.agents() {
                assert_eq!(a.route().legs()[4].edge().unwrap().raw().id, "9062547291>25656668>0");
            }
            drive_past_merge(&mut pair, ground, wet, takeover, |a, b| a.y < 2183. && b.y < 2183.);
        }
    }
}

#[test]
fn actual_serikova_merge_with_vitezna() {
    // The oncoming traffic on Vítězná is a lane closer than the first
    // rail. Leave that lane open while waiting to cross the tracks.
    use sop_core::traffic::SpawnKind;
    for wet in [0., 1.] {
        for (start, takeover) in [(0.75, 0), (0.75, 70), (0.80, 120)] {
            let mut draws = [0.35, start, 0.95].into_iter();
            let mut pair = spawn_driver_by(
                TileId(52, 61), "6815151918>172517>0", SpawnKind::Explicit("sedan".into()),
                &mut || draws.next().unwrap_or(0.5),
            );
            let tile = pair.world.clone();
            pair._roads.record_shared_lanes(tile.as_ref());
            pair.add_driver("sedan", "25674495>172517>0", 0.72, 0.5);
            pair.assert_exits(["172517>25674495>0", "172517>2100509959>0"]);
            drive_past_merge(&mut pair, tile.as_ref(), wet, takeover, |a, b| {
                a.x > -4246. && b.x < -4268.
            });
        }
    }
}

#[test]
fn actual_bertramka_left_across_the_tracks_and_the_through_lane() {
    // A taxi crosses the tracks on the left turn onto Plzeňská.
    // The faster hatchback approaches on a curve beyond the rails.
    use sop_core::traffic::SpawnKind;
    for wet in [0., 1.] {
        for (start, takeover) in [(0.82, 0), (0.86, 0), (0.65, 90), (0.73, 1), (0.73, 90), (0.65, 150)] {
            let mut draws = [0.35, 0.27, 0.01].into_iter();
            let mut pair = spawn_driver_by(
                TileId(49, 57), "1249818497>3874534998>0", SpawnKind::Explicit("taxi".into()),
                &mut || draws.next().unwrap_or(0.5),
            );
            let tile = pair.world.clone();
            let east = install_neighbour(&mut pair.scene, TileId(50, 57));
            let ground = &RoadTiles([&tile, &east]);
            pair._roads.record_shared_lanes(ground);
            pair.add_driver("hatch", "1249876232>1182748521>0", start, 0.5);
            pair.assert_exits(["3874534998>1108432985>0", "1182748521>1108432985>0"]);
            drive_past_merge(&mut pair, ground, wet, takeover, |a, b| {
                a.x < -4873. && a.y > 1397. && b.x < -4873.
            });
        }
    }
}

#[test]
fn actual_panska_two_left_turns_out_of_the_shared_running_lanes() {
    // At Panská both vehicles already share the tracks. The old
    // crossing-only rule let the mini pull away as soon as the refuse
    // truck's bumper entered the junction. The two met nose to nose.
    for wet in [0., 1.] {
        for start in [0.62, 0.68, 0.73, 0.76, 0.79, 0.82, 0.85, 0.88, 0.92, 0.94] {
            panska_pair(start, wet);
        }
    }
}

fn panska_pair(start: f64, wet: f64) {
    use sop_core::{traffic::{SpawnKind, SpawnSampler, SpawnOutcome}, vehicle::RoadConditions};
    let mut draws = [0.35, 0.70, 0.5].into_iter();
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        spawn_driver_by(TileId(58, 63), "25655262>21672755>0", SpawnKind::Explicit("garbage".into()),
            &mut || draws.next().unwrap_or(0.5));
    let other_tile = install_neighbour(&mut scene, TileId(58, 62));
    let world = &RoadTiles([&world, &other_tile]);
    _roads.record_shared_lanes(world);
    let edge = graph.edges().iter().find(|e| e.raw().id == "4747985363>21672755>0").unwrap();
    let sampler = SpawnSampler::new(
        &graph, vec![edge.clone()], SpawnKind::Explicit("mini".into()),
    ).unwrap();
    let mut choices = [0.35, start, 0.5].into_iter();
    let SpawnOutcome::Spawned(other) = traffic.spawn(
        &graph, &sampler, &mut || choices.next().unwrap_or(0.5), &mut |_, _, _| true, &mut |_| true,
    ).unwrap() else { panic!("second driver") };
    let target = |n: usize| traffic.agents()[n].route().legs()[2].edge().unwrap().raw().id.clone();
    assert_eq!(target(0), "21672755>21672756>0");
    assert_eq!(target(1), "21672755>268782596>0");
    let mut closest = f64::INFINITY;
    let road = RoadConditions { wet, ..Default::default() };
    for i in 0..1800 {
        traffic.track_support(world).unwrap();
        let requests = [actor, other].map(|id| {
            let cmd = traffic.agents().iter().find(|a| a.vehicle().id() == id).unwrap().motion_intent();
            (id, Some(driver::Intent::Traffic(cmd)))
        });
        step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
        update_pair(&mut traffic, &graph, world, &mut || 0.5);
        let one = &traffic.agents()[0].vehicle().car;
        let two = &traffic.agents()[1].vehicle().car;
        closest = closest.min(body_gap(one, two));
        assert_eq!((one.damage, two.damage), (0., 0.));
        assert!(closest > 0.5, "Panská {start} wet={wet}, frame {i}, gap {closest:.3}");
        if one.y < 2672. && two.y > 2693. {
            eprintln!("Panská {start} wet={wet} passed at {i} with clearance {closest:.3}");
            return;
        }
    }
    panic!("Panská {start} wet={wet} did not clear, minimum gap {closest:.3}");
}
#[test]
fn actual_jindrisska_turnaround_on_the_tram_tracks_is_visible_from_the_previous_fork() {
    let StreetDriver { graph, _roads, world, traffic, .. } = street_driver(
        TileId(58, 63), "4747985363>21672755>0", "sedan", 0.52,
    );
    let edge = |id: &str| graph.edges().iter().find(|e| e.raw().id == id).unwrap();
    let approach = edge("4747985363>21672755>0");
    let feed = edge("21672755>25655262>0");
    let last = edge("25655262>110622704>0");
    let back = edge("110622704>25655262>0");
    let selected = |lean| (0..100).filter(|i| {
        let next = graph.next_edge(approach, *i as f64 / 100., false, lean).unwrap().unwrap();
        next.serial() == feed.serial()
    }).count();
    let spawn = |edge: &Arc<sop_core::network::DriveEdge>| {
        use sop_core::traffic::{SpawnSampler, SpawnKind};
        let sampler = SpawnSampler::new(&graph, vec![edge.clone()], SpawnKind::Ordinary).unwrap();
        traffic.prepare_candidate(&graph, &sampler, &mut || 0.42, &mut |_, _, _| true).unwrap().is_some()
    };
    // Without rail evidence, keep normal routing. After the tracks
    // load, the last real choice is at Panská, one lane before the
    // dead end. Růžová and Nekázanka are both one-way into Jindřišská.
    assert!(selected(true) > 0 && spawn(feed) && spawn(last));
    _roads.record_shared_lanes(world.as_ref());
    assert_eq!(selected(true), 0);
    assert!(!spawn(feed) && !spawn(last));
    // Preserve explicit routes and the sole exit of a driver who has
    // already entered, including the legitimate turn back.
    assert!(selected(false) > 0);
    assert_eq!(graph.next_edge(feed, 0.5, false, true).unwrap().unwrap().serial(), last.serial());
    assert_eq!(graph.next_edge(last, 0.5, false, true).unwrap().unwrap().serial(), back.serial());
}

#[test]
fn actual_jindrisska_driver_avoids_a_blocked_turn_before_reaching_the_rails() {
    for (kind, draw) in [("smallvan", 0.85), ("bike", 0.90), ("moto", 0.98), ("taxi", 0.67)] {
        panska_exit(kind, draw);
    }
}

// Use the reported obstructions with a reconstructed approach. The van
// faced an overturned refuse truck. The cyclist and the unbooked cab
// came up behind disabled taxis on different runs.
fn panska_exit(kind: &str, draw: f64) {
    use sop_core::traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind, SpawnKind};

    for wet in [0., 1.] {
        let mut draws = [0.4, draw, 0.77, 0.51].into_iter();
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            spawn_driver_by(TileId(58, 63), "25655262>21672755>0", SpawnKind::Ordinary,
                &mut || draws.next().unwrap_or(0.5));
        let world = world.as_ref();
        _roads.record_shared_lanes(world);
        let turn = |traffic: &Traffic| {
            let a = &traffic.agents()[0];
            a.route().legs()[2].edge().unwrap().raw().id.clone()
        };
        let left = "21672755>21672756>0";
        let right = "21672755>268782596>0";
        assert_eq!(turn(&traffic), left);
        let c = &traffic.agents()[0].vehicle().car;
        let (x, y, h, length, r, roof, key, required_gap) = if kind == "smallvan" {
            assert_eq!(c.four_wheel().unwrap().class.body_key(), kind);
            (-2683.78204, 2672.76073, 1.6010997_f64, 9.6, 1.27, 3.3, (33 << 32) + 13, 4.)
        } else if kind == "taxi" {
            let a = &traffic.agents()[0];
            assert_eq!(c.four_wheel().unwrap().class.body_key(), kind);
            assert!(!a.hired() && a.taxi_order().is_none());
            (-2683.26223, 2679.46820, -1.84051, 4.60, 0.93, 1.6, (21 << 32) + 50, 1.5)
        } else {
            let wheels = match kind {
                "bike" => sop_core::two_wheel::Kind::Bike,
                "moto" => sop_core::two_wheel::Kind::Moto,
                _ => unreachable!(),
            };
            assert_eq!(c.kind(), sop_core::driving::VehicleKind::TwoWheel(wheels));
            (-2683.16195, 2680.28720, -1.88490786, 4.60, 0.93, 1.6, (17 << 32) + 16, 1.5)
        };
        let stopped = ExternalCar {
            key: CarKey(key), mode: CarMode::Loose, h, length,
            working: false, bin_round: false,
        };
        let update = |traffic: &mut Traffic, body: ExternalCar, z, speed, busy: bool| {
            let mut near = |_, _, buffer: &mut ObstacleBuffer| {
                // Same four circles as the moving and standing car snapshot.
                for i in 0..4 {
                    let s = (body.length / 2. - r) * (2. * i as f64 / 3. - 1.);
                    buffer.push(Obstacle {
                        x: x + s * h.cos(), y: y + s * h.sin(), z: Some(z),
                        vx: 0., vy: speed, r, kind: ObstacleKind::Car,
                        car_key: Some(body.key), piece_key: None,
                    })?;
                }
                if busy {
                    buffer.push(Obstacle {
                        x: -2688., y: 2689.75, z: Some(16.2), vx: 0., vy: 0., r: 0.4,
                        kind: ObstacleKind::Person, car_key: None, piece_key: None,
                    })?;
                }
                Ok(())
            };
            let mut inputs = ControllerInputs {
                near: &mut near, parked_cars: None, external_cars: &[body], emergencies: &[],
                signals: SignalProvider::Street {
                    lights: None, rail_queue: &mut |_, _| Ok(None),
                    rail_aim: &|a, at, tangent, right| {
                        sop_core::traffic::rail_crossing::paired_street(a, at, tangent, right, world)
                    },
                },
            };
            traffic.update_observed(
                &graph, DT, &mut inputs, &mut || 0.5, &mut |_| true,
                &mut |a| a.vehicle().id() == actor,
                Some(&|_, decision| assert_eq!(decision.rail_queue.is_some(), busy)),
            ).unwrap();
        };
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        let mut min_gap = f64::INFINITY;
        let mut passed = false;
        for frame in 0..1500 {
            let cmd = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, cmd, road);
            match frame {
                0 => update(&mut traffic, stopped, 16.17, 3., false),
                1 => update(&mut traffic, stopped, 24.17, 0., false),
                2 => update(&mut traffic, ExternalCar { mode: CarMode::Other, ..stopped }, 16.17, 0., false),
                3..=362 => update(&mut traffic, stopped, 16.17, 0., true),
                _ => update(&mut traffic, stopped, 16.17, 0., false),
            }
            if frame < 363 { assert_eq!(turn(&traffic), left); }
            if frame == 362 { assert!(traffic.agents()[0].vehicle().car.speed() < 0.2); }
            if frame == 363 { assert_eq!(turn(&traffic), right); }
            drain(&mut scene);
            let a = &traffic.agents()[0];
            let c = &a.vehicle().car;
            // Even a tipped body fits inside the sphere from its ground
            // origin to the furthest roof corner. The truck can have
            // any roll. Do not treat the upturned side as a lane edge.
            let dims = c.dimensions();
            let radius = (length * 0.5).hypot(r).hypot(roof)
                + dims.length.hypot(dims.width) / 2.;
            min_gap = min_gap.min((c.x - x).hypot(c.y - y) - radius);
            if a.route().head().raw().id == right && c.x < -2700. {
                passed = true;
                break;
            }
        }
        let c = &traffic.agents()[0].vehicle().car;
        eprintln!("Panska {kind} wet {wet} x {:.2} y {:.2} gap {min_gap:.2}", c.x, c.y);
        assert!(passed && min_gap > required_gap);
    }
}

#[test]
fn actual_vodickova_through_traffic_avoids_a_turn_at_the_tram_platform() {
    use sop_core::traffic::{SpawnKind, SpawnSampler};

    let StreetDriver { graph, _roads, world, .. } =
        street_driver(TileId(57, 61), "4747985386>25655303>0", "sedan", 0.65);
    let edge = |id: &str| graph.edges().iter().find(|e| e.raw().id == id).unwrap();
    let approach = edge("25655304>25655303>0");
    let inbound = edge("25655303>4747985386>0");
    let outbound = edge("4747985386>25655303>0");
    let next = |lean| graph.next_edge(approach, 0., false, lean).unwrap().unwrap();
    assert_eq!(next(true).serial(), inbound.serial());
    _roads.record_shared_lanes(world.as_ref());
    assert_eq!(next(true).raw().id, "25655303>305304117>0");
    assert_eq!(next(false).serial(), inbound.serial());
    // A car already there still has a route back out.
    let turn = graph.next_edge(inbound, 0., false, true).unwrap().unwrap();
    assert_eq!(turn.serial(), outbound.serial());

    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let traffic = Traffic::new(&graph, ids, TrafficLimits::default()).unwrap();
    let spawn = |edge: &Arc<sop_core::network::DriveEdge>, kind| {
        let sampler = SpawnSampler::new(&graph, vec![edge.clone()], kind).unwrap();
        traffic.prepare_candidate(&graph, &sampler, &mut || 0.6, &mut |_, _, _| true)
            .unwrap().is_some()
    };
    assert!(!spawn(inbound, SpawnKind::Ordinary));
    let bin_round = || SpawnKind::Explicit("garbage".into());
    assert!(!spawn(inbound, bin_round()));
    assert!(spawn(outbound, bin_round()));
    assert!(spawn(outbound, SpawnKind::Ordinary));
    assert!(spawn(inbound, SpawnKind::Explicit("sedan".into())));
}

#[test]
fn actual_garbage_avoids_the_platform_loop_from_vodickova() {
    // The truck stopped at (-2898.98, 2427.67) halfway around a 177°
    // loop. The exit before the stop goes left into Palackého.
    for wet in [0., 1.] {
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        let mut random = || 0.25;
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            spawn_on_street(TileId(57, 61), "25655304>25655303>0",
                sop_core::traffic::SpawnKind::Explicit("garbage".into()), &mut random, true);
        let world = world.as_ref();
        let _round = traffic.configure_refuse(actor).unwrap();
        let route = traffic.agents()[0].route();
        let turn = route.legs().iter().filter_map(|l| l.edge()).nth(1).unwrap();
        assert_eq!(turn.raw().id, "25655303>305304117>0");
        for _ in 0..1200 {
            let cmd = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, cmd, road);
            update_lone_driver(&mut traffic, &graph, actor, world, &mut random);
            drain(&mut scene);
            let car = &traffic.agents()[0].vehicle().car;
            assert_eq!(car.damage, 0.);
            assert!(car.external_motion.unwrap().up > 0.98);
            if car.x < -2992. { break; }
        }
        let a = &traffic.agents()[0];
        let car = &a.vehicle().car;
        assert_eq!(a.route().head().raw().id, "305304117>25655302>0");
        assert!(car.x < -2992., "wet {wet}, collection truck at {:.2}, {:.2}", car.x, car.y);
    }
}

#[test]
fn actual_senovazne_pair_passes_through_the_surveyed_split() {
    use sop_core::traffic::{SpawnKind, SpawnOutcome, SpawnSampler};
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        street_driver(TileId(60, 64), "25655163>25655180>0", "sedan", 0.86);
    let world = world.as_ref();
    let edge = graph.edges().iter().find(|e| e.raw().id == "25655177>8346382207>0").unwrap();
    let sampler = SpawnSampler::new(
        &graph, vec![edge.clone()], SpawnKind::Explicit("hatch".into()),
    ).unwrap();
    let mut random = || 0.35;
    let SpawnOutcome::Spawned(other) = traffic.spawn(
        &graph, &sampler, &mut random, &mut |_, _, _| true, &mut |_| true,
    ).unwrap() else { panic!("second driver") };
    // Stop the sedan at the turnout. Release it once the hatch has
    // left the wide carriageway and reached the pair of one-way edges.
    let mut random = || 0.69;
    let mut min_gap = f64::INFINITY;
    for frame in 0..1320 {
        traffic.track_support(world).unwrap();
        if frame > 0 {
            update_pair(&mut traffic, &graph, world, &mut random);
        }
        assert_eq!(traffic.agents().len(), 2);
        let requests: Vec<_> = traffic.agents().iter().map(|a| {
            let v = a.vehicle();
            let mut command = a.motion_intent();
            if v.id() == actor && frame < 708 && v.car.x > -2254. {
                command.speed = 0.;
                command.braking = true;
            }
            if v.id() == other && frame < 260 {
                command.speed = 0.;
                command.braking = true;
            }
            (v.id(), Some(driver::Intent::Traffic(command)))
        }).collect();
        step_pair(&mut scene, &mut traffic, world, &input, &requests, Default::default());
        let a = traffic.agents();
        let c = &a[0].vehicle().car;
        let car = &a[1].vehicle().car;
        let gap = body_gap(c, car);
        min_gap = min_gap.min(gap);
        assert!(gap > 0., "pair gap {gap} at frame {frame}");
        assert_eq!((c.damage, car.damage), (0., 0.));
        if c.x > -2234. && car.x < -2260. {
            eprintln!("Senovazne pair, closest gap {min_gap:.3} m");
            return;
        }
    }
    panic!("pair did not clear {min_gap}");
}

#[test]
fn actual_garbage_keeps_to_vodickova_at_the_short_palackeho_entrance() {
    let entry = "4747985386>25655303>0";
    let side = "25655303>305304117>0";
    let through = "25655303>25655304>0";
    let sample = 0.65;
    {
        let car = street_driver(TileId(57, 61), entry, "sedan", sample);
        let route = car.traffic.agents()[0].route();
        let second = route.legs().iter().filter_map(|leg| leg.edge()).nth(1).unwrap();
        assert_eq!(second.raw().id, side);
    }
    drive_collection_through(
        TileId(57, 61), entry, sample, through, side, |_, y| y < 2323.,
    );
}

#[test]
fn actual_mikulandska_turn_fits_a_car_but_fouls_the_truck_nose() {
    // At 7.2 m into the side street the 9.6 m truck stood at
    // (-3429.47, 2475.97), nose against the corner (-3425.18, 2473.83).
    // Both streets are long. It is the turn itself that lacks space.
    let entry = "25657389>25657382>0";
    let side = "25657382>25656653>0";
    let through = "25657382>25657274>0";
    let sample = 0.47;
    {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(55, 62), entry, "sedan", sample);
        let mut random = || sample;
        let mut clear = false;
        for _ in 0..1200 {
            let request = traffic.agents()[0].motion_intent();
            step_driver(&mut scene, &mut traffic, actor, world.as_ref(), &input, request);
            update_lone_driver(&mut traffic, &graph, actor, world.as_ref(), &mut random);
            drain(&mut scene);
            let a = &traffic.agents()[0];
            if a.route().head().raw().id == side && a.vehicle().car.y < 2464. {
                clear = true;
                break;
            }
        }
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        assert!(clear, "sedan on {} at {:.2}, {:.2}", a.route().head().raw().id, c.x, c.y);
    }
    drive_collection_through(
        TileId(55, 62), entry, sample, through, side, |x, _| x > -3418.,
    );
}

#[test]
fn actual_hartigova_truck_avoids_a_forced_second_turn_across_the_tracks() {
    // At 1841.59, 3637.25 the truck had reached the north kerb while
    // its tail was still across the westbound track, ahead of the cab.
    // The survey leaves only 2.92 m of the 8 m street open to traffic.
    let link = "24969860>25917343>0";
    let east = "24969860>1627168771>0";
    for entry in ["25917176>24969860>0", "25917184>24969860>0"] {
        drive_collection_through(
            TileId(76, 66), entry, 0.78, east, link, |x, _| x > 1852.,
        );
    }
}

#[test]
fn actual_garbage_clears_the_forced_left_at_the_end_of_stefanikova() {
    // At (-4416.39, 1502.37) the front corner stopped at the far kerb
    // while the rear still covered the outbound track towards Arbesovo.
    // The only other outgoing link would turn straight back on the rails.
    use sop_core::{traffic::MotionIntent, vehicle::RoadConditions};
    for (sample, restart, wet) in [
        (0.78, false, 0.), (0.78, false, 1.), (0.89, true, 0.), (0.89, true, 1.),
    ] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(51, 58), "25675064>25675061>0", "garbage", sample);
        let world = world.as_ref();
        let _round = traffic.configure_refuse(actor).unwrap();
        if restart {
            let c = &mut traffic.vehicle_mut(actor).unwrap().car;
            (c.vx, c.vy, c.w) = (0., 0., 0.);
        }
        let road = RoadConditions { wet, ..Default::default() };
        let mut closest = f64::INFINITY;
        let mut passed = false;
        for i in 0..1200 {
            let a = &traffic.agents()[0];
            let request = if restart && i < 90 {
                let c = &a.vehicle().car;
                MotionIntent { heading: c.h, target: [c.x, c.y], speed: 0., braking: true }
            } else {
                a.motion_intent()
            };
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, request, road);
            update_lone_driver(&mut traffic, &graph, actor, world, &mut || sample);
            drain(&mut scene);
            let a = &traffic.agents()[0];
            let c = &a.vehicle().car;
            let (s, f) = c.h.sin_cos();
            let shape = c.dimensions();
            // The six sign cylinders at the two kerbs, including the
            // original standing position of the knocked-down 30 sign.
            for [x, y] in [
                [-4417.70020, 1499.20862], [-4414.13490, 1499.10061], [-4412.23486, 1499.00061],
                [-4408.42617, 1499.15046], [-4411.15381, 1507.53564], [-4412.65320, 1509.48322],
            ] {
                let (dx, dy) = (x - c.x, y - c.y);
                let along = (dx * f + dy * s).abs() - shape.length * 0.5;
                let side = (dy * f - dx * s).abs() - shape.width * 0.5;
                closest = closest.min(along.max(0.).hypot(side.max(0.)) - 0.5);
            }
            assert_ne!(world.road_at(c.x, c.y), Some(false));
            if c.x > -4395. {
                passed = a.route().head().raw().id == "25675061>237745342>0";
                break;
            }
        }
        eprintln!("Stefanikova restart={restart} wet={wet} post clearance={closest:.3}");
        assert!(passed && closest > 0.25);
    }
}

#[test]
fn actual_garbage_continues_west_on_taboritska_without_a_turning_loop() {
    drive_collection_through(
        TileId(66, 62), "1826208712>305830601>0", 0.65,
        "305830601>29381084>0", "305830601>1826208700>0", |x, _| x < -720.,
    );
}

fn drive_collection_through(
    tile: TileId, entry: &str, sample: f64, through: &str, side: &str,
    clear: impl Fn(f64, f64) -> bool,
) {
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        street_driver(tile, entry, "garbage", sample);
    let world = world.as_ref();
    let mut random = || sample;
    let _round = traffic.configure_refuse(actor).unwrap();
    let mut passed = false;
    for _ in 0..1200 {
        let request = traffic.agents()[0].motion_intent();
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        update_lone_driver(&mut traffic, &graph, actor, world, &mut random);
        drain(&mut scene);
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        let edge = &a.route().head().raw().id;
        assert_ne!(edge, side);
        passed |= edge == through;
        if passed && clear(c.x, c.y) {
            return;
        }
    }
    let car = &traffic.agents()[0].vehicle().car;
    panic!("collection truck from {entry} stalled at {:.2}, {:.2}", car.x, car.y);
}

#[test]
fn actual_garbage_queue_on_vodickova_leaves_the_running_line_clear() {
    use sop_core::{
        traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind},
        vehicle::{FourWheelClass, profile},
    };
    let StreetDriver {
        mut scene,
        graph,
        _roads,
        mut traffic,
        world,
        actor,
        input,
    } = street_driver(TileId(57, 61), "25655303>4747985386>0", "garbage", 0.52);
    let world = world.as_ref();
    let mut random = || 0.52;
    let _round = traffic.configure_refuse(actor).unwrap();
    // The hatch waiting to turn, and the final kerbside car before it,
    // from the same observation. Leave them stationary for the queue.
    let car = |class, x, y, h| {
        sop_core::driving::Car::from_profile(profile(class, None).unwrap(), x, y, h).unwrap()
    };
    let bodies = [
        car(FourWheelClass::Hatch, -2899.749126, 2417.197557, 1.158689),
        car(FourWheelClass::Sedan, -2914.354235, 2396.116192, 0.891230),
    ];
    let metadata = [0, 1].map(|i| ExternalCar {
        key: [CarKey(30064771148), CarKey((5u64 << 32) + 6915)][i],
        mode: [CarMode::Traffic, CarMode::Loose][i],
        h: bodies[i].h,
        length: bodies[i].dimensions().length,
        working: false,
        bin_round: false,
    });
    let mut nearest = f64::INFINITY;
    for frame in 0..1200 {
        let request = traffic.agents()[0].motion_intent();
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        let mut near = |_, _, buffer: &mut ObstacleBuffer| {
            for (i, c) in bodies.iter().enumerate() {
                for along in c.collision_offsets() {
                    buffer.push(Obstacle {
                        x: c.x + along * c.h.cos(),
                        y: c.y + along * c.h.sin(),
                        z: Some([17.48180, 17.51519][i]),
                        r: c.collision_radius(),
                        vx: 0.,
                        vy: 0.,
                        kind: ObstacleKind::Car,
                        car_key: Some(metadata[i].key),
                        piece_key: None,
                    })?;
                }
            }
            Ok(())
        };
        let mut source = ControllerInputs {
            near: &mut near,
            parked_cars: None,
            external_cars: &metadata,
            emergencies: &[],
            signals: SignalProvider::Street {
                lights: None,
                rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::queue_line(a, at, tangent, right, world)
                },
            },
        };
        traffic
            .update_guarded_with_external(
                &graph,
                DT,
                &mut source,
                &mut random,
                &mut |_| true,
                &mut |a| a.vehicle().id() == actor,
            )
            .unwrap();
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        drain(&mut scene);
        for b in &bodies {
            for s in c.collision_offsets() {
                for t in b.collision_offsets() {
                    let x = c.x + s * c.h.cos() - b.x - t * b.h.cos();
                    let y = c.y + s * c.h.sin() - b.y - t * b.h.sin();
                    nearest = nearest.min(x.hypot(y) - c.collision_radius() - b.collision_radius());
                }
            }
        }
        let (s, f) = 0.8804113772530959_f64.sin_cos();
        let delta = c.h - 0.8804113772530959;
        let lateral = (c.x + 2915.71053855) * s - (c.y - 2402.19160222) * f;
        let side = lateral
            - c.dimensions().length * 0.5 * delta.sin().abs()
            - c.dimensions().width * 0.5 * delta.cos().abs()
            - 1.25;
        if frame == 1199 {
            assert!(c.speed() < 0.1 && (c.y - 2411.4).abs() < 3.);
            assert!(nearest > 0.25, "road clearance {nearest}");
            assert!(side > 0.25, "rail clearance {side}");
        }
    }
}

#[test]
fn actual_vodickova_driver_rejoins_with_the_same_solved_car_and_stops_in_queue() {
    use sop_core::{
        driving::Car,
        traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind},
        vehicle::{FourWheelClass, profile},
    };
    let mut driver = street_driver(TileId(57, 61), "4747985386>25655303>0", "mini", 0.27);
    let pose = [-2921.4848879962806, 2399.2607463984023, -2.403930837471726];
    rejoin_after_contact(&mut driver, pose, 0.27, false);
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } = driver;
    let world = world.as_ref();
    let stamp = traffic.agents()[0].vehicle().car.external_motion.unwrap();
    let mut random = || 0.27;
    let traffic_ahead = graph.edges().iter()
        .find(|e| e.raw().id == "4747985386>25655303>0").unwrap().path().at(54.);
    let other = Car::from_profile(profile(FourWheelClass::Hatch, None).unwrap(),
        traffic_ahead.x, traffic_ahead.y, traffic_ahead.ang).unwrap();
    let car = ExternalCar {
        key: CarKey(30064771148), mode: CarMode::Traffic, h: other.h,
        length: other.dimensions().length, working: false, bin_round: false,
    };
    let mut near = |_, _, buffer: &mut ObstacleBuffer| {
        for along in other.collision_offsets() {
            buffer.push(Obstacle {
                x: other.x + along * other.h.cos(), y: other.y + along * other.h.sin(),
                z: Some(17.46), r: other.collision_radius(), vx: 0., vy: 0.,
                kind: ObstacleKind::Car, car_key: Some(car.key), piece_key: None,
            })?;
        }
        Ok(())
    };
    for frame in 0..720 {
        let mut source = ControllerInputs {
            near: &mut near, parked_cars: None, external_cars: std::slice::from_ref(&car),
            emergencies: &[],
            signals: SignalProvider::Street {
                lights: None, rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::queue_line(a, at, tangent, right, world)
                },
            },
        };
        traffic.update_guarded_with_external(
            &graph, DT, &mut source, &mut random, &mut |_| true, &mut |a| a.vehicle().id() == actor,
        ).unwrap();
        let request = traffic.agents()[0].motion_intent();
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        drain(&mut scene);
        let v = traffic.agents()[0].vehicle();
        assert_eq!(v.id(), actor);
        let c = &v.car;
        assert_eq!(c.damage, 2.);
        assert_eq!(c.external_motion.unwrap().sequence, stamp.sequence + frame + 1);
        let gap = (other.x - c.x).hypot(other.y - c.y)
            - (other.dimensions().length + c.dimensions().length) * 0.5;
        let progress = (c.x - pose[0]).hypot(c.y - pose[1]);
        assert!(gap > 0., "queue contact at frame {frame}");
        if progress > 15. && c.speed() < 0.1 && gap < 6. {
            return;
        }
    }
    let c = &traffic.agents()[0].vehicle().car;
    panic!("failed to reach a safe stop: {} {} {}", c.x, c.y, c.speed());
}

// Vodičkova at Školská. The through lane shifts between the two map
// edges. Two lightly damaged cars came to rest side by side near the
// join. Both must keep their actual wheels and see each other on restart.
fn step_pair(
    scene: &mut Scene, traffic: &mut Traffic, world: &impl Ground, input: &actors::Inputs,
    requests: &[(sop_core::city_identity::CityActorId, Option<driver::Intent>)],
    road: sop_core::vehicle::RoadConditions,
) {
    let intent = |v: &sop_core::traffic::CityVehicle| {
        requests.iter().find(|p| p.0 == v.id()).unwrap().1
    };
    {
        let prepared: Vec<_> = traffic.agents().iter().map(|a| {
            let v = a.vehicle();
            Some(ridden::Prepared {
                vehicle: v, matrix: matrix(v, world), intent: intent(v),
            })
        }).collect();
        scene.set_r2_ridden_footprints(&prepared).unwrap();
        scene.prepare_r2_original(1, None, input).unwrap();
        scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
    }
    {
        let mut moved: Vec<_> = traffic.vehicles_mut().map(|v| {
            Some(ridden::Input { matrix: matrix(v, world), intent: intent(v), vehicle: v })
        }).collect();
        scene.run_r2_without_original(1, None, input, road, &mut moved).unwrap();
    }
    drain(scene);
}

fn stopped_tram_on_straight(tx: f64, ty: f64, angle: f64) -> [sop_core::traffic::Obstacle; 21] {
    use sop_core::traffic::{Obstacle, ObstacleKind};
    let (s, f) = angle.sin_cos();
    std::array::from_fn(|i| {
        let d = (i / 7) as f64 * sop_core::trams::STEP - 2. * sop_core::trams::STEP
            + ((i % 7) as f64 - 3.) * (5.1 - 1.25) / 3.;
        Obstacle { x: tx + f * d, y: ty + s * d, vx: 0., vy: 0., z: None, r: 1.25,
            kind: ObstacleKind::Tram, car_key: None, piece_key: None }
    })
}

#[test]
fn actual_kotlarka_hatch_backs_clear_on_the_straight_connector() {
    use sop_core::{
        traffic::{MotionIntent, rail_crossing::entry::Entry},
        vehicle::RoadConditions,
    };
    let (tx, ty, angle) = (-7464.69723, 1104.78867, 0.04285269_f64);
    let (s, f) = angle.sin_cos();
    let tram = stopped_tram_on_straight(tx, ty, angle);
    for wet in [0., 1.] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(39, 56), "331519202>67386334>0", "hatch", 0.16);
        let world = world.as_ref();
        assert_eq!(traffic.agents()[0].route().legs()[2].edge().unwrap().raw().id, "67386334>67386332>0");
        _roads.record_shared_lanes(world);
        let road = RoadConditions { wet, ..Default::default() };
        let c = &mut traffic.vehicle_mut(actor).unwrap().car;
        (c.x, c.y, c.h, c.vx, c.vy, c.w) = (-7451.20479, 1102.55609, 1.87559, 0., 0., 0.);
        let hold = MotionIntent {
            heading: c.h, target: [c.x, c.y], speed: 0., braking: true,
        };
        let mut reversed = false;
        for i in 0..420 {
            traffic.track_support(world).unwrap();
            let c = &traffic.agents()[0].vehicle().car;
            if i == 0 {
                step_driver_on(&mut scene, &mut traffic, actor, world, &input, hold, road);
                drain(&mut scene);
                continue;
            }
            if i == 2 {
                let route = traffic.agents()[0].route();
                assert!((route.legs()[0].turn().unwrap() - 0.02439849).abs() < 0.001);
                assert!((route.station() - 7.5).abs() < 0.1);
                assert!(matches!(Entry::occupied(0., c, world, 0, &tram), Entry::NoseAcross));
            }
            let mut near = |_, _, buffer: &mut ObstacleBuffer| {
                for &o in &tram { buffer.push_rail(o, [f, s])?; }
                Ok(())
            };
            let mut source = ControllerInputs {
                near: &mut near, parked_cars: None, external_cars: &[], emergencies: &[],
                signals: SignalProvider::Street {
                    lights: None,
                    rail_queue: &mut |a, _| Ok(Some(Entry::occupied(0., &a.vehicle().car, world, 0, &tram))),
                    rail_aim: &|_, _, _, _| None,
                },
            };
            traffic.update_guarded_with_external(
                &graph, DT, &mut source, &mut || 0.16,
                &mut |_| true, &mut |a| a.vehicle().id() == actor,
            ).unwrap();
            let request = traffic.agents()[0].motion_intent();
            if i < 150 { assert!(request.speed >= 0.); }
            reversed |= request.speed < 0.;
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, request, road);
            drain(&mut scene);
        }
        let c = &traffic.agents()[0].vehicle().car;
        let (sin, cos) = (c.h - angle).sin_cos();
        let d = c.dimensions();
        let gap = ((c.y - ty) * f - (c.x - tx) * s).abs()
            - 0.5 * (sin.abs() * d.length + cos.abs() * d.width) - 1.25;
        assert!((1102.55609 - c.y).abs() < 1.6);
        assert!(reversed && gap > 0.2 && c.speed() < 0.08, "wet={wet}, gap={gap}");
        assert_eq!(c.damage, 0.);
    }
}

#[test]
fn actual_jungmannova_sedan_makes_room_for_the_tram_only_after_the_walker_passes() {
    use sop_core::{
        traffic::{CarKey, MotionIntent, Obstacle, ObstacleKind, SpawnKind, SpawnOutcome, SpawnSampler,
            rail_crossing::entry::Entry},
        vehicle::RoadConditions,
    };
    let (tx, ty, angle) = (-3095.43956, 2194.19254, -2.41432189_f64);
    let (s, f) = angle.sin_cos();
    let tram = stopped_tram_on_straight(tx, ty, angle);
    for wet in [0., 1.] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(56, 61), "290034580>9062547291>0", "sedan", 0.578);
        let world = world.as_ref();
        let edge = graph.edges().iter().find(|e| e.raw().id == "9062547291>415004424>0").unwrap();
        let sampler = SpawnSampler::new(
            &graph, vec![edge.clone()], SpawnKind::Explicit("suv".into()),
        ).unwrap();
        let SpawnOutcome::Spawned(other) = traffic.spawn(
            &graph, &sampler, &mut || 0.85, &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("second driver") };
        for (id, x, y, h) in [
            (actor, -3105.07195, 2189.74994, -1.61708523),
            (other, -3104.51313, 2196.19858, -1.69647456),
        ] {
            let c = &mut traffic.vehicle_mut(id).unwrap().car;
            (c.x, c.y, c.h, c.vx, c.vy, c.w) = (x, y, h, 0., 0., 0.);
        }
        let road = RoadConditions { wet, ..Default::default() };
        let mut reversed = false;
        for i in 0..540 {
            traffic.track_support(world).unwrap();
            let follower = &traffic.agents()[1].vehicle().car;
            let rear: Vec<_> = follower.collision_offsets().map(|u| Obstacle {
                x: follower.x + u * follower.h.cos(), y: follower.y + u * follower.h.sin(),
                vx: follower.vx, vy: follower.vy, z: None, r: follower.collision_radius(),
                kind: ObstacleKind::Car, car_key: Some(CarKey(other.encoded())), piece_key: None,
            }).collect();
            let brake = MotionIntent {
                heading: follower.h, target: [follower.x, follower.y], speed: 0., braking: true,
            };
            if i == 0 {
                // Both actors need one physical readback before the
                // controller takes ownership of their speed requests.
                let c = &traffic.agents()[0].vehicle().car;
                let requests = [
                    (actor, Some(driver::Intent::Traffic(MotionIntent {
                        heading: c.h, target: [c.x, c.y], speed: 0., braking: true,
                    }))),
                    (other, Some(driver::Intent::Traffic(brake))),
                ];
                step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
                continue;
            }
            let mut near = |_, _, buffer: &mut ObstacleBuffer| {
                for &o in &tram { buffer.push_rail(o, [f, s])?; }
                for &o in &rear { buffer.push(o)?; }
                if i < 240 {
                    // Cross from the kerb, not yet inside the rear rectangle.
                    buffer.push(Obstacle {
                        x: -3107.2, y: 2192.55, vx: 1.45, vy: 0., z: None, r: 0.32,
                        kind: ObstacleKind::Person, car_key: None, piece_key: None,
                    })?;
                }
                Ok(())
            };
            let mut source = ControllerInputs {
                near: &mut near, parked_cars: None, external_cars: &[], emergencies: &[],
                signals: SignalProvider::Street {
                    lights: None,
                    rail_queue: &mut |a, _| Ok(Some(Entry::occupied(0., &a.vehicle().car, world, 0, &tram))),
                    rail_aim: &|_, _, _, _| None,
                },
            };
            traffic.update_guarded_with_external(
                &graph, DT, &mut source, &mut || 0.578,
                &mut |a| a.vehicle().id() == actor, &mut |_| true,
            ).unwrap();
            let request = traffic.agents()[0].motion_intent();
            if i < 240 { assert!(request.speed >= 0., "walker at {i}"); }
            reversed |= request.speed < 0.;
            let requests = [
                (actor, Some(driver::Intent::Traffic(request))),
                (other, Some(driver::Intent::Traffic(brake))),
            ];
            step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
        }
        let c = &traffic.agents()[0].vehicle().car;
        let follower = &traffic.agents()[1].vehicle().car;
        let (sin, cos) = (c.h - angle).sin_cos();
        let d = c.dimensions();
        let gap = ((c.y - ty) * f - (c.x - tx) * s).abs()
            - 0.5 * (sin.abs() * d.length + cos.abs() * d.width) - 1.25;
        eprintln!("Jungmannova wet={wet}, gap {gap:.3}, y={:.3}, h={:.3}", c.y, c.h);
        assert!(reversed && gap > 0.2 && c.speed() < 0.08 && follower.speed() < 0.08);
        assert_eq!((c.damage, follower.damage), (0., 0.));
    }
}

#[test]
fn actual_pitterova_pickup_pulls_forward_away_from_a_braked_hatch() {
    use sop_core::{
        driving::Car,
        traffic::{MotionIntent, SpawnKind, SpawnOutcome, SpawnSampler, rail_crossing::Corridor},
        vehicle::{FourWheelClass, RoadConditions, profile},
    };
    let tracks: [&[[f64; 2]]; 3] = [
        &[[-203.09, 2606.44], [-133.97, 2623.26], [231.34, 2713.24]],
        &[[230.4, 2717.11], [-135.06, 2627.1], [-204.13, 2610.3]],
        &[[235.35, 2718.33], [-135.06, 2627.1], [-204.13, 2610.3]],
    ];
    for wet in [0., 1.] {
        let StreetDriver {mut scene, graph, _roads, mut traffic, world, actor, input} =
            street_driver(TileId(68, 62), "4761483230>384773256>0", "pickup", 0.18);
        let world = world.as_ref();
        let edge = graph.edges().iter().find(|e| e.raw().id == "9254639008>4761483230>0").unwrap();
        let sampler = SpawnSampler::new(
            &graph, vec![edge.clone()], SpawnKind::Explicit("hatch".into()),
        ).unwrap();
        let SpawnOutcome::Spawned(other) = traffic.spawn(
            &graph, &sampler, &mut || 0.4, &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("second driver") };
        // At the time of the call a loose hatchback was resting against
        // the pickup's rear bumper. Reversing would push it into traffic.
        for (id, x, y, h, damage) in [
            (actor, -130.46882438, 2620.34581985, 1.27419516, 2.),
            (other, -131.50113481, 2615.34364214, 0.88006497, 5.),
        ] {
            let c = &mut traffic.vehicle_mut(id).unwrap().car;
            (c.x, c.y, c.h, c.damage) = (x, y, h, damage);
            (c.vx, c.vy, c.w) = (0., 0., 0.);
        }
        let c = &traffic.agents()[0].vehicle().car;
        let rear = &traffic.agents()[1].vehicle().car;
        let van = Car::from_profile(profile(FourWheelClass::Smallvan, None).unwrap(),
            -135.01555, 2615.85185, 0.505227).unwrap();
        let mini = Car::from_profile(profile(FourWheelClass::Mini, None).unwrap(),
            -138.32, 2631.09, -1.40).unwrap();
        let lane = Corridor::new(c).crossing(tracks).unwrap().paved_exit(world).unwrap();
        let back = Corridor::backing(c).crossing(tracks).unwrap();
        assert!(lane.car(0., rear) && lane.leaving_follower(c, rear));
        assert!(back.car(0., &van) && !back.backs_away_from(c, rear));
        assert!(!lane.car(0., &van) && !lane.car(0., &mini));
        assert!(!lane.blocked(0., [-133.22, 2626.17], [0.; 2], [0.55; 2]));
        assert!(lane.blocked(0., [-128.8, 2626.17], [0.; 2], [0.55; 2]));
        let road = RoadConditions { wet, ..Default::default() };
        let mut stopped = 0;
        for i in 0..1800 {
            traffic.track_support(world).unwrap();
            let c = &traffic.agents()[0].vehicle().car;
            let rear = &traffic.agents()[1].vehicle().car;
            let [u, _] = lane.local(c.x, c.y);
            let brake = |v: &Car| MotionIntent {
                heading: v.h, target: [v.x, v.y], speed: 0., braking: true,
            };
            let request = if i < 60 {
                brake(c)
            } else if let Some(go) = lane.pedal(c.x, c.y, c.h) {
                assert!(lane.paved(world, u));
                assert!(!lane.car(u, rear) || lane.leaving_follower(c, rear), "frame {i} after {u:.2}");
                go
            } else {
                assert!(u >= lane.distance(), "off path at {i} after {u:.2} of {:.2}", lane.distance());
                stopped += 1;
                brake(c)
            };
            assert!(body_gap(c, rear) > -0.025);
            let requests = [
                (actor, Some(driver::Intent::Traffic(request))),
                (other, Some(driver::Intent::Traffic(brake(rear)))),
            ];
            step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
            if stopped >= 120 { break; }
        }
        let c = &traffic.agents()[0].vehicle().car;
        let rear = &traffic.agents()[1].vehicle().car;
        let gap = rail_gap(c, &tracks);
        eprintln!("Olšanská pickup wet={wet}, rail gap {gap:.3} m");
        assert!(stopped >= 120 && c.speed() < 0.08 && rear.speed() < 0.08);
        assert!(gap >= sop_core::traffic::rail_crossing::RAIL_MARGIN);
        assert_eq!((c.damage, rear.damage), (2., 5.));
    }
}

#[test]
fn actual_erbenova_seated_hatch_can_clear_both_tracks_after_a_cold_import() {
    use sop_core::{
        traffic::rail_crossing::{Corridor, RAIL_MARGIN},
        vehicle::RoadConditions,
    };
    let tracks: [&[[f64; 2]]; 2] = [
        &[[-5523.99, 1345.7], [-5434.81, 1364.1], [-5345.42, 1381.58]],
        &[[-5310.53, 1390.62], [-5430.61, 1368.03], [-5524.47, 1348.7]],
    ];
    let lead = (-5453.39047, 1360.26640, 0.20346914);
    for wet in [0., 1.] {
        let StreetDriver {
            mut scene,
            mut traffic,
            world,
            actor,
            input,
            ..
        } = street_driver(TileId(47, 57), "8481134121>31781518>0", "hatch", 0.48);
        let world = world.as_ref();
        let road = RoadConditions {
            wet,
            ..Default::default()
        };
        let v = traffic.vehicle_mut(actor).unwrap();
        v.support = Default::default();
        let c = &mut v.car;
        (c.x, c.y, c.h) = (-5444.499786, 1360.497220, 1.7875112);
        (c.vx, c.vy, c.w) = (-0.0006166, -0.0004997, 0.0092641);
        c.damage = 8.;
        assert!(c.external_motion.is_none());
        let mut lane = None;
        let mut stopped = 0;
        for i in 0..1800 {
            traffic.track_support(world).unwrap();
            let c = &traffic.agents()[0].vehicle().car;
            // Keep the normal loose-car brake until a supported readback
            // and the usual four seconds to react to the waiting tram.
            if i == 240 {
                let m = c.external_motion.unwrap();
                assert!(m.wheel_contact.iter().all(|&b| b) && m.up > 0.95);
                let exit = Corridor::new(c)
                    .crossing(tracks)
                    .unwrap()
                    .paved_exit(world)
                    .unwrap();
                // A pedestrian waiting on the far side must still prevent entry.
                assert!(exit.blocked(0., [-5445.80, 1364.52], [0.; 2], [0.55; 2]));
                lane = Some(exit);
            }
            let request = lane.and_then(|path| {
                let [along, _] = path.local(c.x, c.y);
                if let Some(pedal) = path.pedal(c.x, c.y, c.h) {
                    assert!(path.paved(world, along) && pedal.speed > 0.);
                    Some(driver::Intent::Traffic(pedal))
                } else {
                    assert!(along >= path.distance());
                    stopped += 1;
                    None
                }
            });
            assert!(gap_to_section(c, lead) > 0.25 && c.w.abs() < 0.12);
            step_pair(
                &mut scene,
                &mut traffic,
                world,
                &input,
                &[(actor, request)],
                road,
            );
            if stopped >= 120 {
                break;
            }
        }
        let c = &traffic.agents()[0].vehicle().car;
        let gap = rail_gap(c, &tracks);
        eprintln!(
            "Erbenova wet={wet}, rail gap {gap:.3}, speed {:.3}, damage {:.3}",
            c.speed(),
            c.damage
        );
        assert!(stopped >= 120 && c.speed() < 0.08 && gap >= RAIL_MARGIN);
        assert_eq!(c.damage, 8.);
    }
}

#[test]
fn actual_slanska_hatch_opens_the_rear_gap_before_the_queue_fills() {
    use sop_core::{
        driving::Car, traffic::{MotionIntent, SpawnKind, SpawnOutcome, SpawnSampler, rail_crossing::{Corridor, reposition::PullAside}},
        vehicle::RoadConditions,
    };
    let tracks: [&[[f64; 2]]; 2] = [
        &[[-11439.54, 678.80], [-11433.93, 676.75], [-11427.86, 674.09], [-11416.50, 667.71]],
        &[[-11414.75, 670.37], [-11425.57, 676.52], [-11434.66, 680.46], [-11439.41, 682.12]],
    ];
    for wet in [0., 1.] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(23, 54), "12791903118>26005239>0", "hatch", 0.18);
        let world = world.as_ref();
        let edge = graph.edges().iter().find(|e| e.raw().id == "10030939268>26005238>0").unwrap();
        let sampler = SpawnSampler::new(
            &graph, vec![edge.clone()], SpawnKind::Explicit("hatch".into()),
        ).unwrap();
        let SpawnOutcome::Spawned(other) = traffic.spawn(
            &graph, &sampler, &mut || 0.4, &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("second driver") };
        // Rear driver has caught the loose hatchback within the extra
        // buffer. There is still a full clear exit across both tracks.
        for (id, x, y, h, damage) in [
            (actor, -11428.81915, 673.49925, 0.76730, 2.),
            (other, -11432.15815, 671.05341, 0.26417, 0.),
        ] {
            let c = &mut traffic.vehicle_mut(id).unwrap().car;
            (c.x, c.y, c.h, c.damage) = (x, y, h, damage);
            (c.vx, c.vy, c.w) = (0., 0., 0.);
        }
        let c = &traffic.agents()[0].vehicle().car;
        let road = Corridor::new(c).crossing(tracks).unwrap();
        assert!(road.paved_exit(world).is_none());
        let turn = PullAside::across(c, tracks.into_iter(), world).expect("paved exit around kerb");
        let lane = turn.swept();
        let rear = &traffic.agents()[1].vehicle().car;
        assert!(lane.car(0., rear) && turn.leaving_follower(c, rear));
        let p = sop_core::vehicle::profile(rear.four_wheel().unwrap().class, None).unwrap();
        let mut arriving = Car::from_profile(p, rear.x, rear.y, rear.h).unwrap();
        arriving.vx = 0.5;
        assert!(!turn.leaving_follower(c, &arriving));
        arriving.vx = 0.;
        arriving.x += 0.3;
        assert!(!turn.leaving_follower(c, &arriving));
        let initial = body_gap(c, rear);
        assert!((0. ..0.04).contains(&initial), "rear {initial}");
        let road = RoadConditions { wet, ..Default::default() };
        let mut stopped = 0;
        for i in 0..1800 {
            traffic.track_support(world).unwrap();
            let c = &traffic.agents()[0].vehicle().car;
            let rear = &traffic.agents()[1].vehicle().car;
            let [u, _] = lane.local(c.x, c.y);
            let brake = |v: &Car| MotionIntent {
                heading: v.h, target: [v.x, v.y], speed: 0., braking: true,
            };
            let request = if i < 60 {
                brake(c)
            } else if let Some(go) = turn.pedal(c, world) {
                assert!(!lane.car(turn.cleared(c), rear) || turn.leaving_follower(c, rear), "blocked at {i} after {u:.2}");
                go
            } else {
                assert!(u >= lane.distance() - 0.15, "off path at {i} after {u:.2} of {:.2}",lane.distance());
                stopped += 1;
                brake(c)
            };
            assert!(body_gap(c, rear) > -0.025);
            let requests = [
                (actor, Some(driver::Intent::Traffic(request))),
                (other, Some(driver::Intent::Traffic(brake(rear)))),
            ];
            step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
            if stopped >= 120 { break; }
        }
        let c = &traffic.agents()[0].vehicle().car;
        let rear = &traffic.agents()[1].vehicle().car;
        let gap = rail_gap(c, &tracks);
        eprintln!("Slanska hatch wet={wet}, rail gap {gap:.3} m");
        assert!(stopped >= 120 && c.speed() < 0.08 && rear.speed() < 0.08);
        assert!(gap >= sop_core::traffic::rail_crossing::RAIL_MARGIN);
        assert_eq!((c.damage, rear.damage), (2., 0.));
    }
}

#[test]
fn actual_spojovaci_estate_meets_the_crossing_bus() {
    // The estate crosses both tracks on a left turn towards Učňovská.
    // Use line 109 for the observed bus movement from Českobrodská.
    // A later approach must let the estate finish, an earlier one goes first.
    for start in [5748., 5753., 5758., 5763., 5768., 5773.] {
        spojovaci_crossing(start, usize::MAX, 0.);
    }
    for wet in [0., 1.] {
        for takeover in [0, 20, 60, 110, 150, 195, 240, 280, 330] {
            spojovaci_crossing(5768., takeover, wet);
        }
    }
}

fn spojovaci_crossing(start: f64, takeover: usize, wet: f64) {
    use sop_core::traffic::{SpawnKind, SpawnSampler, SpawnOutcome};
    let BusApproach { mut scene, graph, _roads, mut traffic, world, bus } = bus_approach(
        TileId(78, 66), "109", "Nádraží Dolní Počernice", start, "318031956>8533550691>0",
    );
    let world = world.as_ref();
    _roads.record_shared_lanes(world);
    let entry = graph.edges().iter().find(|e| e.raw().id == "21262875>30727076>0").unwrap();
    let sampler = SpawnSampler::new(
        &graph, vec![entry.clone()], SpawnKind::Explicit("estate".into()),
    ).unwrap();
    let candidate = traffic.prepare_candidate(
        &graph, &sampler, &mut || 0.72, &mut |_, _, _| true,
    ).unwrap().unwrap();
    let SpawnOutcome::Spawned(actor) = traffic.admit(
        &graph, candidate, &mut |_| true, &mut || 0.21,
    ).unwrap() else { panic!("no estate") };
    assert_eq!(traffic.agents()[1].route().legs().iter().filter_map(|l| l.edge())
        .nth(3).unwrap().raw().id, "257822135>4548605903>0");
    let mut random = || 0.365;
    let mut min = f64::INFINITY;
    let input = actors::Inputs::default();
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let mut held = 0;
    for frame in 0..1500 {
        traffic.track_support(world).unwrap();
        if frame < takeover {
            let cars = pair_obstacles(&traffic);
            update_with_queue(&mut traffic, &graph, world, &mut random, &cars, &[], false);
        } else {
            let requests = [0, 1].map(|i| {
                let a = &traffic.agents()[i];
                (a.vehicle().id(), Some(driver::Intent::Traffic(a.motion_intent())))
            });
            step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
            update_pair(&mut traffic, &graph, world, &mut random);
        }
        let a = traffic.agents();
        assert_eq!(a[1].vehicle().id(), actor);
        let c = &a[1].vehicle().car;
        let b = &a[0].vehicle().car;
        assert_eq!(a[0].vehicle().id(), bus);
        min = min.min(body_gap(c, b));
        if b.speed() < 0.3 { held += 1; }
        assert_eq!((b.damage, c.damage), (0., 0.));
        assert!(min > 1., "Spojovací {start} handoff {takeover} wet {wet} step {frame} gap {min:.3}");
        if c.x > 2350. && b.y > 3600. {
            if takeover == usize::MAX {
                if start == 5768. { assert!(held > 60 && c.x > 2390.); }
                if start == 5773. { assert!(held == 0 && b.y > 3635.); }
            }
            eprintln!("Spojovací {start} handoff {takeover} wet {wet} gap {min:.3} held {held}");
            return;
        }
    }
    panic!("Spojovací {start} handoff {takeover} wet {wet} did not clear");
}

#[test]
fn actual_spojovaci_estate_backs_clear_of_the_side_of_a_stopped_bus() {
    use sop_core::{
        driving::Car, traffic::{MotionIntent, SpawnKind, SpawnOutcome, SpawnSampler, rail_crossing::Corridor},
        vehicle::{FourWheelClass, RoadConditions, profile},
    };
    let tracks: [&[[f64; 2]]; 2] = [
        &[[2289.88, 3583.89], [2329.35, 3580.31], [2342.58, 3578.74], [2361.32, 3575.53]],
        &[[2350.26, 3580.67], [2338.77, 3582.4], [2331.63, 3583.21], [2025.42, 3610.21]],
    ];
    for wet in [0., 1.] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(78, 66), "21262875>30727076>0", "estate", 0.365);
        let world = world.as_ref();
        let edge = graph.edges().iter().find(|e| e.raw().id == "257822135>4548605903>0").unwrap();
        // Reserve a second traffic identity. A service bus has no
        // ordinary spawn profile. Install its actual body before R2
        // prepares either actor, without scheduling a new bus route.
        let sampler = SpawnSampler::new(
            &graph, vec![edge.clone()], SpawnKind::Explicit("sedan".into()),
        ).unwrap();
        let SpawnOutcome::Spawned(other) = traffic.spawn(
            &graph, &sampler, &mut || 0.37, &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("second driver") };
        let mut bus = Car::from_profile(
            profile(FourWheelClass::Bus, None).unwrap(), 2335.91918979, 3589.62747944, 2.35721145179,
        ).unwrap();
        bus.damage = 1.;
        traffic.vehicle_mut(other).unwrap().car = bus;
        let c = &mut traffic.vehicle_mut(actor).unwrap().car;
        (c.x, c.y, c.h, c.damage) = (2334.68789377, 3585.51111011, 1.26805395142, 2.);
        (c.vx, c.vy, c.w) = (0., 0., 0.);
        let lane = Corridor::backing(c).crossing(tracks).unwrap().paved_exit(world).unwrap();
        assert!((10.3..10.6).contains(&lane.distance()));
        let road = RoadConditions { wet, ..Default::default() };
        let mut stopped = 0;
        for i in 0..1800 {
            traffic.track_support(world).unwrap();
            let c = &traffic.agents()[0].vehicle().car;
            let bus = &traffic.agents()[1].vehicle().car;
            let [u, _] = lane.local(c.x, c.y);
            let brake = |v: &Car| MotionIntent {
                heading: v.h, target: [v.x, v.y], speed: 0., braking: true,
            };
            let request = if i < 120 {
                brake(c)
            } else if let Some(rev) = lane.pedal(c.x, c.y, c.h) {
                assert!(lane.paved(world, u));
                assert!(!lane.car(u, bus) || lane.backs_away_from(c, bus), "blocked at {i} after {u:.2}");
                rev
            } else {
                assert!(u >= lane.distance(), "off path at {i} after {u:.2}");
                stopped += 1;
                brake(c)
            };
            let requests = [
                (actor, Some(driver::Intent::Traffic(request))),
                (other, Some(driver::Intent::Traffic(brake(bus)))),
            ];
            step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
            if stopped >= 120 { break; }
        }
        let c = &traffic.agents()[0].vehicle().car;
        let bus = &traffic.agents()[1].vehicle().car;
        assert!(stopped >= 120 && c.speed() < 0.08 && bus.speed() < 0.08);
        // The car is facing the tracks after reversing. A forward
        // crossing query would therefore still find them ahead. Test
        // the actual resting rectangle against both tracks instead.
        let gap = rail_gap(c, &tracks);
        eprintln!("Spojovaci estate wet={wet}, rail gap {gap:.3} m");
        assert!(gap >= sop_core::traffic::rail_crossing::RAIL_MARGIN + 0.025);
        assert_eq!((c.damage, bus.damage), (2., 1.));
    }
}

// Sample the measured rectangle at most 2.5 cm from the closest
// point on each rail segment.
fn rail_gap(c: &sop_core::driving::Car, tracks: &[&[[f64; 2]]]) -> f64 {
    use sop_core::traffic::rail_crossing::Corridor;
    let body = Corridor::new(c);
    let dims = c.dimensions();
    let mut gap = f64::INFINITY;
    for rail in tracks {
        for pair in rail.windows(2) {
            let [x, y] = pair[0];
            let (dx, dy) = (pair[1][0] - x, pair[1][1] - y);
            let n = (dx.hypot(dy) * 20.).ceil() as i32;
            for i in 0..=n {
                let t = f64::from(i) / f64::from(n);
                let [u, v] = body.local(x + t * dx, y + t * dy);
                let du = (u.abs() - dims.length * 0.5).max(0.);
                let dv = (v.abs() - dims.width * 0.5).max(0.);
                gap = gap.min(du.hypot(dv));
            }
        }
    }
    gap
}

#[test]
fn actual_jungmannova_roaming_cars_choose_a_turn_their_steering_can_make() {
    use sop_core::driving::VehicleKind::FourWheel;
    use sop_core::traffic::SpawnKind;
    use sop_core::vehicle::FourWheelClass::{Pickup, Sedan, Van};
    // Same approach, station and route draw. The sedan can turn left into
    // Vodičkova. The pickup and van used to stall with their tail on the rails.
    let south = TileId(56, 60);
    let left = "9062547291>415004424>0";
    let right = "9062547291>25656668>0";
    for wet in [0., 1.] {
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        for (draw, kind, exit) in [(0.703, Pickup, right), (0.624, Van, right), (0.27, Sedan, left)] {
            for handoff in [0, 85, 102, 115, 145] {
                let mut draws = [0.35, draw, 0.2, 0.01].into_iter();
                let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
                    spawn_with_neighbours(
                        TileId(56, 61), &[south], "290034580>9062547291>0", SpawnKind::Ordinary,
                        &mut || draws.next().unwrap_or(0.01), true,
                    );
                let next = install_neighbour(&mut scene, south);
                let world = &RoadTiles([world.as_ref(), next.as_ref()]);
                _roads.record_shared_lanes(world);
                let a = &traffic.agents()[0];
                assert_eq!(a.vehicle().car.kind(), FourWheel(kind));
                assert_eq!(a.route().legs()[2].edge().unwrap().raw().id, exit);
                let mut passed = false;
                for frame in 0..750 {
                    traffic.track_support(world).unwrap();
                    let physical = (frame >= handoff).then_some(actor);
                    if physical.is_some() {
                        let intent = traffic.agents()[0].motion_intent();
                        step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
                        drain(&mut scene);
                    }
                    update_beside_tram(&mut traffic, &graph, physical, world, &mut || 0.65, None);
                    let c = &traffic.agents()[0].vehicle().car;
                    assert_eq!(c.damage, 0., "{kind:?} handoff={handoff} wet={wet}");
                    let beyond = if exit == left { c.x > -3085. } else { c.y < 2172. };
                    if physical.is_some() && beyond && c.speed() > 2. {
                        passed = true;
                        break;
                    }
                }
                assert!(passed, "{kind:?} handoff={handoff} wet={wet}");
            }
        }
    }
}

#[test]
fn actual_spojovaci_leader_clears_the_rails_before_the_follower_turns() {
    use sop_core::traffic::SpawnKind;
    // The estate keeps to Českobrodská. The sedan behind it can
    // either follow or take Spojovací. Both have already entered the
    // crossing when the reservation for the sedan reaches the bend.
    let street = "318031956>8533550691>0";
    let through = "257822135>30727076>0";
    let turn = "257822135>5644343837>0";
    let data = ready(bus_files().read("signals.json")).unwrap();
    for wet in [0., 1.] {
        for (start, gap, handoff) in [(0.92, 0.23, 0), (0.8, 0.25, 120),
            (0.92, 0.23, 225), (0.92, 0.23, 350)] {
            for (draw, exit) in [(0.01, through), (0.48, turn)] {
                let mut draws = [0.35, start].into_iter();
                let mut pair = spawn_on_street(
                    TileId(78, 66), street, SpawnKind::Explicit("estate".into()),
                    &mut || draws.next().unwrap_or(0.01), true,
                );
                let tile = pair.world.clone();
                let signals = sop_world::signals::Source::decode(
                    pair.scene.map.clone(), &data, pair.graph.budget(),
                ).unwrap();
                pair.add_driver("sedan", street, start - gap, draw);
                for (a, id) in pair.traffic.agents().iter().zip([through, exit]) {
                    let road = a.route().legs().iter().filter_map(|l| l.edge()).nth(3).unwrap();
                    assert_eq!(road.raw().id, id);
                }
                let mut cleared = false;
                for frame in 0..1420 {
                    let lights = (signals.catalogue(), 288294. + frame as f64 * DT);
                    let [a, b] = pair.drive_pair(tile.as_ref(), wet, frame >= handoff, Some(lights));
                    assert_eq!((a.damage, b.damage), (0., 0.));
                    assert!(body_gap(a, b) > 0.3);
                    if a.x < 2330. && (if exit == turn { b.y > 3598. } else { b.x < 2330. }) {
                        cleared = true;
                        break;
                    }
                }
                assert!(cleared, "Spojovací {exit} wet={wet} handoff={handoff}");
            }
        }
    }
}

#[test]
fn actual_ujezd_queue_takes_the_right_track_across_the_straight_junction() {
    // At both recorded stops on Újezd the left rail belongs to
    // the oncoming tram. The lane graph runs between the tracks.
    let track = sop_core::network::Polyline::new(vec![
        [-4355.03, 2241.63], [-4364.32, 2322.43], [-4366.8, 2351.01],
        [-4368.75, 2370.], [-4368.48, 2376.14],
    ]).unwrap();
    let edge = "2100509959>1550175803>0";
    for wet in [0., 1.] {
        for front in [8789.357, 8792.276] {
            let tram = TestTram::along(&track, front - 8709.28881, 0., Some(12.66));
            for handoff in [0, 60, 130, 200] {
                let mut queue = street_driver(TileId(51, 61), edge, "estate", 0.9);
                queue.add_driver("sedan", edge, 0.46, 0.5);
                queue.add_driver("sedan", edge, 0.02, 0.5);
                let world = queue.world.clone();
                let mut cleared = false;
                for frame in 0..1170 {
                    let cars = queue.drive_queue::<3>(
                        world.as_ref(), wet, frame >= handoff, None, Some(&tram),
                    );
                    for car in cars {
                        for section in tram.sections {
                            assert!(gap_to_section(car, section) > 0.25, "{front} {wet} {handoff}");
                        }
                        assert_eq!(car.damage, 0.);
                    }
                    assert!(cars.windows(2).all(|p| body_gap(p[0], p[1]) > 0.25));
                    if cars[2].y < 2315. {
                        cleared = true;
                        break;
                    }
                }
                assert!(cleared, "tram at {front}, wet {wet}, takeover {handoff}");
            }
        }
    }
}

fn post_clearance(c: &sop_core::driving::Car, [x, y]: [f64; 2], radius: f64) -> f64 {
    let (s, f) = c.h.sin_cos();
    let d = c.dimensions();
    let (dx, dy) = (x - c.x, y - c.y);
    let along = (dx * f + dy * s).abs() - d.length * 0.5;
    let side = (dy * f - dx * s).abs() - d.width * 0.5;
    along.max(0.).hypot(side.max(0.)) - radius
}

#[test]
fn actual_ucnovska_small_cars_can_finish_the_sharp_turn_on_wet_pavement() {
    use sop_core::driving::VehicleKind::FourWheel;
    use sop_core::traffic::SpawnKind;
    use sop_core::vehicle::FourWheelClass::{Hatch, Mini};
    // From Českobrodská the turn into Učňovská is about 115°.
    // Switch to the tyre model by position, since a slower approach
    // moves the same part of the bend to a much later step.
    for wet in [0., 1.] {
        for (draw, kind) in [(0.1, Hatch), (0.75, Mini)] {
            for y in [0., 3584.74, 3585.32, 3585.88, 3586.56, 3588.7] {
                let mut draws = [0.35, draw, 0.92].into_iter();
                let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
                    spawn_on_street(
                        TileId(78, 66), "318031956>8533550691>0", SpawnKind::Ordinary,
                        &mut || draws.next().unwrap_or(0.98), true,
                    );
                let a = &traffic.agents()[0];
                assert_eq!(a.vehicle().car.kind(), FourWheel(kind));
                let turn = a.route().legs().iter().filter_map(|l| l.edge()).nth(3).unwrap();
                assert_eq!(turn.raw().id, "257822135>4548605903>0");
                let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
                let world = world.as_ref();
                let mut physical = false;
                let mut through = false;
                for _ in 0..960 {
                    traffic.track_support(world).unwrap();
                    physical |= traffic.agents()[0].vehicle().car.y >= y;
                    if physical {
                        let intent = traffic.agents()[0].motion_intent();
                        step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
                        drain(&mut scene);
                    }
                    update_beside_tram(
                        &mut traffic, &graph, physical.then_some(actor), world, &mut || 0.65, None,
                    );
                    let c = &traffic.agents()[0].vehicle().car;
                    assert_eq!(c.damage, 0., "wet={wet} {kind:?} y={y}");
                    if c.x > 2358. && c.y > 3592. && c.speed() > 2. {
                        through = true;
                        break;
                    }
                }
                assert!(physical && through, "wet={wet} {kind:?} y={y}");
            }
        }
    }
}

fn install_street_posts(
    scene: &mut Scene, id: TileId, tile: sop_world::tile_job::PreparedTile, ordinal: u32,
    lamp: Option<(u32, [f64; 2])>,
) -> (Arc<sop_world::native_wire_poles::Pole>, Option<Arc<crate::native_lamp_post_source::Lamp>>) {
    use sop_world::{
        native_wire_poles::{LiveSource, Pole},
        native_wires::{Coverage, Error},
        streaming::{Budget, Cache, Demand},
    };
    let mut cache = Cache::new(Budget {
        cpu_bytes: 768 * 1024 * 1024,
        ..Default::default()
    }).unwrap();
    let scope = cache.reserve_temporary_cpu(R2_SHAPE_BYTES + R2_OWNER_RECORD_BYTES).unwrap();
    cache.reconcile([Demand {
        tile: id, cpu_required: false, gpu_requested: true, priority: 0, required: true,
    }]).unwrap();
    let ticket = cache.requests().into_iter().next().unwrap();
    assert_eq!(ticket, Ticket { tile: id, generation: 1 });
    let bytes = tile.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((tile, bytes))));
    let tile = cache.resident(id).unwrap().payload.as_ref().unwrap();
    let world = &tile.world;
    // The span can end on a different tile. Lend its real ground to
    // the same wire recipe the game uses for an already resident tile.
    let files = bus_files();
    let index = scene.map.clone();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let bytes = ready(TileBytes::fetch(&files, &index, id)).unwrap()
        .with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49);
    let home = Coverage::from_prepared(ticket, tile).unwrap();
    let mut donors = Vec::new();
    let receipt = loop {
        match bytes.prepare_wires_for_existing_world(
            index.clone(), Some(context.clone()), &home, &donors, || false,
        ) {
            Ok(r) => break r,
            Err(Error::UnreadyCoverage([x, y])) => {
                let neighbor = index.local_tile_ids(id).find(|&n| {
                    index.tile_bounds(n).is_some_and(|[l, b, r, t]| {
                        (l..r).contains(&x) && (b..t).contains(&y)
                    })
                }).unwrap();
                assert!(neighbor != id && donors.iter().all(|d| d.provenance().ticket.tile != neighbor));
                let support = ready(TileBytes::fetch(&files, &index, neighbor)).unwrap()
                    .with_source_ground()
                    .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                    .build(index.clone()).unwrap();
                donors.push(Coverage::from_prepared(
                    Ticket { tile: neighbor, generation: 1 }, &support,
                ).unwrap());
            }
            Err(e) => panic!("map wires: {e:?}"),
        }
    };
    let pole = Pole::prepare(ticket, world, &receipt, ordinal).unwrap();
    let _charge = cache.reserve_temporary_cpu(pole.retained_bytes()).unwrap();
    let scratch = cache.reserve_temporary_cpu(Scene::wire_pole_construction_bytes()).unwrap();
    scene.prepare_wire_poles(
        1, &[LiveSource { ticket, world, receipt: &receipt }], std::slice::from_ref(&pole), None,
        wire_poles::Work::prepare(&cache, &scope, &scratch).unwrap(),
    ).unwrap().publish();
    let lamp = lamp.map(|(id, facing)| {
        use crate::native_lamp_post_source::{Lamp, Owner, Style};
        let data = sop_world::street_lamps::Source::decode(
            &index, &ready(files.read("lamps.bin.gz")).unwrap(),
            &sop_core::network::GraphBudget::new(Default::default()),
        ).unwrap();
        let row = *data.rows().iter().find(|row| row.id == id).unwrap();
        assert_eq!(row.kind, 0);
        let [x, y] = row.point;
        let models = Arc::new(sop_world::models::street_lamps::Prepared::prepare().unwrap());
        let owner = Owner { ticket, world, digest: tile.source_digest };
        let style = Style {
            model: 0, ground: world.lamp_terrain(x, y).unwrap(),
            angle: (facing[1] - y).atan2(facing[0] - x),
        };
        let lamp = Lamp::survey(&data, row, owner, &models, style).unwrap();
        let _charge = cache.reserve_temporary_cpu(lamp.retained_bytes()).unwrap();
        let scratch = cache.reserve_temporary_cpu(Scene::lamp_post_construction_bytes()).unwrap();
        scene.prepare_lamp_posts(
            1, &[lamp_posts::LiveSource { ticket, world, descriptor: &lamp }],
            std::slice::from_ref(&lamp), None,
            lamp_posts::Work::prepare(&cache, &scope, &scratch).unwrap(),
        ).unwrap().publish();
        lamp
    });
    (pole, lamp)
}

#[test]
fn actual_narodni_join_avoids_the_traction_pole_at_the_theatre() {
    for wet in [0., 1.] {
        for (kind, start, handoff) in [
            ("smallvan", 0.01, 0), ("smallvan", 0.2, 15), ("smallvan", 0.2, 50),
            ("smallvan", 0.6, 0), ("smallvan", 0.99, 0), ("smallvan", 0.2, 100),
            ("sedan", 0.2, 0), ("sedan", 0.95, 55),
        ] {
            narodni_post_pass(kind, start, handoff, wet);
        }
    }
}

fn narodni_post_pass(kind: &str, start: f64, handoff: usize, wet: f64) {
    use sop_core::traffic::SpawnKind;
    let id = TileId(54, 61);
    let mut draws = [0.35, start, 0.01].into_iter();
    let (driver, tile) = spawn_with_tile(
        id, &[], "8810430>1014525982>0", SpawnKind::Explicit(kind.into()),
        &mut || draws.next().unwrap_or(0.5), true,
    );
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } = driver;
    let world = world.as_ref();
    let (pole, _) = install_street_posts(&mut scene, id, tile, 15, None);
    let [x, y, _] = pole.point();
    assert!((x + 3747.807).hypot(y - 2414.344) < 0.01);
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let route = traffic.agents()[0].route();
    assert_eq!(route.legs()[2].edge().unwrap().raw().id, "1014525982>1265637966>0");
    for frame in 0..600 {
        traffic.track_support(world).unwrap();
        let physical = (frame >= handoff).then_some(actor);
        if physical.is_some() {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            assert_eq!(scene.take_wire_pole_knocks(1).unwrap().records().count(), 0);
            drain(&mut scene);
        }
        update_beside_tram(&mut traffic, &graph, physical, world, &mut || 0.5, None);
        // Before the handoff the vehicle still has to fit past the
        // pole. Otherwise it can pass through it without a contact.
        let c = &traffic.agents()[0].vehicle().car;
        let (s, f) = c.h.sin_cos();
        let d = c.dimensions();
        let (dx, dy) = (x - c.x, y - c.y);
        let along = (dx * f + dy * s).abs() - d.length * 0.5;
        let side = (dy * f - dx * s).abs() - d.width * 0.5;
        let gap = along.max(0.).hypot(side.max(0.)) - 0.18;
        assert!(gap > 0.3 && c.damage == 0.,
            "{kind} start={start} wet={wet} handoff={handoff} frame={frame} gap={gap}");
        if c.x > -3736. && physical.is_some() && c.speed() > 2. { return; }
    }
    panic!("blocked by traction pole, {kind} start={start} wet={wet} handoff={handoff}");
}

#[test]
fn actual_bertramka_sedan_stays_on_the_deck_above_the_tram() {
    // The old outer wheel track missed the slab at the handoff.
    // The control case moves the same tram up onto the road.
    for wet in [0., 1.] {
        for handoff in [0, 80, 145, 172, 221] {
            bertramka_crossing(handoff, wet, false);
        }
        for handoff in [0, 80] {
            bertramka_crossing(handoff, wet, true);
        }
    }
}

fn bertramka_crossing(handoff: usize, wet: f64, same_level: bool) {
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        street_driver(TileId(49, 57), "29901182>653434564>0", "sedan", 0.19);
    let world = world.as_ref();
    let mut tram = TestTram::pose([
        (-4846.36, 1382.04, -0.46688), (-4837.03, 1377.33, -0.46688),
        (-4827.59, 1372.87, -0.40168),
    ], 0.);
    for section in &mut tram.circles {
        section.z = Some(if same_level { 26.77 } else { 19.4 });
    }
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    for frame in 0..600 {
        traffic.track_support(world).unwrap();
        let physical = (frame >= handoff).then_some(actor);
        if physical.is_some() {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        update_beside_tram(&mut traffic, &graph, physical, world, &mut || 0.45, Some(&tram));
        let v = traffic.agents()[0].vehicle();
        let c = &v.car;
        let z = matrix(v, world)[3][1];
        assert!(z > 25.9 && c.damage == 0., "frame={frame} handoff={handoff} wet={wet} z={z}");
        if same_level {
            assert!(c.y > 1378.);
            if frame == 599 {
                assert!(c.y < 1383. && c.speed() < 0.1);
                return;
            }
        } else if c.y < 1357. {
            assert!(physical.is_some() && c.speed() > 5.);
            return;
        }
    }
    panic!("failed to pass above tram, handoff={handoff} wet={wet}");
}

#[test]
fn actual_hartigova_suv_leaves_the_tracks_clear_behind_a_standing_queue() {
    // The recorded queue, one closer to the corner, and an open exit
    // with room for this SUV behind the same stationary car.
    for wet in [0., 1.] {
        for handoff in [0, 150, 240, 290, 345, 390, 425, 460] {
            hartigova_queue(handoff, wet, 0.);
            if handoff == 0 || handoff == 345 {
                hartigova_queue(handoff, wet, 3.);
                hartigova_queue(handoff, wet, -8.);
            }
        }
    }
}

fn hartigova_queue(handoff: usize, wet: f64, setback: f64) {
    use sop_core::traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind, SpawnKind};
    let mut draws = [0.35, 0.39, 0.3].into_iter();
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        spawn_with_neighbours(TileId(71, 66), &[TileId(72, 66)], "11570619131>21673418>0",
            SpawnKind::Explicit("suv".into()), &mut || draws.next().unwrap_or(0.96), true);
    let world = world.as_ref();
    let route = traffic.agents()[0].route();
    assert_eq!(route.legs()[2].edge().unwrap().raw().id, "21673418>25973398>0");
    assert_eq!(route.legs()[4].edge().unwrap().raw().id, "25973398>29527233>0");

    // Westbound Mini behind a taxi stopped by a fallen sign. The SUV
    // turns left from Na Vápence. Its heading is still nearly transverse
    // to the queue when its route preview reaches the Mini's rear.
    let key = CarKey((7 << 32) + 14);
    let h = -2.88158_f64;
    let (s, f) = h.sin_cos();
    let queue = [ExternalCar { key, mode: CarMode::Traffic, h, length: 3.6,
        working: false, bin_round: false }];
    let circles = [-0.955, 0., 0.955].map(|d| Obstacle {
        x: 671.2594 + (d - setback) * f, y: 3560.0965 + (d - setback) * s,
        z: Some(79.15), vx: 0., vy: 0., r: 0.845,
        kind: ObstacleKind::Car, car_key: Some(key), piece_key: None,
    });
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let mut held = 0;
    let mut queue_gap = f64::INFINITY;
    let mut rail_gap = f64::INFINITY;
    for frame in 0..2000 {
        traffic.track_support(world).unwrap();
        let physical = frame >= handoff;
        if physical {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        let stopped = frame < 1100;
        update_with_queue(&mut traffic, &graph, world, &mut || 0.96,
            if stopped { &circles } else { &[] }, &queue, physical);
        let c = &traffic.agents()[0].vehicle().car;
        assert_eq!(c.damage, 0.);
        if stopped {
            let dim = c.dimensions();
            let (s, f) = c.h.sin_cos();
            for p in &circles {
                let (dx, dy) = (p.x - c.x, p.y - c.y);
                let u = (dx * f + dy * s).abs() - dim.length * 0.5;
                let v = (dy * f - dx * s).abs() - dim.width * 0.5;
                queue_gap = queue_gap.min(u.max(0.).hypot(v.max(0.)) - p.r);
            }
            if frame >= 950 {
                held += usize::from(c.speed() < 0.3);
                // Sweep a 15T section past the waiting SUV on both
                // service tracks using the actual bogie positions.
                for part in [
                    (675.70088, 3552.42692, 0.19983),
                    (677.66019, 3552.82375, 0.18266),
                    (679.62249, 3553.20586, 0.16978),
                    (681.59373, 3553.54378, 0.16978),
                    (683.56498, 3553.88171, 0.16978),
                    (681.49853, 3557.1319, -2.976),
                    (679.52853, 3556.7882, -2.97192),
                    (677.56348, 3556.41818, -2.96019),
                    (675.59844, 3556.04816, -2.94846),
                    (673.63339, 3555.67815, -2.93673),
                ] {
                    rail_gap = rail_gap.min(gap_to_section(c, part));
                }
            }
            if frame == 1099 {
                assert_eq!(held, 150, "handoff={handoff} wet={wet} setback={setback}");
                assert!(rail_gap > 1., "fouled the running line by the depot, gap={rail_gap}");
                assert!(queue_gap > 1., "crowded the back of the Mini, gap={queue_gap}");
                if setback >= 0. {
                    assert!(c.y < 3547., "entered with a blocked exit at {},{}", c.x, c.y);
                } else {
                    assert!(c.x < 671., "passed up a clear exit at {},{}", c.x, c.y);
                }
            }
        } else if c.x < 662. {
            assert!(c.speed() > 2.);
            return;
        }
    }
    let c = &traffic.agents()[0].vehicle().car;
    panic!("still blocked at {},{} handoff={handoff} wet={wet}", c.x, c.y);
}

#[test]
fn actual_hartigova_truck_avoids_a_tight_turn_at_the_end_of_the_median() {
    use sop_core::traffic::SpawnKind;
    // The short two-way link across the median has only a tight
    // left at its far end. The other edge is its own reverse.
    let along = "370685556>25917176>0";
    let across = "267019191>25917176>0";
    let through = "25917176>24969860>0";
    let median = "25917176>25917342>0";
    for wet in [0., 1.] {
        // From Na Jarově both turns are narrow. A direct right needs
        // less extra width than crossing the median and then turning left.
        for (entry, handoff) in [
            (along, 0), (along, 390), (along, 580), (along, 630),
            (across, 0), (across, 100), (across, 260),
        ] {
            let mut draws = [0.35, 0.6, 0.84].into_iter();
            let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
                spawn_on_street(TileId(76, 66), entry, SpawnKind::Explicit("garbage".into()),
                    &mut || draws.next().unwrap_or(0.84), true);
            let world = world.as_ref();
            let _round = traffic.configure_refuse(actor).unwrap();
            let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
            let mut passed = false;
            for frame in 0..1100 {
                traffic.track_support(world).unwrap();
                let physical = (frame >= handoff).then_some(actor);
                if physical.is_some() {
                    let intent = traffic.agents()[0].motion_intent();
                    step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
                    drain(&mut scene);
                }
                update_beside_tram(&mut traffic, &graph, physical, world, &mut || 0.84, None);
                let a = &traffic.agents()[0];
                assert_ne!(a.route().head().raw().id, median);
                let c = &a.vehicle().car;
                assert_eq!(c.damage, 0.);
                passed |= a.route().head().raw().id == through;
                if c.x > 1770. && physical.is_some() {
                    break;
                }
            }
            let c = &traffic.agents()[0].vehicle().car;
            assert!(passed && c.x > 1770. && c.speed() > 2., "{entry} handoff={handoff} wet={wet}");
        }
    }
}

#[test]
fn actual_olsanske_bus_passes_the_person_waiting_on_the_island() {
    for wet in [0., 1.] {
        for takeover in [0., 2547., 2550., 2555., 2557., 2560., 2562.] {
            olsanske_island(takeover, wet);
        }
    }
}

fn olsanske_island(takeover: f64, wet: f64) {
    use sop_core::traffic::{Obstacle, ObstacleKind};
    let person = [-467.35730316460933, 2570.683680722578];
    let BusApproach { mut scene, graph, _roads, mut traffic, world, bus } = bus_on_lane(
        TileId(67, 62), "136", "Horčičkova", |graph, line| {
            let edge = graph.get("307184496>29527227>0").unwrap().clone();
            sop_core::buses::Start { line, edge, station: 6.4, along: 11519. }
        },
    );
    let world = world.as_ref();
    assert_eq!(world.road_at(person[0], person[1]), Some(false));
    let c = &mut traffic.vehicle_mut(bus).unwrap().car;
    (c.vx, c.vy) = (8. * c.h.cos(), 8. * c.h.sin());
    let input = actors::Inputs::default();
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut physical = false;
    let mut closest = f64::INFINITY;
    for _ in 0..1100 {
        traffic.track_support(world).unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        physical |= c.y >= takeover;
        let (s, f) = c.h.sin_cos();
        let (dx, dy) = (person[0] - c.x, person[1] - c.y);
        let d = c.dimensions();
        let along = (dx * f + dy * s).abs() - d.length * 0.5;
        let side = (dy * f - dx * s).abs() - d.width * 0.5;
        let gap = along.max(0.).hypot(side.max(0.)) - 0.4;
        closest = closest.min(gap);
        assert_eq!(c.damage, 0.);
        if c.y > 2580. {
            eprintln!("Olšanské island wet={wet} takeover={takeover} gap={closest:.3}");
            assert!(physical && closest > 0.85);
            assert_eq!(a.route().head().raw().id, "29403188>1483392071>0");
            return;
        }
        if physical {
            let intent = a.motion_intent();
            step_driver_on(&mut scene, &mut traffic, bus, world, &input, intent, road);
            drain(&mut scene);
        }
        let mut near = |_, _, buffer: &mut ObstacleBuffer| {
            buffer.push(Obstacle {
                x: person[0], y: person[1], z: Some(62.36399), vx: 0., vy: 0., r: 0.4,
                kind: ObstacleKind::Person, car_key: None, piece_key: None,
            })
        };
        let mut source = ControllerInputs {
            near: &mut near, parked_cars: None, external_cars: &[],
            emergencies: &[], signals: SignalProvider::Street {
                lights: None, rail_queue: &mut |_, _| Ok(None),
                rail_aim: &|a, at, tangent, right| {
                    sop_core::traffic::rail_crossing::queue_line(a, at, tangent, right, world)
                },
            },
        };
        traffic.update_guarded_with_external(
            &graph, DT, &mut source, &mut || 0.5, &mut |_| true,
            &mut |a| physical && a.vehicle().id() == bus,
        ).unwrap();
    }
    panic!("bus stopped for a person on the island, takeover={takeover} wet={wet}");
}

#[test]
fn actual_vodickova_patrol_stays_out_of_the_turnaround_on_the_tracks() {
    use sop_core::traffic::{SpawnKind, SpawnOutcome, SpawnSampler};
    let StreetDriver { graph, _roads, world, mut traffic, .. } = street_driver(
        TileId(57, 61), "4747985386>25655303>0", "hatch", 0.15,
    );
    let edge = |id: &str| graph.edges().iter().find(|e| e.raw().id == id).unwrap();
    let last = edge("25655303>4747985386>0");
    let approach = edge("25655304>25655303>0");
    let patrol = |e: &Arc<sop_core::network::DriveEdge>| {
        SpawnSampler::new(&graph, vec![e.clone()], SpawnKind::Explicit("police".into())).unwrap()
    };
    let end = patrol(last);
    let at_end = || traffic.prepare_candidate(
        &graph, &end, &mut || 0.48, &mut |_, _, _| true,
    ).unwrap().is_some();
    // Before the rail data arrives this is an ordinary dead end.
    assert!(at_end());
    _roads.record_shared_lanes(world.as_ref());
    let accepts = at_end();
    let fork = patrol(approach);
    let mut draws = [0.35, 0.45, 0.01].into_iter();
    let candidate = traffic.prepare_candidate(
        &graph, &fork, &mut || draws.next().unwrap_or(0.5), &mut |_, _, _| true,
    ).unwrap().unwrap();
    let SpawnOutcome::Spawned(_) = traffic.admit_police(
        &graph, candidate, &mut || true, &mut || 0.5,
    ).unwrap() else { panic!("patrol admission") };
    let assigned = traffic.agents().last().unwrap().route().legs().iter()
        .filter_map(|l| l.edge()).nth(1).unwrap();
    assert!(!accepts);
    assert_eq!(assigned.raw().id, "25655303>305304117>0");
}

#[test]
fn actual_olsanska_hatch_clears_the_relocated_sign() {
    for wet in [0., 1.] {
        for handoff in [0, 290, 315, 345, 390, 435, 460] {
            olsanska_sign_pass(handoff, wet);
        }
    }
}

fn olsanska_sign_pass(handoff: usize, wet: f64) {
    use sop_core::traffic::SpawnKind;
    let south = TileId(69, 62);
    let mut draws = [0.35, 0.66, 0.5].into_iter();
    let mut driver = spawn_with_neighbours(
        TileId(69, 63), &[south], "1134588980>25972980>0",
        SpawnKind::Explicit("hatch".into()), &mut || draws.next().unwrap_or(0.5), false,
    );
    let tile = driver.world.clone();
    let south = install_neighbour(&mut driver.scene, south);
    let world = &RoadTiles([&tile, &south]);
    driver._roads.record_shared_lanes(world);
    let route = driver.traffic.agents()[0].route();
    assert_eq!(route.legs()[2].edge().unwrap().raw().id, "25972980>25973017>0");
    let StreetDriver { mut scene, graph, mut traffic, actor, input, .. } = driver;
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    let mut clearance = [f64::INFINITY; 2];
    // Compare the entire hatchback against a 10 cm post allowance.
    // The map test checks the actual old and new mounting points.
    for frame in 0..850 {
        traffic.track_support(world).unwrap();
        let physical = (frame >= handoff).then_some(actor);
        if physical.is_some() {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        update_beside_tram(&mut traffic, &graph, physical, world, &mut || 0.5, None);
        let c = &traffic.agents()[0].vehicle().car;
        for (min, post) in clearance.iter_mut().zip([[89.43087, 2684.69116], [89.11677, 2675.69664]]) {
            *min = min.min(post_clearance(c, post, 0.1));
        }
        assert_eq!(c.damage, 0.);
        assert!(clearance[1] > 1.75, "frame={frame} handoff={handoff} wet={wet} {clearance:?}");
        if c.y < 2673. {
            if handoff == 345 && wet == 0. {
                // In this handoff the original post was inside the body.
                assert!(clearance[0] < -0.09);
            }
            return;
        }
    }
    panic!("failed to exit the crossing, handoff={handoff} wet={wet}");
}

#[test]
fn actual_olsanske_bus_turns_between_the_two_tram_routes() {
    use sop_core::{
        traffic::{MotionIntent, rail_crossing::{Corridor, RAIL_MARGIN, reposition::PullAside}},
        vehicle::RoadConditions,
    };
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(bus_files().read("lines.json")).unwrap()).unwrap();
    let paths = raw["lines"].as_array().unwrap().iter().map(|l| {
        serde_json::from_value::<Vec<[f64; 2]>>(l["pts"].clone()).unwrap()
    }).collect::<Vec<_>>();
    let lines = || paths.iter().map(Vec::as_slice);
    // Check clearance independently against the nearest segments of
    // both lines. The driver's plan uses the entire tram network.
    let nine = [[-486.1, 2552.66], [-235.48, 2599.63]];
    let fifteen = [
        [-453.18, 2534.99], [-457.09, 2538.68], [-460.91, 2541.73],
        [-465.89, 2545.03], [-470.29, 2547.43], [-475.57, 2549.74],
    ];
    let cab = (-484.98037, 2552.86551, 0.18648008);
    for wet in [0., 1.] {
        // First queue sample and final pose after the slow downhill drift.
        for (x, y, h) in [
            (-466.96627, 2550.17490, -0.72752),
            (-467.12937, 2550.38331, -0.71926),
        ] {
            let BusApproach { mut scene, _roads, mut traffic, world, bus, .. } = bus_on_lane(
                TileId(67, 62), "136", "Krystalová", |graph, line| {
                    let edge = graph.edges().iter()
                        .find(|e| e.raw().id == "29403188>29527227>0").unwrap();
                    sop_core::buses::Start { line, edge: edge.clone(), station: 7.5, along: 14369. }
                },
            );
            let world = world.as_ref();
            let road = RoadConditions { wet, ..Default::default() };
            let v = traffic.vehicle_mut(bus).unwrap();
            v.support = Default::default();
            let c = &mut v.car;
            (c.x, c.y, c.h, c.damage) = (x, y, h, 5.);
            (c.vx, c.vy, c.w) = (0., 0., 0.);
            let input = actors::Inputs::default();
            traffic.track_support(world).unwrap();
            scene.prepare_r2_original(1, None, &input).unwrap();
            let c = &traffic.bus_agent(bus).unwrap().vehicle().car;
            assert!(Corridor::new(c).crossing(lines()).is_none());
            let turn = PullAside::between_tracks(c, lines(), world).expect("exit between tracks");
            let strip = turn.swept();
            let walker = [x + 8. * h.cos(), y + 8. * h.sin()];
            assert!(strip.blocked(0., walker, [0.; 2], [0.55; 2]));
            let start = rail_gap(c, &[&fifteen]);
            let mut smallest = start;
            let mut held = 0;
            for step in 0..1200 {
                let c = &traffic.bus_agent(bus).unwrap().vehicle().car;
                let occupied = step < 100 && strip.blocked(0., walker, [0.; 2], [0.55; 2]);
                // Once the driver has stopped steering, the host releases the
                // request and ordinary braking takes over on the same body.
                let intent = if occupied || held > 0 { None } else { turn.pedal(c, world) };
                if !occupied && intent.is_none() { held += 1; }
                let request = intent.unwrap_or(MotionIntent {
                    speed: 0., heading: c.h, target: [c.x, c.y], braking: true,
                });
                assert!((0.0..=0.55).contains(&request.speed));
                step_driver_on(&mut scene, &mut traffic, bus, world, &input, request, road);
                drain(&mut scene);
                let c = &traffic.bus_agent(bus).unwrap().vehicle().car;
                if occupied { assert!((c.x-x).hypot(c.y-y) < 0.1); }
                assert!(gap_to_section(c, cab) > 2. && c.speed() < 1.4 && c.w.abs() < 0.12);
                smallest = smallest.min(rail_gap(c, &[&fifteen]));
                if held >= 100 { break; }
                traffic.track_support(world).unwrap();
            }
            let c = &traffic.bus_agent(bus).unwrap().vehicle().car;
            let gap = [rail_gap(c, &[&nine]), rail_gap(c, &[&fifteen])];
            eprintln!("Olšanské wet {wet} gaps {gap:?} nearest {smallest:.3} start {start:.3}");
            assert!(smallest >= start - 0.025 && gap.iter().all(|d| *d > RAIL_MARGIN + 0.5));
            assert!(held >= 100 && c.speed() < 0.08 && (c.x-x).hypot(c.y-y) < 3.5);
        }
    }
}

#[test]
fn actual_kinskych_van_gives_the_suv_room_to_clear_the_rails() {
    use sop_core::{
        driving::Car,
        traffic::{MotionIntent, SpawnKind, SpawnOutcome, SpawnSampler, rail_crossing::{Corridor, RAIL_MARGIN}},
        vehicle::{FourWheelClass, RoadConditions, profile},
    };
    let tracks: [&[[f64; 2]]; 3] = [
        &[[-4399.59, 2110.69], [-4398.95, 2116.86], [-4397.49, 2124.19], [-4395.1, 2131.79], [-4393.6, 2135.45]],
        &[[-4399.36, 2113.59], [-4398.43, 2119.95], [-4396.87, 2126.45], [-4395.1, 2131.79], [-4391.84, 2139.12]],
        &[[-4396.94, 2135.98], [-4398.63, 2131.64], [-4400.38, 2126.01], [-4401.48, 2121.32], [-4402.7, 2112.5]],
    ];
    for wet in [0., 1.] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(51, 60), "338798772>338798773>0", "suv", 0.6);
        let world = world.as_ref();
        let edge = graph.edges().iter().find(|e| e.raw().id == "3896663849>12439698422>0").unwrap();
        let sampler = SpawnSampler::new(
            &graph, vec![edge.clone()], SpawnKind::Explicit("smallvan".into()),
        ).unwrap();
        let SpawnOutcome::Spawned(other) = traffic.spawn(
            &graph, &sampler, &mut || 0.38, &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("second driver") };
        // Both cars have already come to rest after the impact.
        for (id, x, y, h, damage) in [
            (actor, -4396.24577388, 2126.43919042, -0.15321534, 3.),
            (other, -4394.11323871, 2122.85511163, 1.75063485, 2.),
        ] {
            let c = &mut traffic.vehicle_mut(id).unwrap().car;
            (c.x, c.y, c.h, c.damage) = (x, y, h, damage);
            (c.vx, c.vy, c.w) = (0., 0., 0.);
        }
        let bus = Car::from_profile(
            profile(FourWheelClass::Bus, None).unwrap(), -4407.86, 2127.48, 0.09,
        ).unwrap();
        let lane = |c: &Car| Corridor::new(c).crossing(tracks).unwrap().paved_exit(world).unwrap();
        let reverse = |c: &Car| Corridor::backing(c).crossing(tracks).unwrap().paved_exit(world).unwrap();
        let brake = |v: &Car| MotionIntent {
            heading: v.h, target: [v.x, v.y], speed: 0., braking: true,
        };
        let road = RoadConditions { wet, ..Default::default() };
        let mut path = None;
        let mut exit = None;
        let mut resting = 0;
        for i in 0..1100 {
            traffic.track_support(world).unwrap();
            let suv = &traffic.agents()[0].vehicle().car;
            let van = &traffic.agents()[1].vehicle().car;
            let mut first = brake(suv);
            let mut second = brake(van);
            if i == 120 {
                let back = reverse(van);
                assert!(reverse(suv).car(0., &bus));
                assert!(lane(suv).car(0., van));
                assert!(back.opens_exit(van, suv, lane(suv)));
                assert!(!back.opens_exit(van, suv, reverse(suv)));
                path = Some(back);
            }
            if let Some(back) = path {
                let u = back.local(van.x, van.y)[0];
                if let Some(rev) = back.pedal(van.x, van.y, van.h) {
                    assert!(back.paved(world, u) && !back.car(u, &bus));
                    assert!(!back.car(u, suv) || back.backs_away_from(van, suv));
                    second = rev;
                } else {
                    assert!(u >= back.distance());
                    resting += 1;
                    if resting == 120 {
                        exit = Some(lane(suv));
                        path = None;
                        resting = 0;
                    }
                }
            } else if let Some(forward) = exit {
                let u = forward.local(suv.x, suv.y)[0];
                if let Some(request) = forward.pedal(suv.x, suv.y, suv.h) {
                    assert!(forward.paved(world, u) && !forward.car(u, &bus) && !forward.car(u, van));
                    first = request;
                } else {
                    assert!(u >= forward.distance());
                    resting += 1;
                    if resting == 120 { break; }
                }
            }
            let requests = [
                (actor, Some(driver::Intent::Traffic(first))),
                (other, Some(driver::Intent::Traffic(second))),
            ];
            step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
        }
        let suv = &traffic.agents()[0].vehicle().car;
        let van = &traffic.agents()[1].vehicle().car;
        assert!(resting >= 120 && suv.speed() < 0.08 && van.speed() < 0.08);
        let gap = rail_gap(suv, &tracks).min(rail_gap(van, &tracks));
        eprintln!("Kinskych wet={wet}, rail gap {gap:.3} m");
        assert!(gap >= RAIL_MARGIN + 0.025);
        assert_eq!((suv.damage, van.damage), (3., 2.));
    }
}

fn update_pair(
    traffic: &mut Traffic, graph: &DriveGraph, world: &impl Ground, random: &mut dyn FnMut() -> f64,
) {
    let cars = pair_obstacles(traffic);
    update_with_queue(traffic, graph, world, random, &cars, &[], true);
}

fn pair_obstacles(traffic: &Traffic) -> Vec<sop_core::traffic::Obstacle> {
    use sop_core::traffic::{CarKey, Obstacle, ObstacleKind};
    let mut cars = Vec::new();
    for a in traffic.agents() {
        let v = a.vehicle();
        let c = &v.car;
        for u in c.collision_offsets() {
            cars.push(Obstacle {
                x: c.x + u * c.h.cos(), y: c.y + u * c.h.sin(), z: v.support.height,
                r: c.collision_radius(), vx: c.vx, vy: c.vy, kind: ObstacleKind::Car,
                car_key: Some(CarKey(v.id().encoded())), piece_key: None,
            });
        }
    }
    cars
}

fn update_with_queue(
    traffic: &mut Traffic, graph: &DriveGraph, world: &impl Ground, random: &mut dyn FnMut() -> f64,
    cars: &[sop_core::traffic::Obstacle], external_cars: &[sop_core::traffic::ExternalCar], physical: bool,
) {
    update_with_signals(traffic, graph, world, random, cars, external_cars, physical, None, None);
}

fn update_with_signals(
    traffic: &mut Traffic, graph: &DriveGraph, world: &impl Ground, random: &mut dyn FnMut() -> f64,
    cars: &[sop_core::traffic::Obstacle], external_cars: &[sop_core::traffic::ExternalCar], physical: bool,
    signals: Option<(&sop_core::signals::Catalogue, f64)>, tram: Option<&TestTram>,
) {
    use sop_core::traffic::rail_crossing;
    let mut near = |p: [f64; 2], r: f64, buffer: &mut ObstacleBuffer| {
        for &o in cars { buffer.push(o)?; }
        if let Some(t) = tram {
            for (i, o) in t.circles.iter().enumerate() {
                // The native short-range scan sees only 10 m cells touching
                // the car's query. The crossing forecast still sees the fleet.
                if t.local_cells {
                    let inside = |v: f64, centre: f64| {
                        let cell = |x: f64| (x / 10.).floor() as i32;
                        (cell(centre - r)..=cell(centre + r)).contains(&cell(v))
                    };
                    if !inside(o.x, p[0]) || !inside(o.y, p[1]) {
                        continue;
                    }
                }
                let h = t.sections[i / 7].2;
                buffer.push_rail(*o, [h.cos(), h.sin()])?;
            }
        }
        Ok(())
    };
    let mut light = |route: &sop_core::routing::Route, front, speed, reckless| {
        let (source, time) = signals.unwrap();
        source.ahead(graph, route, front, speed, time, reckless)
    };
    let mut source = ControllerInputs {
        near: &mut near, parked_cars: None, external_cars, emergencies: &[],
        signals: SignalProvider::Street {
            lights: if signals.is_some() { Some(&mut light) } else { None },
            rail_queue: &mut |a, light| {
                let bodies = tram.map_or(&[][..], |t| &t.circles[..]);
                let courses = tram.map_or(&[][..], |t| t.course.as_slice());
                rail_crossing::passage::wait_at(a, light, world, bodies, courses, |_, _, see| {
                    cars.iter().copied().for_each(see);
                    Ok(())
                })
            },
            rail_aim: &|a, at, tangent, right| {
                if a.route().head().raw().oneway {
                    rail_crossing::paired_street(a, at, tangent, right, world)
                } else {
                    rail_crossing::queue_line(a, at, tangent, right, world)
                }
            },
        },
    };
    traffic.update_guarded_with_external(
        graph, DT, &mut source, random, &mut |_| true, &mut |_| physical,
    ).unwrap();
}

fn body_gap(c: &sop_core::driving::Car, car: &sop_core::driving::Car) -> f64 {
    use sop_core::driving::Car;
    let mut gap = f64::NEG_INFINITY;
    for h in [c.h, car.h] {
        for (u, v) in [(h.cos(), h.sin()), (-h.sin(), h.cos())] {
            let extent = |a: &Car| {
                let d = a.dimensions();
                (d.length * (a.h.cos() * u + a.h.sin() * v).abs()
                    + d.width * (a.h.cos() * v - a.h.sin() * u).abs())
                    * 0.5
            };
            let distance = ((c.x - car.x) * u + (c.y - car.y) * v).abs();
            gap = gap.max(distance - extent(c) - extent(car));
        }
    }
    gap
}

#[test]
fn actual_arbesovo_turn_yields_to_the_van_before_crossing_its_track() {
    for wet in [0., 1.] {
        arbesovo_yield(wet);
    }
}

fn arbesovo_yield(wet: f64) {
    use sop_core::traffic::{SpawnKind, SpawnOutcome, SpawnSampler};
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor: van, input } =
        street_driver(TileId(51, 59), "317872847>3373766175>0", "van", 0.65);
    let world = world.as_ref();
    // The stretch approaching Arbesovo has a narrow section and
    // disallows spawning. Follow the actual route into it first.
    for _ in 0..1800 {
        let c = &traffic.agents()[0].vehicle().car;
        if c.y >= 1846. { break; }
        let mut source = ControllerInputs {
            near: &mut |_, _, _| Ok(()), parked_cars: None, external_cars: &[],
            emergencies: &[], signals: SignalProvider::Absent,
        };
        traffic.update_guarded_with_external(
            &graph, DT, &mut source, &mut || 0.99, &mut |_| true, &mut |_| false,
        ).unwrap();
    }
    let a = &traffic.agents()[0];
    assert_eq!(a.route().head().raw().id, "3373766175>25675035>0");
    assert_eq!(a.route().legs().iter().filter_map(|l| l.edge()).nth(1).unwrap().raw().id, "25675035>109901443>0");
    let edge = graph.edges().iter().find(|e| e.raw().id == "109901443>25675035>0").unwrap();
    let sampler = SpawnSampler::new(
        &graph, vec![edge.clone()], SpawnKind::Explicit("taxi".into()),
    ).unwrap();
    let mut draw = 0;
    let mut seed = || { draw += 1; if draw < 3 { 0.75 } else { 0.01 } };
    let SpawnOutcome::Spawned(taxi) = traffic.spawn(
        &graph, &sampler, &mut seed, &mut |_, _, _| true, &mut |_| true,
    ).unwrap() else { panic!("no taxi") };
    assert_eq!(traffic.agents()[1].route().legs().iter().filter_map(|l| l.edge()).nth(1).unwrap().raw().id, "25675035>25675009>0");
    for (id, x, y, h, vx, vy) in [
        (taxi, -4401.299, 1873.016, 4.624, -0.222, -2.568),
        (van, -4401.072, 1846.033, 1.459, 0.754, 6.636),
    ] {
        let c = &mut traffic.vehicle_mut(id).unwrap().car;
        (c.x, c.y, c.h, c.vx, c.vy) = (x, y, h, vx, vy);
        assert!(ridden::admitted(c));
    }
    let mut random = || 0.5;
    let mut min = f64::INFINITY;
    let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
    for frame in 0..960 {
        traffic.track_support(world).unwrap();
        if frame > 0 { update_pair(&mut traffic, &graph, world, &mut random); }
        assert_eq!(traffic.agents().len(), 2);
        let requests: Vec<_> = traffic.agents().iter().map(|a|
            (a.vehicle().id(), Some(driver::Intent::Traffic(a.motion_intent())))).collect();
        step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
        let a = traffic.agents();
        let c = &a[1].vehicle().car;
        let car = &a[0].vehicle().car;
        let gap = body_gap(c, car);
        min = min.min(gap);
        if car.y < 1865. {
            assert!(c.y > 1868., "entered before the van at frame {frame}");
        }
        assert!(gap > 0.25, "contact at frame {frame}");
        if c.x > -4384. && car.y > 1875. {
            eprintln!("Arbesovo wet {wet} passed at {frame} with clearance {min:.3}");
            return;
        }
    }
    panic!("pair did not clear, minimum {min}");
}

#[test]
fn actual_vodickova_pair_restarts_across_the_lateral_shift() {
    use sop_core::traffic::{MotionIntent, SpawnKind, SpawnOutcome, SpawnSampler};
    let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
        street_driver(TileId(57, 61), "415004424>415004426>0", "hatch", 0.63);
    let world = world.as_ref();
    let edge = graph.edges().iter().find(|e| e.raw().id == "415004426>25655304>0").unwrap();
    let sampler = SpawnSampler::new(
        &graph, vec![edge.clone()], SpawnKind::Explicit("suv".into()),
    ).unwrap();
    let mut random = || 0.37;
    let SpawnOutcome::Spawned(other) = traffic.spawn(
        &graph, &sampler, &mut random, &mut |_, _, _| true, &mut |_| true,
    ).unwrap() else { panic!("second driver") };
    let starts = [
        (actor, -3014.117307765979, 2278.3825158065833, 1.0518362611965226, 2.),
        (other, -3012.1314635112108, 2277.4248709402477, 1.2509895338247565, 1.),
    ];
    for (id, x, y, h, damage) in starts {
        let c = &mut traffic.vehicle_mut(id).unwrap().car;
        (c.x, c.y, c.h, c.damage) = (x, y, h, damage);
        (c.vx, c.vy) = (0., 0.);
        assert!(ridden::admitted(c));
    }
    for frame in 0..1320 {
        traffic.track_support(world).unwrap();
        if frame == 120 {
            for (id, ..) in starts {
                let mut v = traffic.detach_after_body_contact(id).unwrap();
                assert!(v.complete_source_contact_release());
                v.publish_source_loose().unwrap();
                let before = (v.car.x, v.car.y, v.car.h, v.car.damage);
                assert!(traffic.rejoin_shared_lane(&graph, v, &mut random).is_ok(), "rejoin {id:?}");
                let c = &traffic.vehicle_mut(id).unwrap().car;
                assert_eq!((c.x, c.y, c.h, c.damage), before);
            }
        }
        if frame >= 120 {
            update_pair(&mut traffic, &graph, world, &mut random);
        }
        assert_eq!(traffic.agents().len(), 2);
        let requests: Vec<_> = traffic.agents().iter().map(|a| {
            let v = a.vehicle();
            let c = &v.car;
            let command = if frame < 120 {
                MotionIntent {
                    speed: 0., heading: c.h, braking: true,
                    target: [c.x + c.h.cos() * 3., c.y + c.h.sin() * 3.],
                }
            } else {
                a.motion_intent()
            };
            (v.id(), Some(driver::Intent::Traffic(command)))
        }).collect();
        step_pair(&mut scene, &mut traffic, world, &input, &requests, Default::default());
        let a = traffic.agents();
        let c = &a[0].vehicle().car;
        let car = &a[1].vehicle().car;
        let gap = body_gap(c, car);
        assert!(gap > 0., "pair gap {gap} at frame {frame}");
        let mut clear = true;
        for (id, x, y, _, damage) in starts {
            let car = &traffic.vehicle_mut(id).unwrap().car;
            assert_eq!(car.external_motion.unwrap().sequence, scene.steps());
            assert_eq!(car.damage, damage);
            clear &= (car.x - x).hypot(car.y - y) > 14.;
        }
        if clear { return; }
    }
    for a in traffic.agents() {
        let c = &a.vehicle().car;
        eprintln!("pair {:?} at {} {} {} {:?}", a.vehicle().id(), c.x, c.y, c.h, a.motion_intent());
    }
    panic!("pair did not clear");
}

fn install_neighbour(scene: &mut Scene, id: TileId) -> Arc<sop_world::bounded::World> {
    let files = bus_files();
    let index = scene.map.clone();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    // Match the native street cache, including dense city-centre tiles.
    let tile = ready(TileBytes::fetch(&files, &index, id)).unwrap()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .build_r1(index, Some(context), None, || false).unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let cooked = Cooked::prepare(source, CookLimits::for_source(source), || false).unwrap();
    let ticket = Ticket { tile: id, generation: 1 };
    scene.expect(1, ticket).unwrap();
    scene.install(1, ticket, cooked).unwrap();
    tile.world.clone()
}

#[test]
fn actual_postovka_sedan_waits_for_the_next_lane_then_keeps_to_plzenska() {
    // The incoming lane arrives on tile 35. The adjacent road surface
    // can be ready before navigation publishes the exits on tile 36.
    let StreetDriver { mut scene, mut graph, _roads, mut traffic, world, actor, input } =
        spawn_driver(TileId(35, 56), "243491432>67409028>0",
            sop_core::traffic::SpawnKind::Ordinary, 0.25);
    let next = install_neighbour(&mut scene, TileId(36, 56));
    let before = &traffic.agents()[0];
    assert!(before.route().dead());
    assert_eq!(before.vehicle().car.logical_key(), "sedan");
    let mut random = || 0.99;
    let mut stopped = 0;
    let mut roads = None;
    for _ in 0..2700 {
        let ground = &RoadTiles([&world, &next]);
        traffic.track_support(ground).unwrap();
        let request = traffic.agents()[0].motion_intent();
        step_driver(&mut scene, &mut traffic, actor, ground, &input, request);
        update_lone_driver(&mut traffic, &graph, actor, ground, &mut random);
        drain(&mut scene);
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        assert_eq!(a.vehicle().id(), actor);
        assert!(c.y < 950. && c.h.cos() > 0.7, "turned around at {}, {}", c.x, c.y);
        if roads.is_none() {
            assert!(c.x < -8275., "overshot the incomplete approach");
            if c.x > -8281. && c.speed() < 0.1 {
                stopped += 1;
                if stopped == 120 {
                    let bytes = ready(bus_files().read("tiles/36_56.json")).unwrap();
                    let raw: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                    let edges = serde_json::from_value(raw["drive"].clone()).unwrap();
                    roads = Some(graph.add_batch(edges).unwrap());
                }
            } else {
                stopped = 0;
            }
        } else if c.x > -8259. {
            assert_eq!(a.route().head().raw().id, "67409028>12042378657>0");
            return;
        }
    }
    let c = &traffic.agents()[0].vehicle().car;
    panic!("failed to continue on Plzenska at {}, {}, speed {}, stopped {stopped}", c.x,c.y,c.speed());
}

#[test]
fn actual_motol_rider_can_restart_across_the_plzenska_tracks() {
    // At rest on the lip of the crossing the old belly took the load
    // off the driven wheel. The bike starts east of the tile boundary,
    // a couple of metres to the right of the northbound lane.
    for wet in [0., 1.] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(31, 55), "21516838>21516897>0", "moto", 0.365);
        let east = install_neighbour(&mut scene, TileId(32, 55));
        {
            let v = traffic.vehicle_mut(actor).unwrap();
            // Drop the spawn height before placing the two wheels at the recorded stop.
            v.support = Default::default();
            let c = &mut v.car;
            c.x = -9313.08553;
            c.y = 898.07495;
            c.h = 1.41207461;
            c.vx = 0.;
            c.vy = 0.;
            c.w = 0.;
        }
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        let mut random = || 0.95;
        let mut clear = false;
        let mut rear = false;
        for _ in 0..600 {
            let world = &RoadTiles([&world, &east]);
            traffic.track_support(world).unwrap();
            let request = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, request, road);
            update_lone_driver(&mut traffic, &graph, actor, world, &mut random);
            drain(&mut scene);
            let c = &traffic.agents()[0].vehicle().car;
            rear |= c.external_motion.unwrap().wheel_contact[1] && c.speed() > 0.5;
            if c.y > 906. {
                clear = true;
                break;
            }
        }
        let c = &traffic.agents()[0].vehicle().car;
        assert!(rear && clear, "motorcycle stuck at Motol {:.2}, {:.2}, wet={wet}", c.x, c.y);
    }
}

#[test]
fn actual_hlusickova_rider_turns_from_ke_koh_i_nooru_without_entering_the_tracks() {
    use sop_core::play::Ground;
    // The tight bend is inside the incoming lane, just before a short
    // link to Plzenska. Cover both early braking and a late approach.
    for (sample, wet) in [(0.81, 1.), (0.86, 1.), (0.955, 1.), (0.995, 1.), (0.86, 0.), (0.955, 0.)] {
        let StreetDriver { mut scene, graph, _roads, mut traffic, world, actor, input } =
            street_driver(TileId(27, 54), "25924846>476083232>0", "moto", sample);
        let world = world.as_ref();
        let mut random = || sample;
        let mut east = false;
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        for _ in 0..1500 {
            let agent = &traffic.agents()[0];
            let c = &agent.vehicle().car;
            let request = agent.motion_intent();
            // Probe across both east-west tracks at the front and rear of
            // the solved bike, independent of which way it is pointing.
            for u in c.collision_offsets() {
                let x = c.x + u * c.h.cos();
                let y = c.y + u * c.h.sin();
                assert!(!world.crossing_rail(x, y, 0, [0., 1.]),
                    "rider on tramway at {x}, {y} from {sample}, wet={wet}");
            }
            if c.x > -10388. && c.y > 607. {
                east = true;
                break;
            }
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, request, road);
            update_lone_driver(&mut traffic, &graph, actor, world, &mut random);
            drain(&mut scene);
        }
        assert!(east, "turn not completed from {sample}, wet={wet}");
    }
}

#[test]
fn actual_vodickova_sedan_reverse_parks_clear_of_the_standing_tram() {
    use sop_core::{
        driving::Car,
        traffic::{MotionIntent, rail_crossing::{Corridor, RAIL_MARGIN, reposition::PullAside}},
        vehicle::{FourWheelClass, profile},
    };
    let h = 0.7282527065041052_f64;
    let track = |s: f64| [
        -3097.15837 + (s + 5.1) * h.cos(),
        2188.18419 + (s + 5.1) * h.sin(),
    ];
    // The four distinct service paths here differ from the simplified
    // tram-bed line by up to 13 cm. Check all of the actual trajectories.
    let rails: [&[[f64; 2]]; 4] = [
        &[[-3110.81, 2176.01], [-3061.93, 2219.6]],
        &[[-3077.6, 2210.07], [-3112.15, 2179.32]],
        &[[-3064.53, 2222.01], [-3105.23, 2185.36]],
        &[[-3106.11, 2180.03], [-3061.93, 2219.6]],
    ];
    let mini = Car::from_profile(profile(FourWheelClass::Mini, None).unwrap(),
        -3091.75269, 2189.56639, 0.660886).unwrap();
    for wet in [0., 1.] {
        let StreetDriver { mut scene, mut traffic, world, actor, input, _roads, graph: _graph } =
            street_driver(TileId(56, 61), "9062547291>415004424>0", "sedan", 0.52);
        let world = world.as_ref();
        let road = sop_core::vehicle::RoadConditions { wet, ..Default::default() };
        let car = Car::from_profile(profile(FourWheelClass::Sedan, None).unwrap(),
            -3088.02388, 2193.27389, -2.37826844).unwrap();
        let turn = PullAside::new(&car, track).expect("on the straight beside the cab");
        assert!(turn.paved(world));
        assert!(turn.clear_exit(rails));
        let strip = turn.swept();
        assert!(!strip.car(0., &mini));
        let x = car.x;
        let y = car.y;
        traffic.vehicle_mut(actor).unwrap().car = car;
        let mut stopped = 0;
        for frame in 0..1400 {
            traffic.track_support(world).unwrap();
            let c = &traffic.agents()[0].vehicle().car;
            let request = if let Some(intent) = turn.pedal(c, world) {
                assert!(intent.speed < 0.);
                stopped = 0;
                intent
            } else {
                stopped += 1;
                MotionIntent { speed: 0., heading: c.h, target: [c.x, c.y], braking: true }
            };
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, request, road);
            drain(&mut scene);
            let c = &traffic.agents()[0].vehicle().car;
            let [u, v] = strip.local(c.x, c.y);
            let offset = (c.x - track(0.)[0]) * h.sin() - (c.y - track(0.)[1]) * h.cos();
            let d = c.dimensions();
            let gap = offset - 0.5 * (d.width * (c.h - h).cos().abs() + d.length * (c.h - h).sin().abs());
            assert!(world.road_at(c.x, c.y) == Some(true));
            assert!(u > -0.15 && v.abs() < 0.6 && c.speed() < 0.95);
            if stopped >= 120 {
                eprintln!("Vodičkova reverse {frame} gap {gap:.3} at {u:.2}/{v:.2}, wet={wet}");
                assert!(gap >= RAIL_MARGIN && c.speed() < 0.08);
                assert!((c.x-x).hypot(c.y-y) < 6.4);
                assert!(Corridor::new(c).crossing(rails).is_none());
                break;
            }
        }
        assert!(stopped >= 120);
    }
}

// Two seated drivers at the crossing after Hlušičkova. Use the actual
// street and the bumper contact pose as the initial conditions. The
// fixed sedan is a clearance constraint throughout, never moved by us.
#[test]
fn actual_hatch_can_back_away_and_clear_both_tracks_after_hlusickova() {
    use sop_core::{
        driving::Car,
        traffic::{
            MotionIntent,
            rail_crossing::{Corridor, reposition::{Action, Reposition}},
        },
        vehicle::{FourWheelClass, profile},
    };
    let StreetDriver {
        mut scene,
        graph: _graph,
        _roads,
        mut traffic,
        world,
        actor,
        input,
    } = street_driver(TileId(25, 53), "10025607499>26005145>0", "hatch", 0.52);
    let world = world.as_ref();
    let hatch = Car::from_profile(
        profile(FourWheelClass::Hatch, None).unwrap(),
        -10883.584590378347,
        378.930588901666,
        1.7984985276125547,
    )
    .unwrap();
    let sedan = Car::from_profile(
        profile(FourWheelClass::Sedan, None).unwrap(),
        -10881.638665649703,
        382.85648528832803,
        -2.5417506680749034,
    )
    .unwrap();
    let tracks: [&[[f64; 2]]; 2] = [
        &[[-10891.88, 376.8], [-10886.12, 375.82], [-10877.93, 375.34], [-10869.8, 375.96]],
        &[[-10872.15, 378.95], [-10880.24, 378.62], [-10884.16, 378.87], [-10892.3, 380.22]],
    ];
    let clear = |lane: Corridor| lane.crossing(tracks).and_then(|l| l.paved_exit(world));
    assert!(clear(Corridor::new(&hatch)).unwrap().car(0., &sedan));
    assert!(clear(Corridor::backing(&hatch)).is_none());
    let turn = Reposition::new(&hatch, &sedan).unwrap();
    assert!(turn.paved(world));
    assert!(!clear(turn.exit()).unwrap().car(0., &sedan));
    traffic.vehicle_mut(actor).unwrap().car = hatch;
    let mut through: Option<Corridor> = None;
    let mut held = 0;
    for frame in 0..1500 {
        traffic.track_support(world).unwrap();
        let c = &traffic.agents()[0].vehicle().car;
        let brake = MotionIntent {
            heading: c.h,
            target: [c.x, c.y],
            speed: 0.,
            braking: true,
        };
        let request = if let Some(lane) = through {
            let [u, _] = lane.local(c.x, c.y);
            assert!(lane.paved(world, u));
            assert!(!lane.car(u, &sedan));
            if let Some(request) = lane.pedal(c.x, c.y, c.h) {
                request
            } else {
                assert!(u >= lane.distance());
                held += 1;
                brake
            }
        } else {
            match turn.action(c, &sedan).unwrap_or_else(|| {
                panic!("reverse {frame}: ({:.3},{:.3}) h={:.4} v={:.3}", c.x,c.y,c.h,c.speed())
            }) {
                Action::Reverse(request) => request,
                Action::Brake => brake,
                Action::Forward => {
                    let lane = clear(Corridor::new(c)).expect("paved forward exit");
                    assert!(!lane.car(0., &sedan));
                    eprintln!("Hlusickova reverse {frame} h={:.4}, forward {:.2} m", c.h, lane.distance());
                    through = Some(lane);
                    brake
                }
            }
        };
        step_driver(&mut scene, &mut traffic, actor, world, &input, request);
        drain(&mut scene);
        let c = &traffic.agents()[0].vehicle().car;
        assert_eq!(c.external_motion.unwrap().sequence, scene.steps());
        assert_eq!(world.road_at(c.x,c.y), Some(true));
        if held >= 120 {
            assert!(c.speed() < 0.08 && c.y > 382.5);
            assert!(Corridor::new(c).crossing(tracks).is_none());
            eprintln!("Hlusickova clear {frame} at {:.3}, {:.3}", c.x, c.y);
            return;
        }
    }
    panic!("failed to leave the tram crossing");
}
