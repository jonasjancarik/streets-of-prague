//! Actual source-grid, frozen obstacle and Police Network consumers. Readiness
//! demands are supplied by the existing Streaming owner before Source credit.
use super::*;
use sop_core::{
    ambulance::{FootEnvironment, Replan},
    traffic::{CarKey, ObstacleKind},
};

pub(crate) trait Environment {
    type World: Ground;
    fn world(&self) -> &Self::World;
    fn offscreen(&self, point: Point) -> bool;
    fn pictures_ready(&self, assets: &Assets, people: usize) -> Result<bool, NetworkError>;
    /// Certify/request the entire real Source collision region; false retains
    /// the phase. Sleeping support and parked actors remain separately pinned.
    fn scope(&self, from: Point, to: Point, padding: f64) -> Result<bool, NetworkError>;
    /// Complete actual map/Drive/Walk receipts, independent of fine draw LOD.
    /// This does not require full-tile Rapier shape construction.
    fn navigation_scope(&self, at: Point, radius: f64) -> Result<bool, NetworkError>;
    fn signals_ready(&self) -> bool;
    fn red_against(&self, point: Point, heading: f64, far: f64) -> Result<bool, NetworkError>;
}
pub(super) struct Feet<'a, E> {
    pub environment: &'a E,
    pub traffic: &'a NativeTraffic,
}
impl<E: Environment> FootEnvironment for Feet<'_, E> {
    fn cell_blocked(&mut self, [x, y]: Point) -> Result<bool, NetworkError> {
        if self.environment.world().outside_coverage(x, y) { return Ok(true); }
        if !self.environment.world().ready(x, y) {
            return Err(NetworkError::Invalid("medical certified grid unavailable"));
        }
        Ok(self.environment.world().grid_at(x, y) != 0)
    }
    fn blocked(&mut self, p: Point) -> Result<bool, NetworkError> {
        for [dx, dy] in [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]] {
            if self.cell_blocked([p[0] + dx, p[1] + dy])? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn body_at(
        &mut self,
        p: Point,
        radius: f64,
        skip: Option<CityActorId>,
    ) -> Result<bool, NetworkError> {
        let mut blocked = false;
        self.traffic.frozen_obstacles(p, radius + 3., &mut |o| {
            // Same pre-controller Source spatial hash: real cars, trams and
            // loose pieces; people do not block this predicate. Skip only the
            // exact actual ambulance lease, never a numeric slot reuse.
            if o.kind != ObstacleKind::Person
                && !skip.is_some_and(|id| o.car_key == Some(CarKey(id.encoded())))
                && distance(p, [o.x, o.y]) < o.r + radius
            {
                blocked = true;
            }
            Ok(())
        })?;
        Ok(blocked)
    }
    fn offscreen(&self, point: Point) -> bool {
        self.environment.offscreen(point)
    }
}
impl Rig {
    pub(crate) const SUPPORT: f64 = 16.;
    pub(crate) fn support_bounds(x: f64, y: f64) -> [[f64; 2]; 2] {
        let r = Self::SUPPORT;
        [[x - r, y - r], [x + r, y + r]]
    }

    pub(crate) fn policy_ready(
        &self, env: &impl Environment, advance: bool,
    ) -> Result<bool, NetworkError> {
        let at = [self.vehicle.car.x, self.vehicle.car.y];
        if !env.scope(at, at, Self::SUPPORT)? {
            return Ok(false);
        }
        // Work and departure do not replan to the patient. The actual way
        // out, crew movement, transfer and vehicle motion have separate gates.
        if self.policy.wrecked || self.policy.phase != Phase::Go {
            return Ok(true);
        }
        let margin = if advance { 1. } else { 0. };
        Ok((!self.policy.needs_patient_sight(at, self.patient.point)
                || env.scope(at, self.patient.point, 1.)?)
            && env.navigation_scope(at, 430. + margin)?
            && env.navigation_scope(self.patient.point, 100. + margin)?)
    }
}
const EXIT_DRAWS: usize = 24;
const EXIT_RADIUS: f64 = 350.;

fn departure_point(
    edges: &[Arc<sop_core::network::DriveEdge>],
    at: Point,
    random: &mut impl FnMut() -> f64,
) -> Result<Option<Point>, NetworkError> {
    if edges.is_empty() {
        return Ok(None);
    }
    let edge = &edges[(sample(random)? * edges.len() as f64).floor() as usize];
    if edge.raw().bridge || edge.raw().tunnel {
        return Ok(None);
    }
    let q = edge.path().at(sample(random)? * edge.path().length());
    let point = [q.x, q.y];
    Ok((distance(point, at) >= 250.).then_some(point))
}

pub(super) enum Departure {
    // An en-route diversion can replan to the patient first.
    Candidates(native_police_routes::ReservedEdges),
    // A stationary crew performs no route query before leaving. Keep
    // only the winning path, and consume the real draws on policy commit.
    Prepared { way: Option<sop_core::police::Way>, draws: u64 },
}

fn choose_departure(
    edges: &[Arc<sop_core::network::DriveEdge>],
    at: Point,
    heading: f64,
    random: &mut impl FnMut() -> f64,
    mut route: impl FnMut(Point) -> Result<Option<sop_core::police::Way>, NetworkError>,
) -> Result<Option<sop_core::police::Way>, NetworkError> {
    let mut best = -2.;
    let mut result = None;
    for _ in 0..EXIT_DRAWS {
        let Some(point) = departure_point(edges, at, random)? else { continue };
        let Some(path) = route(point)? else { continue };
        let ahead = (path.line().at(10_f64.min(path.line().length())).ang - heading).cos();
        if ahead > best {
            best = ahead;
            result = Some(path);
        }
        if best > 0.8 { break; }
    }
    Ok(result)
}

/// Check only endpoints up to the accepted heading. If a necessary
/// endpoint is missing, collect the remaining possible requests together
/// and retry without advancing shared random state or mutating a rig.
pub(super) fn departure_candidates(
    routes: &mut native_police_routes::State,
    navigation: &Navigation,
    coverage: &Coverage,
    at: Point,
    work_heading: Option<f64>,
    mut preview: sop_core::random::SessionRandom,
    mut scope: impl FnMut(Point, f64) -> Result<bool, NetworkError>,
) -> Result<Option<Departure>, NetworkError> {
    if !scope(at, EXIT_RADIUS)? {
        return Ok(None);
    }
    let edges = routes.candidate_edges(navigation, coverage, at, EXIT_RADIUS)?;
    let endpoint = sop_core::police::ROUTE_ENDPOINT_RADIUS;
    let mut ready = true;
    let mut checked = 0;
    let before = preview.draws();
    let way = choose_departure(&edges, at, work_heading.unwrap_or(0.), &mut || preview.draw(), |point| {
        if distance(point, at) >= EXIT_RADIUS - endpoint - 0.0001 {
            ready &= scope(point, endpoint)?;
            checked += 1;
        }
        if ready && work_heading.is_some() {
            routes.route_with_foot(navigation, coverage, at, point, true, None)
        } else {
            Ok(None)
        }
    })?;
    let draws = preview.draws() - before;
    tracing::debug!(target: "sop_native::residency", candidates = edges.len(), checked, draws,
        work = work_heading.is_some(), ready, "ambulance exit support");
    if !ready { return Ok(None); }
    Ok(Some(if work_heading.is_some() {
        Departure::Prepared { way, draws }
    } else {
        Departure::Candidates(edges)
    }))
}

pub(super) struct Roads<'a, E, R> {
    pub exit_candidates: Option<Departure>,
    pub environment: &'a E,
    pub routes: &'a mut native_police_routes::State,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub random: &'a mut R,
}
impl<E: Environment, R: FnMut() -> f64> ambulance::Roads for Roads<'_, E, R> {
    fn sees(&mut self, from: Point, to: Point) -> Result<bool, NetworkError> {
        let n = (distance(from, to) / 0.8).ceil() as usize;
        for i in 1..n {
            let p = [0, 1].map(|a| from[a] + (to[a] - from[a]) * i as f64 / n as f64);
            if self.environment.world().outside_coverage(p[0], p[1]) { return Ok(false); }
            if !self.environment.world().ready(p[0], p[1]) {
                return Err(NetworkError::Invalid("medical certified sight unavailable"));
            }
            if self.environment.world().grid_at(p[0], p[1]) != 0 {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn to_patient(
        &mut self,
        car: &sop_core::driving::Car,
        patient: Point,
        roads: bool,
    ) -> Result<Replan, NetworkError> {
        let Some(stop) =
            self.routes
                .roadside_with_foot(self.navigation, self.coverage, patient, !roads, 0)?
        else {
            return Ok(Replan::NoRoadside);
        };
        Ok(Replan::Path(self.routes.route_with_foot(
            self.navigation,
            self.coverage,
            [car.x, car.y],
            stop,
            !roads,
            None,
        )?))
    }
    fn way_out(
        &mut self,
        car: &sop_core::driving::Car,
    ) -> Result<Option<sop_core::police::Way>, NetworkError> {
        let exit = self.exit_candidates.take()
            .ok_or(NetworkError::Invalid("medical exit without candidate receipts"))?;
        match exit {
            Departure::Prepared { way, draws } => {
                for _ in 0..draws { sample(self.random)?; }
                Ok(way)
            }
            Departure::Candidates(edges) => {
                let at = [car.x, car.y];
                choose_departure(&edges, at, car.h, self.random, |point| {
                    self.routes.route_with_foot(self.navigation, self.coverage, at, point, true, None)
                })
            }
        }
    }
    fn red_against(&mut self, point: Point, heading: f64, far: f64) -> Result<bool, NetworkError> {
        self.environment.red_against(point, heading, far)
    }
}
pub(super) fn sample(random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let r = random();
    if r.is_finite() && (0. ..1.).contains(&r) {
        Ok(r)
    } else {
        Err(NetworkError::Invalid("medical shared Source random"))
    }
}

#[cfg(test)]
#[test]
fn actual_ambulance_exits_keep_all_sampled_endpoints_without_distant_roads() {
    use sop_core::random::SessionRandom;
    use sop_world::{MapIndex, streaming::NearbyTiles};
    use std::collections::BTreeSet;

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let coverage = Coverage::new(&index);
    let at = [-4373.63214408067, 2125.772635509082];
    let mut tiles = NearbyTiles::new(49).unwrap();
    coverage.around(at, 431., &mut tiles).unwrap();
    let mut nav = Navigation::full_city(&index).unwrap();
    for &(_, tile) in tiles.entries() {
        crate::navigation::tests::load_fire_metadata(&mut nav, &root, &index, tile);
    }
    let mut routes = native_police_routes::State::new(&nav).unwrap();
    let edges = routes.edges(&nav, &coverage, at, 350.).unwrap();
    let mut full = BTreeSet::new();
    assert!(!routes.way_out_ready(&nav, &coverage, at, |p, r| {
        coverage.around(p, r, &mut tiles).unwrap();
        full.extend(tiles.entries().iter().map(|(_, t)| *t));
        Ok(nav.near(&tiles).is_ok())
    }).unwrap());
    let before = nav.drive.budget().usage().bytes;
    let mut avoided = 0;
    let mut required = 0;
    let mut max_tiles = 0;
    for seed in 1..=128 {
        let start = SessionRandom::from_seed(seed * 10007).unwrap();
        let mut wanted = BTreeSet::new();
        let ready = departure_candidates(&mut routes, &nav, &coverage, at, None, start, |p, r| {
            coverage.around(p, r, &mut tiles).unwrap();
            wanted.extend(tiles.entries().iter().map(|(_, t)| *t));
            Ok(nav.near(&tiles).is_ok())
        }).unwrap();
        assert_eq!(start.draws(), 0);
        max_tiles = max_tiles.max(wanted.len());
        assert!(wanted.is_subset(&full));
        if let Some(Departure::Candidates(selected)) = &ready {
            assert!(selected.iter().zip(&edges).all(|(a, b)| Arc::ptr_eq(a, b)));
            assert_eq!(selected.len(), edges.len());
            avoided += 1;
        }
        // Independently replay the original random order. A successful
        // heading uses a prefix, so verify all possible early exits.
        let mut old = start;
        let mut actual = start;
        let mut missing = false;
        for _ in 0..24 {
            let edge = &edges[(old.draw() * edges.len() as f64).floor() as usize];
            let mut expected = None;
            if !edge.raw().bridge && !edge.raw().tunnel {
                let q = edge.path().at(old.draw() * edge.path().length());
                if distance([q.x, q.y], at) >= 250. {
                    expected = Some([q.x, q.y]);
                    coverage.around([q.x, q.y], 40., &mut tiles).unwrap();
                    assert!(tiles.entries().iter().all(|(_, t)| wanted.contains(t)));
                    missing |= nav.near(&tiles).is_err();
                }
            }
            assert_eq!(departure_point(&edges, at, &mut || actual.draw()).unwrap(), expected);
            assert_eq!((actual.draws(), actual.state()), (old.draws(), old.state()));
        }
        assert_eq!(ready.is_none(), missing);
        required += usize::from(missing);
        drop(ready);
        assert_eq!(nav.drive.budget().usage().bytes, before);
    }
    eprintln!("ambulance exit: {} edges, {} old tiles, {max_tiles} max sampled, {avoided} avoided holds, {required} retained", edges.len(), full.len());
    assert!(avoided > 0 && required > 0);

    // Independent Source traversal against the same resident Andel graph.
    // Missing endpoints after a good heading must never hold the city.
    let mut accepted = 0;
    let mut shortened = 0;
    for seed in 1..=128 {
        let start = SessionRandom::from_seed(seed * 10007).unwrap();
        let heading = seed as f64 * 0.53;
        let mut old = start;
        let mut missing = false;
        let mut best = -2.;
        let mut winning = None;
        for _ in 0..24 {
            let edge = &edges[(old.draw() * edges.len() as f64).floor() as usize];
            if edge.raw().bridge || edge.raw().tunnel { continue; }
            let q = edge.path().at(old.draw() * edge.path().length());
            let point = [q.x, q.y];
            if distance(point, at) < 250. { continue; }
            coverage.around(point, 40., &mut tiles).unwrap();
            if nav.near(&tiles).is_err() { missing = true; break; }
            let Some(path) = routes.route_with_foot(&nav, &coverage, at, point, true, None).unwrap()
                else { continue; };
            let ahead = (path.line().at(10_f64.min(path.line().length())).ang - heading).cos();
            if ahead > best {
                best = ahead;
                winning = Some((path.line().pts().to_vec(), path.foot().to_vec()));
            }
            if best > 0.8 { break; }
        }
        let exit = departure_candidates(&mut routes, &nav, &coverage, at, Some(heading), start, |p, r| {
            coverage.around(p, r, &mut tiles).unwrap();
            Ok(nav.near(&tiles).is_ok())
        }).unwrap();
        assert_eq!(start.draws(), 0);
        assert_eq!(exit.is_none(), missing);
        if missing { continue; }
        let Some(Departure::Prepared { way, draws }) = exit else { panic!("no prepared exit") };
        let mut committed = start;
        for _ in 0..draws { committed.draw(); }
        assert_eq!((committed.draws(), committed.state()), (old.draws(), old.state()));
        assert!(way.as_ref().is_none_or(|w| w.valid(&nav.drive, &nav.walk)));
        assert_eq!(way.map(|p| (p.line().pts().to_vec(), p.foot().to_vec())), winning);
        shortened += usize::from(best > 0.8);
        accepted += 1;
    }
    eprintln!("ambulance work exit: {accepted} ready, {shortened} good headings vs {avoided} full draws");
    assert!(accepted > avoided && shortened > 0 && accepted < 128);
}
