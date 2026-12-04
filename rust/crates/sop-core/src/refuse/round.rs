//! One Source round, retaining the actual Traffic token and no movement owner.
use super::*;
use crate::{
    network::{DriveEdge, DriveGraph},
    traffic::{RefuseCart, Traffic},
};
use std::sync::Arc;
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub phase: Phase,
    pub since: f64,
    pub gap: f64,
    pub time: f64,
    pub crew: [Dustman; CREW],
    doors: [Option<Door>; CREW],
    previous_velocity: Point,
}
pub struct RoundFrame<'a> {
    pub traffic: &'a Traffic,
    pub token: &'a RefuseCart,
    pub cart: Cart,
    pub dt: f64,
    pub driven: bool,
}
enum Command {
    None,
    Stop(Arc<DriveEdge>, f64),
    Work,
    Resume,
    Abandon,
}
/// A pure prepared round prefix. Its candidate RNG and queries belong to the
/// host's existing Source credit until commit; it issues no body write or birth.
pub struct Advance {
    cart: Cart,
    next: Round,
    command: Command,
}
impl Advance {
    pub fn next(&self) -> &Round {
        &self.next
    }
    pub fn commit(
        mut self,
        round: &mut Round,
        traffic: &mut Traffic,
        graph: &DriveGraph,
        token: &RefuseCart,
        bins: &mut [Bin],
        world: &impl Environment,
    ) -> Result<(), NetworkError> {
        match self.command {
            Command::None => {}
            Command::Stop(edge, s) => traffic.stop_refuse(graph, token, edge, s)?,
            Command::Work => traffic.work_refuse(token)?,
            Command::Resume => traffic.resume_refuse(token)?,
            Command::Abandon => {
                self.next.abandon(self.cart, false, bins, world);
                if traffic.refuse_frame(token).is_some() {
                    traffic.abandon_refuse(token)?;
                }
            }
        }
        *round = self.next;
        Ok(())
    }
}
impl Round {
    /// Call in Source order after the actual Garbage constructor: gap draw,
    /// then the two existing animation phase draws. No replacement selection.
    pub fn new(
        cart: Cart,
        first_id: u64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Self, NetworkError> {
        let gap = 16. * (1. + sample(random)?);
        let crew = [
            Dustman::new(first_id, cart, 0, sample(random)?)?,
            Dustman::new(
                first_id
                    .checked_add(1)
                    .ok_or(NetworkError::Limit("dustman logical IDs"))?,
                cart,
                1,
                sample(random)?,
            )?,
        ];
        Ok(Self {
            phase: Phase::Drive,
            since: 0.,
            gap,
            time: 0.,
            crew,
            doors: [None; CREW],
            previous_velocity: cart.velocity,
        })
    }
    pub fn lit(&self) -> bool {
        self.phase != Phase::Gone
            && (self.phase != Phase::Taken
                || self
                    .crew
                    .iter()
                    .any(|m| !m.gone && m.job == Job::Ride && m.down <= 0.))
    }
    pub fn empty(&self) -> bool {
        self.crew.iter().all(|m| m.gone)
    }
    /// Source take/abandon preparation. Bins are copied back by actual ID at
    /// publication, before the caller transfers the same car lease.
    pub fn abandon(&mut self, cart: Cart, taken: bool, bins: &mut [Bin], world: &impl Environment) {
        self.phase = if taken { Phase::Taken } else { Phase::Gone };
        self.previous_velocity = cart.velocity;
        self.time = 0.;
        for m in &mut self.crew {
            if m.gone {
                continue;
            }
            let bin = m.bin.and_then(|id| bins.iter_mut().find(|b| b.id == id));
            m.abandon(cart, taken, bin, world);
        }
    }
    /// Exact Source house-query eligibility, before any geometry/RNG work.
    pub fn house_probe(
        &self,
        traffic: &Traffic,
        token: &RefuseCart,
        cart: Cart,
        dt: f64,
    ) -> Option<Point> {
        if self.phase != Phase::Drive {
            return None;
        }
        let frame = traffic.refuse_frame(token)?;
        let leg = frame.route.legs().front()?;
        let edge = leg.edge()?;
        let raw = edge.raw();
        let s = frame.route.station() + 6.;
        if self.since + frame.speed * dt <= self.gap
            || !street(&raw.hw, raw.bridge, raw.tunnel)
            || distance(cart.point, CENTRE) >= ROUNDS
            || s <= leg.start() + 8.
            || s >= leg.end() - 10.
        {
            return None;
        }
        let p = leg.path().at(s);
        Some([p.x, p.y])
    }
    /// Runs BEFORE walking all dustmen, matching Refuse.update's round loop.
    /// Native uses a private candidate SessionRandom; held support does not
    /// publish this candidate or replay any earlier city phase.
    pub fn prepare(
        &self,
        frame: RoundFrame<'_>,
        world: &mut impl Environment,
        tram_near: &mut impl FnMut(Point, f64) -> Result<bool, NetworkError>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Advance, NetworkError> {
        let RoundFrame {
            traffic,
            token,
            cart,
            dt,
            driven,
        } = frame;
        if token.id() != cart.id
            || !traffic.refuse_is_current(token)
            || !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
        {
            return Err(NetworkError::Invalid("Refuse actual round frame"));
        }
        let mut next = *self;
        let mut command = Command::None;
        if self.phase == Phase::Taken {
            if next.empty() {
                next.phase = Phase::Gone;
                return Ok(Advance {
                    cart,
                    next,
                    command,
                });
            }
            let pull = distance(cart.velocity, next.previous_velocity) / dt.max(1e-3);
            next.previous_velocity = cart.velocity;
            next.time = if driven || cart.speed() > 0.5 {
                0.
            } else {
                next.time + dt
            };
            if cart.burnt || next.time > 6. {
                for m in &mut next.crew {
                    if m.gone {
                        continue;
                    }
                    if m.job == Job::Ride {
                        m.point[0] += -cart.heading.sin() * m.side * 0.8;
                        m.point[1] += cart.heading.cos() * m.side * 0.8;
                    }
                    if m.job != Job::Leave {
                        m.go(Job::Leave);
                    }
                }
                next.phase = Phase::Gone;
            } else {
                for m in &mut next.crew {
                    if !m.gone {
                        m.hold_on(cart, pull, dt, random)?;
                    }
                }
            }
        } else if self.phase != Phase::Gone {
            let Some(frame) = traffic.refuse_frame(token) else {
                // The caller must apply Source abandon to its actual bins too.
                next.phase = Phase::Gone;
                next.time = 0.;
                next.previous_velocity = cart.velocity;
                return Ok(Advance {
                    cart,
                    next,
                    command: Command::Abandon,
                });
            };
            if frame.car.id() != cart.id {
                return Err(NetworkError::Invalid("Refuse same actual car"));
            }
            next.time += dt;
            match self.phase {
                Phase::Drive => {
                    next.since += frame.speed * dt;
                    if let Some(leg) = frame.route.legs().front()
                        && let Some(edge) = leg.edge()
                    {
                        let s = frame.route.station() + 6.;
                        let raw = edge.raw();
                        if next.since > next.gap
                            && street(&raw.hw, raw.bridge, raw.tunnel)
                            && distance(cart.point, CENTRE) < ROUNDS
                            && s > leg.start() + 8.
                            && s < leg.end() - 10.
                        {
                            let p = leg.path().at(s);
                            let found = if tram_near([p.x, p.y], 3.)? {
                                Vec::new()
                            } else {
                                doors(leg.path(), s, raw.oneway, raw.width, world)?
                            };
                            if found.is_empty() {
                                next.since = next.gap - 5.;
                            } else {
                                next.doors = std::array::from_fn(|i| found.get(i).copied());
                                next.phase = Phase::Brake;
                                next.time = 0.;
                                command = Command::Stop(edge.clone(), s);
                            }
                        }
                    }
                }
                Phase::Brake => {
                    if frame.speed < 0.3 && frame.left < 1.5 {
                        next.phase = Phase::Work;
                        next.time = 0.;
                        command = Command::Work;
                        let count = next.doors.iter().flatten().count();
                        if count == 0 {
                            return Err(NetworkError::Invalid(
                                "Refuse stopped without actual door",
                            ));
                        }
                        for (i, m) in next.crew.iter_mut().enumerate() {
                            if !m.gone && m.job == Job::Ride {
                                m.start_fetch(cart, next.doors[i % count].unwrap(), i >= count);
                            }
                        }
                    } else if next.time > 12. || frame.left == f64::INFINITY {
                        next.phase = Phase::Drive;
                        next.since = 0.;
                        command = Command::Resume;
                    }
                }
                Phase::Work => {
                    command = Command::Work;
                    if next.time > 1.
                        && next
                            .crew
                            .iter()
                            .filter(|m| !m.gone)
                            .all(|m| m.job == Job::Ride)
                    {
                        next.phase = Phase::Drive;
                        next.since = 0.;
                        next.gap = 16. * (1. + sample(random)?);
                        next.time = 0.;
                        command = Command::Resume;
                    }
                }
                Phase::Taken | Phase::Gone => unreachable!(),
            }
            for m in &mut next.crew {
                if !m.gone && m.job == Job::Ride && m.down <= 0. {
                    m.ride(cart);
                }
            }
        }
        Ok(Advance {
            cart,
            next,
            command,
        })
    }
}
