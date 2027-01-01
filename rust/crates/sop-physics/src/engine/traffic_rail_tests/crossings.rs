//! Road queues and departures after a tram hold, replayed with R2.
use super::*;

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
