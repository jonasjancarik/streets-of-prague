//! Resumable Source Brigade phase BEFORE Medical/Traffic. Only next Controls
//! reach the same finite R2 body; no actor moves twice on a readiness retry.
use super::*;
impl State {
    fn own_targets(
        &self,
    ) -> Result<[Option<(Target, fire::Body)>; brigade::RETAINED_ENGINES], NetworkError> {
        let mut out = [None; brigade::RETAINED_ENGINES];
        for (i, r) in self.rigs.iter().enumerate() {
            out[i] = Some(target_from(&r.vehicle, fire::Key::City(r.vehicle.id()))?);
        }
        Ok(out)
    }
    pub fn update<E: Environment, T: Targets>(
        &mut self,
        f: &mut Frame<'_, E, T>,
        random: &mut impl FnMut() -> f64,
        bodies: &impl HostBodies,
    ) -> Result<bool, NetworkError> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        let result = self.advance(f, random, bodies);
        if let Err(error) = result {
            self.fault = Some(error);
        }
        result
    }
    fn advance<E: Environment, T: Targets>(
        &mut self,
        f: &mut Frame<'_, E, T>,
        random: &mut impl FnMut() -> f64,
        bodies: &impl HostBodies,
    ) -> Result<bool, NetworkError> {
        if !f.navigation.drive.owns_identity(&self.owner)
            || !f.fires.owns(&f.navigation.drive)
            || f.stamp == 0
            || !f.dt.is_finite()
            || !(0. ..=0.05).contains(&f.dt)
            || !f.me.into_iter().chain([f.radius]).all(f64::is_finite)
            || f.radius < 0.
        {
            return Err(NetworkError::Invalid("fire actual Source frame"));
        }
        if !f
            .environment
            .pictures_ready(&self.assets, self.crew.len())?
        {
            return self.wait("fire_actual_body_roles_and_equipment");
        }
        if self.completed.is_some_and(|s| s >= f.stamp) {
            return Err(NetworkError::Invalid("fire Source prefix consumed"));
        }
        if let Some(c) = self.credit {
            if c.stamp != f.stamp
                || c.dt != f.dt
                || c.me != f.me
                || c.radius != f.radius
                || [
                    c.conditions.wet,
                    c.conditions.snow,
                    c.conditions.street_snow,
                ] != [
                    f.conditions.wet,
                    f.conditions.snow,
                    f.conditions.street_snow,
                ]
                || c.conditions.driven != f.conditions.driven
            {
                return Err(NetworkError::Invalid("fire retained Source prefix"));
            }
        } else {
            self.credit = Some(Credit {
                stamp: f.stamp,
                dt: f.dt,
                me: f.me,
                radius: f.radius,
                conditions: f.conditions,
            });
            self.stage = Stage::Start;
            self.events.clear();
            self.retired.fill(None);
            self.impacts.fill(None);
        }
        self.hold = None;
        loop {
            match self.stage {
                Stage::Start => {
                    self.spawn_t -= f.dt;
                    self.stage = Stage::Dispatch;
                }
                Stage::Dispatch => {
                    if self.spawn_t < 0. && !self.calls.is_empty() || self.dispatch.is_some() {
                        if let Some(target) = self.target(self.calls[0].call.target, f)? {
                            self.calls[0].target = target;
                        }
                        if !self.calls[0].target.on_fire {
                            self.calls.remove(0);
                            self.spawn_t = 1.;
                        } else if self.rigs.len() < brigade::RETAINED_ENGINES
                            && self
                                .rigs
                                .iter()
                                .filter(|r| r.policy.phase != Phase::Leave)
                                .count()
                                < brigade::ACTIVE_ENGINES
                        {
                            // Metadata owns its real32MiB until completion. A
                            // route reservation cannot overlap it in every
                            // all-service frame; retain the exact drawn choice
                            // while the earlier, unheld Navigation phase drains.
                            let dispatched=match self.dispatch_call(f, random){
                                Err(NetworkError::Limit("retained graph budget"))=>return self.wait("fire_dispatch_graph_credit"),
                                result=>result?,
                            };
                            if !dispatched {
                                return self.wait("fire_actual_dispatch_choice_support");
                            }
                            self.spawn_t = 1.;
                        } else {
                            self.spawn_t = 1.;
                        }
                    }
                    self.stage = Stage::Cannon(0);
                }
                Stage::Cannon(i) => {
                    if i == self.rigs.len() {
                        self.stage = Stage::Walk(0);
                        continue;
                    }
                    if let Some(t) = self.target(self.rigs[i].target.key, f)? {
                        self.rigs[i].target = t;
                    }
                    let r = &self.rigs[i];
                    let p = [r.vehicle.car.x, r.vehicle.car.y];
                    if !f.environment.scope(p, p, 16.)?
                        || !f.environment.scope(p, r.target.point, 1.)?
                        || !f.environment.navigation_scope(p, 431.)?
                        || !f.environment.navigation_scope(r.target.point, 101.)?
                    {
                        return self.wait("fire_actual_engine_policy_support");
                    }
                    self.rigs[i].policy.wrecked |= self.rigs[i].vehicle.car.damage
                        > brigade::WRECKED
                        || self.rigs[i].vehicle.car.rollover().is_some()
                        || self.rigs[i].vehicle.car.overturned();
                    if !self.rigs[i].policy.wrecked {
                        let own = self.own_targets()?;
                        let r = &mut self.rigs[i];
                        let mut roads = environment::Roads {
                            environment: f.environment,
                            routes: f.routes,
                            navigation: f.navigation,
                            coverage: f.coverage,
                            sources: &*f.targets,
                            own,
                            fires: &*f.fires,
                            support: &r.vehicle.support,
                            random,
                        };
                        let water = r
                            .policy
                            .cannon(&r.vehicle.car, r.target, f.dt, &mut roads)?;
                        if let Some((key, amount)) = water {
                            self.water(key, amount, f)?;
                            if let Some(t) = self.target(key, f)? {
                                self.rigs[i].target = t;
                            }
                        }
                    } else {
                        self.rigs[i].policy.spraying = false;
                    }
                    self.stage = Stage::Policy(i);
                }
                Stage::Policy(i) => {
                    if self.rigs[i].policy.wrecked {
                        self.rigs[i].controls = None;
                        self.stage = Stage::Motion(i);
                        continue;
                    }
                    if !f.environment.signals_ready(){
                        return self.wait("fire_actual_signal_gathering");
                    }
                    let own = self.own_targets()?;
                    let outside = self
                        .crew
                        .iter()
                        .any(|m| m.memo.car.id == self.rigs[i].vehicle.id());
                    let r = &self.rigs[i];
                    let may_leave = match r.policy.phase {
                        Phase::Go => !r.target.on_fire && !r.target.smouldering,
                        Phase::Work => !outside && !r.policy.crew_aboard,
                        Phase::Leave => false,
                    };
                    if may_leave && !f.routes.way_out_ready(
                        f.navigation, f.coverage, [r.vehicle.car.x,r.vehicle.car.y],
                        |at,radius| f.environment.navigation_scope(at,radius),
                    )? {
                        return self.wait("fire_actual_departure_endpoint_support");
                    }
                    let r = &mut self.rigs[i];
                    let mut roads = environment::Roads {
                        environment: f.environment,
                        routes: f.routes,
                        navigation: f.navigation,
                        coverage: f.coverage,
                        sources: &*f.targets,
                        own,
                        fires: &*f.fires,
                        support: &r.vehicle.support,
                        random,
                    };
                    let step =
                        r.policy
                            .drive(&r.vehicle.car, r.target, outside, f.dt, &mut roads)?;
                    if r.policy.crew_aboard {
                        r.crew_authority.board(&mut r.vehicle)?;
                    }
                    self.stage = Stage::Effects(i, step);
                }
                Stage::Effects(i, _) => {
                    let Stage::Effects(_, step) = std::mem::replace(&mut self.stage, Stage::Finish)
                    else {
                        unreachable!()
                    };
                    let memo = self.memo(i)?;
                    if (step.get_out || step.next_target.is_some())
                        && (!f.environment.scope(memo.car.point, memo.car.point, 6.)?
                            || !f.environment.scope(
                                step.next_target.map_or(memo.target.point, |t| t.point),
                                step.next_target.map_or(memo.target.point, |t| t.point),
                                6.,
                            )?)
                    {
                        self.stage = Stage::Effects(i, step);
                        return self.wait("fire_actual_crew_exit_or_next_target");
                    }
                    if let Some(target) = step.next_target {
                        self.rigs[i].target = target;
                        let mut feet = environment::Feet {
                            environment: f.environment,
                            traffic: f.traffic,
                            support: &self.rigs[i].vehicle.support,
                        };
                        let car = engine_car(&self.rigs[i].vehicle);
                        for person in self.crew.iter_mut().filter(|m| m.memo.car.id == car.id) {
                            person.policy.spot =
                                brigade::crew_spot(car, target, person.policy.member, &mut feet)?;
                            person.policy.back = false;
                            person.policy.best = f64::INFINITY;
                            person.policy.stuck = 0.;
                        }
                    }
                    if step.get_out {
                        self.get_out(i, f)?;
                    }
                    self.rigs[i].controls = Some(step.controls);
                    self.stage = Stage::Motion(i);
                }
                Stage::Motion(i) => {
                    let r = &mut self.rigs[i];
                    if let Some(m) = r.vehicle.car.external_motion {
                        if r.vehicle.car.physical.is_some()
                            || !m.valid_wheels()
                            || m.wheel_count != 4
                            || self.r2_movers.as_ref().is_none_or(|(e, s, ids)| {
                                *e != m.owner
                                    || *s != m.sequence
                                    || !ids.contains(&Some(r.vehicle.id()))
                            })
                        {
                            return Err(NetworkError::Invalid("fire sole finite mover"));
                        }
                        r.vehicle.support.track(
                            f.environment.world(),
                            r.vehicle.car.x,
                            r.vehicle.car.y,
                        );
                    } else {
                        if !native_car::ready(&r.vehicle.car, f.environment.world(), f.dt) {
                            return self.wait("fire_actual_engine_motion_support");
                        }
                        let moved = native_car::advance_on(
                            &mut r.vehicle.car,
                            &mut r.vehicle.support,
                            f.environment.world(),
                            r.controls,
                            f.dt,
                            f.conditions,
                            Default::default(),
                        )
                        .map_err(|_| NetworkError::Invalid("fire existing Source car motion"))?;
                        if !moved.impacts.is_empty() {
                            let slot = self
                                .impacts
                                .iter_mut()
                                .find(|r| r.is_none())
                                .ok_or(NetworkError::Limit("fire Source impact phase"))?;
                            *slot = Some((native_motion::Key::City(r.vehicle.id()), moved.impacts));
                        }
                    }
                    r.transform = presentation::car_transform(
                        &r.vehicle.car,
                        &r.vehicle.support,
                        f.environment.world(),
                    )
                    .map_err(|_| NetworkError::Invalid("fire actual engine transform"))?;
                    self.stage = Stage::Retire(i);
                }
                Stage::Retire(i) => {
                    let r = &self.rigs[i];
                    let p = [r.vehicle.car.x, r.vehicle.car.y];
                    let waiting = self.crew.iter().any(|m| m.memo.car.id == r.vehicle.id());
                    let mut gone = !waiting
                        && f.environment.offscreen(p)
                        && if r.policy.wrecked {
                            distance(p, f.me) > 120.
                        } else {
                            distance(p, f.me) > 250. && r.policy.phase == Phase::Leave
                        };
                    if !r.policy.wrecked
                        && r.policy.phase == Phase::Go
                        && r.policy.time > 8.
                        && f.environment.offscreen(p)
                        && r.target.on_fire
                    {
                        let (t, roads) = (
                            r.target,
                            r.policy.roads
                                || r.policy.path.as_ref().is_some_and(|p| !p.foot().is_empty()),
                        );
                        self.enqueue(t, roads)?;
                        gone = true;
                    }
                    if gone {
                        let id = self.rigs[i].vehicle.id();
                        let memo = self.memo(i)?;
                        for m in self.crew.iter_mut().filter(|m| m.memo.car.id == id) {
                            m.memo = memo;
                        }
                        let slot = self
                            .retired
                            .iter_mut()
                            .find(|s| s.is_none())
                            .ok_or(NetworkError::Limit("fire actual retirement phase"))?;
                        *slot = Some(id);
                        self.event(Event::Retired { car: id })?;
                        let r = self.rigs.remove(i);
                        let key = fire::Key::City(id);
                        let referenced = f.fires.contains(key)
                            || self.calls.iter().any(|c| c.call.target == key)
                            || self.rigs.iter().any(|r| r.target.key == key)
                            || self.crew.iter().any(|m| m.memo.target.key == key||m.memo.car.id==id);
                        let driven=!r.policy.wrecked||r.vehicle.car.rollover().is_some();
                        f.targets.retain_retired(r.vehicle, referenced,driven)?;
                        self.stage = Stage::Cannon(i);
                    } else {
                        self.stage = Stage::Cannon(i + 1);
                    }
                }
                Stage::Walk(i) => {
                    if i == self.crew.len() {
                        self.stage = Stage::Finish;
                        continue;
                    }
                    let p = self.crew[i].policy.point;
                    if !f.environment.scope(p, p, 36.)? {
                        return self.wait("fire_actual_person_support");
                    }
                    let car = self.crew[i].memo.car.id;
                    let rig = self.rigs.iter().position(|r| r.vehicle.id() == car);
                    let mut memo = if let Some(j) = rig {
                        self.memo(j)?
                    } else {
                        self.crew[i].memo
                    };
                    if let Some(t) = self.target(memo.target.key, f)? {
                        memo.target = t;
                    }
                    if let Some(c) = bodies
                        .logical_car(native_motion::Key::City(car))
                        .or_else(|| f.motion.vehicle(car).map(|v| &v.car))
                    {
                        memo.car.point = [c.x, c.y];
                        memo.car.heading = c.h;
                    }
                    let support = self.crew[i].support.clone();
                    let mut feet = environment::Feet {
                        environment: f.environment,
                        traffic: f.traffic,
                        support: &support,
                    };
                    if let Some((key, amount)) = self.crew[i].step(
                        memo,
                        rig.is_some(),
                        f.me,
                        f.dt,
                        &mut feet,
                        f.environment.world(),
                        random,
                    )? {
                        self.water(key, amount, f)?;
                    }
                    if self.crew[i].policy.gone {
                        let id = self.crew[i].id();
                        let member = usize::from(self.crew[i].policy.member);
                        self.retire_person(id);
                        self.crew.remove(i);
                        if let Some(j) = rig.filter(|j| !self.rigs[*j].policy.wrecked) {
                            self.rigs[j].crew_capacity[member] =
                                Some(self.ids.reserve_capacity(1)?);
                        }
                        self.event(Event::Returned { person: id })?;
                        self.stage = Stage::Walk(i);
                    } else {
                        self.stage = Stage::Walk(i + 1);
                    }
                }
                Stage::Finish => {
                    self.credit = None;
                    self.completed = Some(f.stamp);
                    self.stage = Stage::Start;
                    return Ok(true);
                }
            }
        }
    }
    pub(super) fn get_out<E: Environment, T: Targets>(
        &mut self,
        i: usize,
        f: &Frame<'_, E, T>,
    ) -> Result<(), NetworkError> {
        if !self.rigs[i].policy.crew_aboard
            || self.crew.len() + 3 > self.crew.capacity()
            || self.rigs[i].crew_capacity.iter().any(|p| {
                p.as_ref()
                    .is_none_or(|p| !self.ids.owns_capacity(p) || p.remaining() != 1)
            })
        {
            return Err(NetworkError::Invalid(
                "fire genuine global crew exit capacity",
            ));
        }
        let memo = self.memo(i)?;
        let mut feet = environment::Feet {
            environment: f.environment,
            traffic: f.traffic,
            support: &self.rigs[i].vehicle.support,
        };
        let placements = brigade::crew_placements(memo.car, memo.target, &mut feet)?;
        let mut prepared = [None, None, None];
        for (member, p) in placements.iter().enumerate() {
            let mut support = self.rigs[i].vehicle.support.clone();
            support.track(f.environment.world(), p.point[0], p.point[1]);
            prepared[member] = Some(Prepared::new(
                &self.assets,
                member as u8,
                p.point,
                p.spot,
                support,
                memo,
            )?);
        }
        let a = prepared[0]
            .take()
            .unwrap()
            .adopt(&self.ids, self.rigs[i].crew_capacity[0].as_mut().unwrap())?;
        let b = prepared[1]
            .take()
            .unwrap()
            .adopt(&self.ids, self.rigs[i].crew_capacity[1].as_mut().unwrap())?;
        let c = prepared[2]
            .take()
            .unwrap()
            .adopt(&self.ids, self.rigs[i].crew_capacity[2].as_mut().unwrap())?;
        let r = &mut self.rigs[i];
        r.crew_authority
            .release(&mut r.vehicle, [a.lease(), b.lease(), c.lease()])?;
        r.policy.crew_left();
        let people = [a.id(), b.id(), c.id()];
        self.crew.extend([a, b, c]);
        self.event(Event::CrewOut {
            car: memo.car.id,
            people,
        })
    }
    pub(super) fn retire_person(&mut self, id: CityActorId) {
        #[cfg(feature = "rapier-physics")]
        self.r2_people.retired(id);
        #[cfg(not(feature = "rapier-physics"))]
        let _ = id;
    }
}
