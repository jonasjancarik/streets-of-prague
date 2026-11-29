use serde::Deserialize;
use sop_core::interaction::{self, Door, Vehicle, VehicleGeometry};
#[derive(Deserialize)]
struct DoorPoints {
    door: Door,
    seat: [f64; 2],
    beside: [f64; 2],
    goal: [f64; 2],
}
#[derive(Deserialize)]
struct Exit {
    speed: f64,
    door: Option<Door>,
}
#[derive(Deserialize)]
struct Case {
    geometry: VehicleGeometry,
    pose: [f64; 3],
    walker: [f64; 2],
    walker_height: Option<f64>,
    vehicle_height: Option<f64>,
    obstacles: Vec<[f64; 4]>,
    doors: Vec<DoorPoints>,
    gap: f64,
    apart: bool,
    reachable: bool,
    selected: Option<Door>,
    goal: Option<[f64; 2]>,
    exits: Vec<Exit>,
}
#[derive(Deserialize)]
struct Golden {
    hatch: VehicleGeometry,
    cases: Vec<Case>,
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}
fn point(a: [f64; 2], b: [f64; 2]) {
    near(a[0], b[0]);
    near(a[1], b[1]);
}
#[test]
fn source_real_doors_reach_goals_height_separation_and_exit_order() {
    let fixture: Golden =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/interaction.json")).unwrap();
    let hatch = VehicleGeometry::default();
    near(hatch.length, fixture.hatch.length);
    near(hatch.width, fixture.hatch.width);
    assert_eq!(hatch.doors, fixture.hatch.doors);
    for (i, c) in fixture.cases.into_iter().enumerate() {
        let v = Vehicle {
            x: c.pose[0],
            y: c.pose[1],
            h: c.pose[2],
            speed: 0.,
            geometry: &c.geometry,
        };
        let blocked = |p: [f64; 2]| {
            [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                .iter()
                .any(|d| {
                    c.obstacles.iter().any(|[x0, y0, x1, y1]| {
                        p[0] + d[0] - v.x >= *x0
                            && p[0] + d[0] - v.x <= *x1
                            && p[1] + d[1] - v.y >= *y0
                            && p[1] + d[1] - v.y <= *y1
                    })
                })
        };
        near(v.gap(c.walker), c.gap);
        assert_eq!(
            interaction::apart(c.walker_height, c.vehicle_height),
            c.apart
        );
        assert_eq!(
            interaction::reachable(v, c.walker, c.walker_height, c.vehicle_height),
            c.reachable,
            "case {i} gap {} source {} pose {:?} point {:?}",
            v.gap(c.walker),
            c.gap,
            c.pose,
            c.walker
        );
        for d in c.doors {
            point(v.seat(d.door), d.seat);
            point(v.beside(d.door, 0.55), d.beside);
            point(v.goal(d.door, c.walker), d.goal);
        }
        let selected = v.entry_door(c.walker, blocked);
        assert_eq!(
            selected,
            c.selected,
            "case {i} pose {:?} walker {:?}: {:?}",
            c.pose,
            c.walker,
            c.geometry
                .doors
                .iter()
                .map(|&d| {
                    let p = v.beside(d, 0.55);
                    (d.n, p, (p[0] - c.walker[0]).hypot(p[1] - c.walker[1]))
                })
                .collect::<Vec<_>>()
        );
        if let Some(d) = selected {
            point(v.goal(d, c.walker), c.goal.unwrap());
        }
        for e in c.exits {
            assert_eq!(
                Vehicle {
                    speed: e.speed,
                    ..v
                }
                .exit_door(blocked),
                e.door
            );
        }
    }
}

#[test]
fn game_consumes_door_plans_and_preserves_source_reach_and_exit_order() {
    use sop_core::{
        driving::Car,
        play::{Game, Ground},
        player::Walker,
    };
    struct Street {
        left_wall: bool,
        right_wall: bool,
    }
    impl Ground for Street {
        fn height(&self, x: f64, y: f64) -> f64 {
            2. + 0.03 * x + 0.02 * y
        }
        fn solid(&self, _: f64, y: f64) -> bool {
            (self.left_wall && y > 1.2) || (self.right_wall && y < -1.2)
        }
    }
    let clear = Street {
        left_wall: false,
        right_wall: false,
    };
    let mut g = Game::default();
    g.car = Car::new(0., 0., 0.);
    g.walker = Walker {
        x: 4.,
        ..Default::default()
    };
    assert!(g.interaction_plan(&clear).is_none());
    assert!(!g.interact_quick(&clear));
    g.walker.x = 3.75;
    assert!(matches!(
        g.interaction_plan(&clear),
        Some(interaction::Plan::Enter { .. })
    ));
    assert!(g.interact_quick(&clear));
    let only_right = Street {
        left_wall: true,
        right_wall: false,
    };
    let plan = g.interaction_plan(&only_right).unwrap();
    let interaction::Plan::Exit { approach, .. } = plan else {
        panic!("not exit");
    };
    assert_eq!(approach.door.n, 2);
    assert!(g.interact_quick(&only_right));
    point([g.walker.x, g.walker.y], approach.beside);
    assert!(!only_right.solid(g.walker.x, g.walker.y));
    near(
        g.walker_support.height.unwrap(),
        only_right.height(g.walker.x, g.walker.y),
    );
    g.driving = true;
    let blocked = Street {
        left_wall: true,
        right_wall: true,
    };
    assert!(g.interaction_plan(&blocked).is_none());
    assert!(!g.interact_quick(&blocked));
    // Safe doors use the source 2.5 m/s limit; the earlier MVP rejected >1 m/s.
    g.car.vx = 2.5;
    assert!(g.interaction_plan(&clear).is_some());
    g.car.vx = 2.50001;
    assert!(g.interaction_plan(&clear).is_none());
}

#[test]
fn exit_uses_occupied_car_support_without_loading_the_hidden_walker_location() {
    use sop_core::{
        driving::Car,
        play::{Game, Ground},
        player::Walker,
    };
    struct Loaded;
    impl Ground for Loaded {
        fn ready(&self, x: f64, _: f64) -> bool {
            x >= 0.
        }
        fn height(&self, x: f64, _: f64) -> f64 {
            assert!(x >= 0., "queried retired hidden-walker tile");
            3.
        }
        fn solid(&self, x: f64, _: f64) -> bool {
            assert!(x >= 0.);
            false
        }
    }
    let mut g = Game::default();
    g.car = Car::new(10., 0., 0.);
    g.walker = Walker {
        x: -100.,
        y: -100.,
        ..Default::default()
    };
    g.driving = true;
    assert!(matches!(
        g.interaction_plan(&Loaded),
        Some(interaction::Plan::Exit { .. })
    ));
    assert!(g.interact_quick(&Loaded));
    assert!(g.walker.x >= 0.);
    assert_eq!(g.walker_support.height, Some(3.));
}

#[test]
fn enter_source_no_door_fallback_accepts_moving_car_with_down_gate() {
    use sop_core::{
        driving::Car,
        play::{Game, Ground},
        player::Walker,
    };
    struct Boxed;
    impl Ground for Boxed {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, y: f64) -> bool {
            y.abs() > 1.
        }
    }
    let mut g = Game::default();
    g.car = Car::new(0., 0., 0.);
    g.walker = Walker {
        x: 3.4,
        ..Default::default()
    };
    assert!(matches!(
        g.interaction_plan(&Boxed),
        Some(interaction::Plan::Enter { approach: None, .. })
    ));
    assert!(g.interact_quick(&Boxed));
    g.driving = false;
    g.car.vx = 1.01;
    assert!(g.interaction_plan(&Boxed).is_some());
    g.car.vx = 0.;
    g.walker.down = 1.;
    assert!(g.interaction_plan(&Boxed).is_none());
    let mut malformed = VehicleGeometry::default();
    malformed.doors.swap(0, 1);
    assert!(!malformed.valid());
}
