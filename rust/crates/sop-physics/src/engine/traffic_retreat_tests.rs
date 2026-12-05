//! Actual Elišky Peškové road and Source policy through the sole finite body.
use super::*;
use sop_core::traffic::{
    MotionIntent, Obstacle, ObstacleKind, SignalAhead, SpawnKind, SpawnOutcome, SpawnSampler,
};

#[test]
fn actual_elisky_source_rear_clearance_reverse_stop_forward_keeps_same_body() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let tile_id = TileId(51, 60);
    let raw: serde_json::Value =
        serde_json::from_slice(&ready(files.read("tiles/51_60.json")).unwrap()).unwrap();
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, tile_id))
        .unwrap()
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    let world = tile.world.as_ref();
    let mut graph = DriveGraph::default();
    let _roads = graph
        .add_batch(serde_json::from_value(raw["drive"].clone()).unwrap())
        .unwrap();
    let edge = graph
        .edges()
        .iter()
        .find(|e| e.raw().id == "25674995>21713478>0")
        .unwrap()
        .clone();
    let sampler =
        SpawnSampler::new(&graph, vec![edge], SpawnKind::Explicit("hatch".into())).unwrap();
    let ids = CityIds::new(graph.budget(), 1024).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), TrafficLimits::default()).unwrap();
    traffic
        .prepare_controller(&graph, ControllerLimits::default())
        .unwrap();
    let mut draws = 0;
    let mut random = || {
        draws += 1;
        0.25
    };
    let actor = match traffic
        .spawn(
            &graph,
            &sampler,
            &mut random,
            &mut |_, _, _| true,
            &mut |_| true,
        )
        .unwrap()
    {
        SpawnOutcome::Spawned(id) => id,
        other => panic!("actual road constructor: {other:?}"),
    };
    traffic.track_support(world).unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Box::new(
        Scene::new(
            1,
            index,
            assets,
            Limits {
                shape_bytes: R2_SHAPE_BYTES,
                ..Default::default()
            },
        )
        .unwrap(),
    );
    scene.configure_r2_budget().unwrap();
    let ticket = Ticket {
        tile: tile_id,
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene
        .install(
            1,
            ticket,
            Cooked::prepare(
                tile.physics.as_ref().unwrap().as_ref().unwrap(),
                CookLimits::default(),
                || false,
            )
            .unwrap(),
        )
        .unwrap();
    let input = actors::Inputs::default();
    let initial = traffic.agents()[0].motion_intent();
    let reverse = MotionIntent {
        speed: -1.2,
        ..initial
    };
    let mut cycle =
        sop_core::driving::Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 0., 0., 0.)
            .unwrap();
    cycle
        .seat_cycle(sop_core::crowd::Look::SOURCE_SELF)
        .unwrap();
    assert!(
        matches!(
            ridden::controls(&cycle, Some(driver::Intent::Traffic(reverse))),
            Err(Error::Invalid)
        ),
        "a signed retreat must refuse a cycle visibly"
    );
    assert!(
        matches!(
            ridden::controls(
                &traffic.agents()[0].vehicle().car,
                Some(driver::Intent::Traffic(MotionIntent {
                    speed: -1.3,
                    ..initial
                }))
            ),
            Err(Error::Invalid)
        ),
        "retreat cannot exceed the Source bound"
    );
    let mut intent = MotionIntent {
        speed: 0.,
        braking: true,
        ..initial
    };
    let mut body = None;
    let mut credit = |obstacles: &[Obstacle], stopped: bool| {
        {
            let v = traffic.vehicle_mut(actor).unwrap();
            let prepared = vec![Some(ridden::Prepared {
                matrix: matrix(v, world),
                vehicle: v,
                intent: Some(driver::Intent::Traffic(intent)),
            })];
            scene.set_r2_ridden_footprints(&prepared).unwrap();
            scene.prepare_r2_original(1, None, &input).unwrap();
            scene.prepare_r2_ridden(1, &prepared, &[]).unwrap();
        }
        {
            let v = traffic.vehicle_mut(actor).unwrap();
            let m = matrix(v, world);
            let mut borrowed = vec![Some(ridden::Input {
                vehicle: v,
                matrix: m,
                intent: Some(driver::Intent::Traffic(intent)),
            })];
            scene
                .run_r2_without_original(1, None, &input, Default::default(), &mut borrowed)
                .unwrap();
        }
        let state = scene.r2_status();
        let row = &state["nearby_four_wheel"][0];
        assert_eq!(row["id"], serde_json::to_value(actor).unwrap());
        if let Some(old) = &body {
            assert_eq!(old, &row["body_handle"]);
        } else {
            body = Some(row["body_handle"].clone());
        }
        let c = &traffic.agents()[0].vehicle().car;
        assert!(c.physical.is_none());
        assert_eq!(c.external_motion.unwrap().sequence, scene.steps());
        let frozen = (c.x, c.y, c.h, c.vx, c.vy, c.origin, c.axes);
        let mut near = |_, _, out: &mut ObstacleBuffer| {
            for &o in obstacles {
                out.push(o)?;
            }
            Ok(())
        };
        let mut signal = |_: &sop_core::routing::Route, _, _| {
            Ok(SignalAhead {
                distance: if stopped { 0. } else { f64::INFINITY },
                held: stopped,
            })
        };
        let mut source = ControllerInputs {
            near: &mut near,
            parked_cars:None, external_cars: &[],
            emergencies: &[],
            signals: SignalProvider::Query(&mut signal),
        };
        traffic
            .update_guarded_with_external(
                &graph,
                DT,
                &mut source,
                &mut random,
                &mut |_| true,
                &mut |_| true,
            )
            .unwrap();
        let a = &traffic.agents()[0];
        let c = &a.vehicle().car;
        assert_eq!(
            (c.x, c.y, c.h, c.vx, c.vy, c.origin, c.axes),
            frozen,
            "Source clearance/policy cannot move its finite chassis"
        );
        intent = a.motion_intent();
        let ctl = ridden::controls(c, Some(driver::Intent::Traffic(intent)))
            .unwrap()
            .unwrap();
        if intent.speed < 0. {
            assert!((-1.2..0.).contains(&intent.speed));
            assert!(!ctl.handbrake && ctl.cap.is_none());
            assert!(
                (intent.target[0] - c.x) * c.h.cos() + (intent.target[1] - c.y) * c.h.sin() < 0.,
                "reverse preview must be behind the actual body"
            );
        }
        let result = (
            [c.x, c.y],
            c.vx * c.h.cos() + c.vy * c.h.sin(),
            intent,
            a.route().station(),
        );
        drain(&mut scene);
        traffic.track_support(world).unwrap();
        result
    };
    let mut start = credit(&[], true);
    for _ in 0..59 {
        start = credit(&[], true);
    }
    assert!(start.1.abs() < 0.1);
    let heading = initial.heading;
    let forward = [heading.cos(), heading.sin()];
    // Controlled Source obstacle inputs, on the captured road: a standing
    // player ahead, then a rear person in the existing clearance exclusion.
    // This is a policy/physical-body test, not a mapped object identity claim.
    let player = Obstacle {
        x: start.0[0] + forward[0] * 3.6,
        y: start.0[1] + forward[1] * 3.6,
        z: None,
        r: 0.35,
        vx: 0.,
        vy: 0.,
        kind: ObstacleKind::Player,
        car_key: None,
        piece_key: None,
    };
    let rear = Obstacle {
        x: start.0[0] - forward[0] * 2.,
        y: start.0[1] - forward[1] * 2.,
        kind: ObstacleKind::Person,
        ..player
    };
    // Let Source's genuine wait/honk/around policy become eligible; never seed
    // its private timer. The real 7m street has room for its passing decision.
    for _ in 0..600 {
        let s = credit(&[player, rear], false);
        assert_eq!(
            s.2.speed, 0.,
            "actual Source rear blocker must veto retreat"
        );
        assert!(
            (s.0[0] - start.0[0]).hypot(s.0[1] - start.0[1]) < 0.1,
            "same body must stay stopped behind the actual obstruction"
        );
    }
    let mut backed = 0.;
    let mut reverse_speed: f64 = 0.;
    let mut reverse_requests = 0;
    let mut final_station = start.3;
    for _ in 0..360 {
        let s = credit(&[player], false);
        if s.2.speed < 0. {
            reverse_requests += 1;
        }
        reverse_speed = reverse_speed.min(s.1);
        backed = (start.0[0] - s.0[0]) * forward[0] + (start.0[1] - s.0[1]) * forward[1];
        final_station = s.3;
        if backed > 0.8 {
            break;
        }
    }
    assert!(
        reverse_requests > 12,
        "genuine Source request must survive normal reverse-gear engagement: distance={backed}, speed={reverse_speed}, requests={reverse_requests}"
    );
    assert!(
        backed > 0.8 && reverse_speed < -0.25,
        "actual reverse: distance={backed}, speed={reverse_speed}, requests={reverse_requests}"
    );
    assert!(
        final_station < start.3,
        "route cursor follows actual physical reverse"
    );
    let mut stopped = credit(&[], true);
    for _ in 0..179 {
        stopped = credit(&[], true);
    }
    assert!(stopped.1.abs() < 0.15);
    let mut continued = stopped;
    for _ in 0..240 {
        continued = credit(&[], false);
    }
    let advanced =
        (continued.0[0] - stopped.0[0]) * forward[0] + (continued.0[1] - stopped.0[1]) * forward[1];
    assert!(
        advanced > 2. && continued.1 > 0.3,
        "same reverse gear must recover forward: {advanced}, {}",
        continued.1
    );
    assert!(ids.is_live(actor));
    eprintln!(
        "actual Elisky: rear veto600 credits including real Source wait/honk, reverse={backed:.3}m/{reverse_speed:.3}m/s, requests={reverse_requests}, forward={advanced:.3}m; same fullID/body; Source draws={draws}"
    );
}
