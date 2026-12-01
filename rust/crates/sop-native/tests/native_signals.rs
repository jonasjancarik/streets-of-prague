//! CPU-only NativeTraffic adapter/controller integration on real mapped lanes.
//! Flat reference support is not a real Prague scene/GPU qualification.
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
use native_traffic::*;
use sop_core::{
    city_identity::CityIds,
    clock::{Clock, ClockOptions, PragueTime},
    network::*,
    play::{Game, Ground},
    traffic::traffic_wanted,
};
use sop_world::MapIndex;
use std::{cell::Cell, sync::Arc};
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn fixture() -> serde_json::Value {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/signals.json.gz")).unwrap(),
    )
    .unwrap()
}
fn setup(f: &serde_json::Value) -> (DriveGraph, DriveBatch, Arc<MapIndex>, CityIds) {
    let mut g = DriveGraph::default();
    let b = g
        .add_batch(serde_json::from_value(f["roads"].clone()).unwrap())
        .unwrap();
    let index = Arc::new(MapIndex::decode(&serde_json::to_vec(&f["index"]).unwrap()).unwrap());
    let ids = CityIds::new(g.budget(), 1024).unwrap();
    (g, b, index, ids)
}
fn frame<'a>(
    game: &'a Game,
    edges: &'a [Arc<DriveEdge>],
    clock: f64,
    off: &'a mut dyn FnMut(f64, f64) -> bool,
) -> Frame<'a> {
    Frame {
        game,
        dt: 1. / 60.,
        clock,
        density: Density {
            graphics: 1. / f64::from(traffic_wanted(43230.).unwrap()),
            country: 1.,
            quiet: false,
        },
        edges: Candidates::Ready(edges),
        offscreen: off,
        profile: Profile::NativeKnownActors,
    }
}
fn spawn_random() -> Vec<f64> {
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "hatch" && c["mode"] == "ordinary")
        .unwrap()["random"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap())
        .collect()
}
#[test]
fn required_source_and_single_use_actual_clock_hold_before_rng_or_agent_changes() {
    let f = fixture();
    let (g, _batch, index, ids) = setup(&f);
    let edges = [Arc::clone(
        g.get(f["first_edge"].as_str().unwrap()).unwrap(),
    )];
    let mut t = NativeTraffic::new(&g, ids.clone(), Limits::default()).unwrap();
    assert!(!t.signal_status().requested);
    t.require_signals();
    let game = Game::default();
    let mut off = |_, _| false;
    let mut input = frame(&game, &edges, 43230., &mut off);
    assert_eq!(
        t.initialize(
            &g,
            &Flat,
            &mut input,
            &mut || panic!("requested missing data consumed RNG"),
            &mut |_| panic!()
        )
        .unwrap()
        .held,
        Some(Held::Signals)
    );
    assert!(!t.initialized());
    assert_eq!(ids.available(), 1024);
    let source = signals::prepare(
        Arc::clone(&index),
        g.budget(),
        f["raw_json"].as_str().unwrap().as_bytes(),
    )
    .unwrap();
    assert!(
        t.install_signals(Arc::clone(&source), &Arc::new((*index).clone()))
            .is_err()
    );
    let other = GraphBudget::new(GraphLimits::default());
    let foreign = signals::prepare(
        Arc::clone(&index),
        &other,
        f["raw_json"].as_str().unwrap().as_bytes(),
    )
    .unwrap();
    assert!(t.install_signals(foreign, &index).is_err());
    assert!(!t.signal_status().ready);
    t.install_signals(Arc::clone(&source), &index).unwrap();
    assert_eq!(
        t.signal_status().source_cpu_bytes,
        source.retained_bytes() + 2 * std::mem::size_of::<usize>()
    );
    assert_eq!(
        t.initialize(
            &g,
            &Flat,
            &mut input,
            &mut || panic!("missing clock consumed RNG"),
            &mut |_| panic!()
        )
        .unwrap()
        .held,
        Some(Held::Signals)
    );
    for bad in [f64::NAN, -1., 604800.] {
        assert!(t.set_signal_time(bad).is_err());
    }
    let values = spawn_random();
    let draws = Cell::new(0);
    let mut random = || {
        let n = draws.get();
        draws.set(n + 1);
        values.get(n).copied().unwrap_or(0.5)
    };
    t.set_signal_time(input.clock).unwrap();
    assert_eq!(
        t.initialize(&g, &Flat, &mut input, &mut random, &mut |_| true)
            .unwrap()
            .spawned,
        1
    );
    let before = serde_json::to_value(t.poses()).unwrap();
    input.dt = 0.;
    assert_eq!(
        t.step(&g, &Flat, &mut input, &mut random, &mut |_| true)
            .unwrap()
            .held,
        Some(Held::Paused)
    );
    assert!(t.signal_status().time_ready);
    input.dt = 1. / 60.;
    assert!(
        t.step(&g, &Flat, &mut input, &mut random, &mut |_| true)
            .unwrap()
            .updated
    );
    assert!(!t.signal_status().time_ready);
    assert_eq!(t.signal_status().last_time, Some(input.clock));
    assert_eq!(t.signal_status().queries.queried, 1);
    let after = serde_json::to_value(t.poses()).unwrap();
    let n = draws.get();
    assert_eq!(
        t.step(
            &g,
            &Flat,
            &mut input,
            &mut || panic!("stale clock consumed RNG"),
            &mut |_| panic!()
        )
        .unwrap()
        .held,
        Some(Held::Signals)
    );
    assert_eq!(serde_json::to_value(t.poses()).unwrap(), after);
    assert_eq!(draws.get(), n);
    assert!(
        t.events().is_empty() && t.honk_origins().is_empty(),
        "held signal input replayed prior source events"
    );
    t.set_signal_time(input.clock + 1.).unwrap();
    assert!(
        t.step(&g, &Flat, &mut input, &mut random, &mut |_| true)
            .is_err()
    );
    assert_eq!(serde_json::to_value(t.poses()).unwrap(), after);
    assert_eq!(t.fault(), None);
    assert_ne!(after, before);
    t.set_signal_time(input.clock).unwrap();
    t.install_signals(Arc::clone(&source), &index).unwrap();
    assert!(
        t.signal_status().time_ready,
        "idempotent same-owner install discarded pending clock"
    );
    let replacement = signals::prepare(
        index.clone(),
        g.budget(),
        f["raw_json"].as_str().unwrap().as_bytes(),
    )
    .unwrap();
    assert!(t.install_signals(replacement, &index).is_err());
    assert_eq!(t.signal_status().supplied_time, Some(input.clock));
}
#[test]
fn actual_native_ordinary_agent_stops_for_real_mapped_red_and_resumes_source_green() {
    let f = fixture();
    let (g, _batch, index, ids) = setup(&f);
    let edge = Arc::clone(g.get(f["first_edge"].as_str().unwrap()).unwrap());
    let edges = [edge.clone()];
    let source = signals::prepare(
        index.clone(),
        g.budget(),
        f["raw_json"].as_str().unwrap().as_bytes(),
    )
    .unwrap();
    let mut t = NativeTraffic::new(&g, ids, Limits::default()).unwrap();
    t.require_signals();
    t.install_signals(source.clone(), &index).unwrap();
    let mut clock = Clock::new(
        ClockOptions::default(),
        PragueTime {
            day: 0,
            seconds: 43230.,
        },
    );
    let mut game = Game::default();
    game.car_support.track(&Flat, game.car.x, game.car.y);
    let hosts = HostSnapshot::from_values([
        Some(
            ExternalBody::from_car(
                BodyKey::Foreground,
                &game.car,
                &game.car_support,
                sop_core::driving::native_coast::moving(&game.car),
                false,
                game.driving,
            )
            .unwrap(),
        ),
        None,
    ])
    .unwrap();
    let admission = VehicleAdmission {
        wardrobe: Default::default(),
        spare_ejections: 7,
    };
    let mut off = |_, _| false;
    let values = spawn_random();
    let mut n = 0;
    let mut random = || {
        let value = values.get(n).copied().unwrap_or(0.5);
        n += 1;
        value
    };
    let mut input = frame(&game, &edges, clock.t, &mut off);
    t.set_signal_time(clock.t).unwrap();
    assert_eq!(
        t.initialize(&g, &Flat, &mut input, &mut random, &mut |_| true)
            .unwrap()
            .spawned,
        1
    );
    let id = t.agents()[0].vehicle().id();
    let sig = source.catalogue().signal(&edge.raw().id).unwrap();
    let stop = edge.path().length() - sig.stop;
    let mut stopped = false;
    let mut resumed = false;
    let mut stopped_at = 0.;
    let mut stopped_position = None;
    for _ in 0..2400 {
        input.clock = clock.t;
        t.set_signal_time(clock.t).unwrap();
        assert!(
            t.step_owned_with_vehicles(
                &g,
                &Flat,
                &mut input,
                std::iter::empty(),
                &[],
                &mut random,
                admission,
                &mut |_| true,
                &hosts
            )
            .unwrap()
            .updated
        );
        assert_eq!(t.agents().len(), 1);
        let a = &t.agents()[0];
        assert_eq!(
            a.vehicle().id(),
            id,
            "signal recycled or replaced actual actor"
        );
        let show = source
            .catalogue()
            .light(sig.junction, sig.phase, clock.t)
            .unwrap();
        if show == sop_core::signals::Light::Red
            && a.speed() < 0.1
            && a.route().head().serial() == edge.serial()
        {
            assert!(
                a.route().station() + a.vehicle().car.dimensions().length / 2. <= stop + 0.5,
                "agent crossed its real stop line at red"
            );
            assert_eq!(t.signal_status().queries.held, 1);
            assert_eq!(t.signal_status().queries.stopping, 1);
            stopped = true;
            stopped_at = clock.t;
            stopped_position = Some([a.vehicle().car.x, a.vehicle().car.y]);
        }
        if stopped
            && show == sop_core::signals::Light::Green
            && a.speed() > 1.
            && a.route().station() > stop
        {
            assert!(clock.t > stopped_at);
            let p = stopped_position.unwrap();
            assert!((a.vehicle().car.x - p[0]).hypot(a.vehicle().car.y - p[1]) > 1.);
            resumed = true;
            break;
        }
        clock.advance(input.dt);
    }
    assert!(
        stopped,
        "actual ordinary AI never reached its mapped red stop"
    );
    assert!(
        resumed,
        "same ordinary actor failed to resume after actual source green"
    );
}
