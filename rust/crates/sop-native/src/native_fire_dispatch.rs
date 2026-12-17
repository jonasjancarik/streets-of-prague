//! Actual thirty-try/four-found Source dispatch, with both through/road plans.
//! One selected edge, paint constructor and path survive readiness holds.
use super::*;
use environment::sample;
use sop_core::{
    brigade::FootEnvironment, network::DriveEdge, police::Way, traffic::FireConstructor,
};
#[derive(Clone, Copy)]
struct Plan {
    roads: bool,
    stop: Point,
}
pub(super) const PLANS_BYTES: usize = 2 * std::mem::size_of::<Plan>();
struct Choice {
    edge: Arc<DriveEdge>,
    station: f64,
    distance: f64,
    plan: usize,
    constructor: Option<FireConstructor>,
    support: Option<Support>,
    path: Option<Way>,
    best: Option<(Way, f64, bool)>,
}
struct Best {
    constructor: FireConstructor,
    support: Support,
    path: Way,
    time: f64,
    roads: bool,
}
pub(super) struct Pending {
    target: Target,
    far: f64,
    plans: Vec<Plan>,
    edges: native_police_routes::ReservedEdges,
    _tube_memory: GraphMemory,
    tube: Vec<usize>,
    attempts: usize,
    found: usize,
    choice: Option<Choice>,
    best: Option<Best>,
}
impl State {
    pub(super) fn dispatch_call<E: Environment, T: Targets>(
        &mut self,
        f: &mut Frame<'_, E, T>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        let waiting = self.calls[0];
        if self.dispatch.is_none() {
            let far = 300_f64.max(f.radius + 120.);
            if !f
                .environment
                .navigation_scope(waiting.target.point, far + 80.)?
            {
                return Ok(false);
            }
            f.routes.ensure(f.navigation, f.coverage)?;
            let through = f.routes.roadside_with_foot(
                f.navigation,
                f.coverage,
                waiting.target.point,
                true,
                waiting.target.level,
            )?;
            let round = f.routes.roadside_with_foot(
                f.navigation,
                f.coverage,
                waiting.target.point,
                false,
                waiting.target.level,
            )?;
            let mut plans = Vec::with_capacity(2);
            if let Some(stop) = through
                && !(waiting.call.roads && round.is_some())
            {
                plans.push(Plan { roads: false, stop });
            }
            if let Some(stop) = round
                && !(through == round && !plans.is_empty())
            {
                plans.push(Plan { roads: true, stop });
            }
            let edges =
                f.routes
                    .reserved_edges(f.navigation, f.coverage, waiting.target.point, far)?;
            let tube_count = edges
                .iter()
                .filter(|e| {
                    waiting.target.level < 0
                        && e.raw().tunnel
                        && e.raw().level == Some(waiting.target.level)
                })
                .count();
            let tube_memory = f
                .navigation
                .drive
                .budget()
                .reserve_memory(tube_count * std::mem::size_of::<usize>())?;
            let mut tube = Vec::with_capacity(tube_count);
            tube.extend(edges.iter().enumerate().filter_map(|(i, e)| {
                (waiting.target.level < 0
                    && e.raw().tunnel
                    && e.raw().level == Some(waiting.target.level))
                .then_some(i)
            }));
            self.dispatch = Some(Pending {
                target: waiting.target,
                far,
                plans,
                edges,
                tube,
                _tube_memory: tube_memory,
                attempts: 0,
                found: 0,
                choice: None,
                best: None,
            });
        }
        loop {
            let p = self.dispatch.as_mut().unwrap();
            if p.target.key != waiting.target.key {
                return Err(NetworkError::Invalid("fire retained dispatch target"));
            }
            if p.choice.is_none() {
                if p.attempts == 30 || p.found == 4 || p.edges.is_empty() {
                    break;
                }
                let attempt = p.attempts;
                p.attempts += 1;
                let i = if attempt < 12 && !p.tube.is_empty() {
                    p.tube[(sample(random)? * p.tube.len() as f64).floor() as usize]
                } else {
                    (sample(random)? * p.edges.len() as f64).floor() as usize
                };
                let edge = p.edges[i].clone();
                if edge.raw().bridge
                    || edge.raw().tunnel && p.target.level >= 0
                    || edge.path().length() < 14.
                {
                    continue;
                }
                let station = sample(random)? * edge.path().length();
                let q = edge.path().at(station);
                let d = distance([q.x, q.y], p.target.point);
                if d < 150. || d > p.far || !f.environment.offscreen([q.x, q.y]) {
                    continue;
                }
                p.choice = Some(Choice {
                    edge,
                    station,
                    distance: d,
                    plan: 0,
                    constructor: None,
                    support: None,
                    path: None,
                    best: None,
                });
            }
            let choice = p.choice.as_mut().unwrap();
            if choice.plan == p.plans.len() {
                let choice = p.choice.take().unwrap();
                if let Some((path, time, roads)) = choice.best
                    && p.best.as_ref().is_none_or(|b| time < b.time)
                {
                    p.best = Some(Best {
                        constructor: choice.constructor.unwrap(),
                        support: choice.support.unwrap(),
                        path,
                        time,
                        roads,
                    });
                }
                if p.best
                    .as_ref()
                    .is_some_and(|b| b.time < choice.distance / 12. * 1.3)
                {
                    break;
                }
                continue;
            }
            let q = choice.edge.path().at(choice.station);
            let plan = p.plans[choice.plan];
            if !f.environment.navigation_scope([q.x, q.y], 80.)? {
                return Ok(false);
            }
            if choice.path.is_none() {
                choice.path = f.routes.route_with_foot(
                    f.navigation,
                    f.coverage,
                    [q.x, q.y],
                    plan.stop,
                    !plan.roads,
                    Some([
                        if choice.edge.raw().tunnel {
                            choice.edge.raw().level.unwrap_or(p.target.level)
                        } else {
                            0
                        },
                        p.target.level,
                    ]),
                )?;
                if choice.path.is_none() {
                    choice.plan += 1;
                    continue;
                }
            }
            if choice.constructor.is_none() {
                let path = choice.path.as_ref().unwrap();
                let heading = path.line().at(6_f64.min(path.line().length())).ang;
                choice.constructor = Some(FireConstructor::on_source_edge(
                    &f.navigation.drive,
                    &choice.edge,
                    choice.station,
                    heading,
                    p.target.level,
                    random,
                )?);
            }
            if choice.support.is_none() {
                if crate::native_traffic::birth_outside_map(
                    f.environment.world(), choice.constructor.as_ref().unwrap().car(),
                )? {
                    p.choice = None;
                    continue;
                }
                if !f.environment.scope([q.x, q.y], [q.x, q.y], 8.)? {
                    return Ok(false);
                }
                let mut support = Support::default();
                if choice.edge.raw().tunnel {
                    support.hint = Some(sop_core::support::Hint::Kind(
                        sop_core::support::Kind::Tunnel,
                    ));
                    support.edge = Some(sop_core::support::EdgeHint {
                        bridge: false,
                        tunnel: true,
                        level: choice.edge.raw().level,
                    });
                }
                support.track(f.environment.world(), q.x, q.y);
                if support.height.is_none_or(|h| !h.is_finite()) {
                    return Ok(false);
                }
                let car = choice.constructor.as_ref().unwrap().car();
                let mut feet = environment::Feet {
                    environment: f.environment,
                    traffic: f.traffic,
                    support: &support,
                };
                let mut blocked = false;
                for at in car.world_samples() {
                    if f.environment.world().cell_at(
                        at[0],
                        at[1],
                        support.level.unwrap_or(0),
                        support.height.unwrap(),
                    ) != 0
                        || feet.body_at(at, 1.2, None)?
                    {
                        blocked = true;
                        break;
                    }
                }
                if blocked {
                    p.choice = None;
                    continue;
                }
                p.found += 1;
                choice.support = Some(support);
            }
            let path = choice.path.take().unwrap();
            let foot = path.foot().iter().map(|(a, b)| b - a).sum::<f64>();
            let gap = distance(plan.stop, p.target.point);
            let time = (path.line().length() - foot) / 12.
                + foot / 5.
                + (gap - 14.).max(0.) / if gap > brigade::ON_FOOT { 1. } else { 3.5 };
            if choice.best.as_ref().is_none_or(|(_, old, _)| time < *old) {
                choice.best = Some((path, time, plan.roads));
            }
            choice.plan += 1;
        }
        if let Some(best) = &self.dispatch.as_ref().unwrap().best {
            let c = best.constructor.car();
            if !f.environment.scope([c.x, c.y], [c.x, c.y], 8.)?
                || self.ids.available() < f.protected_ids + 4
            {
                return Ok(false);
            }
        }
        let pending = self.dispatch.take().unwrap();
        if let Some(best) = pending.best {
            let crew_capacity = [
                Some(self.ids.reserve_capacity(1)?),
                Some(self.ids.reserve_capacity(1)?),
                Some(self.ids.reserve_capacity(1)?),
            ];
            let (mut vehicle, crew_authority) =
                best.constructor
                    .adopt(&f.navigation.drive, &self.ids, best.support)?;
            vehicle.car.h = best
                .path
                .line()
                .at(6_f64.min(best.path.line().length()))
                .ang;
            let transform =
                presentation::car_transform(&vehicle.car, &vehicle.support, f.environment.world())
                    .map_err(|_| NetworkError::Invalid("fire actual dispatch transform"))?;
            let policy = brigade::Engine::new(
                vehicle.id(),
                pending.target,
                &vehicle.car,
                best.path,
                best.roads,
            )?;
            let id = vehicle.id();
            self.rigs.push(Rig {
                vehicle,
                crew_authority,
                crew_capacity,
                policy,
                target: pending.target,
                controls: None,
                transform,
            });
            self.calls.remove(0);
            self.event(Event::Dispatched {
                car: id,
                target: pending.target.key,
            })?;
        } else {
            self.calls[0].call.waited += 1.;
            if self.calls[0].call.waited > brigade::GIVE_UP {
                self.calls.remove(0);
            }
        }
        Ok(true)
    }
}
