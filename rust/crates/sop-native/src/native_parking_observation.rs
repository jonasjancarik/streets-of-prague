//! Bounded read-only Source pavement preconditions for ordinary observation.
//! No RNG, floor/collision query, world pin, actor or route is created here.
use super::*;
const ROWS: usize = 4;
#[derive(Clone, Copy, serde::Serialize)]
struct Candidate<'a> {
    id: CityActorId,
    ticket: sop_world::streaming::Ticket,
    x: f64,
    y: f64,
    h: f64,
    level: Option<i32>,
    distance: f64,
    logical: bool,
    edge: &'a str,
    station: f64,
    min_run: f64,
    max_run: f64,
    heading_cos: f64,
}
/// This is the SAME edge-end and heading precondition as PavementRun::choose.
/// It describes the entire Source random run interval without drawing from it.
fn preconditions(car: &sop_core::driving::Car, edge: &DriveEdge, station: f64) -> [f64; 3] {
    let cap = edge.path().length() - station - 20. - 8.;
    [10_f64.min(cap), 30_f64.min(cap), (car.h - edge.path().at(station).ang).cos()]
}
#[derive(serde::Serialize)]
pub(super) struct Observation<'a> {
    live_pavement: usize,
    station_ready: usize,
    // Nearest four stationary, undamaged four-wheel rows which pass the actual
    // Source run/heading precondition. This is diagnostic selection ONLY.
    candidates: [Option<Candidate<'a>>; ROWS],
}
// Charged in Registry::header_bytes before its first allocation/publication.
// Status scans the already bounded accepted registry ONCE, then compares at
// most four ordinals per actual pavement row; no growing scratch vector.
pub(super) const SCRATCH_BYTES: usize = size_of::<Observation<'static>>();
impl<'a> Observation<'a> {
    pub fn new() -> Self { Self { live_pavement: 0, station_ready: 0, candidates: [None; ROWS] } }
    pub fn visit(&mut self, entry: &'a Entry, car: &sop_core::driving::Car, support: &sop_core::support::Support, id: CityActorId, ticket: sop_world::streaming::Ticket, distance: f64) {
        let Some((edge, station)) = &entry.pavement else { return; };
        self.live_pavement += 1;
        let [min_run, max_run, heading_cos] = preconditions(car, edge, *station);
        let stopped = car.speed() < 0.1;
        if car.two_wheel().is_some() || !stopped || car.damage != 0. || max_run < 6. || heading_cos < 0.9 { return; }
        self.station_ready += 1;
        let mut row = Candidate { id, ticket, x: car.x, y: car.y, h: car.h, level: support.level, distance, logical: entry.owner.is_some(), edge: &edge.raw().id, station: *station, min_run, max_run, heading_cos };
        for place in &mut self.candidates {
            match place {
                None => { *place = Some(row); return; }
                Some(previous) if (row.distance, row.id.encoded()) < (previous.distance, previous.id.encoded()) => { std::mem::swap(previous, &mut row); }
                Some(_) => {}
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_pavement_observation_run_bounds_match_source_choose_without_random_draws() {
        let source: serde_json::Value = serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
        let mut graph = sop_core::network::DriveGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(source["raws"].clone()).unwrap()).unwrap();
        let edge = graph.edges().iter().find(|e| e.path().length() > 50.).unwrap().clone();
        let p = edge.path().at(10.);
        let (profile, _) = sop_core::traffic::source_constructor_profile(sop_core::vehicle::FourWheelClass::Hatch, &mut || 0.5).unwrap();
        let mut car = sop_core::driving::Car::from_profile(profile, p.x + p.ang.sin()*3., p.y-p.ang.cos()*3., p.ang).unwrap();
        for station in [10., edge.path().length()-34., edge.path().length()-33.] {
            let p = edge.path().at(station); car.h = p.ang;
            let [low, high, heading] = preconditions(&car, &edge, station);
            assert_eq!(heading, 1.);
            for (draw, expected) in [(0., low), (1.-f64::EPSILON/2., high)] {
                let mut draws = 0;
                let run = sop_core::traffic::PavementRun::choose(&car, edge.clone(), station, &mut || { draws += 1; draw }).unwrap();
                assert_eq!(draws, 1);
                assert_eq!(run.is_some(), expected >= 6.);
                if let Some(run) = run { assert!((run.run-expected).abs() < 1e-12); }
            }
        }
        car.h += std::f64::consts::PI;
        assert!(preconditions(&car, &edge, 10.)[2] < 0.9);
        assert!(sop_core::traffic::PavementRun::choose(&car, edge, 10., &mut || 0.).unwrap().is_none());
        assert!(size_of::<Observation<'_>>() <= SCRATCH_BYTES);
    }
}
