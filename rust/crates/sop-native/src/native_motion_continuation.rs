//! Cursor over the existing Source body pass. No second solve or contact queue.
use super::*;
#[derive(Clone, Copy)]
struct OuterPlan {
    keys: [Option<Key>; 2],
    borrowed: Option<(Key, usize)>,
    host_count: usize,
    insert: Option<usize>,
    ordinary: usize,
    count: usize,
}
#[derive(Clone, Copy)]
struct Current {
    key: Key,
    circles: body_contact::Circles,
    index: usize,
    saw_foreground: bool,
    retry: Option<Key>,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Cursor {
    started: bool,
    phase: u8,
    external: usize,
    detached: Option<CityActorId>,
    fall: usize,
    plan: Option<OuterPlan>,
    outer: usize,
    current: Option<Current>,
    foreground_done: bool,
}
impl NativeMotion {
    pub(super) fn collide_retained<H: HostBodies, T: TrafficAccess, E: CycleEffects>(
        &mut self,
        host: &mut H,
        traffic: &mut T,
        world: &impl Ground,
        effects: &mut E,
        contact: &mut impl FnMut(&mut Self, &mut H, &mut T, &mut E, PairNotice) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut c = self.car_cursor.take().unwrap_or_default();
        let result = self.collide_cursor(&mut c, host, traffic, world, effects, contact);
        if matches!(result, Err(Error::Held)) {
            self.car_cursor = Some(c);
        }
        result
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Same Source pass owners and its retained bounded cursor"
    )]
    fn collide_cursor<H: HostBodies, T: TrafficAccess, E: CycleEffects>(
        &mut self,
        c: &mut Cursor,
        host: &mut H,
        traffic: &mut T,
        world: &impl Ground,
        effects: &mut E,
        contact: &mut impl FnMut(&mut Self, &mut H, &mut T, &mut E, PairNotice) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let stamp = self.last_external;
        if !c.started {
            effects.begin_external_contacts(stamp)?;
            c.started = true;
        }
        if c.phase == 0 {
            while c.external < self.external_contacts.len() {
                let i = c.external;
                if let Some(hit) = self.external_contacts[i] {
                    let (owner, sequence) = stamp.ok_or(Error::Sequence)?;
                    if [hit.source,hit.other].into_iter().any(|key|matches!(key,Key::City(id) if host.body(key).is_none()&&self.index(id).is_none()&&traffic.vehicle(id).is_none()&&(traffic.retired_before_contacts(id)||host.retired_before_contacts(id)))){
                        self.counters.external_retired_before_effects+=1;self.external_contacts[i]=None;c.external+=1;continue;
                    }
                    let car = self.actual_body(host, traffic, hit.source)?.car;
                    if car
                        .external_motion
                        .is_none_or(|m| m.owner != owner || m.sequence != sequence)
                    {
                        tracing::error!(source=?hit.source,other=?hit.other,expected=?stamp,actual=?car.external_motion.map(|m|(m.owner,m.sequence)),"car contact source receipt phase mismatch");
                        return Err(Error::Sequence);
                    }
                    if matches!(hit.response, ExternalResponse::AlreadySolved)
                        && self
                            .actual_body(host, traffic, hit.other)?
                            .car
                            .external_motion
                            .is_none_or(|m| m.owner != owner || m.sequence != sequence)
                    {
                        tracing::error!(source=?hit.source,other=?hit.other,expected=?stamp,actual=?self.actual_body(host,traffic,hit.other)?.car.external_motion.map(|m|(m.owner,m.sequence)),"car contact solved peer receipt phase mismatch");
                        return Err(Error::Sequence);
                    }
                    if c.detached.is_none()
                        && let Key::City(id) = hit.source
                        && host.body(hit.source).is_none()
                        && self.index(id).is_none()
                        && hit.contact.hit > 3.5
                    {
                        effects.preflight(
                            hit.source,
                            &traffic.vehicle(id).ok_or(Error::MissingBody)?.car,
                        )?;
                        if self.loose.len() + self.reserved_returns() == self.limits.loose {
                            return Err(Error::Limit);
                        }
                        effects.prepare_throw(
                            hit.source,
                            &traffic.vehicle(id).unwrap().car,
                            hit.other_velocity,
                            u8::from(hit.contact.hit > 9.),
                        )?;
                        let notice = PairNotice {
                            phase: PairPhase::Preflight,
                            a: hit.other,
                            b: hit.source,
                            traffic: true,
                            shunted: true,
                            closing: hit.contact.hit,
                            hit: 0.,
                        };
                        contact(self, host, traffic, effects, notice)?;
                        let vehicle = traffic.take_for_shunt(id).ok_or(Error::Provider)?;
                        if vehicle.id() != id {
                            return Err(Error::Provider);
                        }
                        let n = self.loose.len();
                        self.loose.push(LooseVehicle {
                            vehicle,
                            settled: false,
                            held: false,
                            transform: None,
                            active: false,
                            already_advanced: false,
                        });
                        self.indices[id.slot() as usize] = Some(n);
                        effects.throw_rider(
                            hit.source,
                            &mut self.loose[n].vehicle.car,
                            hit.other_velocity,
                            u8::from(hit.contact.hit > 9.),
                        )?;
                        let v = &mut self.loose[n];
                        v.transform = Some(
                            presentation::car_transform(&v.vehicle.car, &v.vehicle.support, world)
                                .map_err(|_| Error::MissingBody)?,
                        );
                        v.vehicle.complete_source_contact_release();
                        c.detached = Some(id);
                        contact(
                            self,
                            host,
                            traffic,
                            effects,
                            PairNotice {
                                phase: PairPhase::Released,
                                ..notice
                            },
                        )?;
                    }
                    let ca = self
                        .actual_body(host, traffic, hit.source)?
                        .car
                        .collision_circles()
                        .map_err(Error::Contact)?;
                    self.pair(
                        host,
                        traffic,
                        world,
                        hit.source,
                        hit.other,
                        &ca,
                        effects,
                        Some(hit),
                        contact,
                    )?;
                    if let Some(id) = c.detached
                        && let Some(event) = self.events.last_mut()
                    {
                        event.detached_source = Some(id);
                    }
                }
                self.external_contacts[i] = None;
                c.external += 1;
                c.detached = None;
            }
            c.phase = 1;
        }
        if c.phase == 1 {
            while c.fall < self.external_falls.len() {
                let i = c.fall;
                if let Some((id, velocity)) = self.external_falls[i] {
                    let key = Key::City(id);
                    let body = match self.actual_body(host, traffic, key) {
                        Ok(v) => v,
                        Err(_)
                            if traffic.retired_before_contacts(id)
                                || host.retired_before_contacts(id) =>
                        {
                            self.counters.external_retired_before_effects += 1;
                            self.external_falls[i] = None;
                            c.fall += 1;
                            continue;
                        }
                        Err(e) => return Err(e),
                    };
                    if body.car.cycle_rider().is_some() {
                        if body.car.two_wheel().is_none_or(|s| s.fell.is_none())
                            || body
                                .car
                                .external_motion
                                .is_none_or(|m| Some((m.owner, m.sequence)) != stamp)
                        {
                            tracing::error!(?id,expected=?stamp,actual=?body.car.external_motion.map(|m|(m.owner,m.sequence)),fell=?body.car.two_wheel().and_then(|s|s.fell),"natural cycle fall receipt phase mismatch");
                            return Err(Error::Sequence);
                        }
                        effects.preflight(key, body.car)?;
                        effects.prepare_throw(key, body.car, velocity, 0)?;
                        let pos = if let Some(j) = self.index(id) {
                            j
                        } else {
                            if host.body(key).is_some() {
                                return Err(Error::Provider);
                            }
                            if self.loose.len() + self.reserved_returns() == self.limits.loose {
                                return Err(Error::Limit);
                            }
                            let vehicle = traffic.take_for_shunt(id).ok_or(Error::Provider)?;
                            if vehicle.id() != id {
                                return Err(Error::Provider);
                            }
                            let j = self.loose.len();
                            self.loose.push(LooseVehicle {
                                vehicle,
                                settled: false,
                                held: false,
                                transform: None,
                                active: false,
                                already_advanced: false,
                            });
                            self.indices[id.slot() as usize] = Some(j);
                            j
                        };
                        let v = &mut self.loose[pos];
                        effects.throw_rider(key, &mut v.vehicle.car, velocity, 0)?;
                        v.transform = Some(
                            presentation::car_transform(&v.vehicle.car, &v.vehicle.support, world)
                                .map_err(|_| Error::MissingBody)?,
                        );
                        v.vehicle.complete_source_contact_release();
                    }
                }
                self.external_falls[i] = None;
                c.fall += 1;
            }
            effects.end_external_contacts()?;
            c.phase = 2;
        }
        if c.plan.is_none() {
            let keys = host.active_keys();
            let mut borrowed = None;
            for &key in keys.iter().flatten() {
                if let Some(position) = host.borrowed_loose_index(key) {
                    if borrowed.is_some() || position > self.loose.len() {
                        return Err(Error::Provider);
                    }
                    borrowed = Some((key, position));
                }
            }
            let host_count = keys
                .iter()
                .flatten()
                .filter(|&&key| host.borrowed_loose_index(key).is_none())
                .count();
            let insert = borrowed.map(|(_, position)| {
                self.active
                    .iter()
                    .take_while(|&&id| self.index(id).is_some_and(|i| i < position))
                    .count()
            });
            let ordinary = self.active.len() + host_count + usize::from(borrowed.is_some());
            let extra = host.external_count();
            if extra > 1024 || extra + self.loose.len() > self.indices.len() {
                return Err(Error::Limit);
            }
            c.plan = Some(OuterPlan {
                keys,
                borrowed,
                host_count,
                insert,
                ordinary,
                count: ordinary + extra,
            });
        }
        let plan = c.plan.unwrap();
        while c.outer < plan.count {
            if c.current.is_none() {
                let index = c.outer;
                let a = if index >= plan.ordinary {
                    let key = host
                        .external_key(index - plan.ordinary)
                        .ok_or(Error::Provider)?;
                    if !matches!(key, Key::City(_)) || host.body(key).is_none() {
                        return Err(Error::Provider);
                    }
                    if !host.external_active(key) {
                        c.outer += 1;
                        continue;
                    }
                    key
                } else if index < plan.host_count {
                    plan.keys
                        .iter()
                        .flatten()
                        .filter(|&&key| host.borrowed_loose_index(key).is_none())
                        .nth(index)
                        .copied()
                        .ok_or(Error::Provider)?
                } else {
                    let offset = index - plan.host_count;
                    if plan.insert == Some(offset) {
                        plan.borrowed.ok_or(Error::Provider)?.0
                    } else {
                        Key::City(
                            self.active
                                [offset - usize::from(plan.insert.is_some_and(|i| offset > i))],
                        )
                    }
                };
                match a {
                    Key::Foreground => c.foreground_done = true,
                    Key::City(id) => {
                        let slot = self
                            .done
                            .get_mut(id.slot() as usize)
                            .ok_or(Error::Provider)?;
                        if *slot == Some(id) {
                            return Err(Error::Provider);
                        }
                        *slot = Some(id);
                    }
                }
                let car = self.actual_body(host, traffic, a)?.car;
                let circles = car.collision_circles().map_err(Error::Contact)?;
                let center = [car.x, car.y];
                self.candidates.values.clear();
                traffic.candidates(center, 8., &mut self.candidates)?;
                self.counters.queries += 1;
                self.seen.fill(None);
                c.current = Some(Current {
                    key: a,
                    circles,
                    index: 0,
                    saw_foreground: false,
                    retry: None,
                });
            }
            let mut current = c.current.unwrap();
            while current.index < self.candidates.values.len() {
                let b = if let Some(retry) = current.retry {
                    retry
                } else {
                    self.counters.candidates += 1;
                    let b = self.candidates.values[current.index];
                    if current.key == b {
                        current.index += 1;
                        continue;
                    }
                    match b {
                        Key::Foreground => {
                            if c.foreground_done || current.saw_foreground {
                                current.index += 1;
                                continue;
                            }
                            current.saw_foreground = true;
                        }
                        Key::City(id) => {
                            let slot = id.slot() as usize;
                            if slot >= self.seen.len() {
                                return Err(Error::Provider);
                            }
                            if self.done[slot] == Some(id) || self.seen[slot] == Some(id) {
                                current.index += 1;
                                continue;
                            }
                            self.seen[slot] = Some(id);
                        }
                    }
                    if self.counters.pairs == self.limits.pairs {
                        return Err(Error::Limit);
                    }
                    self.counters.pairs += 1;
                    current.retry = Some(b);
                    b
                };
                c.current = Some(current);
                self.pair(
                    host,
                    traffic,
                    world,
                    current.key,
                    b,
                    &current.circles,
                    effects,
                    None,
                    contact,
                )?;
                current.retry = None;
                current.index += 1;
                c.current = Some(current);
            }
            c.current = None;
            c.outer += 1;
        }
        Ok(())
    }
}
