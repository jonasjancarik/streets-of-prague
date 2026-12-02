//! Source main.ts car/tram pass, using the existing body_contact kernel.
//! Tram keys remain a separate namespace and their rail controller is immutable
//! to this pass. No car-pair smash, dent damage or passenger-profile crime.
use super::*;
use sop_core::{
    traffic::CarKey,
    trams::{MAX_TRAMS, Part, TramId},
};
#[derive(Clone, Debug)]
pub struct TramKey {
    scope: Arc<()>,
    epoch: u32,
    id: TramId,
}
impl TramKey {
    pub(crate) fn new(scope: Arc<()>, epoch: u32, id: TramId) -> Self {
        Self { scope, epoch, id }
    }
    pub fn id(&self) -> TramId {
        self.id
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub(crate) fn owns(&self, scope: &Arc<()>, epoch: u32) -> bool {
        epoch == self.epoch && Arc::ptr_eq(scope, &self.scope)
    }
}
#[derive(Clone)]
pub struct TramBody {
    pub key: TramKey,
    pub point: [f64; 2],
    pub velocity: [f64; 2],
    pub height: Option<f64>,
    pub circles: [[f64; 2]; 21],
    pub parts: [Part; 3],
    pub heights: [Option<f64>; 3],
    pub shove: [Option<CarKey>; 64],
    pub shove_count: usize,
}
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    scope: &'a Arc<()>,
    epoch: u32,
    sequence: u64,
    bodies: &'a [TramBody],
    rider: Option<TramId>,
}
impl<'a> Frame<'a> {
    pub fn bodies(&self) -> &'a [TramBody] {
        self.bodies
    }
    pub fn riding(&self) -> bool {
        self.rider.is_some()
    }
    pub(crate) fn new(
        scope: &'a Arc<()>,
        epoch: u32,
        sequence: u64,
        bodies: &'a [TramBody],
        rider: Option<TramId>,
    ) -> Self {
        Self {
            scope,
            epoch,
            sequence,
            bodies,
            rider,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Contact {
    pub tram: TramKey,
    pub car: Key,
    pub contact: body_contact::Contact,
    pub detached: Option<CityActorId>,
    pub mass: f64,
    pub controlled: bool,
}
fn car_key(key: Key) -> CarKey {
    CarKey(match key {
        Key::Foreground => 2,
        Key::City(id) => id.encoded(),
    })
}
impl NativeMotion {
    pub fn prepare_trams(&mut self, budget: &sop_core::network::GraphBudget) -> Result<(), Error> {
        if self.tram_charge.is_some() {
            return Ok(());
        }
        let bytes = self
            .limits
            .events
            .checked_mul(std::mem::size_of::<Contact>())
            .ok_or(Error::Limit)?;
        let charge = budget.reserve_memory(bytes).map_err(|_| Error::Limit)?;
        let mut events = Vec::new();
        events
            .try_reserve_exact(self.limits.events)
            .map_err(|_| Error::Limit)?;
        if events.capacity() > self.limits.events {
            return Err(Error::Limit);
        }
        self.tram_events = events;
        self.tram_charge = Some(charge);
        Ok(())
    }

    pub fn collide_trams_without_cycles(
        &mut self,
        host: &mut impl HostBodies,
        traffic: &mut impl TrafficAccess,
        world: &impl Ground,
        frame: Frame<'_>,
    ) -> Result<(), Error> {
        self.collide_trams(host, traffic, world, &mut NoCycleEffects, frame)
    }
    pub fn tram_events(&self) -> &[Contact] {
        &self.tram_events
    }
    #[allow(clippy::too_many_arguments)]
    pub fn collide_trams(
        &mut self,
        host: &mut impl HostBodies,
        traffic: &mut impl TrafficAccess,
        world: &impl Ground,
        effects: &mut impl CycleEffects,
        frame: Frame<'_>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if host.game().paused {
            return Ok(());
        }
        if self.phase_generation == 0
            || self.advanced
            || self.standing_pending
            || frame.sequence == 0
            || self
                .last_tram
                .as_ref()
                .is_some_and(|(scope, epoch, sequence)| {
                    Arc::ptr_eq(scope, frame.scope)
                        && (*epoch > frame.epoch
                            || *epoch == frame.epoch && *sequence >= frame.sequence)
                })
        {
            return Err(Error::Sequence);
        }
        if self.tram_charge.is_none() || frame.bodies.len() > MAX_TRAMS {
            return Err(Error::Limit);
        }
        if frame
            .rider
            .is_some_and(|id| !frame.bodies.iter().any(|b| b.key.id() == id))
        {
            return Err(Error::Provider);
        }
        for (i, t) in frame.bodies.iter().enumerate() {
            if !t.key.owns(frame.scope, frame.epoch)
                || frame.bodies[..i].iter().any(|b| b.key.id == t.key.id)
                || t.shove_count > 64
                || !t
                    .point
                    .into_iter()
                    .chain(t.velocity)
                    .chain(t.circles.iter().flatten().copied())
                    .chain(t.height)
                    .chain(t.heights.into_iter().flatten())
                    .chain(t.parts.iter().flat_map(|p| [p.x, p.y, p.angle]))
                    .all(f64::is_finite)
            {
                return Err(Error::Provider);
            }
        }
        self.last_tram = Some((frame.scope.clone(), frame.epoch, frame.sequence));
        self.tram_events.clear();
        let result = (|| {
            for t in frame.bodies {
                self.candidates.values.clear();
                traffic.candidates(t.point, 20., &mut self.candidates)?;
                self.seen.fill(None);
                let mut foreground = false;
                for ci in 0..self.candidates.values.len() {
                    let key = self.candidates.values[ci];
                    match key {
                        Key::Foreground => {
                            if foreground {
                                continue;
                            }
                            foreground = true;
                        }
                        Key::City(id) => {
                            let slot = id.slot() as usize;
                            if slot >= self.seen.len() {
                                return Err(Error::Provider);
                            }
                            if self.seen[slot] == Some(id) {
                                continue;
                            }
                            self.seen[slot] = Some(id);
                        }
                    }
                    // Genuine retired snapshot members are skipped only through the existing
                    // exact full-ID retirement witness, never inferred missing-body success.
                    if let Key::City(id) = key
                        && traffic.retired_before_contacts(id)
                        && self.index(id).is_none()
                        && host.body(key).is_none()
                    {
                        continue;
                    }
                    let body = self.actual_body(host, traffic, key)?;
                    let car = body.car;
                    if (car.x - t.point[0]).abs() >= 22.
                        || (car.y - t.point[1]).abs() >= 22.
                        || body_contact::apart(body.support.height, t.height)
                    {
                        continue;
                    }
                    if car.external_motion.is_some() {
                        return Err(Error::Provider);
                    } // Required real Rapier tram proxy is not installed.
                    let circles = car.collision_circles().map_err(Error::Contact)?;
                    let touching = t.circles.iter().any(|a| {
                        circles
                            .points()
                            .iter()
                            .any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1.25 + circles.radius)
                    });
                    let city = if let Key::City(id) = key {
                        Some(id)
                    } else {
                        None
                    };
                    let loose = city.and_then(|id| self.index(id));
                    let is_traffic = host.body(key).is_none() && loose.is_none();
                    let shove = t.shove[..t.shove_count].contains(&Some(car_key(key)));
                    let d = (car.x - t.point[0]).hypot(car.y - t.point[1]);
                    let closing = ((t.velocity[0] - car.vx) * (car.x - t.point[0])
                        + (t.velocity[1] - car.vy) * (car.y - t.point[1]))
                        / if d == 0. { 1. } else { d };
                    if is_traffic && (!touching || closing < 1. && !shove) {
                        continue;
                    }
                    if !touching {
                        continue;
                    }
                    if body.held || !native_car::ready(car, world, 0.05) {
                        return Err(Error::Unready);
                    }
                    presentation::car_transform(car, body.support, world)
                        .map_err(|_| Error::MissingBody)?;
                    if self.events.len() + self.tram_events.len() == self.limits.events {
                        return Err(Error::Limit);
                    }
                    if is_traffic {
                        if self.loose.len() + self.reserved_returns() == self.limits.loose {
                            return Err(Error::Limit);
                        }
                        effects.preflight(key, car)?;
                    }
                    let mut index = loose;
                    let mut detached = None;
                    if is_traffic {
                        let id = city.ok_or(Error::Provider)?;
                        let vehicle = traffic.take_for_shunt(id).ok_or(Error::Provider)?;
                        if vehicle.id() != id {
                            return Err(Error::Provider);
                        }
                        let i = self.loose.len();
                        self.loose.push(LooseVehicle {
                            vehicle,
                            settled: false,
                            held: false,
                            transform: None,
                            active: false,
                            already_advanced: false,
                        });
                        self.indices[id.slot() as usize] = Some(i);
                        index = Some(i);
                        detached = Some(id);
                        let car = &mut self.loose[i].vehicle.car;
                        effects.throw_rider(key, car, t.velocity, 0)?;
                    }
                    let controlled = host.controls(key);
                    let car = if host.body(key).is_some() {
                        host.car_mut(key).ok_or(Error::Provider)?
                    } else if let Some(i) = index {
                        &mut self.loose[i].vehicle.car
                    } else {
                        return Err(Error::Provider);
                    };
                    let role = if controlled {
                        Role::Player
                    } else {
                        Role::Loose
                    };
                    let contact = body_contact::resolve_tram(
                        body_contact::KinematicTram {
                            position: t.point,
                            velocity: t.velocity,
                            circles: &t.circles,
                        },
                        car,
                        role,
                        &circles,
                    )
                    .map_err(Error::Contact)?;
                    if contact.hit >= 1. && !controlled {
                        car.tip_cycle(car.x - contact.point[0], car.y - contact.point[1])
                            .map_err(|_| Error::Provider)?;
                    }
                    if contact.hit > 0. && shove {
                        let ang = t.parts[2].angle;
                        let right = [ang.sin(), -ang.cos()];
                        let lat = car.vx * right[0] + car.vy * right[1];
                        if lat < 1.2 {
                            car.vx += right[0] * (1.2 - lat);
                            car.vy += right[1] * (1.2 - lat);
                        }
                    }
                    let mass = 30000f64.max(car.mass());
                    if contact.hit > 0. {
                        self.tram_events.push(Contact {
                            tram: t.key.clone(),
                            car: key,
                            contact,
                            detached,
                            mass,
                            controlled,
                        });
                    }
                    if controlled {
                        host.game_mut().last_impact = host.game().last_impact.max(contact.hit);
                    }
                    if host.body(key).is_some() {
                        host.refresh_transform(key, world)?;
                    }
                    if let Some(i) = index {
                        let v = &mut self.loose[i];
                        v.settled = false;
                        v.transform = Some(
                            presentation::car_transform(&v.vehicle.car, &v.vehicle.support, world)
                                .map_err(|_| Error::MissingBody)?,
                        );
                        if detached.is_some() {
                            v.vehicle.complete_source_contact_release();
                        }
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.fatal = Some(e)
        }
        result
    }
}
