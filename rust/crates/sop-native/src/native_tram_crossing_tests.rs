//! Exercise an actual three-way conflict on the source line geometry.
//! Traffic times and train placement are local to this CPU fixture.

use super::{Empty, GraphBudget, PreparedService, Service};
use sop_core::{
    clock::Clock,
    trams::{
        HALF, Kind, Part, SECTION,
        manual::{Controls, Drive, TrackNet},
    },
};
use std::sync::Arc;

#[test]
fn actual_line9_t15_clears_andels_triple_crossing_without_ghosting() {
    let Some(public) = std::env::var_os("SOP_NATIVE_PUBLIC") else {
        eprintln!("Anděl crossing requires SOP_NATIVE_PUBLIC");
        return;
    };
    let root = std::path::PathBuf::from(public).join("data/praha_now");
    let budget = GraphBudget::new(Default::default());
    let index = Arc::new(
        sop_world::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap(),
    );
    let bytes = std::fs::read(root.join("lines.json")).unwrap();
    let document = sop_world::timetables::parse_trams(&bytes, Default::default()).unwrap();
    let prepared =
        PreparedService::prepare_all(index, &document, &bytes, &budget, &|| false).unwrap();
    let lines: Vec<_> = ["9", "10", "15"]
        .map(|number| {
            prepared
                .lines
                .iter()
                .find(|line| line.reference == number)
                .unwrap()
                .clone()
        })
        .into();
    let net = TrackNet::new(&lines, &budget).unwrap();
    let mut clock = Clock {
        t: 127230.,
        linked_time: false,
    };
    let mut service = Service::new_all(lines, &budget, &clock, &mut || 0.1).unwrap();
    let ids = [0, 1, 2].map(|i| service.actors().iter().find(|v| v.line == i).unwrap().id);
    let at = [-4410.36, 1379.54];
    // Freeze the remaining timetable outside the junction so only the
    // three specified trains can affect the outcome.
    for id in service.actors().iter().map(|v| v.id).collect::<Vec<_>>() {
        let v = service.actor_mut(id).unwrap();
        v.station = 640.;
        v.dwell = 90.;
        v.pending = 0.;
    }
    for (i, (front, speed)) in [(7806.15, 0.), (36926., 4.1), (8310., 6.)]
        .into_iter()
        .enumerate()
    {
        let halt = service.lines()[i]
            .halts
            .iter()
            .position(|h| h.station > front)
            .unwrap();
        let car = service.actor_mut(ids[i]).unwrap();
        car.station = front - HALF;
        car.speed = speed;
        car.halt = halt;
        car.dwell = if i == 0 { 1. } else { 0. };
    }
    let id = ids[0];
    let car = service.actor_mut(id).unwrap();
    car.rider = true;
    assert_eq!(car.kind, Kind::T15);
    let car = service.actor(id).unwrap();
    assert_eq!(service.lines()[0].halts[car.halt].name, "Anděl");
    let (drive, _) = Drive::lay(&service.lines()[0], car.station, &net, &budget).unwrap();
    service.start_duty(id, drive).unwrap();
    service
        .actor_mut(id)
        .unwrap()
        .manual
        .as_mut()
        .unwrap()
        .duty
        .as_mut()
        .unwrap()
        .exchanged = true;
    let dt = 1. / 60.;
    let mut waited = [false; 2];
    let mut min_clear = [f64::INFINITY; 2];
    for _ in 0..(60 * 42) {
        clock.t += dt;
        service
            .drive_steps(
                dt,
                Some(id),
                Controls {
                    movement: 1.,
                    ..Default::default()
                },
                &net,
            )
            .unwrap();
        service
            .update(&clock, dt, at, 350., &Empty, false, &mut || 0.1)
            .unwrap();
        let cab = service.actor(id).unwrap();
        assert_eq!(cab.manual.as_ref().unwrap().hit, 0.);
        for (i, &other) in ids[1..].iter().enumerate() {
            let car = service.actor(other).unwrap();
            assert_eq!(car.ghost, 0.);
            waited[i] |= car.wait_for == Some(id) && car.speed < 0.1;
            for a in cab.parts {
                for b in car.parts {
                    min_clear[i] = min_clear[i].min(clearance(a, b)).min(clearance(b, a));
                }
            }
        }
    }
    let front = ids.map(|id| service.actor(id).unwrap().station + HALF);
    assert_eq!(waited, [true, true]);
    assert!(
        front[0] > 7895. && front[1] > 36981. && front[2] > 8384.,
        "fronts {front:?}"
    );
    assert!(
        min_clear.iter().all(|d| *d > 2.5),
        "clearance {min_clear:?}"
    );
}

// Distance from each end of one rigid section to the other centreline.
fn clearance(a: Part, b: Part) -> f64 {
    let (s, c) = b.angle.sin_cos();
    let half = SECTION / 2.;
    [-half, half]
        .into_iter()
        .map(|d| {
            let x = a.x + d * a.angle.cos() - b.x;
            let y = a.y + d * a.angle.sin() - b.y;
            let along = x * c + y * s;
            (along - along.clamp(-half, half)).hypot(y * c - x * s)
        })
        .fold(f64::INFINITY, f64::min)
}
