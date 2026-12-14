//! Actual Source funicular car/body phase, after ordinary body contacts. A
//! solved R2 body receives gameplay jolt only; legacy peers use the same Source
//! collideBodies kernel. Nothing detaches a service or moves the rail authority.
use super::*;
use sop_core::funicular::contact::Frame;
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Receipt {
    pub epoch: u32,
    pub sequence: u64,
    pub legacy_hits: usize,
    pub solved_hits: usize,
    pub controlled_hit: f64,
}
#[derive(Clone, Copy)]
pub struct Solved {
    pub epoch: u32,
    pub sequence: u64,
    pub source: Key,
    pub car: usize,
    pub hit: f64,
    pub point: [f64;2],
}
impl NativeMotion {
    pub fn funicular_receipt(&self) -> Option<Receipt> {
        self.last_funicular
    }
    #[allow(clippy::too_many_arguments, reason="same solved contact stream, independent Source listeners")]
    pub fn collide_funicular(
        &mut self,
        host: &mut impl HostBodies,
        traffic: &mut impl TrafficAccess,
        world: &impl Ground,
        frame: Frame,
        sequence: u64,
        solved: impl IntoIterator<Item = Solved>,
        mut crash: impl FnMut([f64;2], f64),
    ) -> Result<Receipt, Error> {
        if self.fatal.is_some()
            || host.game().paused
            || frame.epoch == 0
            || sequence == 0
            || self.phase_generation == 0
            || self.last_funicular.is_some_and(|last| {
                last.epoch > frame.epoch || last.epoch == frame.epoch && last.sequence >= sequence
            })
        {
            return Err(Error::Sequence);
        }
        let mut receipt = Receipt {
            epoch: frame.epoch,
            sequence,
            legacy_hits: 0,
            solved_hits: 0,
            controlled_hit: 0.,
        };
        for hit in solved {
            if hit.epoch != frame.epoch
                || hit.sequence != sequence
                || hit.car >= 3
                || !hit.point.into_iter().all(f64::is_finite)
                || !hit.hit.is_finite()
                || hit.hit < 0.
            {
                return Err(Error::Provider);
            }
            let body = self.actual_body(host, traffic, hit.source)?;
            if body
                .car
                .external_motion
                .is_none_or(|m| m.owner != u64::from(frame.epoch) || m.sequence != sequence)
            {
                return Err(Error::Provider);
            }
            if hit.hit >= 1.2 { crash(hit.point,hit.hit); }
            receipt.solved_hits += 1;
            if host.controls(hit.source) {
                receipt.controlled_hit = receipt.controlled_hit.max(hit.hit);
            }
        }
        for f in frame.bodies.into_iter().flatten() {
            let (points, n) = f.circles().map_err(|_| Error::Provider)?;
            self.candidates.values.clear();
            traffic.candidates(f.point, f.length / 2. + 5., &mut self.candidates)?;
            self.seen.clear();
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
                        if self.seen.contains(&id) {
                            continue;
                        }
                        if self.seen.len()==self.limits.slots{return Err(Error::Limit);}
                        self.seen.insert(id);
                    }
                }
                if let Key::City(id) = key
                    && traffic.retired_before_contacts(id)
                    && self.index(id).is_none()
                    && host.body(key).is_none()
                {
                    continue;
                }
                let body = self.actual_body(host, traffic, key)?;
                let car = body.car;
                if body_contact::apart(body.support.height, Some(f.height))
                    || car.external_motion.is_some()
                {
                    continue;
                }
                let circles = car.collision_circles().map_err(Error::Contact)?;
                if !points[..n].iter().any(|a| {
                    circles
                        .points()
                        .iter()
                        .any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) < f.width / 2. + circles.radius)
                }) {
                    continue;
                }
                if self.dormant_body(host,traffic,key)? {return Err(Error::DormantContact);}
                if body.held || !native_car::ready(car, world, 0.05) {
                    return Err(Error::Unready);
                }
                let controlled = host.controls(key);
                let city = if let Key::City(id) = key {
                    Some(id)
                } else {
                    None
                };
                let index = city.and_then(|id| self.index(id));
                let role = if controlled {
                    Role::Player
                } else if index.is_some() || host.body(key).is_some() {
                    Role::Loose
                } else {
                    Role::Traffic
                };
                let car = if host.body(key).is_some() {
                    host.car_mut(key).ok_or(Error::Provider)?
                } else if let Some(i) = index {
                    &mut self.loose[i].vehicle.car
                } else {
                    &mut traffic
                        .vehicle_mut(city.ok_or(Error::Provider)?)
                        .ok_or(Error::Provider)?
                        .car
                };
                let contact = body_contact::resolve_rail(
                    body_contact::KinematicRail {
                        position: f.point,
                        velocity: f.velocity,
                        circles: &points[..n],
                        radius: f.width / 2.,
                    },
                    car,
                    role,
                    &circles,
                )
                .map_err(Error::Contact)?;
                if contact.impulse && contact.hit >= 1.2 { crash(contact.point,contact.hit); }
                receipt.legacy_hits += 1;
                if controlled {
                    receipt.controlled_hit = receipt.controlled_hit.max(contact.hit);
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
                }
            }
        }
        host.game_mut().last_impact = host.game().last_impact.max(receipt.controlled_hit);
        self.last_funicular = Some(receipt);
        Ok(receipt)
    }
}
