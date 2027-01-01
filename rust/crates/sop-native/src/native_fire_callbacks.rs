//! Actual Source onIgnite/onBlast/onSpread consumers. All car references resolve
//! to their existing mutable owner. The single chosen driver constructor waits
//! in Birth; an IO retry never repeats health, crime, RNG or a car impulse.
use crate::{
    native_crowd::{NativeCrowd, SourceBirth, SourceBirthKey, SourceBirthKind},
    native_fire, native_fire_main, native_fire_particles,
    native_fire_sources::{self, Sources},
    native_fires::{self, Body},
    native_motion::{HostBodies, NativeMotion},
    native_physics_main, native_police,
    native_police::inspector as native_inspector,
    native_traffic::NativeTraffic,
    navigation::Navigation,
};
use sop_core::{
    brigade::Target,
    crowd::{Person, Wardrobe},
    driving::{Car, cycle::RiderLook},
    fire::{self, Blaze, Burn, Key},
    network::NetworkError,
    play::Ground,
};
use sop_world::streaming::Coverage;

#[derive(Default)]
pub(crate) struct Birth {
    key: Option<SourceBirthKey>,
    cursor: Option<SourceBirth>,
}
impl Birth {
    pub fn pending(&self) -> bool {
        self.cursor.is_some()
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.cursor.as_ref().map_or(0, SourceBirth::retained_bytes)
    }
}
pub(crate) struct Events<'a, 'b, H: HostBodies, E: native_police::Environment> {
    pub statistics: &'a mut crate::native_statistics::Statistics,
    pub notice:&'a mut crate::native_ticket_notice::TicketNotice,
    pub lang:sop_app::persistence::preferences::Lang,
    pub parked:Option<&'a mut crate::native_parking_registry::Registry>,
    pub missions:Option<&'a crate::native_mission_runtime::NativeMissionRuntime>,
    pub player_air:Option<&'a mut crate::native_player_air::State>,
    pub epoch: u32,
    pub stamp: u64,
    pub bodies: &'a mut native_police::Bodies<'b, H>,
    pub sources: &'a mut Sources,
    pub traffic: &'a mut NativeTraffic,
    pub motion: &'a mut NativeMotion,
    pub crowd: &'a mut NativeCrowd,
    pub inspector: Option<&'a mut native_inspector::Inspector>,
    pub environment: &'a E,
    pub fire_environment: &'a native_fire_main::Environment<'a, 'a>,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub dim: f64,
    pub physics: &'a mut native_physics_main::State,
    pub particles: &'a mut native_fire_particles::Particles,
    pub birth: &'a mut Birth,
    pub wardrobe: Wardrobe,
    pub ready_picture: &'a mut dyn FnMut(&Person) -> bool,
    pub shake: &'a mut f64,
    pub riding: bool,
    pub sound: Option<&'a mut crate::audio::Sound>,
    pub ear: Option<sop_app::sound::EarRight>,
    /// Source hapticBlast beside sound.boom; the host's sole haptic owner.
    pub haptics: Option<crate::native_gamepad::BlastSink<'a>>,
}
fn invalid(_: impl std::fmt::Debug) -> NetworkError {
    NetworkError::Invalid("Fire actual retained Source callback")
}
fn away(origin: [f64; 2], p: [f64; 2], speed: f64) -> [f64; 2] {
    let d = (p[0] - origin[0]).hypot(p[1] - origin[1]);
    let d = if d == 0. { 1. } else { d };
    [
        (p[0] - origin[0]) * speed / d,
        (p[1] - origin[1]) * speed / d,
    ]
}
fn near(origin: [f64; 2], p: [f64; 2]) -> f64 {
    1. - (p[0] - origin[0]).hypot(p[1] - origin[1]) / fire::BLAST
}
impl<H: HostBodies, E: native_police::Environment> Events<'_, '_, H, E> {
    fn car(&self, key: Key) -> Result<&Car, NetworkError> {
        self.sources
            .car_with_parked(key, &*self.bodies, self.traffic, self.motion,self.parked.as_deref())
            .ok_or(NetworkError::Invalid("Fire actual full-key body missing"))
    }
    fn target(&self, key: Key) -> Result<Target, NetworkError> {
        use native_fire::Targets;
        self.sources
            .target(key)?
            .map(|v| v.0)
            .ok_or(NetworkError::Invalid("Fire actual call target missing"))
    }
    fn call(&mut self, key: Key) -> Result<(), NetworkError> {
        let t = self.target(key)?;
        if let Some(f) = self.bodies.fire.as_deref_mut() {
            f.call(t, self.sources)?;
        }
        Ok(())
    }
    fn release(&mut self, key: Key, reason: &'static str) -> Result<(), NetworkError> {
        if let Key::City(id) = key
            && self.traffic.vehicle(id).is_some()
        {
            self.motion
                .release_source_fire(self.traffic, id, self.environment.world())
                .map_err(invalid)?;
            // A blast can release a driver even if this car never catches
            // fire. Record the same lease as the road and tram contacts.
            if tracing::enabled!(target:"sop_native::tram_lookout", tracing::Level::DEBUG)
                && let Some(v) = self.motion.vehicle(id)
            {
                let c = &v.car;
                tracing::debug!(target:"sop_native::tram_lookout", stamp=self.stamp, ?id, reason,
                    kind=c.logical_key(), x=c.x, y=c.y, h=c.h, speed=c.speed(), "fire release");
            }
        }
        Ok(())
    }
    fn within(&self, key: Key, other: Key, gap: f64) -> Result<bool, NetworkError> {
        let a = self.car(key)?;
        let b = self.car(other)?;
        if b.burnt == Some(true)
            || matches!(
                b.kind(),
                sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)
            )
        {
            return Ok(false);
        }
        let ca = a
            .collision_circles()
            .map_err(|_| NetworkError::Invalid("Fire Source circles"))?;
        let cb = b
            .collision_circles()
            .map_err(|_| NetworkError::Invalid("Fire Source circles"))?;
        let reach = (ca.radius + cb.radius + gap).powi(2);
        Ok(cb.points().iter().any(|b| {
            ca.points()
                .iter()
                .any(|a| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) <= reach)
        }))
    }
    fn same_level(&self, a: Key, b: Key) -> bool {
        let az = self.sources.body(a).map(|b| b.ground);
        let bz = self.sources.body(b).map(|b| b.ground);
        !sop_core::driving::body_contact::apart(az, bz)
    }
    fn crime(
        &mut self,
        crime: sop_core::police::Crime,
        at: [f64; 2],
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if let Some(p) = self.bodies.police.as_deref_mut() {
            p.crime(
                crime,
                at,
                None,
                self.environment,
                self.traffic,
                self.motion,
                self.crowd,
                self.navigation,
                self.coverage,
                self.dim,
                random,
            )?;
        }
        Ok(())
    }
}
impl<H: HostBodies, E: native_police::Environment> native_fires::Host for Events<'_, '_, H, E> {
    fn body(&self, key: Key) -> Result<Option<Body>, NetworkError> {
        Ok(self.sources.body(key))
    }
    fn candidates(
        &self,
        visit: &mut dyn FnMut(Body) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        for b in self.sources.bodies() {
            visit(b)?;
        }
        Ok(())
    }
    fn awaited(&self, key: Key) -> Result<bool, NetworkError> {
        let t = self.target(key)?;
        self.bodies
            .fire
            .as_deref()
            .map_or(Ok(false), |f| f.awaited(t, self.sources))
    }
    fn preflight(
        &mut self,
        b: Body,
        first_ignition: bool,
        explosion: bool,
    ) -> Result<native_fires::Admission, NetworkError> {
        use native_fire::Environment;
        if explosion {
            if !self.fire_environment.scope(b.point, b.point, fire::BLAST)? {
                return Ok(native_fires::Admission::Hold);
            }
            if let Some(p) = self.bodies.police.as_deref()
                && let Some(point) = p.sight_support(
                    self.traffic,
                    self.environment.world(),
                    self.coverage,
                    b.point,
                    self.crowd,
                )?
            {
                self.fire_environment.scope(point, point, 0.)?;
                return Ok(native_fires::Admission::Hold);
            }
            let player = self.bodies.game();
            if player.driving
                && (self.bodies.controlled_key() == native_fire_sources::car_key(b.key)
                    || near(b.point, [player.car.x, player.car.y]) > 0.)
                && let Some(point) = crate::native_player_vehicle::exit_readiness(
                    player, self.environment.world()).map_err(invalid)?
            {
                self.fire_environment.waits.borrow_mut().target = Some(point);
                return Ok(native_fires::Admission::Hold);
            }
            // Every possible actual car transfer is count-checked before the
            // burn token/health/RNG. Source blast creates no driver births.
            let search = fire::BLAST.max(b.length / 2. + fire::BLAST_IGNITION_GAP + 2.);
            self.sources.near(self.traffic, b.point, search)?;
            let mut n = 0;
            while let Some(key) = self.sources.near_key(n) {
                n += 1;
                if key != b.key
                    && self.same_level(b.key, key)
                    && near(b.point, self.sources.body(key).unwrap().point) > 0.
                    && let Key::City(id) = key
                    && self.traffic.vehicle(id).is_some()
                {
                    self.motion.fire_release_ready(id).map_err(invalid)?;
                }
            }
        }
        if first_ignition
            && let Key::City(id) = b.key
            && (self.traffic.vehicle(id).is_some() || self.motion.vehicle(id).is_some_and(|v|v.crashed_driver()))
            && native_fire_sources::car_key(b.key) != self.bodies.controlled_key()
        {
            let key = SourceBirthKey {
                epoch: self.epoch,
                stamp: self.stamp,
                source: id,
            };
            if self.birth.cursor.is_none() {
                if self.traffic.vehicle(id).is_some(){self.motion.fire_release_ready(id).map_err(invalid)?;}
                let protected = self.traffic.mounted_riders()
                    + self.motion.mounted_riders()
                    + self.crowd.future_actor_obligations();
                let reserved = self.crowd.reserve_source_birth(
                    &self.navigation.walk,
                    key,
                    SourceBirthKind::FireDriver,
                    protected,
                );
                let Some(cursor) = (match reserved {
                    Ok(v) => v,
                    Err(NetworkError::Limit(_)) => return Ok(native_fires::Admission::Deferred),
                    Err(e) => return Err(e),
                }) else {
                    return Ok(native_fires::Admission::Deferred);
                };
                let car = self.car(b.key)?;
                let point = [car.x - car.h.sin() * 1.6, car.y + car.h.cos() * 1.6];
                let rider = car.rider.map(|look| RiderLook {
                    look,
                    seed: car.rider_seed,
                });
                let mut cursor = cursor;
                let began = self.crowd.begin_source_birth(
                    &mut cursor,
                    key,
                    &self.navigation.walk,
                    point,
                    rider,
                );
                match began {
                    Ok(()) => {}
                    Err(NetworkError::Limit(_)) => return Ok(native_fires::Admission::Deferred),
                    Err(e) => return Err(e),
                };
                self.birth.key = Some(key);
                self.birth.cursor = Some(cursor);
            } else if self.birth.key != Some(key) {
                return Err(NetworkError::Invalid(
                    "Fire pending driver belongs to another event",
                ));
            }
        }
        Ok(native_fires::Admission::Ready)
    }
    fn ignite(&mut self, key: Key, random: &mut impl FnMut() -> f64) -> Result<bool, NetworkError> {
        // The birth remains parked until both the one actual constructor and
        // the SAME Traffic→Motion destination are ready. No fuse redraw.
        if let Some(birth_key) = self.birth.key {
            if key != Key::City(birth_key.source) {
                return Err(NetworkError::Invalid("Fire actual ignition birth full key"));
            }
            let car = self.car(key)?;
            let left = [-car.h.sin(), car.h.cos()];
            let point = [car.x + left[0] * 1.6, car.y + left[1] * 1.6];
            let rider = car.rider.map(|look| RiderLook {
                look,
                seed: car.rider_seed,
            });
            let environment = self.fire_environment;
            let mut support_error = None;
            let mut support = |bounds: [[f64; 2]; 2]| {
                use native_fire::Environment;
                match environment.scope(bounds[0], bounds[1], 0.) {
                    Ok(v) => v,
                    Err(e) => {
                        support_error = Some(e);
                        false
                    }
                }
            };
            let ready = self.crowd.advance_source_birth(
                self.birth.cursor.as_mut().unwrap(),
                birth_key,
                &self.navigation.walk,
                self.environment.world(),
                point,
                rider,
                self.wardrobe,
                random,
                &mut support,
                self.ready_picture,
            )?;
            if let Some(e) = support_error {
                return Err(e);
            }
            if !ready {
                return Ok(false);
            }
            self.release(key, "ignition")?;
            self.crowd.publish_source_birth_flee(
                self.birth.cursor.as_mut().unwrap(),
                birth_key,
                self.environment.world(),
                [left[0] * 5., left[1] * 5.],
                3.,
            )?;
            if let Some(v)=self.motion.vehicle_mut(birth_key.source){v.fire_driver_departed();}
            self.birth.cursor = None;
            self.birth.key = None;
        }
        if self.bodies.game().driving && self.bodies.controlled_key()==native_fire_sources::car_key(key) {
            self.statistics.did(crate::native_statistics::Event::OwnFire);
            self.notice.car_fire(self.lang);
        }
        if !self.sources.is_reserved(key) {
            self.call(key)?;
        }
        Ok(true)
    }
    fn burn(&mut self, key: Key, proof: Burn) -> Result<(), NetworkError> {
        if proof.epoch() != self.epoch || proof.key() != key || proof.stamp() != self.stamp {
            return Err(NetworkError::Invalid("Fire changed burn token owner"));
        }
        let physics = &mut self.physics;
        let stamp = self.stamp;
        // A Source Map can keep a genuinely retired object. Its historical
        // readback is not a live Scene authority and must not recreate one.
        let inert=self.bodies.source_storage(native_fire_sources::car_key(key)).is_some()||match key{
            Key::Original=>false,
            Key::City(id)=>self.sources.retained_body(id).is_some(),
        };
        self.sources
            .mutate_with_parked(key, self.bodies, self.traffic, self.motion, |car| {
                if car.external_motion.is_some()&&!inert {
                    #[cfg(feature = "rapier-physics")]
                    {
                        physics.r2_source_burn(proof, car, stamp).map_err(invalid)?;
                    }
                    #[cfg(not(feature = "rapier-physics"))]
                    {
                        let _ = (physics, stamp, proof);
                        return Err(NetworkError::Invalid("finite Source burn requires Rapier"));
                    }
                } else {
                    let spin = proof.spin();
                    car.burn_from_source(proof)?;
                    car.w += spin;
                }
                Ok(())
            },self.parked.as_deref_mut())
    }
    fn blast_injury(&mut self, key: Key) -> Result<f64, NetworkError> {
        let body = self
            .sources
            .body(key)
            .ok_or(NetworkError::Invalid("Fire blast body missing"))?;
        let origin = body.point;
        if let Some(air)=self.player_air.as_deref_mut(){
            for i in 0..air.entries().len(){let entry=&air.entries()[i];let a=entry.aircraft.snapshot();let points=120.*(1.-(a.point[0]-origin[0]).hypot(a.point[1]-origin[1]).hypot(a.z-body.ground)/fire::BLAST).max(0.);let key=entry.key;air.hit(key,points).map_err(invalid)?;}
        }
        let air_point=self.player_air.as_deref().and_then(|a|a.occupied().and_then(|k|a.vehicle(k))).map(|e|e.aircraft.snapshot().point);
        let player = self.bodies.game();
        // Source inCar changes at takeSeat/leaveCar, independently of door animation.
        let occupied = player.driving;
        let controlled = self.bodies.controlled_key();
        let p = if let Some(point)=air_point{point}else if occupied {
            [player.car.x, player.car.y]
        } else {
            [player.walker.x, player.walker.y]
        };
        let d = (origin[0] - p[0]).hypot(origin[1] - p[1]);
        if let Some(sound) = self.sound.as_deref_mut() {
            sound.boom(d, origin[0] - p[0], origin[1] - p[1], self.ear);
        }
        if let Some(haptics) = self.haptics.as_mut() {
            haptics.blast(d);
        }
        *self.shake = (*self.shake + 1.4 * 30. / (30. + d)).min(1.6);
        let damage = if occupied && native_fire_sources::car_key(key) == controlled {
            100.
        } else if occupied {
            25. * near(origin, p).max(0.)
        } else if !self.riding {
            95. * near(origin, p).max(0.)
        } else {
            0.
        };
        if !occupied && !self.riding && near(origin, p) > 0. && self.bodies.game().walker.down <= 0.
        {
            let v = away(origin, p, 3. + 7. * near(origin, p));
            self.bodies.game_mut().walker.knock(v[0], v[1]);
        }
        Ok(damage)
    }
    fn blast(
        &mut self,
        key: Key,
        blamed: bool,
        added: &mut Vec<(Body, bool)>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        let body = self
            .sources
            .body(key)
            .ok_or(NetworkError::Invalid("Fire blast body missing"))?;
        let origin = body.point;
        // Source order: Crowd, Medical, scare, officers, brigade, call,
        // Inspector, then spatially ordered actual cars and blamed crime.
        for i in 0..self.crowd.poses().len() {
            let p = self.crowd.poses()[i];
            let at = [p.x, p.y];
            let k = near(origin, at);
            if k > 0. && p.state != sop_core::crowd::State::Down {
                self.crowd.fire_knock(
                    p.id,
                    away(origin, at, 3. + 7. * k),
                    if k > 0.6 {
                        2
                    } else if k > 0.35 {
                        1
                    } else {
                        0
                    },
                    random,
                )?;
            }
        }
        if let Some(m) = self.bodies.medical.as_deref_mut() {
            for p in m.crew_mut() {
                let k = near(origin, p.policy.point);
                if k > 0. && p.policy.down <= 0. {
                    p.knock(away(origin, p.policy.point, 3. + 7. * k))?;
                }
            }
        }
        self.crowd.fire_scare(origin, 45., random)?;
        if let Some(police) = self.bodies.police.as_deref_mut() {
            for p in police.officers_mut() {
                let k = near(origin, p.actor.point);
                if k > 0. && p.state.down <= 0. {
                    let velocity = away(origin, p.actor.point, 3. + 7. * k);
                    p.state.knock(&mut p.actor, velocity)?;
                }
            }
        }
        if let Some(f) = self.bodies.fire.as_deref_mut() {
            for p in f.crew_mut() {
                let k = near(origin, p.policy.point);
                if k > 0. && p.policy.down <= 0. {
                    p.knock(away(origin, p.policy.point, 3. + 7. * k))?;
                }
            }
        }
        self.call(key)?;
        if let Some(i) = self.inspector.as_deref_mut()
            && let Some(p) = i.core.person.as_ref()
        {
            let k = near(origin, p.point);
            if k > 0. && p.down <= 0. {
                i.core.knock(away(origin, p.point, 3. + 7. * k))?;
            }
        }
        self.sources.near(
            self.traffic,
            origin,
            fire::BLAST.max(body.length / 2. + fire::BLAST_IGNITION_GAP + 2.),
        )?;
        let mut i = 0;
        while let Some(other) = self.sources.near_key(i) {
            i += 1;
            if other == key || !self.same_level(key, other) {
                continue;
            }
            let b = self.sources.body(other).unwrap();
            let k = near(origin, b.point);
            let ignites = self.within(key, other, fire::BLAST_IGNITION_GAP)?;
            if k <= 0. && !ignites {
                continue;
            }
            if k > 0. {
                self.release(other, "blast")?;
            }
            let physics = &mut self.physics;
            let epoch = u64::from(self.epoch);
            self.sources
                .mutate_with_parked(other, self.bodies, self.traffic, self.motion, |car| {
                    if k > 0. {
                        let v = away(origin, b.point, 8. * k * 1500. / car.mass());
                        let spin = (random() - 0.5) * 3. * k;
                        if car.external_motion.is_some() {
                            #[cfg(feature = "rapier-physics")]
                            {
                                physics
                                    .r2_source_fire_motion(epoch, other, car, v, spin)
                                    .map_err(invalid)?;
                            }
                            #[cfg(not(feature = "rapier-physics"))]
                            {
                                let _ = (physics, epoch);
                                return Err(NetworkError::Invalid(
                                    "finite Source blast requires Rapier",
                                ));
                            }
                        } else {
                            car.vx += v[0];
                            car.vy += v[1];
                            car.w += spin;
                        }
                        car.damage += 120. * k;
                    }
                    if ignites {
                        car.damage = car.damage.max(fire::BURNING);
                    }
                    Ok(())
                },self.parked.as_deref_mut())?;
            if added.len() == added.capacity() {
                return Err(NetworkError::Limit("Fire actual added callback union"));
            }
            added.push((self.sources.body(other).unwrap(), blamed));
        }
        if blamed {
            let cop = self.car(key)?.logical_key() == "police";
            self.crime(
                if cop {
                    sop_core::police::Crime::BlowUpCop
                } else {
                    sop_core::police::Crime::BlowUp
                },
                origin,
                random,
            )?;
        } else {
            self.statistics.did(crate::native_statistics::Event::NearbyBlast);
        }
        Ok(true)
    }
    fn spread(
        &mut self,
        key: Key,
        blamed: bool,
        added: &mut Vec<(Body, bool)>,
        _: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let b = self
            .sources
            .body(key)
            .ok_or(NetworkError::Invalid("Fire spread body"))?;
        self.sources
            .near(self.traffic, b.point, b.length / 2. + fire::FLAME_GAP + 2.)?;
        let mut i = 0;
        while let Some(other) = self.sources.near_key(i) {
            i += 1;
            if other == key
                || !self.same_level(key, other)
                || self.sources.body(other).unwrap().state.damage >= fire::BURNING
                || !self.within(key, other, fire::FLAME_GAP)?
            {
                continue;
            }
            self.sources
                .mutate_with_parked(other, self.bodies, self.traffic, self.motion, |car| {
                    car.damage = fire::BURNING;
                    Ok(())
                },self.parked.as_deref_mut())?;
            if added.len() == added.capacity() {
                return Err(NetworkError::Limit("Fire actual spread union"));
            }
            added.push((self.sources.body(other).unwrap(), blamed));
        }
        Ok(())
    }
    fn emit(
        &mut self,
        b: Body,
        blaze: &mut Blaze,
        dt: f64,
        fire: f64,
        thick: f64,
        r: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        self.particles.emit(b, blaze, dt, fire, thick, r);
        Ok(())
    }
    fn steam(
        &mut self,
        b: Body,
        blaze: &mut Blaze,
        dt: f64,
        r: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        self.particles.steam(b, blaze, dt, r);
        Ok(())
    }
    fn fireball(&mut self, b: Body, r: &mut impl FnMut() -> f64) -> Result<(), NetworkError> {
        self.particles.fireball(b, r);
        Ok(())
    }
    fn particles(&mut self, dt: f64) -> Result<(), NetworkError> {
        let world = self.environment.world();
        self.particles.advance(dt, |key, p| {
            if !world.ready(p[0], p[1]) {
                return None;
            }
            let Some(key)=key else {
                let z=sop_core::support::guess(world,p[0],p[1]).1;
                return z.is_finite().then_some(z);
            };
            let level = self.sources.level(key)?;
            let z = sop_core::support::surface(world, p[0], p[1], level);
            z.is_finite().then_some(z)
        })?;
        Ok(())
    }
    fn retired(&mut self, key: Key) -> Result<bool, NetworkError> {
        let car_key=native_fire_sources::car_key(key);
        let referenced=self.bodies.references_source_car(car_key)||self.missions.is_some_and(|m|m.references_source_car(car_key));
        Ok(self.sources.retire_unreferenced(key, referenced))
    }
}
