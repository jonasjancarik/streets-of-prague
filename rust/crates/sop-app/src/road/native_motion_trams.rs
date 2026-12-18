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
    pub fn new(scope: Arc<()>, epoch: u32, id: TramId) -> Self {
        Self { scope, epoch, id }
    }
    pub fn id(&self) -> TramId {
        self.id
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn owns(&self, scope: &Arc<()>, epoch: u32) -> bool {
        epoch == self.epoch && Arc::ptr_eq(scope, &self.scope)
    }
}
/// Genuine Source tram circle radius (src/main.ts tram contact phase).
pub const BODY_RADIUS:f64=1.25;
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
/// A borrowed view of the sole sealed rigid solve. No rail/car receipt is
/// copied into a second queue, and absent contacts are distinct from an absent
/// three-part proxy group.
pub trait RigidContacts {
    fn stamp(&self) -> Result<(u64, u64), Error>;
    fn covers(&self, epoch: u32, body: &TramBody) -> bool;
    fn contact(&self, epoch: u32, id: TramId, car: Key) -> Option<body_contact::Contact>;
    /// Strict penetration from the same solve, for a requested shove only.
    fn shove_overlap(&self, _epoch:u32, _id:TramId, _car:Key)->Option<body_contact::Contact>{None}
}
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    scope: &'a Arc<()>,
    epoch: u32,
    sequence: u64,
    bodies: &'a [TramBody],
    rider: Option<TramId>,
    driving: bool,
    rigid: Option<&'a dyn RigidContacts>,
}
impl<'a> Frame<'a> {
    pub fn bodies(&self) -> &'a [TramBody] {
        self.bodies
    }
    pub fn riding(&self) -> bool {
        self.rider.is_some()
    }
    /// main.ts offTrams. The contact normal gates the response, but the
    /// escape direction is perpendicular to the normal-boosted velocity.
    /// A blocked push still has a contact and can cause the leap.
    pub fn civilian_leap(&self, id: TramId, velocity: [f64;2], normal: [f64;2], down: bool) -> Option<[f64;2]> {
        if down || !self.driving || self.rider != Some(id)
            || velocity[0]*normal[0]+velocity[1]*normal[1] <= 2. {
            return None;
        }
        let vx = velocity[0] + normal[0]*2.;
        let vy = velocity[1] + normal[1]*2.;
        let speed = vx.hypot(vy);
        Some([-vy/speed, vx/speed])
    }
    pub fn with_driver(mut self, driving: bool) -> Self {
        self.driving = driving;
        self
    }
    pub fn with_rigid(mut self, rigid: &'a dyn RigidContacts) -> Self {
        self.rigid = Some(rigid);
        self
    }
    pub fn rigid(&self) -> bool {
        self.rigid.is_some()
    }
    pub fn new(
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
            driving: false,
            rigid: None,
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
    /// Applied by the same rigid owner after the original Source contact
    /// phase. The legacy branch has already applied its own lateral velocity.
    pub rigid_shove: bool,
}
fn car_key(key: Key) -> CarKey {
    CarKey(match key {
        Key::Foreground => 2,
        Key::City(id) => id.encoded(),
    })
}
#[derive(Clone, Copy, Default)]
pub(super) struct Cursor {
    tram: usize,
    candidate: usize,
    foreground: bool,
    retry: Option<Key>,
}
// Additional persistent contacts beyond the ordinary event array. Both
// the full-city budget and the actual allocation use this same capacity.
const RIGID_PAIRS: usize = MAX_TRAMS * contact_capacity::HOST_CAR_BODIES;
pub const RIGID_PAIR_BYTES: usize = RIGID_PAIRS * std::mem::size_of::<Contact>();

impl NativeMotion {
    pub fn prepare_trams(&mut self, budget: &sop_core::network::GraphBudget) -> Result<(), Error> {
        self.prepare_tram_events(budget, self.limits.events)
    }
    pub fn prepare_rigid_trams(
        &mut self,
        budget: &sop_core::network::GraphBudget,
    ) -> Result<(), Error> {
        let capacity = RIGID_PAIRS
            .checked_add(self.limits.events)
            .ok_or(Error::Limit)?;
        self.prepare_tram_events(budget, capacity)
    }
    pub fn tram_event_reservation_bytes(&self) -> usize {
        self.tram_events.capacity() * std::mem::size_of::<Contact>()
    }
    fn prepare_tram_events(
        &mut self,
        budget: &sop_core::network::GraphBudget,
        capacity: usize,
    ) -> Result<(), Error> {
        if self.tram_charge.is_some() && self.tram_events.capacity() >= capacity {
            return Ok(());
        }
        if !self.tram_events.is_empty() {
            return Err(Error::Sequence);
        }
        let bytes = capacity
            .checked_mul(std::mem::size_of::<Contact>())
            .ok_or(Error::Limit)?;
        let charge = budget.reserve_memory(bytes).map_err(|_| Error::Limit)?;
        let mut events = Vec::new();
        events
            .try_reserve_exact(capacity)
            .map_err(|_| Error::Limit)?;
        if events.capacity() > capacity {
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
        self.collide_trams_with_releases(host, traffic, world, effects, frame, &mut |_,_,_,_,_| Ok(()))
    }

    /// The ridden line's controller decides whether the rider is the driver.
    /// Notify at actual Traffic release, including a shove without an impact.
    pub fn collide_trams_with_releases<H: HostBodies, T: TrafficAccess, E: CycleEffects>(
        &mut self,
        host: &mut H,
        traffic: &mut T,
        world: &impl Ground,
        effects: &mut E,
        frame: Frame<'_>,
        released: &mut impl FnMut(&mut Self, &mut H, &mut T, &mut E, [f64; 2]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fatal {
            return Err(e);
        }
        if host.game().paused {
            return Ok(());
        }
        let rigid_stamp = frame.rigid.map(|rigid| rigid.stamp()).transpose()?;
        if rigid_stamp
            .is_some_and(|(owner, sequence)| owner != u64::from(frame.epoch) || sequence == 0)
        {
            tracing::error!(?rigid_stamp,epoch=frame.epoch,"tram rigid frame epoch mismatch");
            return Err(Error::Sequence);
        }
        // The sealed rigid batch, rather than a newly minted Source view, owns
        // once-only effects under R2. Legacy keeps its original body sequence.
        let contact_sequence = rigid_stamp.map_or(frame.sequence, |(_, sequence)| sequence);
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
                            || *epoch == frame.epoch
                                && (*sequence > contact_sequence
                                    || *sequence == contact_sequence && self.tram_cursor.is_none()))
                })
        {
            tracing::error!(generation=self.phase_generation,advanced=self.advanced,standing=self.standing_pending,body_sequence=frame.sequence,contact_sequence,last=?self.last_tram.as_ref().map(|(_,e,s)|(*e,*s)),resume=self.tram_cursor.is_some(),"tram Source contact phase or replay mismatch");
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
        let fresh = self.tram_cursor.is_none();
        if fresh {
            self.last_tram = Some((frame.scope.clone(), frame.epoch, contact_sequence));
            self.tram_events.clear();
            if rigid_stamp.is_some() {
                effects.begin_external_contacts(rigid_stamp)?;
            }
        }
        let mut cursor = self.tram_cursor.take().unwrap_or_default();
        let result = (|| {
            while cursor.tram < frame.bodies.len() {
                let t = &frame.bodies[cursor.tram];
                if cursor.candidate == 0 && cursor.retry.is_none() {
                    self.candidates.values.clear();
                    traffic.candidates(t.point, 20., &mut self.candidates)?;
                    self.seen.clear();
                    cursor.foreground = false;
                }
                while cursor.candidate < self.candidates.values.len() {
                    let key = if let Some(key) = cursor.retry {
                        key
                    } else {
                        let key = self.candidates.values[cursor.candidate];
                        match key {
                            Key::Foreground => {
                                if cursor.foreground {
                                    cursor.candidate += 1;
                                    continue;
                                }
                                cursor.foreground = true;
                            }
                            Key::City(id) => {
                                if self.seen.contains(&id) {
                                    cursor.candidate += 1;
                                    continue;
                                }
                                if self.seen.len()==self.limits.slots{return Err(Error::Limit);}
                        self.seen.insert(id);
                            }
                        }
                        cursor.retry = Some(key);
                        key
                    };
                    self.tram_candidate(host, traffic, world, effects, frame, t, key, released)?;
                    cursor.retry = None;
                    cursor.candidate += 1;
                }
                cursor.tram += 1;
                cursor.candidate = 0;
            }
            if frame.rigid.is_some() {
                effects.end_external_contacts()?;
            }
            Ok(())
        })();
        if matches!(result, Err(Error::Held)) {
            self.tram_cursor = Some(cursor);
        } else if let Err(e) = result {
            self.fatal = Some(e);
        }
        result
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Same Source tram callback owners and frozen body"
    )]
    fn tram_candidate<H: HostBodies, T: TrafficAccess, E: CycleEffects>(
        &mut self,
        host: &mut H,
        traffic: &mut T,
        world: &impl Ground,
        effects: &mut E,
        frame: Frame<'_>,
        t: &TramBody,
        key: Key,
        released: &mut impl FnMut(&mut Self, &mut H, &mut T, &mut E, [f64; 2]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        // Genuine retired snapshot members are skipped only through the existing
        // exact full-ID retirement witness, never inferred missing-body success.
        if let Key::City(id) = key
            && traffic.retired_before_contacts(id)
            && self.index(id).is_none()
            && host.body(key).is_none()
        {
            return Ok(());
        }
        let body = self.actual_body(host, traffic, key)?;
        let car = body.car;
        if (car.x - t.point[0]).abs() >= 22.
            || (car.y - t.point[1]).abs() >= 22.
            || body_contact::apart(body.support.height, t.height)
        {
            return Ok(());
        }
        let circles = car.collision_circles().map_err(Error::Contact)?;
        let touching = t.circles.iter().any(|a| {
            circles.points().iter().any(|b| (a[0]-b[0]).hypot(a[1]-b[1])<BODY_RADIUS+circles.radius)
        });
        if self.dormant_body(host,traffic,key)? {
            if touching {
                tracing::error!(
                    ?key, tram=?t.key.id(), car=?[car.x,car.y], floor=?body.support.height,
                    centre=?t.point, heights=?t.heights, phase="trams",
                    "actual dormant parked contact lacks promotion"
                );
                return Err(Error::DormantContact);
            }
            return Ok(());
        }
        let shove = t.shove[..t.shove_count].contains(&Some(car_key(key)));
        let rigid_contact = if let Some(motion) = car.external_motion {
            let rigid = frame.rigid.ok_or(Error::Provider)?;
            let stamp=rigid.stamp()?;
            if stamp != (motion.owner, motion.sequence)||motion.owner != u64::from(frame.epoch){
                tracing::error!(?key,tram=?t.key.id(),?stamp,car_owner=motion.owner,car_sequence=motion.sequence,epoch=frame.epoch,"tram car receipt phase mismatch");
                return Err(Error::Sequence);
            }
            let contact=rigid.contact(frame.epoch,t.key.id(),key).or_else(|| {
                if shove {rigid.shove_overlap(frame.epoch,t.key.id(),key)} else {None}
            });
            // Source's 22m near query is broadphase only. Neither its circles
            // nor the sole rigid solve found contact: no rail body is needed
            // for this unrelated candidate. Actual Source or solved contacts
            // still require the complete same-frame three-part proxy group.
            if !touching&&contact.is_none(){return Ok(());}
            if !rigid.covers(frame.epoch,t){
                tracing::error!(?key,tram=?t.key.id(),?stamp,touching,solved=contact.is_some(),car=?[car.x,car.y],tram_centre=?t.point,"tram contact missing same-frame three-part coverage");
                return Err(Error::Sequence);
            }
            match contact {
                Some(contact) => Some(contact),
                None => return Ok(()),
            }
        } else {
            None
        };
        let city = if let Key::City(id) = key {
            Some(id)
        } else {
            None
        };
        let loose = city.and_then(|id| self.index(id));
        let is_traffic = host.body(key).is_none() && loose.is_none();
        let d = (car.x - t.point[0]).hypot(car.y - t.point[1]);
        let closing = ((t.velocity[0] - car.vx) * (car.x - t.point[0])
            + (t.velocity[1] - car.vy) * (car.y - t.point[1]))
            / if d == 0. { 1. } else { d };
        if is_traffic
            && rigid_contact.map_or(!touching || closing < 1. && !shove, |hit| {
                hit.hit < 1. && !shove
            })
        {
            return Ok(());
        }
        if !touching && rigid_contact.is_none() {
            return Ok(());
        }
        if body.held || !native_car::ready(car, world, 0.05) || effects.contact_support_pending() {
            effects.prepare_contact_support(&[(key,body)])?;
        }
        presentation::car_transform(car, body.support, world).map_err(|_| Error::MissingBody)?;
        if if frame.rigid.is_some() {
            self.tram_events.len() == self.tram_events.capacity()
        } else {
            self.events.len() + self.tram_events.len() == self.limits.events
        } {
            return Err(Error::Limit);
        }
        if is_traffic {
            if self.loose.len() + self.reserved_returns() == self.limits.loose {
                return Err(Error::Limit);
            }
            effects.preflight(key, car)?;
            effects.prepare_throw(key, car, t.velocity, 0)?;
        }
        let mut index = loose;
        let mut detached = None;
        if is_traffic {
            let id = city.ok_or(Error::Provider)?;
            let mut vehicle = traffic.take_for_shunt(id).ok_or(Error::Provider)?;
            if vehicle.id() != id {
                return Err(Error::Provider);
            }
            let i = self.loose.len();
            vehicle.publish_source_loose().map_err(|_|Error::Provider)?;
            self.loose.push(LooseVehicle {
                standing: Default::default(),
                vehicle,
                settled: false,
                held: false,
                transform: None,
                active: false,
                already_advanced: false,
            });
            self.indices.insert(id,i);
            index = Some(i);
            detached = Some(id);
            let car = &mut self.loose[i].vehicle.car;
            effects.throw_rider(key, car, t.velocity, 0)?;
            if frame.driving && frame.rider == Some(t.key.id()) {
                let at = [car.x, car.y];
                released(self, host, traffic, effects, at).map_err(|_| Error::ContactCallback)?;
            }
        }
        // Only a support-held body reaches here after the same canonical
        // footprint/pose was authenticated; resume no movement clock.
        if host.body(key).is_some(){host.resume_contact_support(key,world)?;}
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
        let contact = if let Some(contact) = rigid_contact {
            contact
        } else {
            body_contact::resolve_tram(
                body_contact::KinematicTram {
                    position: t.point,
                    velocity: t.velocity,
                    circles: &t.circles,
                },
                car,
                role,
                &circles,
            )
            .map_err(Error::Contact)?
        };
        if contact.impulse && contact.hit >= 1.2 {
            effects.smash(Smash::Rail{point:contact.point,speed:contact.hit});
        }
        if contact.hit >= 1. && !controlled {
            car.tip_cycle(car.x - contact.point[0], car.y - contact.point[1])
                .map_err(|_| Error::Provider)?;
        }
        // car.ts collideBodies returns a truthy 0.001 for separating
        // penetration. Preserve the shove decision and actual measured speed.
        let rigid_shove = rigid_contact.is_some() && shove;
        if contact.hit > 0. && shove && rigid_contact.is_none() {
            let ang = t.parts[2].angle;
            let right = [ang.sin(), -ang.cos()];
            let lat = car.vx * right[0] + car.vy * right[1];
            if lat < 1.2 {
                car.vx += right[0] * (1.2 - lat);
                car.vy += right[1] * (1.2 - lat);
            }
        }
        let mass = 30000f64.max(car.mass());
        if contact.hit > 0. || rigid_shove {
            self.tram_events.push(Contact {
                tram: t.key.clone(),
                car: key,
                contact,
                detached,
                mass,
                controlled,
                rigid_shove,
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
            v.held = false;
            v.settled = false;
            v.transform = Some(
                presentation::car_transform(&v.vehicle.car, &v.vehicle.support, world)
                    .map_err(|_| Error::MissingBody)?,
            );
            if detached.is_some() {
                v.vehicle.complete_source_contact_release();
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod driven_leap_tests {
    use super::*;
    #[test]
    fn only_a_driven_approaching_tram_causes_a_lateral_leap() {
        let scope=Arc::new(());
        let id=TramId(7);
        let passenger=Frame::new(&scope,1,1,&[],Some(id));
        let v=[4.,8.];
        let n=[1.,0.];
        assert_eq!(passenger.civilian_leap(id,v,n,false),None);
        let driver=passenger.with_driver(true);
        assert_eq!(driver.civilian_leap(id,v,n,false),Some([-0.8,0.6]));
        assert_eq!(driver.civilian_leap(TramId(8),v,n,false),None);
        assert_eq!(driver.civilian_leap(id,v,n,true),None);
        assert_eq!(driver.civilian_leap(id,[2.,8.],n,false),None);
        assert_eq!(driver.civilian_leap(id,[-3.,0.],n,false),None);
    }
}
