//! Actual Source road/grid/level consumers. All mutable policy/RNG follows a
//! read-only readiness proof from the existing Streaming owner.
use super::*;
use sop_core::{
    brigade::{FootEnvironment, Replan},
    traffic::{CarKey, ObstacleKind},
};
pub(crate) trait Environment {
    type World: Ground;
    fn world(&self) -> &Self::World;
    fn offscreen(&self, p: Point) -> bool;
    fn pictures_ready(&self, assets: &Assets, people: usize) -> Result<bool, NetworkError>;
    fn scope(&self, from: Point, to: Point, pad: f64) -> Result<bool, NetworkError>;
    fn navigation_scope(&self, at: Point, radius: f64) -> Result<bool, NetworkError>;
    fn signals_ready(&self) -> bool;
    fn red_against(&self, p: Point, h: f64, far: f64) -> Result<bool, NetworkError>;
}
pub(super) fn sample(random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let r = random();
    if r.is_finite() && (0. ..1.).contains(&r) {
        Ok(r)
    } else {
        Err(NetworkError::Invalid("fire shared Source random"))
    }
}
pub(super) struct Feet<'a, E> {
    pub environment: &'a E,
    pub traffic: &'a NativeTraffic,
    pub support: &'a Support,
}
impl<E: Environment> FootEnvironment for Feet<'_, E> {
    fn cell_blocked(&mut self, p: Point) -> Result<bool, NetworkError> {
        if self.environment.world().outside_coverage(p[0], p[1]) { return Ok(true); }
        if !self.environment.world().ready(p[0], p[1]) {
            return Err(NetworkError::Invalid("fire certified grid unavailable"));
        }
        // Source blocked/getOut uses the unlevelled grid. Only sees
        // selects the actual observer's tunnel wall view.
        Ok(self.environment.world().grid_at(p[0], p[1]) != 0)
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
    fn same_level(&self, p: Point, target: Target) -> Result<bool, NetworkError> {
        let mut support = self.support.clone();
        support.track(self.environment.world(), p[0], p[1]);
        let height = support
            .height
            .filter(|h| h.is_finite())
            .ok_or(NetworkError::Invalid("fire actual person level support"))?;
        Ok((height - target.ground).abs() <= brigade::LEVEL_APART)
    }
    fn sees(&mut self, p: Point, target: Target) -> Result<bool, NetworkError> {
        if !self.same_level(p, target)? {
            return Ok(false);
        }
        sight(self.environment.world(), p, target.point, self.support)
    }
    fn offscreen(&self, p: Point) -> bool {
        self.environment.offscreen(p)
    }
}
fn sight(
    world: &impl Ground,
    from: Point,
    to: Point,
    support: &Support,
) -> Result<bool, NetworkError> {
    let n = (distance(from, to) / 0.8).ceil() as usize;
    let level = support
        .level
        .ok_or(NetworkError::Invalid("fire actual sight level"))?;
    let height = support
        .height
        .filter(|h| h.is_finite())
        .ok_or(NetworkError::Invalid("fire actual sight support"))?;
    for i in 1..n {
        let p = [0, 1].map(|a| from[a] + (to[a] - from[a]) * i as f64 / n as f64);
        if world.outside_coverage(p[0], p[1]) { return Ok(false); }
        if !world.ready(p[0], p[1]) {
            return Err(NetworkError::Invalid("fire certified sight unavailable"));
        }
        if world.cell_at(p[0], p[1], level, height) != 0 {
            return Ok(false);
        }
    }
    Ok(true)
}
pub(super) struct Roads<'a, E, T, R> {
    pub environment: &'a E,
    pub routes: &'a mut native_police_routes::State,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub sources: &'a T,
    pub own: [Option<(Target, fire::Body)>; brigade::RETAINED_ENGINES],
    pub fires: &'a native_fires::State,
    pub support: &'a Support,
    pub random: &'a mut R,
}
impl<E: Environment, T: Targets, R: FnMut() -> f64> brigade::Roads for Roads<'_, E, T, R> {
    fn sees(&mut self, car: &Car, target: Target) -> Result<bool, NetworkError> {
        let h = self
            .support
            .height
            .filter(|h| h.is_finite())
            .ok_or(NetworkError::Invalid("fire actual engine sight support"))?;
        if (h - target.ground).abs() > brigade::LEVEL_APART {
            return Ok(false);
        }
        sight(
            self.environment.world(),
            [car.x, car.y],
            target.point,
            self.support,
        )
    }
    fn to_target(
        &mut self,
        car: &Car,
        target: Target,
        roads: bool,
    ) -> Result<Replan, NetworkError> {
        let Some(stop) = self.routes.roadside_with_foot(
            self.navigation,
            self.coverage,
            target.point,
            !roads,
            target.level,
        )?
        else {
            return Ok(Replan::NoRoadside);
        };
        Ok(Replan::Path(self.routes.route_with_foot(
            self.navigation,
            self.coverage,
            [car.x, car.y],
            stop,
            !roads,
            Some([self.support.level.unwrap_or(0), target.level]),
        )?))
    }
    fn way_out(&mut self, car: &Car) -> Result<Option<sop_core::police::Way>, NetworkError> {
        let edges = self
            .routes
            .edges(self.navigation, self.coverage, [car.x, car.y], 350.)?;
        let mut best = -2.;
        let mut out = None;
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
                out = Some(path);
            }
            if best > 0.8 {
                break;
            }
        }
        Ok(out)
    }
    fn red_against(&self, p: Point, h: f64, far: f64) -> Result<bool, NetworkError> {
        self.environment.red_against(p, h, far)
    }
    fn next(&mut self, old: Target) -> Result<Option<Target>, NetworkError> {
        let mut best = None;
        let mut gap = brigade::NEXT;
        for key in self.fires.keys() {
            if key == old.key || self.sources.reserved(key) {
                continue;
            }
            let own = self
                .own
                .iter()
                .flatten()
                .find(|(t, _)| t.key == key)
                .copied();
            let Some((mut t,b))=(if own.is_some(){own}else{self.sources.target(key)?})
            else {
                continue;
            };
            let d = distance(t.point, old.point);
            if d < gap && self.fires.on_fire(key, b.burnt) {
                gap = d;
                t.on_fire = true;
                t.smouldering = self.fires.smouldering(key, b.burnt);
                best = Some(t);
            }
        }
        Ok(best)
    }
}
