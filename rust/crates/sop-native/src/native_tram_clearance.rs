//! A seated driver who has come to rest across a tram line can finish
//! crossing at walking pace. This only proposes a normal Traffic pedal
//! request for an already admitted physical body. The collision, damage,
//! contact ownership and the ordinary post-impact brake all remain live.
use super::State;
use crate::{
    native_crowd::NativeCrowd,
    native_motion::NativeMotion,
    native_parking_registry::Registry,
    native_physics::actors::{Inputs, Key, Primitive},
    native_physics::ridden::Prepared,
    native_traffic::NativeTraffic,
};
use sop_core::{
    city_identity::CityActorId,
    driving::Car,
    play::Ground,
    traffic::rail_crossing::{
        Corridor, RAIL_MARGIN,
        reposition::{Action, PullAside, Reposition},
    },
    traffic::{CityVehicle, MotionIntent},
    trams::TramId,
};

// Driver behaviour in the game. A blocked crossing is not an entitlement
// to move. In particular there is no timed removal or collision bypass.
const REACTION: u64 = 4 * 60;
// First allow the driver to go forward. Only consider backing when
// the whole alternative path can be checked after a longer standstill.
const BACKING_DELAY: u64 = 8 * 60;
// Try both straight exits first. A reverse turn can separate a stopped
// pair or let a nearly parallel car pull out of the tram's path.
const TURN_DELAY: u64 = 12 * 60;

#[derive(Clone, Copy, Default)]
pub(crate) struct Clearance {
    next_scan: u64,
    request: Option<Request>,
}

#[derive(Clone, Copy)]
struct Request {
    driver: CityActorId,
    tram: TramId,
    since: u64,
    level: i32,
    crossing: Option<Corridor>,
    turn: Option<(CityActorId, Reposition)>,
    pull_aside: Option<PullAside>,
}

pub(crate) struct Neighbours<'a> {
    pub peers: &'a [Option<Prepared<'a>>],
    pub traffic: Option<&'a NativeTraffic>,
    pub graph: Option<&'a sop_core::network::DriveGraph>,
    pub motion: Option<&'a NativeMotion>,
    pub crowd: Option<&'a NativeCrowd>,
    pub parking: Option<&'a Registry>,
    pub poles: Option<&'a crate::native_signal_placement::State>,
    pub players: [Option<&'a Car>; 2],
    pub actors: &'a Inputs,
}

impl Neighbours<'_> {
    // The following car can be in traffic or have stopped after a
    // rear-end collision. Exempt at most one braked, stationary car
    // from the buffer, only while the real bumper gap is opening.
    fn follower(
        &self, id: CityActorId, lane: Corridor, along: f64, opening: impl Fn(&Car) -> bool,
    ) -> Option<CityActorId> {
        let behind = |v: &CityVehicle| {
            v.id() != id && lane.car(along, &v.car) && opening(&v.car)
        };
        self.peers.iter().flatten().find_map(|p| {
            let v = p.vehicle;
            (p.intent.is_none() && v.car.braking && eligible(v) && behind(v)).then_some(v.id())
        }).or_else(|| {
            self.traffic?.agents().iter().find_map(|a| {
                let v = a.vehicle();
                (a.motion_intent().braking && behind(v)).then_some(v.id())
            })
        })
    }

    fn turn_blocked(&self, driver: &CityVehicle, turn: PullAside, strip: Corridor) -> bool {
        let c = &driver.car;
        let along = turn.cleared(c);
        let opening = self.follower(driver.id(), strip, along, |o| turn.leaving_follower(c, o));
        self.obstructed(driver.id(), strip, along, opening)
    }

    fn straight_blocked(&self, driver: &CityVehicle, lane: Corridor, along: f64) -> bool {
        let id = driver.id();
        if !lane.reversing() {
            let opening = self.follower(id, lane, along, |o| lane.leaving_follower(&driver.car, o));
            return self.obstructed(id, lane, along, opening);
        }
        // Only one other stopped, seated driver may have an existing
        // contact. Check the actual separating axis before excluding
        // that body's duplicate projections from the swept strip.
        let opening = self.peers.iter().flatten().find_map(|p| {
            let other = p.vehicle;
            (other.id() != id && p.intent.is_none() && other.crashed_driver()
                && lane.car(along, &other.car)
                && lane.backs_away_from(&driver.car, &other.car))
                .then_some(other.id())
        });
        self.obstructed(id, lane, along, opening)
    }

    fn obstructed(
        &self,
        id: CityActorId,
        lane: Corridor,
        along: f64,
        separating: Option<CityActorId>,
    ) -> bool {
        // Look beyond the current finite contacts. A person or a parked
        // vehicle further along may not yet be an R2 collision candidate.
        if self.crowd.is_some_and(|c| {
            c.contact_people()
                .any(|(_, p, _)| lane.blocked(along, [p.x, p.y], [p.vx, p.vy], [0.55; 2]))
        }) {
            return true;
        }
        // During the reverse arc the car touching the nose must pass a
        // four-axis separation test on each tick. Its existing contact
        // always intersects the conservative rectangle around the turn.
        // Leave the actual bodies and contacts in the physics solve.
        let blocks = |v: &CityVehicle| {
            v.id() != id && separating != Some(v.id()) && lane.car(along, &v.car)
        };
        if self.peers.iter().flatten().any(|v| blocks(v.vehicle))
            || self
                .traffic
                .is_some_and(|t| t.agents().iter().any(|a| blocks(a.vehicle())))
            || self
                .motion
                .is_some_and(|m| m.loose().iter().any(|a| blocks(a.vehicle())))
            || self.players.iter().flatten().any(|&v| lane.car(along, v))
            || self
                .parking
                .is_some_and(|p| p.logical().any(|v| lane.car(along, v.car())))
            || self.poles.is_some_and(|p| {
                p.nearby_poles(lane.origin(), lane.reach() + 2.)
                    .any(|v| lane.blocked(along, v.point, [0.; 2], [0.35; 2]))
            })
        {
            return true;
        }
        self.actors.iter().any(|a| {
            if a.key == Key::Car(Some(id))
                || separating.is_some_and(|other| a.key == Key::Car(Some(other)))
            {
                return false;
            }
            let [x, _, z, _] = a.matrix[3];
            let v = [a.velocity[0], -a.velocity[2]];
            let extents = match a.primitive {
                Primitive::Capsule { radius, .. } | Primitive::Cylinder { radius, .. } => {
                    [radius + 0.25; 2]
                }
                Primitive::Box { half, offset } => lane.project(
                    a.matrix[0][0],
                    -a.matrix[0][2],
                    half[0] + offset[0].abs(),
                    half[2] + offset[2].abs(),
                ),
            };
            lane.blocked(along, [x, -z], v, extents)
        })
    }
}

fn choose_exit(
    car: &Car,
    elapsed: u64,
    mut clear: impl FnMut(Corridor) -> Option<Corridor>,
) -> Option<Corridor> {
    clear(Corridor::new(car)).or_else(|| {
        if elapsed < BACKING_DELAY || car.dimensions().length > 6. {
            return None;
        }
        clear(Corridor::backing(car))
    })
}

fn seated(vehicle: &CityVehicle) -> bool {
    let c = &vehicle.car;
    vehicle.crashed_driver()
        && !vehicle.source_parked_origin()
        && c.burnt != Some(true)
        && c.damage < 35.
        && c.four_wheel().is_some()
        && c.external_motion.is_some_and(|m| {
            m.wheel_count == 4
                && m.valid_wheels()
                && m.up > 0.95
                && m.wheel_contact.iter().all(|&b| b)
        })
}

fn level(vehicle: &CityVehicle) -> i32 {
    vehicle.support.level.or(vehicle.support.road_level).unwrap_or(0)
}

// All movement pedals in this module sample ground-level pavement.
fn eligible(vehicle: &CityVehicle) -> bool {
    level(vehicle) == 0 && seated(vehicle)
}

impl Clearance {
    pub(super) fn status(&self) -> serde_json::Value {
        let request=self.request.map(|r|serde_json::json!({
            "driver":r.driver,"tram":r.tram.0,"since":r.since,
            "crossing":r.crossing.map(|c|serde_json::json!({"origin":c.origin(),"distance":c.distance(),"reverse":c.reversing()}))
        }));
        serde_json::json!({"next_scan":self.next_scan,"request":request})
    }
}

// A tram can hold back from a busy crossing with the obstruction on
// the far side. Only respond to its actual path, not a parallel line.
// When every checked exit is blocked, give the next stopped driver
// a turn. At Národní divadlo the first car in the roster was itself
// waiting for another seated driver. Never preempt a moving manoeuvre.
fn clearance_order(count: usize, after: Option<usize>) -> impl Iterator<Item = usize> {
    let first = after.map_or(0, |i| i + 1);
    (first..count).chain(0..first)
}

const SIGHT: u32 = 30;
fn on_path(lane: Corridor, mut at: impl FnMut(f64) -> [f64; 2]) -> bool {
    (1..=SIGHT * 2).any(|n| {
        let [x, y] = at(f64::from(n) * 0.5);
        lane.intersects_rail(x, y)
    })
}

// When rails occupy the whole lane, the driver's road continues
// along the track. A transverse queue still needs a clear exit.
fn shared_lane(lane: Corridor, mut at: impl FnMut(f64) -> [f64; 2]) -> bool {
    (0..=SIGHT * 2).any(|n| {
        let d = f64::from(n) * 0.5;
        let [x, y] = at(d);
        let [u, v] = lane.local(x, y);
        if u.abs() > 0.55 || !lane.intersects_rail(x, y) {
            return false;
        }
        let [a, b] = at(d + 5.);
        let [along, side] = lane.local(a, b);
        // A driver pushed obliquely by a side impact can be angled
        // slightly across the shared lane. Require at least 4.6 m of
        // forward track and less than half a lane of drift over 5 m.
        along - u > 4.6 && (side - v).abs() < 1.75
    })
}

// A car deflected out of its lane towards a stopped opposing tram
// needs space to steer back right. Never start across the tram's nose
// or from the wrong side of its centreline.
fn room_to_pass(lane: Corridor, mut at: impl FnMut(f64) -> [f64; 2]) -> bool {
    (24..=SIGHT * 2).any(|n| {
        let d = f64::from(n) * 0.5;
        let [x, y] = at(d);
        let [u, v] = lane.local(x, y);
        if u.abs() > 0.55 || v < 0.6 || !lane.intersects_rail(x, y) {
            return false;
        }
        let [a, b] = at(d - 5.);
        let [along, side] = lane.local(a, b);
        along - u > 4.8 && (side - v).abs() < 1.
    })
}

impl State {
    /// Resume under the full road controller only when there is no
    /// active clearance manoeuvre or contact. The same solved wheels
    /// and body must be admitted to Traffic in the current frame.
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn resume_shared_lane(
        &mut self,
        stamp: (u64, u64),
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        graph: &sop_core::network::DriveGraph,
        isolated: impl FnOnce(CityActorId) -> bool,
        random: &mut dyn FnMut() -> f64,
    ) -> anyhow::Result<()> {
        let Some(request) = self.clearance.request else { return Ok(()) };
        let elapsed = stamp.1.saturating_sub(request.since);
        let reverse = request.pull_aside.filter(|turn| turn.rejoining());
        if (request.crossing.is_some() && reverse.is_none()) || request.turn.is_some()
            || elapsed < BACKING_DELAY || elapsed % 60 != 0
            || motion.reserved_returns() != 0 || motion.has_external_contacts()
        {
            return Ok(());
        }
        let id = request.driver;
        let Some(body) = motion.loose().iter().find(|b| b.vehicle().id() == id) else {
            return Ok(());
        };
        let vehicle = body.vehicle();
        let c = &vehicle.car;
        if body.held() || !seated(vehicle) || request.level != level(vehicle)
            || c.speed() > 0.15 || c.w.abs() > 0.08
            || c.external_motion.is_none_or(|m| (m.owner, m.sequence) != stamp)
            || !c.source_loose().is_member() || !isolated(id)
        {
            return Ok(());
        }
        if let Some(turn) = reverse {
            // The waiting tram can leave once its track clears. Only
            // transfer when the car has stopped in the surveyed lane.
            if !turn.arrived(c) { return Ok(()); }
        } else {
            let Some(tram) = self.service.actors().iter().find(|t| t.id == request.tram) else {
                return Ok(());
            };
            let front = self.service.front(tram);
            if !tram.waiting_for_road() {
                return Ok(());
            }
            let at = |s| {
                let p = self.service.path_at(tram, front + s);
                [p.x, p.y]
            };
            let lane = Corridor::new(c);
            if !shared_lane(lane, at)
                && !(request.level == 0 && elapsed >= TURN_DELAY && room_to_pass(lane, at)
                    && vehicle.can_return_right(graph))
            {
                return Ok(());
            }
        }
        if traffic.resume_shared_lane(graph, motion, id, random)? {
            self.clearance.request = None;
        }
        Ok(())
    }

    // Freeze the committed manoeuvre with the tram obstacles. An
    // unaccepted R2 plan cannot hold up an approaching road user.
    pub(crate) fn returning_driver(&self) -> Option<Corridor> {
        let request = self.clearance.request?;
        request.pull_aside.filter(|turn| turn.rejoining())?;
        request.crossing
    }

    fn stopped_behind(&self, lane: Corridor, height: f64) -> Option<TramId> {
        self.service
            .actors()
            .iter()
            .find(|tram| {
                let p = tram.parts[2];
                let reach = f64::from(SIGHT) + 5.1 + lane.reach() + 4.;
                if !tram.waiting_for_road()
                    || (p.x - lane.origin()[0]).abs() > reach
                    || (p.y - lane.origin()[1]).abs() > reach
                    || self
                        .body_height(tram.id, 2)
                        .is_none_or(|h| (height - h).abs() > 1.4)
                {
                    return false;
                }
                let start = self.service.front(tram);
                on_path(lane, |distance| {
                    let p = self.service.path_at(tram, start + distance);
                    [p.x, p.y]
                })
            })
            .map(|t| t.id)
    }

    // A tram still outside the contact island can reach the second
    // track before a long vehicle gets its rear clear. Sample its actual
    // route, including any turn, before committing to enter the crossing.
    fn approaching(&self, lane: Corridor, height: f64, delay: f64) -> bool {
        let seconds = delay + lane.distance() / lane.crawl_speed() + 3.;
        self.service.actors().iter().any(|tram| {
            let p = tram.parts[2];
            if tram.speed <= 0.1 || tram.ghost > 0. {
                return false;
            }
            let distance = seconds * tram.speed;
            let reach = distance + lane.reach() + 12.;
            if (p.x - lane.origin()[0]).abs() > reach
                || (p.y - lane.origin()[1]).abs() > reach
                || self
                    .body_height(tram.id, 2)
                    .is_some_and(|h| (height - h).abs() > 1.4)
            {
                return false;
            }
            let start = self.service.front(tram);
            (0..=distance.ceil() as usize).any(|n| {
                let p = self.service.path_at(tram, start + n as f64);
                lane.blocked(0., [p.x, p.y], [0.; 2], [RAIL_MARGIN; 2])
            })
        })
    }

    /// Stage against the admitted roster. Only commit the small timer
    /// with that plan, so worker retries never consume reaction time.
    pub(crate) fn prepare_clearance(
        &self,
        step: u64,
        world: &impl Ground,
        nearby: Neighbours<'_>,
    ) -> (Clearance, Option<(usize, MotionIntent)>) {
        let mut next = self.clearance;
        if step < next.next_scan {
            return (next, None);
        }
        let old = next.request.take();
        next.next_scan = step + 15;
        let after = old.filter(|r| r.crossing.is_none()
            && step.saturating_sub(r.since) >= TURN_DELAY + REACTION)
            .and_then(|r| nearby.peers.iter().position(|row| {
                row.as_ref().is_some_and(|p| p.vehicle.id() == r.driver)
            }));
        for i in clearance_order(nearby.peers.len(), after) {
            let Some(row) = &nearby.peers[i] else { continue };
            let vehicle = row.vehicle;
            let id = vehicle.id();
            let retained = old.filter(|r| r.driver == id);
            if row.intent.is_some() || !seated(vehicle) || level(vehicle) < 0
                || retained.is_some_and(|r| r.level != level(vehicle))
                || (after.is_none() && old.is_some() && retained.is_none())
            {
                continue;
            }
            let c = &vehicle.car;
            let Some(height) = vehicle.support.height else {
                continue;
            };
            let mut request = if let Some(r) = retained {
                if c.speed() > 1.4 || c.w.abs() > 0.12 || step.saturating_sub(r.since) > 60 * 60 {
                    continue;
                }
                r
            } else {
                if c.speed() > 0.15 || c.w.abs() > 0.08 {
                    continue;
                }
                let Some(tram) = self.stopped_behind(Corridor::new(c), height) else {
                    continue;
                };
                Request {
                    driver: id,
                    tram,
                    since: step,
                    level: level(vehicle),
                    crossing: None,
                    turn: None,
                    pull_aside: None,
                }
            };
            if request.level > 0 {
                // No ground-level exit or reverse manoeuvre on a bridge.
                // Only wait for the full road controller to take back a
                // stationary car facing the same way on the same deck.
                let Some(tram) = self.service.actor(request.tram) else { continue };
                let front = self.service.front(tram);
                if c.speed() > 0.15 || c.w.abs() > 0.08
                    || self.stopped_behind(Corridor::new(c), height) != Some(request.tram)
                    || !shared_lane(Corridor::new(c), |s| {
                        let p = self.service.path_at(tram, front + s);
                        [p.x, p.y]
                    })
                    || !nearby.graph.is_some_and(|g| vehicle.can_resume_on_bridge(g))
                {
                    continue;
                }
                next.request = Some(request);
                return (next, None);
            }
            let crossing = |lane: Corridor| {
                lane
                    .crossing(
                        self.service
                            .lines()
                            .iter()
                            .map(|line| line.points.as_slice()),
                    )?
                    .paved_exit(world)
            };
            let available = |lane: Corridor, delay: f64| {
                let lane = crossing(lane)?;
                (!self.approaching(lane, height, delay) && !nearby.straight_blocked(vehicle, lane, 0.))
                    .then_some(lane)
            };
            if request.crossing.is_none() {
                if c.speed() > 0.15
                    || c.w.abs() > 0.08
                    || self.stopped_behind(Corridor::new(c), height) != Some(request.tram)
                {
                    continue;
                }
                if step.saturating_sub(request.since) < REACTION {
                    next.request = Some(request);
                    return (next, None);
                }
                let elapsed = step.saturating_sub(request.since);
                request.crossing = choose_exit(c, elapsed, |lane| available(lane, 0.));
                if request.crossing.is_none() && elapsed >= TURN_DELAY {
                    for other in nearby.peers.iter().flatten() {
                        let peer = other.vehicle;
                        if peer.id() == id || other.intent.is_some() || !eligible(peer) {
                            continue;
                        }
                        let Some(turn) = Reposition::new(c, &peer.car) else {
                            continue;
                        };
                        let strip = turn.swept();
                        if !turn.paved(world)
                            || self.approaching(strip, height, turn.delay())
                            || nearby.obstructed(id, strip, 0., Some(peer.id()))
                            || available(turn.exit(), turn.delay()).is_none()
                        {
                            continue;
                        }
                        request.turn = Some((peer.id(), turn));
                        request.crossing = Some(strip);
                        break;
                    }
                }
                // If a side impact pins the driver across the rails,
                // the other driver may have the only way out. Give them
                // the existing single clearance request for a short,
                // independently checked reverse. Reassess the crossing
                // from rest when their manoeuvre ends.
                if request.crossing.is_none() && elapsed >= TURN_DELAY
                    && let Some(exit) = crossing(Corridor::new(c))
                {
                    for other in nearby.peers.iter().flatten() {
                        let peer = other.vehicle;
                        let car = &peer.car;
                        if peer.id() == id || other.intent.is_some() || !eligible(peer)
                            || car.dimensions().length > 6. || car.speed() > 0.15
                            || car.w.abs() > 0.05 || !exit.car(0., car)
                        {
                            continue;
                        }
                        let Some(back) = crossing(Corridor::backing(car)) else { continue };
                        let Some(z) = peer.support.height else { continue };
                        if (z - height).abs() > 1.4 || !back.opens_exit(car, c, exit)
                            || self.approaching(back, z, 0.)
                            || self.approaching(exit, height, back.distance() / back.crawl_speed())
                            || nearby.obstructed(id, exit, 0., Some(peer.id()))
                            || nearby.straight_blocked(peer, back, 0.)
                        {
                            continue;
                        }
                        request.driver = peer.id();
                        request.crossing = Some(back);
                        next.next_scan = step + 1;
                        next.request = Some(request);
                        return (next, None);
                    }
                }
                if request.crossing.is_none() && elapsed >= BACKING_DELAY
                    && let Some(tram) = self.service.actor(request.tram)
                {
                    let track = |s| {
                        let p = self.service.path_at(tram, self.service.front(tram) + s);
                        [p.x, p.y]
                    };
                    let turn = nearby.graph.and_then(|g| PullAside::return_to_lane(c, track, g, world))
                        .or_else(|| {
                            let t = PullAside::new(c, track)?;
                            (elapsed >= TURN_DELAY && t.paved(world)
                                && t.clear_exit(self.service.lines().iter().map(|l| l.points.as_slice())))
                                .then_some(t)
                        })
                        .or_else(|| {
                            if elapsed < TURN_DELAY { return None; }
                            PullAside::between_tracks(c,
                                self.service.lines().iter().map(|l| l.points.as_slice()), world)
                        })
                        .or_else(|| PullAside::across(c,
                            self.service.lines().iter().map(|l| l.points.as_slice()), world));
                    if let Some(turn) = turn {
                        let strip = turn.swept();
                        if !nearby.turn_blocked(vehicle, turn, strip)
                            && (!turn.rejoining() || nearby.traffic.is_some_and(|t| t.room_to_return(strip)))
                            && !self.approaching(strip, height, turn.delay())
                        {
                            request.pull_aside = Some(turn);
                            request.crossing = Some(strip);
                        }
                    }
                }
                if request.crossing.is_none() {
                    next.request = Some(request);
                    return (next, None);
                }
            }
            if let Some(turn) = request.pull_aside {
                let Some(intent) = turn.pedal(c, world) else {
                    if turn.arrived(c) {
                        next.request = Some(request);
                        return (next, None);
                    }
                    continue;
                };
                let strip = turn.swept();
                let pedal = (!nearby.turn_blocked(vehicle, turn, strip) && !self.approaching(strip, height, turn.delay()))
                    .then_some((i, intent));
                next.next_scan = step + 1;
                next.request = Some(request);
                return (next, pedal);
            }
            if let Some((other, turn)) = request.turn {
                let Some(peer) = nearby.peers.iter().flatten().find(|row| row.vehicle.id() == other)
                else {
                    continue;
                };
                if peer.intent.is_some() || !eligible(peer.vehicle) {
                    continue;
                }
                let Some(action) = turn.action(c, &peer.vehicle.car) else {
                    continue;
                };
                // Hold through the change of gear. The measured pose
                // replaces the planned exit before any forward pedal.
                let mut pedal = None;
                match action {
                    Action::Forward => {
                        if let Some(lane) = available(Corridor::new(c), 0.) {
                            request.crossing = Some(lane);
                            request.turn = None;
                        }
                    }
                    Action::Reverse(intent) => {
                        let strip = turn.swept();
                        if turn.on_road(c, world) && turn.paved(world)
                            && !self.approaching(strip, height, turn.delay())
                            && !nearby.obstructed(id, strip, 0., Some(other))
                        {
                            pedal = Some((i, intent));
                        }
                    }
                    Action::Brake => {}
                }
                next.next_scan = step + 1;
                next.request = Some(request);
                return (next, pedal);
            }
            let lane = request.crossing.expect("verified rail crossing");
            let Some(intent) = lane.pedal(c.x, c.y, c.h) else {
                continue;
            };
            let [along, _] = lane.local(c.x, c.y);
            // Returning no intent lets the seated driver use the ordinary
            // all-wheel brake, including if somebody steps into the path.
            let pedal = (lane.paved(world, along) && !nearby.straight_blocked(vehicle, lane, along))
                .then_some((i, intent));
            next.next_scan = step + 1;
            next.request = Some(request);
            return (next, pedal);
        }
        (next, None)
    }

    pub(crate) fn commit_clearance(&mut self, next: Clearance) {
        let moving = |s: Clearance| {
            s.request
                .and_then(|r| r.crossing.map(|p| (r.driver, r.tram, p.distance())))
        };
        if moving(next) != moving(self.clearance) {
            tracing::debug!(target:"sop_native::tram_lookout",before=?moving(self.clearance),after=?moving(next),"seated driver clearing rails");
        }
        self.clearance = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        driving::ExternalMotion,
        network::DriveGraph,
        traffic::{SpawnKind, SpawnOutcome, SpawnSampler, Traffic},
    };

    #[test]
    fn stalled_drivers_get_a_turn_without_skipping_the_previous_candidate() {
        assert!(clearance_order(0, None).next().is_none());
        assert!(clearance_order(4, None).eq([0, 1, 2, 3]));
        assert!(clearance_order(4, Some(1)).eq([2, 3, 0, 1]));
        assert!(clearance_order(4, Some(3)).eq([0, 1, 2, 3]));
    }

    #[test]
    fn sight_follows_the_bend_to_the_far_side_of_the_slanska_crossing() {
        use sop_core::vehicle::{FourWheelClass, profile};
        let car = Car::from_profile(
            profile(FourWheelClass::Mini, None).unwrap(),
            -11428.582340471188,
            673.9204756641863,
            0.6194694943211668,
        )
        .unwrap();
        let lane = Corridor::new(&car);
        let path = [
            [-11448.30, 681.17],
            [-11446.35, 680.80],
            [-11439.54, 678.80],
            [-11433.93, 676.75],
            [-11427.86, 674.09],
            [-11416.50, 667.71],
        ];
        let sample = |mut d: f64| {
            for pair in path.windows(2) {
                let [x, y] = pair[0];
                let dx: f64 = pair[1][0] - x;
                let dy = pair[1][1] - y;
                let len = dx.hypot(dy);
                if d <= len {
                    return [x + dx * d / len, y + dy * d / len];
                }
                d -= len;
            }
            unreachable!()
        };
        assert!(!on_path(lane, |d| sample(d.min(17.))));
        assert!(on_path(lane, sample));
        assert!(!on_path(lane, |d| {
            let [x, y] = sample(d);
            [x, y + 6.]
        }));
    }

    #[test]
    fn prefer_forward_then_check_a_short_cars_reverse_path_after_waiting() {
        let car = Car::new(0., 0., 0.);
        let back = |lane: Corridor| lane.reversing().then_some(lane);
        assert!(choose_exit(&car, BACKING_DELAY - 1, back).is_none());
        assert!(choose_exit(&car, BACKING_DELAY, back).unwrap().reversing());
        assert!(!choose_exit(&car, BACKING_DELAY, Some).unwrap().reversing());
        assert!(choose_exit(&car, BACKING_DELAY, |_| None).is_none());
        let bus = Car::from_profile(
            sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Bus, None).unwrap(),
            0.,
            0.,
            0.,
        )
        .unwrap();
        assert!(choose_exit(&bus, BACKING_DELAY, back).is_none());
    }

    #[test]
    fn shared_lane_follows_the_same_direction_as_the_tram() {
        use sop_core::vehicle::{FourWheelClass, profile};
        for (class, x, y, h, fx, fy, heading) in [
            (FourWheelClass::Mini, -3792.491, 2417.302, 0.05857, -3802.672, 2417.185, 0.040855_f64),
            (FourWheelClass::Mini, -2921.485, 2399.261, -2.40393, -2915.284, 2407.426, -2.26134_f64),
            (FourWheelClass::Smallvan, -2684.224, 2676.650, 0.85876, -2690.877, 2672.778, 0.80028_f64),
            (FourWheelClass::Hatch, -3014.117, 2278.383, 1.05184, -3023.235, 2265.700, 0.92008_f64),
            (FourWheelClass::Suv, -3012.131, 2277.425, 1.25099, -3023.235, 2265.700, 0.92008_f64),
        ] {
            let car = Car::from_profile(profile(class, None).unwrap(), x, y, h).unwrap();
            let lane = Corridor::new(&car);
            assert!(shared_lane(lane, |s| {
                [fx + (s + 5.) * heading.cos(), fy + (s + 5.) * heading.sin()]
            }));
            assert!(!shared_lane(lane, |s| [x - s * h.cos(), y - s * h.sin()]));
            assert!(!shared_lane(lane, |s| [x - s * h.sin(), y + s * h.cos()]));
            assert!(!shared_lane(lane, |s| [x + 3. * h.sin() + s * h.cos(), y - 3. * h.cos() + s * h.sin()]));
        }
    }

    #[test]
    fn lazarska_requires_space_and_a_clear_return_to_the_right() {
        use sop_core::vehicle::{FourWheelClass, profile};
        let car = Car::from_profile(profile(FourWheelClass::Mpv, None).unwrap(),
            -3167.56697, 2166.13135, -3.115013).unwrap();
        let lane = Corridor::new(&car);
        let h = -0.041071_f64;
        let at = |s: f64| [-3186.09632 + (s + 5.1) * h.cos(), 2165.93185 + (s + 5.1) * h.sin()];
        assert!(!shared_lane(lane, at));
        assert!(room_to_pass(lane, at));
        assert!(!room_to_pass(lane, |s| at(s + 5.)));
        assert!(!room_to_pass(lane, |s| [at(s)[0], at(s)[1] + 1.5]));
        assert!(!room_to_pass(lane, |s| [car.x, car.y + s - 14.]));
    }

    fn after_contact() -> [CityVehicle; 2] {
        let src: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
        let mut graph = DriveGraph::default();
        let _roads = graph
            .add_batch(serde_json::from_value(src["raws"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(graph.budget(), 2).unwrap();
        let mut traffic = Traffic::new(&graph, ids, Default::default()).unwrap();
        let mut make = |kind: &str| {
            let sampler = SpawnSampler::new(
                &graph,
                vec![graph.edges()[0].clone()],
                SpawnKind::Explicit(kind.into()),
            )
            .unwrap();
            let car = traffic
                .prepare_candidate(&graph, &sampler, &mut || 0.5, &mut |_, _, _| true)
                .unwrap()
                .unwrap();
            let SpawnOutcome::Spawned(id) = traffic
                .admit_vehicle(
                    &graph,
                    car,
                    &mut |_| true,
                    &mut || 0.5,
                    sop_core::crowd::Wardrobe::default(),
                )
                .unwrap()
            else {
                panic!("road constructor")
            };
            let mut v = traffic.detach_after_body_contact(id).unwrap();
            v.support.level = Some(0);
            v.car.external_motion = Some(ExternalMotion {
                owner: 3,
                sequence: 1440,
                linear_velocity: [0.; 3],
                angular_velocity: [0.; 3],
                wheel_rotation: [0.; 4],
                wheel_steering: [0.; 4],
                wheel_contact: [true; 4],
                suspension_length: [0.04; 4],
                up: 1.,
                sleeping: true,
                wheel_count: 4,
            });
            v
        };
        [make("hatch"), make("pickup")]
    }

    #[test]
    fn braked_rear_contact_allows_only_the_leading_driver_to_pull_away() {
        let [mut hatch, mut pickup] = after_contact();
        for (v, x, y, h) in [
            (&mut pickup, -130.46882438, 2620.34581985, 1.27419516),
            (&mut hatch, -131.50113481, 2615.34364214, 0.88006497),
        ] {
            assert!(v.complete_source_contact_release());
            (v.car.x, v.car.y, v.car.h) = (x, y, h);
            (v.car.vx, v.car.vy, v.car.w) = (0., 0., 0.);
            v.car.braking = true;
        }
        let track = [[-133.97, 2623.26], [231.34, 2713.24]];
        let actors = Inputs::default();
        let blocked = |a: &CityVehicle, b: &CityVehicle, reverse| {
            let peers = [Some(Prepared {vehicle: b, matrix: [[0.; 4]; 4], intent: None})];
            let nearby = Neighbours {
                peers: &peers, traffic: None, graph: None, motion: None, crowd: None,
                parking: None, poles: None, players: [None, None], actors: &actors,
            };
            let axis = if reverse { Corridor::backing(&a.car) } else { Corridor::new(&a.car) };
            let lane = axis.crossing([track.as_slice()]).unwrap();
            assert!(lane.car(0., &b.car));
            nearby.straight_blocked(a, lane, 0.)
        };
        assert!(!blocked(&pickup, &hatch, false));
        // At this shallow angle the following car has no short crossing
        // of its own. Its nose is facing the pickup, not away from it.
        let following = Corridor::new(&hatch.car);
        assert!(following.crossing([track.as_slice()]).is_none());
        assert!(!following.leaving_follower(&hatch.car, &pickup.car));
        assert!(blocked(&pickup, &hatch, true));
        hatch.car.braking = false;
        assert!(blocked(&pickup, &hatch, false));
        hatch.car.braking = true;
        hatch.car.vy = 0.3;
        assert!(blocked(&pickup, &hatch, false));
        hatch.car.vy = 0.;
        hatch.car.y += 0.15;
        assert!(blocked(&pickup, &hatch, false));
    }

    #[test]
    fn only_a_seated_driver_after_a_completed_release_may_clear_the_rails() {
        let [mut v, _] = after_contact();
        assert!(!eligible(&v));
        assert!(v.complete_source_contact_release());
        assert!(eligible(&v));
        v.car.damage = 35.;
        assert!(!eligible(&v));
        v.car.damage = 0.;
        v.car.external_motion.as_mut().unwrap().wheel_contact[3] = false;
        assert!(!eligible(&v));
        v.car.external_motion.as_mut().unwrap().wheel_contact[3] = true;
        v.support.level = Some(1);
        assert!(!eligible(&v));
        v.support.level = Some(0);
        v.car.burnt = Some(true);
        assert!(!eligible(&v));
        v.car.burnt = None;
        assert!(eligible(&v));
        v.fire_driver_departed();
        assert!(!eligible(&v));
    }
}
