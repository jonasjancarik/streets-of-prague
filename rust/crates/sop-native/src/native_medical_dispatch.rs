//! Retained Source30-try/four-found dispatch. A chosen point/constructor survives
//! a true collision-data hold, so no reroll, duplicate lease or lost paint draw.
use super::*;
use environment::sample;
use sop_core::{ambulance::FootEnvironment, network::DriveEdge, police::Way};

struct Choice {
    edge: Arc<DriveEdge>,
    station: f64,
    distance: f64,
    path: Option<Way>,
    constructor: Option<AmbulanceConstructor>,
}
struct Best {
    constructor: AmbulanceConstructor,
    path: Way,
    time: f64,
}
pub(super) struct Pending {
    patient: PatientTarget,
    roads: bool,
    far: f64,
    stop: Point,
    edges: native_police_routes::ReservedEdges,
    attempts: usize,
    found: usize,
    choice: Option<Choice>,
    best: Option<Best>,
}
impl State {
    pub(super) fn dispatch_call<E: Environment>(
        &mut self,
        f: &mut Frame<'_, E>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        let waiting = self.calls[0];
        if self.dispatch.is_none() {
            let far = 300_f64.max(f.view_radius + 120.);
            if !f
                .environment
                .navigation_scope(waiting.patient.point, far + 80.)?
            {
                return Ok(false);
            }
            f.routes.ensure(f.navigation, f.coverage)?;
            let Some(stop) = f.routes.roadside_with_foot(
                f.navigation,
                f.coverage,
                waiting.patient.point,
                !waiting.call.roads,
                0,
            )?
            else {
                self.failed_dispatch();
                return Ok(true);
            };
            let edges = f
                .routes
                .reserved_edges(f.navigation, f.coverage, waiting.patient.point, far)?;
            self.dispatch = Some(Pending {
                patient: waiting.patient,
                roads: waiting.call.roads,
                far,
                stop,
                edges,
                attempts: 0,
                found: 0,
                choice: None,
                best: None,
            });
        }
        loop {
            let pending = self.dispatch.as_mut().unwrap();
            if pending.patient.id != waiting.patient.id {
                return Err(NetworkError::Invalid("medical retained dispatch patient"));
            }
            if pending.choice.is_none() {
                if pending.attempts == 30 || pending.found == 4 || pending.edges.is_empty() {
                    break;
                }
                pending.attempts += 1;
                let edge = pending.edges
                    [(sample(random)? * pending.edges.len() as f64).floor() as usize]
                    .clone();
                if edge.raw().bridge || edge.raw().tunnel || edge.path().length() < 14. {
                    continue;
                }
                let station = sample(random)? * edge.path().length();
                let q = edge.path().at(station);
                let distance = distance([q.x, q.y], pending.patient.point);
                if distance < 150. || distance > pending.far || !f.environment.offscreen([q.x, q.y])
                {
                    continue;
                }
                pending.choice = Some(Choice {
                    edge,
                    station,
                    distance,
                    path: None,
                    constructor: None,
                });
            }
            let choice = pending.choice.as_mut().unwrap();
            let q = choice.edge.path().at(choice.station);
            if !f.environment.navigation_scope([q.x, q.y], 80.)? {
                return Ok(false);
            }
            if choice.path.is_none() {
                choice.path = f.routes.route_with_foot(
                    f.navigation,
                    f.coverage,
                    [q.x, q.y],
                    pending.stop,
                    !pending.roads,
                    None,
                )?;
                if choice.path.is_none() {
                    pending.choice = None;
                    continue;
                }
            }
            if choice.constructor.is_none() {
                let path = choice.path.as_ref().unwrap();
                let heading = path.line().at(6_f64.min(path.line().length())).ang;
                choice.constructor = Some(AmbulanceConstructor::on_source_edge(
                    &f.navigation.drive,
                    &choice.edge,
                    choice.station,
                    heading,
                    random,
                )?);
            }
            if crate::native_traffic::birth_outside_map(
                f.environment.world(), choice.constructor.as_ref().unwrap().car(),
            )? {
                pending.choice = None;
                continue;
            }
            if !f.environment.scope([q.x, q.y], [q.x, q.y], 8.)? {
                return Ok(false);
            }
            let constructor = choice.constructor.as_ref().unwrap();
            let mut feet = environment::Feet {
                environment: f.environment,
                traffic: f.traffic,
            };
            let mut blocked = false;
            for p in constructor.car().world_samples() {
                if feet.cell_blocked(p)? || feet.body_at(p, 1.2, None)? {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                pending.choice = None;
                continue;
            }
            let choice = pending.choice.take().unwrap();
            let path = choice.path.unwrap();
            let foot = path.foot().iter().map(|(a, b)| b - a).sum::<f64>();
            let time = (path.line().length() - foot) / 14.
                + foot / 5.
                + (distance(pending.stop, pending.patient.point) - 14.).max(0.) / 3.5;
            pending.found += 1;
            if pending.best.as_ref().is_none_or(|b| time < b.time) {
                pending.best = Some(Best {
                    constructor: choice.constructor.unwrap(),
                    path,
                    time,
                });
            }
            if pending
                .best
                .as_ref()
                .is_some_and(|b| b.time < choice.distance / 14. * 1.3)
            {
                break;
            }
        }
        let pending = self.dispatch.as_ref().unwrap();
        if let Some(best) = &pending.best {
            let c = best.constructor.car();
            if !f.environment.scope([c.x, c.y], [c.x, c.y], 8.)? {
                return Ok(false);
            }
            // Capacity is withheld before issuing the genuine car identity and
            // reserves source crew obligations across all owners, not4*2global.
            if self.ids.available() < f.protected_ids + 3 {
                return Ok(false);
            }
        }
        let pending = self.dispatch.take().unwrap();
        if let Some(best) = pending.best {
            let c = best.constructor.car();
            let mut support = Support::default();
            support.track(f.environment.world(), c.x, c.y);
            let crew_capacity = [
                Some(self.ids.reserve_capacity(1)?),
                Some(self.ids.reserve_capacity(1)?),
            ];
            let (vehicle, crew_authority) =
                best.constructor
                    .adopt(&f.navigation.drive, &self.ids, support)?;
            let transform =
                presentation::car_transform(&vehicle.car, &vehicle.support, f.environment.world())
                    .map_err(|_| NetworkError::Invalid("medical actual dispatch transform"))?;
            let policy = ambulance::Rig::new(
                vehicle.id(),
                pending.patient,
                &vehicle.car,
                best.path,
                pending.roads,
            );
            let car = vehicle.id();
            self.rigs.push(Rig {
                vehicle,
                crew_authority,
                crew_capacity,
                policy,
                patient: pending.patient,
                controls: None,
                transform,
            });
            self.calls.remove(0);
            self.event(Event::Dispatched {
                car,
                patient: pending.patient.id,
            })?;
        } else {
            self.failed_dispatch();
        }
        Ok(true)
    }
    fn failed_dispatch(&mut self) {
        self.calls[0].call.waited += 1.;
        if self.calls[0].call.waited > ambulance::CALL_GIVE_UP {
            self.calls.remove(0);
        }
    }
}
