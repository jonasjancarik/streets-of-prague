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
pub(super) struct Roads<'a, E, R> {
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
        let edges = self
            .routes
            .edges(self.navigation, self.coverage, [car.x, car.y], 350.)?;
        let mut best = -2.;
        let mut result = None;
        for _ in 0..24 {
            if edges.is_empty() {
                break;
            }
            let e = &edges[(sample(self.random)? * edges.len() as f64).floor() as usize];
            if e.raw().bridge || e.raw().tunnel {
                continue;
            }
            let q = e.path().at(sample(self.random)? * e.path().length());
            if distance([q.x, q.y], [car.x, car.y]) < 250. {
                continue;
            }
            let Some(path) = self.routes.route_with_foot(
                self.navigation,
                self.coverage,
                [car.x, car.y],
                [q.x, q.y],
                true,
                None,
            )?
            else {
                continue;
            };
            let ahead = (path.line().at(10_f64.min(path.line().length())).ang - car.h).cos();
            if ahead > best {
                best = ahead;
                result = Some(path);
            }
            if best > 0.8 {
                break;
            }
        }
        Ok(result)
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
