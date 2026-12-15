use sop_core::{
    funicular::{State, run_time},
    play::Ground,
};
use sop_world::{
    asset_hash::sha256,
    models::funicular::{CPU_CREDIT, GPU_LIMIT, Prepared},
};
// Diagnostic support function exercises readiness/grade math; it is never a live
// world fallback and does not qualify streamed terrain or ordinary access.
struct Grade(bool);
impl Ground for Grade {
    fn ready(&self, _x: f64, _y: f64) -> bool {
        self.0
    }
    fn height(&self, x: f64, _y: f64) -> f64 {
        -x * 0.25
    }
    fn solid(&self, _x: f64, _y: f64) -> bool {
        false
    }
}
#[test]
#[ignore = "requires explicit actual Source bank/index, not synthetic model fixtures"]
fn actual_source_routes_models_station_lifecycle_and_missing_support() {
    let bank =
        std::fs::read(std::env::var_os("SOP_FUNICULAR_CACHE").expect("actual funicular bank"))
            .unwrap();
    let index =
        std::fs::read(std::env::var_os("SOP_FUNICULAR_INDEX").expect("actual index")).unwrap();
    let p = Prepared::decode(&bank, sha256(&index)).unwrap();
    assert_eq!(p.metadata.pages.len(), 7);
    assert_eq!(p.cars.len(), 3);
    assert_eq!(p.metadata.lines[0].spec.name, "Lanová dráha na Petřín");
    assert_eq!(p.metadata.lines[0].stops[0].name, "Újezd");
    assert!(p.retained_bytes() + bank.len() < CPU_CREDIT);
    assert!((p.vertices.len() * 40 + p.indices.len() * 4 + 8 * 144) as u64 <= GPU_LIMIT);
    let mut state = State::default();
    state.update(&p.metadata.lines, &p.cars, 7. * 3600., &Grade(false));
    assert!(!state.poses[0].visible);
    assert!(!state.board(0));
    state.update(&p.metadata.lines, &p.cars, 7. * 3600., &Grade(true));
    assert_eq!(state.poses[0].stop, Some(0));
    assert_eq!(state.poses[1].stop, Some(2));
    assert_eq!(state.poses[0].point, [-4441.99, 2561.]);
    assert!(state.board(0));
    assert!(!state.board(1));
    assert!(state.can_leave());
    assert_eq!(state.rider, Some(0));
    assert_eq!(state.scale, 1.);
    let line = &p.metadata.lines[0];
    let mid = line.mid.unwrap();
    let first = run_time(mid, line.spec.speed, line.spec.acc);
    let moving = 7. * 3600. + line.spec.end_wait + first / 2.;
    state.update(&p.metadata.lines, &p.cars, moving, &Grade(true));
    assert!(!state.can_leave());
    let before = state.poses;
    state.update(&p.metadata.lines, &p.cars, moving, &Grade(true));
    assert_eq!(
        serde_json::to_value(state.poses).unwrap(),
        serde_json::to_value(before).unwrap()
    );
    for _ in 0..300 {
        state.speed_up(1. / 60., true);
    }
    assert_eq!(state.scale, 6.);
    let (pose, velocity) = state.seat().unwrap();
    assert_eq!(pose.point, state.poses[0].point);
    assert_eq!(velocity, [pose.velocity[0] * 6., pose.velocity[1] * 6.]);
    state.update(
        &p.metadata.lines,
        &p.cars,
        7. * 3600. + line.spec.end_wait + first + 1.,
        &Grade(true),
    );
    assert_eq!(state.poses[0].stop, Some(1));
    assert_eq!(
        state.poses[1].stop, None,
        "inherited Source mirrored middle-stop detection remains explicit"
    );
    let end = 7. * 3600.
        + line.spec.end_wait
        + first
        + line.spec.mid_wait
        + run_time(line.length - mid, line.spec.speed, line.spec.acc)
        + 1.;
    state.update(&p.metadata.lines, &p.cars, end, &Grade(true));
    assert_eq!(state.poses[0].stop, Some(2));
    assert!(state.can_leave());
    assert!(state.leave());
    assert!(!state.leave());
    assert_eq!((state.boardings, state.alightings), (1, 1));
    assert_eq!(state.scale, 1.);
    state.update(&p.metadata.lines, &p.cars, 0., &Grade(true));
    assert!(!state.poses[0].open);
    assert!(!state.board(0));
    // Source's half-metre test follows the surveyed stop, not the
    // mirrored pause. The downhill cabin changes each half-cycle.
    let lines = &p.metadata.lines;
    for (time, uphill, downhill) in [(25350., 0, 1), (25584., 1, 0)] {
        state.update(lines, &p.cars, time, &Grade(true));
        let up = state.poses[uphill];
        let down = state.poses[downhill];
        assert_eq!((up.stop, down.stop), (Some(1), None));
        assert_eq!(state.near(lines, &p.cars, up.point, false), Some(uphill));
        assert!(!state.board(downhill));
        assert!(state.board(uphill) && state.can_leave() && state.leave());
    }
    assert!(!lines[1].spec.ticket);
    state.update(lines, &p.cars, 37799., &Grade(true));
    let bottom = state.poses[2].point;
    assert_eq!(state.near(lines, &p.cars, bottom, true), Some(2));
    assert_eq!(state.near(lines, &p.cars, bottom, false), None);
    assert!(!state.board(2));
    state.update(lines, &p.cars, 37800., &Grade(true));
    assert!(state.board(2));
    state.update(lines, &p.cars, 37860., &Grade(true));
    assert!(!state.can_leave());
    state.update(lines, &p.cars, 37920., &Grade(true));
    assert_eq!(state.poses[2].stop, Some(1));
    assert!(state.can_leave() && state.leave());
    let id = p.identity();
    assert!(p.owns(&id));
    assert!(!Prepared::decode(&bank, sha256(&index)).unwrap().owns(&id));
    let mut corrupt = bank.clone();
    let last = corrupt.len() - 1;
    corrupt[last] ^= 1;
    assert!(Prepared::decode(&corrupt, sha256(&index)).is_err());
    assert!(Prepared::decode(&bank, [0; 32]).is_err());
    println!(
        "Actual funicular bank: bytes={} vertices={} indices={}, three real routes/owners; no device/terrain acceptance",
        bank.len(),
        p.vertices.len(),
        p.indices.len()
    );
}
