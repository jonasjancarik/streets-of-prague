//! Road queues and departures after a tram hold, replayed with R2.
use super::*;

#[test]
fn actual_senovazne_left_turn_checks_the_rail_beyond_the_short_connector() {
    // At frame 140 the earlier approach makes the car wait. The later
    // one leaves time to cross. Extra distant tram sections in
    // the local obstacle query must not induce a stop halfway through.
    for wet in [0., 1.] {
        for stopping in [false, true] {
            for (hand, delay) in [(0, 7.35), (140, 4.95), (140, 5.55), (245, 4.65)] {
                let complete = senovazne_left_turn(hand, wet, delay, stopping, false);
                let local = senovazne_left_turn(hand, wet, delay, stopping, true);
                assert_eq!(local, complete);
                if hand == 140 {
                    assert_eq!(local, delay == 4.95);
                }
            }
        }
    }
}

fn senovazne_left_turn(
    hand: usize,
    wet: f64,
    delay: f64,
    stopping: bool,
    local_cells: bool,
) -> bool {
    use sop_core::{network::Polyline, traffic::SpawnKind, vehicle::RoadConditions};
    let path = Polyline::new(vec![
        [-2266.81, 2947.52],
        [-2393.35, 2903.34],
        [-2397.24, 2901.33],
        [-2433.84, 2888.74],
        [-2438.56, 2887.55],
        [-2466.09, 2877.91],
        [-2472.37, 2875.61],
        [-2477.8, 2873.19],
        [-2482.86, 2870.26],
    ])
    .unwrap();
    let road = RoadConditions {
        wet,
        ..Default::default()
    };
    let mut draws = [0.35, 0.64, 0.01].into_iter();
    let mut d = spawn_with_neighbours(
        TileId(59, 63),
        &[TileId(58, 63)],
        "25655265>308814375>0",
        SpawnKind::Explicit("sedan".into()),
        &mut || draws.next().unwrap_or(0.01),
        true,
    );
    let world = d.world.as_ref();
    let mut waited = false;
    for i in 0..=2400 {
        let (front, speed) = senovazne_cab(i as f64 * DT - delay, stopping);
        let tram = (front < 23487.).then(|| {
            let mut t = TestTram::along(&path, front - 23261.42, speed, None);
            t.local_cells = local_cells;
            t
        });
        d.traffic.track_support(world).unwrap();
        let a = &d.traffic.agents()[0];
        let c = &a.vehicle().car;
        if let Some(t) = &tram {
            for q in t.sections {
                let gap = gap_to_section(c, q);
                assert!(
                    gap > 0.50,
                    "hand={hand} wet={wet} delay={delay} stopping={stopping} local={local_cells} step={i} gap={gap}"
                );
            }
        }
        assert_eq!(c.damage, 0.);
        waited |= i > 120 && c.speed() < 0.1;
        if c.x > -2425. {
            return waited;
        }
        let physical = i >= hand;
        if physical {
            let req = a.motion_intent();
            step_driver_on(
                &mut d.scene,
                &mut d.traffic,
                d.actor,
                world,
                &d.input,
                req,
                road,
            );
            drain(&mut d.scene);
        }
        update_with_signals(
            &mut d.traffic,
            &d.graph,
            world,
            &mut || 0.01,
            &[],
            &[],
            physical,
            None,
            tram.as_ref(),
        );
    }
    panic!("left turn obstructed after the tram passed");
}

fn senovazne_cab(time: f64, stopping: bool) -> (f64, f64) {
    // Measured front station and speed during the approach in
    // 1798793063372-25832. The cab stopped 116 m before Jindřišská.
    let samples = [
        (-0.4, 23416.857, 7.82),
        (0., 23419.970, 7.69),
        (0.1, 23420.720, 7.36),
        (0.2, 23421.437, 7.04),
        (0.3, 23422.123, 6.72),
        (0.4, 23422.776, 6.40),
        (1.6, 23429.321, 4.55),
        (2.8, 23433.669, 2.73),
        (4., 23436.026, 1.60),
        (5.2, 23437.201, 0.50),
        (6.4, 23437.540, 0.),
    ];
    let (t, s, v) = samples[0];
    if !stopping || time < t {
        return (s + v * (time - t), v);
    }
    for pair in samples.windows(2) {
        let (a, s0, v0) = pair[0];
        let (b, s1, v1) = pair[1];
        if time < b {
            let f = (time - a) / (b - a);
            return (s0 + f * (s1 - s0), v0 + f * (v1 - v0));
        }
    }
    // Continue in the test to check the entire side of the passing 15T.
    let leave = (time - 7.4).max(0.);
    (
        23437.540 + 0.5 * leave.min(3.).powi(2) + (leave - 3.).max(0.) * 3.,
        leave.min(3.),
    )
}

#[test]
fn actual_plzenska_bus_does_not_brake_across_the_track_after_the_red_light() {
    for wet in [0., 1.] {
        for hand in [0, 210, 865] {
            for when in [13.5666667, 18.75, 19., 19.25, 21.] {
                motol_departure(wet, hand, when);
            }
        }
    }
}

fn motol_departure(wet: f64, hand: usize, when: f64) {
    // Duty 1798792441304-8616. Replay the recorded red light on
    // Plzeňská. A tram approaches from behind as the bus turns left.
    // Vary the approach so the tram can also arrive as the tail clears.
    use sop_core::{network::Polyline, vehicle::RoadConditions};
    let path = Polyline::new(vec![
        [-9639.74, 873.19],
        [-9631.6, 875.36],
        [-9611.13, 879.97],
        [-9600.82, 881.85],
        [-9589.73, 883.54],
        [-9577.66, 885.01],
        [-9564.17, 886.23],
        [-9462.52, 891.72],
        [-9142.65, 908.52],
    ])
    .unwrap();
    let reach = 178.6073852 + (-9323.5076_f64 + 9462.52).hypot(899.021 - 891.72) + 5.1;
    let reference = 375102.016665;
    let speed = 9.54954;
    // With a later handoff, let the bus approach the red signal
    // from upstream instead of introducing a moving driver at rest.
    let road = RoadConditions {
        wet,
        ..Default::default()
    };
    let BusApproach {
        mut scene,
        graph,
        _roads,
        mut traffic,
        world,
        bus,
    } = bus_on_lane(TileId(31, 55), "180", "Zličín", |g, line| {
        let edge = g.get("1040160356>21516838>0").unwrap().clone();
        sop_core::buses::Start {
            line,
            edge,
            station: if hand == 0 { 57.1994743691 } else { 35. },
            along: if hand == 0 { 7507. } else { 7485. },
        }
    });
    let data = ready(bus_files().read("signals.json")).unwrap();
    let signals =
        sop_world::signals::Source::decode(scene.map.clone(), &data, graph.budget()).unwrap();
    _roads.record_shared_lanes(world.as_ref());
    let east = install_neighbour(&mut scene, TileId(32, 55));
    let world = &RoadTiles([world.as_ref(), &east]);
    let c = &mut traffic.vehicle_mut(bus).unwrap().car;
    if hand == 0 {
        (c.x, c.y, c.h) = (-9330.301812145315, 890.6753396604042, 0.06186753127);
        (c.vx, c.vy, c.w) = (0., 0., 0.);
    }
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    for i in 0..=2610 {
        traffic.track_support(world).unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        let t = i as f64 * DT - if hand == 0 { 0. } else { 6.5 };
        let mut tram = TestTram::along(&path, reach + speed * (t - when), speed, None);
        tram.local_cells = true;
        if (4.0..5.).contains(&t) {
            assert!(c.x < -9329. && c.speed() < 0.3);
        }
        for part in tram.sections {
            let gap = gap_to_section(c, part);
            assert!(
                gap > 0.3,
                "hand={hand} wet={wet} arrival={when} t={t} gap={gap}"
            );
        }
        assert_eq!(c.damage, 0.);
        if c.y > 916. {
            return;
        }
        let physical = i >= hand;
        if physical {
            let req = a.motion_intent();
            step_driver_on(&mut scene, &mut traffic, bus, world, &input, req, road);
            drain(&mut scene);
        }
        let lights = (signals.catalogue(), reference + t);
        update_with_signals(
            &mut traffic,
            &graph,
            world,
            &mut || 0.5,
            &[],
            &[],
            physical,
            Some(lights),
            Some(&tram),
        );
    }
    panic!("Motol bus blocked after the tram cleared the crossing");
}

#[test]
fn actual_basilejske_inside_bus_corner_clears_the_approaching_tram() {
    // At 13.29 m/s a tram 45 m away is already too close for a bus
    // starting the turn on line 133. In a marginal gap the bus can
    // be on the tracks before its route cursor reaches the stop line.
    for wet in [0., 1.] {
        for hand in [0, 180, 295, 390] {
            for when in [10.5, 13.05, 13.25, 16.5] {
                basilejske_bus(when, hand, wet);
            }
        }
    }
}

fn basilejske_bus(when: f64, hand: usize, wet: f64) {
    use sop_core::{network::Polyline, vehicle::RoadConditions};
    let path = Polyline::new(vec![
        [209.55, 3278.05],
        [233.22, 3206.69],
        [294.11, 3022.34],
        [301.33, 2998.2],
        [350.48, 2805.88],
    ])
    .unwrap();
    // Reference position of the leading section of tram 67 on line 7.
    let reach = (209.55_f64 - 233.22).hypot(3278.05 - 3206.69)
        + (288.57456709_f64 - 233.22).hypot(3039.0990254 - 3206.69)
        + 5.1;
    let BusApproach {
        mut scene,
        graph,
        _roads,
        mut traffic,
        world,
        bus,
    } = bus_on_lane(TileId(70, 64), "133", "Pernerova", |g, line| {
        let edge = g.get("8243368862>10567878471>0").unwrap().clone();
        sop_core::buses::Start {
            line,
            edge,
            station: 40.,
            along: 2884.,
        }
    });
    let world = world.as_ref();
    _roads.record_shared_lanes(world);
    let c = &mut traffic.vehicle_mut(bus).unwrap().car;
    (c.vx, c.vy) = (7. * c.h.cos(), 7. * c.h.sin());
    let input = actors::Inputs::default();
    scene.prepare_r2_original(1, None, &input).unwrap();
    let road = RoadConditions {
        wet,
        ..Default::default()
    };
    let mut held = 0;
    for i in 0..1880 {
        traffic.track_support(world).unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        let req = a.motion_intent();
        let position = reach + 13.28889 * (i as f64 * DT - when);
        let tram = TestTram::along(&path, position, 13.28889, None);
        for part in tram.sections {
            let gap = gap_to_section(c, part);
            assert!(
                gap > 0.6,
                "arrival={when} wet={wet} hand={hand} step={i} gap={gap}"
            );
        }
        assert_eq!(c.damage, 0.);
        held += usize::from(c.speed() < 0.3);
        if c.x > 310. {
            if when == 10.5 {
                assert!(held > 120);
            }
            if when == 16.5 {
                assert_eq!(held, 0);
            }
            return;
        }
        let physical = i >= hand;
        if physical {
            step_driver_on(&mut scene, &mut traffic, bus, world, &input, req, road);
            drain(&mut scene);
        }
        update_with_signals(
            &mut traffic,
            &graph,
            world,
            &mut || 0.5,
            &[],
            &[],
            physical,
            None,
            Some(&tram),
        );
    }
    panic!("bus failed to leave crossing: arrival={when} wet={wet} hand={hand}");
}

#[test]
fn actual_na_hlidce_two_left_turns_leave_each_others_exit_free() {
    for draw in [0.01, 0.99] {
        for start in [0.77, 0.83] {
            for wet in [0., 1.] {
                for hand in [0, 230] {
                    na_hlidce_queue(draw, start, wet, hand, false);
                    na_hlidce_queue(draw, start, wet, hand, true);
                }
            }
        }
    }
}

fn na_hlidce_queue(draw: f64, start: f64, wet: f64, hand: usize, occupied: bool) {
    use sop_core::{network::Polyline, traffic::SpawnKind};
    // The police car leaves Hartigova at the north end of the short
    // two-way link. A taxi is entering the link at its opposite end.
    let path = Polyline::new(vec![
        [1172.48, 3636.58],
        [1011.12, 3609.86],
        [702.49, 3560.64],
    ])
    .unwrap();
    let tram = TestTram::along(&path, 157.4865, 0., None);
    let mut draws = [0.35, 0.80, 0.01, draw].into_iter();
    let mut d = spawn_with_neighbours(
        TileId(73, 66),
        &[],
        "25917321>25917320>0",
        SpawnKind::Explicit("police".into()),
        &mut || draws.next().unwrap_or(draw),
        true,
    );
    d.add_driver("taxi", "21673421>25917158>0", start, 0.5);
    let world = d.world.clone();
    for i in 0..=1650 {
        let at = (occupied && i > 345 && i < 690).then_some(&tram);
        let cars = d.drive_queue::<2>(world.as_ref(), wet, i >= hand, None, at);
        let [patrol, taxi] = cars;
        assert!(body_gap(patrol, taxi) > 0.);
        for c in cars {
            assert_eq!(c.damage, 0.);
            if let Some(t) = at {
                assert!(t.sections.iter().all(|&part| gap_to_section(c, part) > 0.));
            }
        }
        if i > 300 && taxi.x < 999. && (patrol.y < 3592. || patrol.x > 1037.) {
            return;
        }
    }
    panic!(
        "blocked left turns: exit={draw} start={start} wet={wet} hand={hand} occupied={occupied}"
    );
}

#[test]
fn actual_spojovaci_second_bus_needs_space_beyond_both_tracks() {
    use sop_core::{
        buses::Start,
        traffic::{CarKey, CarMode, ExternalCar, Obstacle, ObstacleKind},
        vehicle::RoadConditions,
    };
    // Line 109 behind another bus just west of the line 9 terminus.
    // The leader briefly reaches 5 m/s, then has to stop for a queue.
    let rails: [&[[f64; 2]]; 2] = [
        &[[2289.88, 3583.89], [2329.35, 3580.31], [2342.58, 3578.74]],
        &[
            [2350.26, 3580.67],
            [2338.77, 3582.4],
            [2331.63, 3583.21],
            [2025.42, 3610.21],
        ],
    ];
    let key = CarKey((1 << 32) + 23);
    let queue = [ExternalCar {
        key,
        mode: CarMode::Traffic,
        h: 0.,
        length: 4.6,
        working: false,
        bin_round: false,
    }];
    let circles = [-1.37, -0.46, 0.46, 1.37].map(|d| Obstacle {
        x: 2339.15 + d,
        y: 3564.38,
        z: Some(69.7),
        vx: 0.,
        vy: 0.,
        r: 0.93,
        kind: ObstacleKind::Car,
        car_key: Some(key),
        piece_key: None,
    });
    for wet in [0., 1.] {
        for hand in [0, 80, 170, 290, usize::MAX] {
            let mut rear = None;
            let BusApproach {
                mut scene,
                graph,
                _roads,
                mut traffic,
                world,
                bus,
            } = bus_on_lane(TileId(78, 66), "109", "Balabenka", |g, line| {
                let e = g.get("21262875>30727076>0").unwrap().clone();
                rear = Some(Start {
                    line: line.clone(),
                    edge: e.clone(),
                    station: 20.7,
                    along: 3020.6,
                });
                Start {
                    line,
                    edge: e,
                    station: 35.4,
                    along: 3035.3,
                }
            });
            let back = traffic.add_bus(&graph, rear.unwrap(), &mut || 0.5).unwrap();
            let world = world.as_ref();
            _roads.record_shared_lanes(world);
            let input = actors::Inputs::default();
            let road = RoadConditions {
                wet,
                ..Default::default()
            };
            for (actor, speed) in [(bus, 1.265), (back, 0.96)] {
                let c = &mut traffic.vehicle_mut(actor).unwrap().car;
                c.vx = c.h.cos() * speed;
                c.vy = c.h.sin() * speed;
            }
            let mut rolled = false;
            let mut passed = false;
            for i in 0..2060 {
                traffic.track_support(world).unwrap();
                let physical = i >= hand;
                if physical {
                    let requests = [0, 1].map(|j| {
                        let a = &traffic.agents()[j];
                        (
                            a.vehicle().id(),
                            Some(driver::Intent::Traffic(a.motion_intent())),
                        )
                    });
                    step_pair(&mut scene, &mut traffic, world, &input, &requests, road);
                }
                let mut cars = pair_obstacles(&traffic);
                if i < 830 {
                    cars.extend(circles);
                }
                update_with_queue(
                    &mut traffic,
                    &graph,
                    world,
                    &mut || 0.5,
                    &cars,
                    &queue,
                    physical,
                );
                let front = &traffic.bus_agent(bus).unwrap().vehicle().car;
                let c = &traffic.bus_agent(back).unwrap().vehicle().car;
                assert_eq!(front.damage + c.damage, 0.);
                assert!(body_gap(c, front) > 1.);
                if i < 830 {
                    rolled |= front.speed() > 3.;
                    if i % 6 == 0 || i == 829 {
                        let gap = rail_gap(c, &rails);
                        assert!(gap > 1.7, "{wet} {hand} frame {i} gap {gap}");
                    }
                    if i == 829 {
                        assert!(rolled && front.speed() < 0.1 && c.speed() < 0.1);
                    }
                } else if c.x > 2350. {
                    assert!(c.speed() > 4.);
                    passed = true;
                    break;
                }
            }
            assert!(passed, "wet {wet} handover {hand}");
        }
    }
}
