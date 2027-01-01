//! R2 replays of the turns where road vehicles stopped line 9.
use super::*;

#[test]
fn actual_erbenova_start_needs_room_to_stop_before_the_first_track() {
    use sop_core::traffic::{
        SpawnCursor, SpawnKind, SpawnProgress, SpawnSampler, rail_crossing::passage,
    };
    let short = "8481134121>31781518>0";
    let d = street_driver(TileId(47, 57), short, "hatch", 0.48);
    let g = &d.graph;
    let world = d.world.as_ref();
    let ids = CityIds::new(g.budget(), 8).unwrap();
    let t = Traffic::new(g, ids, TrafficLimits::default()).unwrap();
    for kind in ["hatch", "bike", "moto", "van", "taxi", "truck", "garbage"] {
        for (eid, ok) in [(short, false), ("31850403>8481134121>0", true)] {
            let sampler = SpawnSampler::new(
                g,
                vec![g.get(eid).unwrap().clone()],
                SpawnKind::Explicit(kind.into()),
            )
            .unwrap();
            for x in [0.02, 0.5, 0.75, 0.92] {
                let mut rng = [0.35, x].into_iter();
                let mut draw = || rng.next().unwrap_or(0.7);
                let candidate = t
                    .prepare_candidate(g, &sampler, &mut draw, &mut |_, _, _| true)
                    .unwrap()
                    .unwrap();
                // The last draw on the longer road still leaves braking room for
                // a car. A lorry's forward axle chord puts its nose too close.
                let long = matches!(kind, "truck" | "garbage");
                assert_eq!(
                    candidate.can_start_near_rails(world, &[], &[]).unwrap(),
                    ok && !(long && x == 0.92),
                    "{eid} {kind} {x}"
                );
            }
            let mut cursor = SpawnCursor::new(g, &sampler);
            let progress = t
                .advance_candidate_if(
                    g,
                    &sampler,
                    &mut cursor,
                    &mut || 0.5,
                    &mut |_, _, _| Ok(Some(true)),
                    |route, k| passage::can_start(route, k, world, &[], &[]),
                )
                .unwrap();
            assert!(
                matches!(
                    (progress, ok),
                    (SpawnProgress::Ready(_), true) | (SpawnProgress::Empty, false)
                ),
                "{eid} {kind}"
            );
        }
    }
}

#[test]
fn actual_seifertova_start_in_a_shared_lane_checks_the_approaching_tram_and_deck() {
    use sop_core::traffic::rail_crossing::{left_turn::Course, passage};
    let d = street_driver(TileId(65, 63), "29403192>29403191>0", "sedan", 0.46);
    let world = d.world.as_ref();
    let r = d.traffic.agents()[0].route();
    let p = r.lookahead(0.).p;
    let (s, c) = p.ang.sin_cos();
    let height = world.height(p.x, p.y);
    let can_start =
        |trams: &[_], courses: &[_]| passage::can_start(r, "sedan", world, trams, courses).unwrap();
    assert!(can_start(&[], &[]));
    let here = stopped_tram_on_straight(p.x, p.y, p.ang);
    assert!(!can_start(&here, &[]));
    let behind = stopped_tram_on_straight(p.x - 15. * c, p.y - 15. * s, p.ang);
    let course = |z| Course::new(Some(z), 11., |d| [p.x + (d - 10.) * c, p.y + (d - 10.) * s]);
    assert!(can_start(&behind, &[]));
    assert!(!can_start(&behind, &[course(height)]));
    assert!(can_start(&behind, &[course(height + 6.)]));
}

// Before the 22:30 departure an NPC tram repeatedly met a road user
// at (-11812.60, 693.04). Both directions of Galandova cross a pair of
// tracks between the two one-way carriageways of Makovskeho.
#[test]
fn actual_galandova_both_start_lanes_cross_the_rails_at_the_tile_boundary() {
    use sop_core::traffic::{SpawnKind, SpawnSampler};
    let mut d = street_driver(TileId(22, 55), "26006154>26006156>0", "hatch", 0.2);
    let west = install_neighbour(&mut d.scene, TileId(21, 55));
    let world = &RoadTiles([d.world.as_ref(), west.as_ref()]);
    let g = &d.graph;
    let ids = CityIds::new(g.budget(), 8).unwrap();
    let t = Traffic::new(g, ids, TrafficLimits::default()).unwrap();
    for eid in ["26006156>26006230>0", "26006230>26006156>0"] {
        let sampler = SpawnSampler::new(
            g,
            vec![g.get(eid).unwrap().clone()],
            SpawnKind::Explicit("hatch".into()),
        )
        .unwrap();
        for x in [0.35, 0.5, 0.65] {
            let mut rng = [0.35, x].into_iter();
            let candidate = t
                .prepare_candidate(
                    g,
                    &sampler,
                    &mut || rng.next().unwrap_or(0.7),
                    &mut |_, _, _| true,
                )
                .unwrap()
                .unwrap();
            assert!(
                !candidate.can_start_near_rails(world, &[], &[]).unwrap(),
                "{eid} {x}"
            );
        }
    }
}

#[test]
fn actual_opletalova_truck_advances_across_the_short_middle_lane() {
    use sop_core::traffic::SpawnKind;
    for wet in [0., 1.] {
        for take in [-2231., -2226., -2221., -2216.] {
            let mut draws = [0.35, 0.25, 0.01].into_iter();
            let mut d = spawn_with_neighbours(
                TileId(60, 64),
                &[TileId(60, 63)],
                "8346382207>25655177>0",
                SpawnKind::Explicit("garbage".into()),
                &mut || draws.next().unwrap_or(0.01),
                true,
            );
            let primary = d.world.clone();
            let south = install_neighbour(&mut d.scene, TileId(60, 63));
            let ground = &RoadTiles([&primary, &south]);
            d._roads.record_shared_lanes(ground);
            let _round = d.traffic.configure_refuse(d.actor).unwrap();
            let mut physical = None;
            let mut passed = false;
            for i in 0..1200 {
                d.traffic.track_support(ground).unwrap();
                let a = &d.traffic.agents()[0];
                let c = &a.vehicle().car;
                if c.x >= take {
                    physical = Some(d.actor);
                }
                let v = c.four_wheel().unwrap();
                let rear = (v.axles.front - v.axles.rear) * 0.42;
                let (x, y) = (c.x - rear * c.h.cos(), c.y - rear * c.h.sin());
                let r = a.route();
                let p = r.lookahead(0.).p;
                let gap = (x - p.x).hypot(y - p.y);
                assert_eq!(c.damage, 0.);
                // With the original projection the rear reference moved
                // more than 16 m while the route stopped on the 1.90 m
                // bend. The next 0.41 m lane lies under the overhang.
                if c.y > 2965. {
                    assert!(physical.is_some() && c.speed() > 2.);
                    assert_eq!(
                        r.head().raw().id,
                        "5066391877>12534792700>0",
                        "handoff {take}, wet={wet}"
                    );
                    assert!(gap < 1., "handoff {take}, wet={wet}, gap {gap} at {i}");
                    passed = true;
                    break;
                }
                if physical.is_some() {
                    let req = a.motion_intent();
                    step_driver_on(
                        &mut d.scene,
                        &mut d.traffic,
                        d.actor,
                        ground,
                        &d.input,
                        req,
                        sop_core::vehicle::RoadConditions {
                            wet,
                            ..Default::default()
                        },
                    );
                    drain(&mut d.scene);
                }
                update_beside_tram(
                    &mut d.traffic,
                    &d.graph,
                    physical,
                    ground,
                    &mut || 0.01,
                    None,
                );
            }
            assert!(passed, "handoff {take}, wet={wet}");
        }
    }
}

#[test]
fn actual_ostrovni_roaming_cars_leave_the_narrow_turn_to_assigned_traffic() {
    use sop_core::traffic::SpawnKind;
    let entry = "282761013>25657278>0";
    let narrow = "25657278>2271360532>0";
    let through = "25657278>1636909698>0";
    let id = TileId(56, 61);
    let neighbours = [TileId(56, 62), TileId(55, 61)];
    // The car left the common tram lane for a single two-way lane.
    // Its outside front corner reached the one-way post on the corner.
    let mut draws = [0.35, 0.62, 0.99].into_iter();
    let assigned = spawn_with_neighbours(
        id,
        &neighbours,
        entry,
        SpawnKind::Explicit("classic".into()),
        &mut || draws.next().unwrap_or(0.7),
        true,
    );
    let r = assigned.traffic.agents()[0].route();
    assert_eq!(r.legs()[2].edge().unwrap().raw().id, narrow);
    drop(assigned);
    for wet in [0., 1.] {
        let road = sop_core::vehicle::RoadConditions {
            wet,
            ..Default::default()
        };
        for (draw, kind) in [(0.87081, "classic"), (0.272, "sedan"), (0.624, "van")] {
            for handoff in [0, 110, 180] {
                let mut draws = [0.35, draw, 0.62, 0.99].into_iter();
                let StreetDriver {
                    mut scene,
                    graph,
                    _roads,
                    mut traffic,
                    world,
                    actor,
                    input,
                } = spawn_with_neighbours(
                    id,
                    &neighbours,
                    entry,
                    SpawnKind::Ordinary,
                    &mut || draws.next().unwrap_or(0.7),
                    true,
                );
                let world = world.as_ref();
                let a = &traffic.agents()[0];
                assert_eq!(a.vehicle().car.four_wheel().unwrap().class.body_key(), kind);
                assert_eq!(a.route().legs()[2].edge().unwrap().raw().id, through);
                let mut gap = f64::INFINITY;
                for frame in 0..800 {
                    traffic.track_support(world).unwrap();
                    let physical = (frame >= handoff).then_some(actor);
                    if physical.is_some() {
                        let req = traffic.agents()[0].motion_intent();
                        step_driver_on(&mut scene, &mut traffic, actor, world, &input, req, road);
                        drain(&mut scene);
                    }
                    update_beside_tram(&mut traffic, &graph, physical, world, &mut || 0.7, None);
                    let c = &traffic.agents()[0].vehicle().car;
                    gap = gap.min(post_clearance(c, [-3293.69233, 2385.69386], 0.1));
                    assert_eq!(c.damage, 0., "{kind} handoff {handoff} wet {wet}");
                    if c.y < 2377. {
                        break;
                    }
                }
                let c = &traffic.agents()[0].vehicle().car;
                assert!(
                    gap > 0.25 && c.y < 2377. && c.speed() > 2.,
                    "{kind} handoff {handoff} wet {wet} gap {gap}"
                );
            }
        }
    }
}

#[test]
fn actual_senovazne_offsets_keep_forward_motion_through_a_physics_handoff() {
    // At a 2.25 m offset the connector changes tangent from 0.124 to
    // -0.329 at frame 505. A one-frame backwards step used to start
    // R2 at -54 m/s, reaching the parked row near x=-2281 in 0.62 s.
    for kind in ["sedan", "estate", "classic"] {
        for wet in [0., 1.] {
            for hand in [504, 505, 506] {
                senovazne_handoff(kind, wet, hand, 0.99);
            }
        }
    }
    // The branch to Opletalova also had a shorter backward step.
    senovazne_handoff("sedan", 0., usize::MAX, 0.01);
}

fn senovazne_handoff(kind: &str, wet: f64, hand: usize, turn: f64) {
    use sop_core::{traffic::SpawnKind, vehicle::RoadConditions};
    let mut draws = [0.35, 0.73, turn].into_iter();
    let mut d = spawn_with_neighbours(
        TileId(60, 64),
        &[TileId(59, 63), TileId(60, 63)],
        "25655163>25655180>0",
        SpawnKind::Explicit(kind.into()),
        &mut || draws.next().unwrap_or(turn),
        true,
    );
    let primary = d.world.clone();
    let west = install_neighbour(&mut d.scene, TileId(59, 63));
    let south = install_neighbour(&mut d.scene, TileId(60, 63));
    let world = &RoadTiles([&primary, &west, &south]);
    d._roads.record_shared_lanes(world);
    let straight = turn > 0.5;
    let out = d.traffic.agents()[0].route().legs()[2].edge().unwrap();
    assert_eq!(
        out.raw().id,
        if straight {
            "25655180>8346382207>0"
        } else {
            "25655180>1166042422>0"
        }
    );
    let road = RoadConditions {
        wet,
        ..Default::default()
    };
    let mut shifted = false;
    let mut previous = None::<[f64; 2]>;
    let end = if straight { -2232. } else { -2244. };
    for i in 0..=790 {
        d.traffic.track_support(world).unwrap();
        let a = &d.traffic.agents()[0];
        let c = &a.vehicle().car;
        let forward = c.vx * c.h.cos() + c.vy * c.h.sin();
        assert_eq!(c.damage, 0.);
        if let Some([x, y]) = previous.replace([c.x, c.y]) {
            let (dx, dy) = (c.x - x, c.y - y);
            assert!(
                dx.hypot(dy) <= 10. * DT && dx * c.h.cos() + dy * c.h.sin() >= -1e-6,
                "{kind} wet={wet} hand={hand} frame={i} step={dx},{dy}"
            );
            assert!(
                forward >= 0. && c.speed() < 10.,
                "{kind} wet={wet} hand={hand} frame={i} forward={forward} speed={}",
                c.speed()
            );
        }
        if i < hand && a.source_state().off > 2. {
            shifted = true;
        }
        if c.x > end {
            assert!(shifted);
            if straight {
                assert!(i > hand && c.external_motion.is_some());
            }
            return;
        }
        let physical = (i >= hand).then_some(d.actor);
        if physical.is_some() {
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
        update_beside_tram(
            &mut d.traffic,
            &d.graph,
            physical,
            world,
            &mut || turn,
            None,
        );
    }
    panic!("{kind} wet={wet} hand={hand} failed to clear the connector");
}

#[test]
fn actual_bolzanova_drivers_do_not_circle_on_the_opletalova_crossing() {
    use sop_core::{traffic::SpawnKind, vehicle::RoadConditions};
    for wet in [0., 1.] {
        for (pick, kind) in [(0.25, "sedan"), (0.42, "estate")] {
            for hand in [0, 90, 132] {
                // Both recorded drivers approached from Bolzanova. Their former
                // right turn began with 1.39 m almost opposite the approach
                // and then a 0.41 m exit. Both continued circling the tracks.
                let mut draw = [0.35, pick, 0.40, 0.01].into_iter();
                let mut d = spawn_with_neighbours(
                    TileId(60, 64),
                    &[TileId(60, 63)],
                    "1808613944>25655177>0",
                    SpawnKind::Ordinary,
                    &mut || draw.next().unwrap_or(0.01),
                    true,
                );
                let a = &d.traffic.agents()[0];
                assert_eq!(a.vehicle().car.logical_key(), kind);
                assert_eq!(
                    a.route().legs()[2].edge().unwrap().raw().id,
                    "25655177>8346382207>0"
                );
                let ground = d.world.as_ref();
                let mut cleared = false;
                for i in 0..780 {
                    d.traffic.track_support(ground).unwrap();
                    let a = &d.traffic.agents()[0];
                    let c = &a.vehicle().car;
                    assert_eq!(c.damage, 0.);
                    assert!(
                        c.h.cos() < -0.5,
                        "{kind} handover {hand} wet {wet} turned away at step {i}"
                    );
                    if c.x < -2231. {
                        assert!(i > hand && c.speed() > 2.);
                        let p = a.route().lookahead(0.).p;
                        assert!((c.x - p.x).hypot(c.y - p.y) < 1.);
                        cleared = true;
                        break;
                    }
                    let physical = (i >= hand).then_some(d.actor);
                    if physical.is_some() {
                        let request = a.motion_intent();
                        step_driver_on(
                            &mut d.scene,
                            &mut d.traffic,
                            d.actor,
                            ground,
                            &d.input,
                            request,
                            RoadConditions {
                                wet,
                                ..Default::default()
                            },
                        );
                        drain(&mut d.scene);
                    }
                    update_beside_tram(
                        &mut d.traffic,
                        &d.graph,
                        physical,
                        ground,
                        &mut || 0.01,
                        None,
                    );
                }
                assert!(cleared, "{kind} handover {hand} wet {wet}");
            }
        }
    }
}

#[test]
fn actual_plzenska_lane_change_keeps_the_rear_of_the_tram_clear() {
    use sop_core::{traffic::SpawnKind, vehicle::RoadConditions};
    // The westbound primary gains a third lane. The short connection
    // between its fitted lane paths sent a van into the side of line 9
    // near (-6052.38, 1246.48). Also exercise the other arm of the fork.
    let track = (1209.57_f64 - 1283.58).atan2(-6226.94 + 5864.43);
    let (sin, cos) = track.sin_cos();
    for wet in [0., 1.] {
        for kind in ["van", "sedan", "estate"] {
            for (start, take, exit) in [
                (0.084, -5998., 0.01),
                (0.084, -6024., 0.01),
                (0.084, -6037., 0.01),
                (0.88, -6030., 0.01),
                (0.084, -6030., 0.99),
            ] {
                let mut draw = [0.35, start, exit].into_iter();
                let mut d = spawn_with_neighbours(
                    TileId(45, 57),
                    &[TileId(44, 57)],
                    "331512879>359220356>0",
                    SpawnKind::Explicit(kind.into()),
                    &mut || draw.next().unwrap_or(exit),
                    true,
                );
                let primary = d.world.clone();
                let west = install_neighbour(&mut d.scene, TileId(44, 57));
                let ground = &RoadTiles([&primary, &west]);
                d._roads.record_shared_lanes(ground);
                let next = d.traffic.agents()[0].route().legs()[2].edge().unwrap();
                assert_eq!(
                    next.raw().id,
                    if exit < 0.5 {
                        "359220356>31850569>0"
                    } else {
                        "359220356>4153791498>0"
                    }
                );
                let mut cleared = false;
                for i in 0..680 {
                    d.traffic.track_support(ground).unwrap();
                    let a = &d.traffic.agents()[0];
                    let c = &a.vehicle().car;
                    assert_eq!(c.damage, 0.);
                    // Distance from the innermost corner, not the centre,
                    // to the straight surveyed tram axis on this block.
                    let side = (c.x + 5864.43) * sin - (c.y - 1283.58) * cos;
                    let (s, f) = (c.h - track).sin_cos();
                    let size = c.dimensions();
                    let gap = side - 0.5 * (s.abs() * size.length + f.abs() * size.width);
                    assert!(
                        gap > 1.7,
                        "{kind} wet {wet} start {start} handover {take} step {i} gap {gap}"
                    );
                    if c.x < -6080. {
                        assert!(c.speed() > 5.);
                        cleared = true;
                        break;
                    }
                    let physical = (c.x <= take).then_some(d.actor);
                    if physical.is_some() {
                        let request = a.motion_intent();
                        step_driver_on(
                            &mut d.scene,
                            &mut d.traffic,
                            d.actor,
                            ground,
                            &d.input,
                            request,
                            RoadConditions {
                                wet,
                                ..Default::default()
                            },
                        );
                        drain(&mut d.scene);
                    }
                    update_beside_tram(
                        &mut d.traffic,
                        &d.graph,
                        physical,
                        ground,
                        &mut || exit,
                        None,
                    );
                }
                assert!(cleared, "{kind} handover {take} wet {wet}");
            }
        }
    }
}

#[test]
fn actual_stefanikova_rigid_lorry_backs_clear_of_the_waiting_cab() {
    use sop_core::{
        traffic::{
            MotionIntent,
            rail_crossing::{Corridor, reposition::PullAside},
        },
        vehicle::RoadConditions,
    };
    let h = 1.6064707807661716_f64;
    let lead = (-4421.246085355658, 1519.4089097715919, h);
    let track = |d: f64| [lead.0 + (5.1 + d) * h.cos(), lead.1 + (5.1 + d) * h.sin()];
    let rails: [&[[f64; 2]]; 3] = [
        &[[-4420.29, 1492.62], [-4424.42, 1608.34]],
        &[[-4427.08, 1597.02], [-4423.34, 1492.79]],
        &[[-4420.29, 1492.62], [-4424.04, 1597.17]],
    ];
    for kind in ["garbage", "truck"] {
        for wet in [0., 1.] {
            for pause in [0, 100] {
                let mut d = street_driver(TileId(51, 58), "25675064>25675061>0", kind, 0.5);
                // Pose of the refuse truck after contact with an AI tram.
                let c = &mut d.traffic.vehicle_mut(d.actor).unwrap().car;
                (c.x, c.y, c.h, c.vx, c.vy) = (
                    -4419.120229550145,
                    1533.275694387356,
                    -1.511509018137248,
                    0.,
                    0.,
                );
                c.braking = true;
                let world = d.world.as_ref();
                let road = RoadConditions {
                    wet,
                    ..Default::default()
                };
                let mut turn = None::<PullAside>;
                let mut done = None;
                let mut settled = false;
                for i in 0..1700 {
                    d.traffic.track_support(world).unwrap();
                    let c = &d.traffic.agents()[0].vehicle().car;
                    if i == pause {
                        assert!(rail_gap(c, &rails) < 1.3);
                        let t = PullAside::new(c, track).unwrap();
                        assert!(t.paved(world) && t.clear_exit(rails));
                        assert!(!t.clear_exit([
                            &[track(0.), track(50.)][..],
                            &[[-4419., 1533.], [-4419., 1550.]][..]
                        ]));
                        turn = Some(t);
                    }
                    let mut request = MotionIntent {
                        heading: c.h,
                        target: [c.x, c.y],
                        braking: true,
                        speed: 0.,
                    };
                    if let Some(t) = turn {
                        if let Some(req) = t.pedal(c, world) {
                            assert!(req.speed < 0.);
                            request = req;
                        } else {
                            // A finished manoeuvre is released by the host. Brake
                            // for two more seconds to verify the resting footprint.
                            turn = None;
                            done = Some(i);
                        }
                    }
                    assert_eq!(c.damage, 0.);
                    assert!(c.speed() < 0.7 && gap_to_section(c, lead) > 3.5);
                    if done.is_some_and(|at| i >= at + 120) {
                        assert!(c.speed() < 0.04);
                        assert!(rail_gap(c, &rails) > 1.7);
                        assert!(Corridor::new(c).crossing(rails).is_none());
                        settled = true;
                        break;
                    }
                    step_driver_on(
                        &mut d.scene,
                        &mut d.traffic,
                        d.actor,
                        world,
                        &d.input,
                        request,
                        road,
                    );
                    drain(&mut d.scene);
                }
                assert!(settled, "{kind} wet {wet} brake {pause}");
            }
        }
    }
}

// A sedan at (-2551.3, 2807.5) was turning around in the side arm
// of Jindřišská. The end of the road is over six metres from the
// rails, but the loop went between the lamp and the trolley pole.
#[test]
fn actual_jindrisska_turnaround_reaches_the_track_beyond_the_dead_end() {
    use sop_core::traffic::SpawnKind;
    let mut draws = [0.35, 0.1].into_iter();
    let d = spawn_driver_by(
        TileId(59, 63),
        "25655272>303400857>0",
        SpawnKind::Explicit("sedan".into()),
        &mut || draws.next().unwrap_or(0.96),
    );
    let g = &d.graph;
    let fork = g.get("25655272>303400857>0").unwrap();
    let lead = "303400857>4752631098>0";
    let last = "4752631098>303406585>0";
    let return_lane = "303406585>4752631098>0";
    let next = |draw, ambient| {
        g.next_edge(fork, draw, false, ambient)
            .unwrap()
            .unwrap()
            .raw()
            .id
            .clone()
    };
    let draw = [0.01, 0.99]
        .into_iter()
        .find(|&r| next(r, true) == lead)
        .unwrap();
    // Both arms have a narrow stretch where two-way traffic must take
    // turns. The car reached this dead end from the previous junction.
    d._roads.record_shared_lanes(d.world.as_ref());
    assert_eq!(next(draw, true), "303400857>25655265>0");
    assert_eq!(next(draw, false), lead);
    assert_eq!(
        g.next_edge(g.get(last).unwrap(), 0.5, false, true)
            .unwrap()
            .unwrap()
            .raw()
            .id,
        return_lane
    );
}

#[test]
fn actual_lazarska_traffic_clears_the_kerb_and_living_street_sign() {
    // At Magdalény Rettigové the fallen sign held up three cars
    // and a cyclist. Check both the through movement and the right
    // turn, before and after the approach comes under tyre physics.
    for kind in ["estate", "pickup", "bike"] {
        for (choice, exit) in [
            (0.05, "27024738>27024739>0"),
            (0.9, "27024738>2742486431>0"),
        ] {
            for (handoff, wet) in [(0, 0.), (220, 1.)] {
                lazarska_kerb_pass(kind, choice, exit, handoff, wet);
            }
        }
    }
}

fn lazarska_kerb_pass(kind: &str, choice: f64, exit: &str, handoff: usize, wet: f64) {
    use sop_core::traffic::SpawnKind;
    let north = TileId(56, 61);
    let mut draws = [0.58, 0.45, 0.05].into_iter();
    let mut driver = spawn_with_neighbours(
        TileId(56, 60),
        &[north],
        "25656667>25656665>0",
        SpawnKind::Explicit(kind.into()),
        &mut || draws.next().unwrap_or(choice),
        false,
    );
    let tile = driver.world.clone();
    let north = install_neighbour(&mut driver.scene, north);
    let world = &RoadTiles([&tile, &north]);
    driver._roads.record_shared_lanes(world);
    let mut legs = driver.traffic.agents()[0]
        .route()
        .legs()
        .iter()
        .filter_map(|l| l.edge());
    assert_eq!(legs.nth(1).unwrap().raw().id, "25656665>27024738>0");
    assert_eq!(legs.next().unwrap().raw().id, exit);
    let StreetDriver {
        mut scene,
        graph,
        mut traffic,
        actor,
        input,
        ..
    } = driver;
    let road = sop_core::vehicle::RoadConditions {
        wet,
        ..Default::default()
    };
    for frame in 0..1050 {
        traffic.track_support(world).unwrap();
        let physical = (frame >= handoff).then_some(actor);
        if physical.is_some() {
            let intent = traffic.agents()[0].motion_intent();
            step_driver_on(&mut scene, &mut traffic, actor, world, &input, intent, road);
            drain(&mut scene);
        }
        update_beside_tram(&mut traffic, &graph, physical, world, &mut || choice, None);
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        let gap = post_clearance(c, [-3246.62476, 2175.06016], 0.1);
        assert!(
            gap > 0.08,
            "{kind} {exit} {handoff} frame {frame} gap {gap}"
        );
        assert_eq!(c.damage, 0., "{kind} {exit} {handoff} frame {frame}");
        if (-3246.5..-3237.).contains(&c.x) {
            let (s, f) = c.h.sin_cos();
            let side = 0.5 * c.dimensions().width;
            assert_eq!(
                world.road_at(c.x + s * side, c.y - f * side),
                Some(true),
                "kerb {kind} {exit} {handoff} frame {frame}"
            );
        }
        if c.x < -3264. || c.y > 2186. {
            assert_eq!(a.route().head().raw().id, exit);
            return;
        }
    }
    panic!("failed to pass the junction {kind} {exit} {handoff}");
}

#[test]
fn actual_ae_stays_below_the_far_kerb_after_leaving_opletalova() {
    // The rear reference can reach the exit with the body still
    // diagonally across the street. Follow the actual front axle
    // until the bus is parallel to the façade at the far pavement.
    for wet in [0., 1.] {
        for y in [2936., 2939.9, 2944.] {
            for cap in [None, Some(1.8)] {
                ae_far_kerb(y, cap, wet);
            }
        }
        // The last two stops put the nose just over the edge of
        // the junction. Include a slower crawl after the restart.
        ae_far_kerb(2939.9, Some(9.), wet);
        ae_far_kerb(2943., Some(1.8), wet);
        ae_far_kerb(2944., Some(0.8), wet);
    }
}

fn ae_far_kerb(take: f64, cap: Option<f64>, wet: f64) {
    let BusApproach {
        mut scene,
        graph,
        _roads,
        mut traffic,
        world,
        bus,
    } = bus_approach(
        TileId(60, 64),
        "AE",
        "Náměstí Republiky",
        187.,
        "1166042420>5066391878>0",
    );
    let world = world.as_ref();
    _roads.record_shared_lanes(world);
    let input = actors::Inputs::default();
    let road = sop_core::vehicle::RoadConditions {
        wet,
        ..Default::default()
    };
    scene.prepare_r2_original(1, None, &input).unwrap();
    let mut start = None;
    let mut pause = None;
    let mut checked = false;
    for frame in 0..1800 {
        traffic.track_support(world).unwrap();
        let a = traffic.bus_agent(bus).unwrap();
        let c = &a.vehicle().car;
        if start.is_none() && (c.y >= take || a.requires_physical_turn()) {
            assert!(c.y < 2942., "left turn handoff at {}", c.y);
            start = Some(frame);
        }
        if start.is_some() {
            let mut request = a.motion_intent();
            if cap.is_some() && c.y >= take && pause.is_none() {
                pause = Some(frame + 100);
            }
            if pause.is_some_and(|until| frame < until) {
                request.speed = 0.;
                request.braking = true;
            }
            if let Some(limit) = cap
                && c.y > 2947.
                && c.x > -2219.
                && request.speed > limit
            {
                request.speed = limit;
                request.braking = true;
            }
            let (s, f) = c.h.sin_cos();
            let axles = c.four_wheel().unwrap().axles;
            let x = c.x + f * axles.front + s * axles.track * 0.5;
            let y = c.y + s * axles.front - f * axles.track * 0.5;
            if (-2232.60..-2217.66).contains(&x) {
                checked = true;
                assert_eq!(
                    world.road_at(x, y),
                    Some(true),
                    "wheel at {x},{y} from {take} cap={cap:?} wet={wet}"
                );
            }
            assert_eq!(c.damage, 0.);
            let d = c.dimensions();
            let corner_x = c.x + f * d.length * 0.5 + s * d.width * 0.5;
            let corner_y = c.y + s * d.length * 0.5 - f * d.width * 0.5;
            if (-2232.60..-2217.66).contains(&corner_x) {
                let wall = 2966.18 + 0.12985 * (corner_x + 2217.66);
                assert!(wall - corner_y > 3.5, "from {take} cap={cap:?} wet={wet}");
            }
            if c.x < -2231. {
                assert!(checked && (cap.is_none() || pause.is_some()));
                assert_eq!(a.route().head().raw().id, "25655177>8346382207>0");
                return;
            }
            step_driver_on(&mut scene, &mut traffic, bus, world, &input, request, road);
            drain(&mut scene);
        }
        update_beside_tram(
            &mut traffic,
            &graph,
            start.map(|_| bus),
            world,
            &mut || 0.5,
            None,
        );
    }
    panic!("AE stuck leaving Opletalova from {take} cap={cap:?} wet={wet}");
}

#[test]
fn actual_reckova_collection_truck_clears_the_posts_on_hartigova() {
    // From Rečkova the truck crosses one roadway, the tram and
    // then a second roadway. On a wet night it wedged against the
    // lamp and traction pole with its tail across line 9.
    for wet in [0., 1.] {
        for take in [0., 3459., 3464.] {
            reckova_posts(false, 0.88, take, wet);
        }
        // The middle link can also be the first street of the round.
        for draw in [0.20, 0.42, 0.60, 0.80, 0.999] {
            reckova_posts(true, draw, 0., wet);
        }
    }
}

fn reckova_posts(direct: bool, draw: f64, take: f64, wet: f64) {
    use sop_core::traffic::SpawnKind;
    let id = TileId(70, 66);
    let south = TileId(70, 65);
    let link = "21673416>29527237>0";
    let entry = if direct { link } else { "25973228>21673416>0" };
    let mut draws = [0.35, draw, 0.01].into_iter();
    let (mut driver, tile) = spawn_with_tile(
        id,
        &[south],
        entry,
        SpawnKind::Explicit("garbage".into()),
        &mut || draws.next().unwrap_or(0.01),
        true,
    );
    let primary = driver.world.clone();
    let south = install_neighbour(&mut driver.scene, south);
    let world = &RoadTiles([&primary, &south]);
    driver._roads.record_shared_lanes(world);
    let StreetDriver {
        mut scene,
        graph,
        mut traffic,
        actor,
        input,
        ..
    } = driver;
    let _round = traffic.configure_refuse(actor).unwrap();
    let route = traffic.agents()[0].route();
    let mut legs = route.legs().iter().filter_map(|l| l.edge());
    assert_eq!(legs.nth(usize::from(!direct)).unwrap().raw().id, link);
    assert_eq!(legs.next().unwrap().raw().id, "29527237>12215840815>0");
    if direct {
        let car = &traffic.agents()[0].vehicle().car;
        let along = car.dimensions().length * 0.5;
        let p = route.lookahead(0.).p;
        assert!(
            route.station() + along + (p.x - car.x).hypot(p.y - car.y) <= route.legs()[0].end()
        );
    }
    let (pole, lamp) = install_street_posts(
        &mut scene,
        id,
        tile,
        7,
        Some((57146, [351.72863, 3473.19931])),
    );
    let lamp = lamp.unwrap();
    let [x, y, _] = pole.point();
    let [a, b] = lamp.point();
    assert!((x - 351.16124).hypot(y - 3476.35513) < 0.02);
    assert!((a - 350.92545).hypot(b - 3475.90942) < 0.02);
    let road = sop_core::vehicle::RoadConditions {
        wet,
        ..Default::default()
    };
    let mut physical = None;
    for frame in 0..1200 {
        traffic.track_support(world).unwrap();
        let agent = &traffic.agents()[0];
        let c = &agent.vehicle().car;
        if c.y >= take {
            physical = Some(actor);
        }
        for (post, radius) in [
            ([x, y], 0.18),
            ([a, b], 0.18),
            ([349.21344, 3475.35815], 0.10),
        ] {
            let gap = post_clearance(c, post, radius);
            assert!(
                gap > 0.15,
                "{draw} {take} {wet} frame {frame} gap {gap} at {post:?}"
            );
        }
        assert_eq!(c.damage, 0.);
        if c.x < 334. {
            assert!(physical.is_some() && c.speed() > 2.);
            return;
        }
        if physical.is_some() {
            let request = agent.motion_intent();
            step_driver_on(
                &mut scene,
                &mut traffic,
                actor,
                world,
                &input,
                request,
                road,
            );
            assert_eq!(scene.take_wire_pole_knocks(1).unwrap().records().count(), 0);
            assert_eq!(scene.take_lamp_post_knocks(1).unwrap().records().count(), 0);
            drain(&mut scene);
        }
        update_beside_tram(&mut traffic, &graph, physical, world, &mut || 0.01, None);
    }
    panic!("truck stuck crossing Hartigova {draw} {take} {wet}");
}
