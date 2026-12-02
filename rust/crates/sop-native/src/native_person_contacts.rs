//! Actual main.ts person pass over NativeKnown actors, after both car/body
//! passes. No car, lease or independent movement controller is created here.
use crate::{
    native_crowd::NativeCrowd,
    native_motion::{Key, NativeMotion},
    native_traffic::{BodyKey, NativeTraffic},
};
use sop_core::{
    city_identity::CityActorId,
    driving::{Car, body_contact::Role},
    network::NetworkError,
    person_contact::Capsule,
    play::{Game, Ground},
    support::ROOFTOP,
};
#[derive(Clone, Copy, Debug)]
pub enum Event {
    PlayerHurt {
        points: f64,
    },
    Shake {
        amount: f64,
    },
    PersonCrash {
        car: Key,
        point: [f64; 2],
        speed: f64,
        mass: f64,
    },
}
/// Diagnostic source mutations, not invented global gameplay/audio events.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub enum Mutation {
    CivilianLeap {
        person: CityActorId,
        car: Key,
        normal: [f64; 2],
    },
    CivilianPush {
        person: CityActorId,
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerKnock {
        car: Key,
        velocity: [f64; 2],
        carried: bool,
    },
    PlayerPush {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
    PlayerCarry {
        car: Key,
        from: [f64; 2],
        to: [f64; 2],
    },
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub cars: usize,
    pub records: usize,
    pub work: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cars: 1025,
            records: 20_480,
            work: 100_000,
        }
    }
}
#[derive(Clone, Copy)]
struct Body {
    key: Key,
    capsule: Capsule,
    role: Role,
}
#[derive(Clone, Copy)]
struct Carrier {
    key: Key,
    position: [f64; 2],
    heading: f64,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Receipt {
    pub updated: bool,
    pub queries: usize,
    pub candidates: usize,
    pub hits: usize,
    pub held: usize,
    pub work: usize,
}
pub struct NativePersonContacts {
    external_bodies:[Option<Key>;2],
    bodies: Vec<Option<Body>>,
    marks: Vec<Option<(Key, u64)>>,
    candidates: Vec<Key>,
    events: Vec<Event>,
    mutations: Vec<Mutation>,
    carrier: Option<Carrier>,
    limits: Limits,
    fault: Option<NetworkError>,
    last_sequence: Option<u64>,
    query_stamp: u64,
    last: Receipt,
}
impl NativePersonContacts {
    pub fn new(limits: Limits) -> Result<Self, NetworkError> {
        if limits.cars == 0
            || limits.cars > 1025
            || limits.records == 0
            || limits.records > 20_480
            || limits.work == 0
            || limits.work > 100_000
        {
            return Err(NetworkError::Limit("native person contact limits"));
        }
        fn reserve<T>(n: usize) -> Result<Vec<T>, NetworkError> {
            let mut out = Vec::new();
            out.try_reserve_exact(n)
                .map_err(|_| NetworkError::Limit("native person contact allocation"))?;
            Ok(out)
        }
        let mut bodies = reserve(1025)?;
        bodies.resize(1025, None);
        let mut marks = reserve(1025)?;
        marks.resize(1025, None);
        Ok(Self {
            external_bodies:[None;2],
            bodies,
            marks,
            candidates: reserve(limits.cars)?,
            events: reserve(limits.records)?,
            mutations: reserve(limits.records)?,
            carrier: None,
            limits,
            fault: None,
            last_sequence: None,
            query_stamp: 0,
            last: Receipt::default(),
        })
    }
    pub fn reset(&mut self) {
        self.external_bodies=[None;2];
        self.bodies.fill(None);
        self.marks.fill(None);
        self.candidates.clear();
        self.events.clear();
        self.mutations.clear();
        self.carrier = None;
        self.fault = None;
        self.last_sequence = None;
        self.query_stamp = 0;
        self.last = Receipt::default();
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn mutations(&self) -> &[Mutation] {
        &self.mutations
    }
    pub fn fault(&self) -> Option<NetworkError> {
        self.fault
    }
    pub fn retained_bytes(&self) -> usize {
        self.bodies.capacity() * std::mem::size_of::<Option<Body>>()
            + self.marks.capacity() * std::mem::size_of::<Option<(Key, u64)>>()
            + self.candidates.capacity() * std::mem::size_of::<Key>()
            + self.events.capacity() * std::mem::size_of::<Event>()
            + self.mutations.capacity() * std::mem::size_of::<Mutation>()
    }
    fn charge(&mut self) -> Result<(), NetworkError> {
        if self.last.work == self.limits.work {
            return Err(NetworkError::Limit("native person contact work"));
        }
        self.last.work += 1;
        Ok(())
    }
    fn record(&self) -> Result<(), NetworkError> {
        if self.events.len() + self.mutations.len() >= self.limits.records {
            Err(NetworkError::Limit("native person contact records"))
        } else {
            Ok(())
        }
    }
    fn mutation(&mut self, m: Mutation) -> Result<(), NetworkError> {
        self.record()?;
        self.mutations.push(m);
        Ok(())
    }
    fn event(&mut self, e: Event) -> Result<(), NetworkError> {
        self.record()?;
        self.events.push(e);
        Ok(())
    }
    fn insert(
        &mut self,
        key: Key,
        car: &Car,
        height: Option<f64>,
        role: Role,
    ) -> Result<(), NetworkError> {
        self.charge()?;
        let index = index(key)?;
        if self.bodies[index].is_some() {
            return Err(NetworkError::Invalid("duplicate person-pass car owner"));
        }
        self.bodies[index] = Some(Body {
            key,
            capsule: Capsule::from_car(car, height)?,
            role,
        });
        Ok(())
    }
    fn body(&self, key: Key) -> Result<Body, NetworkError> {
        self.bodies
            .get(index(key)?)
            .and_then(|v| *v)
            .filter(|b| b.key == key)
            .ok_or(NetworkError::Invalid("missing current person-pass car"))
    }
    fn query(&mut self, traffic: &NativeTraffic, at: [f64; 2]) -> Result<(), NetworkError> {
        self.charge()?;
        self.last.queries += 1;
        self.candidates.clear();
        self.query_stamp = self.query_stamp.checked_add(1).unwrap_or_else(|| {
            self.marks.fill(None);
            1
        });
        let stamp = self.query_stamp;
        traffic.frozen_body_circles(at, 5., &mut |key, _| {
            self.charge()?;
            let key = match key {
                BodyKey::Foreground => Key::Foreground,
                BodyKey::City(id) => Key::City(id),
            };
            if self.external_bodies.contains(&Some(key)){return Ok(());}
            let i = index(key)?;
            if self.marks[i] == Some((key, stamp)) {
                return Ok(());
            }
            self.marks[i] = Some((key, stamp));
            if self.candidates.len() == self.limits.cars {
                return Err(NetworkError::Limit("native person candidates"));
            }
            self.body(key)?;
            self.candidates.push(key);
            self.last.candidates += 1;
            Ok(())
        })
    }
    fn free(&mut self, ground: &impl Ground, point: [f64; 2]) -> Result<bool, NetworkError> {
        self.charge()?;
        Ok(ground.ready(point[0], point[1]) && ground.base_cell(point[0], point[1]) == 0)
    }
    fn walker_free(
        &mut self,
        ground: &impl Ground,
        game: &Game,
        point: [f64; 2],
    ) -> Result<bool, NetworkError> {
        let level = game.walker_support.level.unwrap_or(0);
        let z = game
            .walker_support
            .height
            .ok_or(NetworkError::Invalid("player contact support absent"))?;
        for d in [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]] {
            self.charge()?;
            let x = point[0] + d[0];
            let y = point[1] + d[1];
            if !ground.ready(x, y) || ground.cell_at(x, y, level, z) != 0 {
                return Ok(false);
            }
        }
        // Same native foot collision/support policy; complete source fences
        // remain an explicit NativeKnown fidelity gap.
        Ok(true)
    }
    /// Once per successful actual Traffic/body frame. Call before final crowd,
    /// avatar/camera extraction and consume ordered effects in this same step.
    #[allow(clippy::too_many_arguments)]
    #[allow(
        dead_code,
        reason = "Legacy Game wrapper remains used by focused source regressions"
    )]
    pub fn step(
        &mut self,
        crowd: &mut NativeCrowd,
        game: &mut Game,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        ground: &impl Ground,
        dt: f64,
        updated: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Receipt, NetworkError> {
        self.step_owned(crowd, game, traffic, motion, ground, dt, updated, random)
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_owned(
        &mut self,
        crowd: &mut NativeCrowd,
        host: &mut impl crate::native_motion::HostBodies,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        ground: &impl Ground,
        dt: f64,
        updated: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Receipt, NetworkError> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        self.events.clear();
        self.mutations.clear();
        self.last = Receipt::default();
        if !updated || host.game().paused || dt == 0. {
            return Ok(self.last);
        }
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(NetworkError::Invalid("native person contact dt"));
        }
        let sequence = traffic.step_sequence();
        if sequence == 0 || self.last_sequence == Some(sequence) {
            return Err(NetworkError::Invalid("native person contact replay/phase"));
        }
        let result = (|| {
            self.bodies.fill(None);
            let keys = host.keys();
            self.external_bodies=keys.map(|key|key.filter(|&k|host.body(k).is_some_and(|b|b.car.external_motion.is_some())));
            if self.carrier.is_some_and(|c|self.external_bodies.contains(&Some(c.key))){self.carrier=None;}
            if traffic.agents().len() + motion.loose().len() + keys.iter().flatten().count()
                > self.limits.cars
            {
                return Err(NetworkError::Limit("native person car table"));
            }
            for key in keys.into_iter().flatten() {
                if self.external_bodies.contains(&Some(key)){continue;}
                let b = host
                    .body(key)
                    .ok_or(NetworkError::Invalid("missing owned person-pass body"))?;
                self.insert(
                    key,
                    b.car,
                    b.support.height,
                    if host.controls(key) {
                        Role::Player
                    } else {
                        Role::Loose
                    },
                )?;
            }
            for a in traffic.agents() {
                let v = a.vehicle();
                self.insert(Key::City(v.id()), &v.car, v.support.height, Role::Traffic)?;
            }
            for a in motion.loose() {
                let v = a.vehicle();
                self.insert(Key::City(v.id()), &v.car, v.support.height, Role::Loose)?;
            }
            let game = host.game_mut();
            let origin = if game.driving {
                [game.car.x, game.car.y]
            } else {
                [game.walker.x, game.walker.y]
            };
            let people: [Option<CityActorId>; 8] =
                std::array::from_fn(|i| crowd.contact_people().nth(i).map(|p| p.0));
            for id in people.into_iter().flatten() {
                self.charge()?;
                let (_, p, held) = crowd
                    .contact_people()
                    .find(|p| p.0 == id)
                    .ok_or(NetworkError::Invalid("person contact civilian"))?;
                if held {
                    self.last.held += 1;
                    continue;
                }
                if (p.x - origin[0]).abs() >= 120. || (p.y - origin[1]).abs() >= 120. {
                    continue;
                }
                self.query(traffic, [p.x, p.y])?;
                for i in 0..self.candidates.len() {
                    self.charge()?;
                    let body = self.body(self.candidates[i])?;
                    let (_, p, _) = crowd
                        .contact_people()
                        .find(|p| p.0 == id)
                        .ok_or(NetworkError::Invalid("person contact civilian"))?;
                    let Some(hit) = body.capsule.hit([p.x, p.y], p.support.height, 0.3)? else {
                        continue;
                    };
                    self.last.hits += 1;
                    if body.capsule.speed > 3.
                        && p.state != sop_core::crowd::State::Down
                        && body.role != Role::Traffic
                    {
                        self.record()?;
                        crowd.leap_contact(id, hit.normal, random)?;
                        self.mutation(Mutation::CivilianLeap {
                            person: id,
                            car: body.key,
                            normal: hit.normal,
                        })?;
                    }
                    if self.free(ground, hit.target)? {
                        let (_, p, _) = crowd.contact_people().find(|p| p.0 == id).unwrap();
                        let from = [p.x, p.y];
                        self.record()?;
                        crowd.push_contact(id, hit.target)?;
                        self.mutation(Mutation::CivilianPush {
                            person: id,
                            car: body.key,
                            from,
                            to: hit.target,
                        })?;
                    }
                }
            }
            if !game.driving
                && !game.boarding.active()
                && game.walker.flight.is_none()
                && game.walker_support.level != Some(ROOFTOP)
            {
                if !ground.ready(game.walker.x, game.walker.y) {
                    self.last.held += 1;
                    return Ok(());
                }
                if let Some(carrier) = self.carrier
                    && game.walker.down <= 0.
                    && game.walker.perch > 0.3
                {
                    let body = self.body(carrier.key)?;
                    let c = body.capsule;
                    let dh = c.heading - carrier.heading;
                    let cs = dh.cos();
                    let sn = dh.sin();
                    let rx = game.walker.x - carrier.position[0];
                    let ry = game.walker.y - carrier.position[1];
                    let to = [
                        c.position[0] + rx * cs - ry * sn,
                        c.position[1] + rx * sn + ry * cs,
                    ];
                    if self.walker_free(ground, game, to)? {
                        let from = [game.walker.x, game.walker.y];
                        self.record()?;
                        [game.walker.x, game.walker.y] = to;
                        self.mutation(Mutation::PlayerCarry {
                            car: body.key,
                            from,
                            to,
                        })?;
                    }
                    game.walker.h += dh;
                    if c.speed > 8. {
                        let lx = -c.heading.sin();
                        let ly = c.heading.cos();
                        let side = if (game.walker.x - c.position[0]) * lx
                            + (game.walker.y - c.position[1]) * ly
                            >= 0.
                        {
                            1.
                        } else {
                            -1.
                        };
                        let velocity = [
                            c.velocity[0] * 0.6 + side * lx * 3.,
                            c.velocity[1] * 0.6 + side * ly * 3.,
                        ];
                        self.record()?;
                        game.walker.knock(velocity[0], velocity[1]);
                        self.mutation(Mutation::PlayerKnock {
                            car: body.key,
                            velocity,
                            carried: true,
                        })?;
                        self.event(Event::Shake { amount: 0.6 })?;
                    }
                }
                let mut top = 0.;
                let mut under = None;
                self.query(traffic, [game.walker.x, game.walker.y])?;
                for i in 0..self.candidates.len() {
                    self.charge()?;
                    let body = self.body(self.candidates[i])?;
                    let c = body.capsule;
                    let Some(hit) = c.hit(
                        [game.walker.x, game.walker.y],
                        game.walker_support.height,
                        0.35,
                    )?
                    else {
                        continue;
                    };
                    self.last.hits += 1;
                    let on = game.walker.perch > 0.3;
                    if !c.two_wheel
                        && game.walker.down <= 0.
                        && if c.speed < 2. {
                            game.walker.jumping() || on
                        } else {
                            self.carrier.is_some_and(|old| old.key == body.key) && on
                        }
                    {
                        if hit.distance < c.radius {
                            let height = c.top_at([game.walker.x, game.walker.y])?;
                            if height > top {
                                top = height;
                                under = Some(body)
                            }
                        }
                        continue;
                    }
                    if c.speed > 4. && game.walker.down <= 0. && !game.walker.airborne() {
                        let velocity = [
                            c.velocity[0] + hit.normal[0] * 2.,
                            c.velocity[1] + hit.normal[1] * 2.,
                        ];
                        self.record()?;
                        game.walker.knock(velocity[0], velocity[1]);
                        self.mutation(Mutation::PlayerKnock {
                            car: body.key,
                            velocity,
                            carried: false,
                        })?;
                        self.event(Event::PlayerHurt {
                            points: c.speed * 2.5,
                        })?;
                        self.event(Event::Shake { amount: 0.6 })?;
                        self.event(Event::PersonCrash {
                            car: body.key,
                            point: [game.walker.x, game.walker.y],
                            speed: c.speed,
                            mass: c.mass,
                        })?;
                    }
                    if self.free(ground, hit.target)? {
                        let from = [game.walker.x, game.walker.y];
                        self.record()?;
                        [game.walker.x, game.walker.y] = hit.target;
                        self.mutation(Mutation::PlayerPush {
                            car: body.key,
                            from,
                            to: hit.target,
                        })?;
                    }
                }
                game.walker.perch = if top > game.walker.perch {
                    game.walker.perch + (top - game.walker.perch) * (dt * 14.).min(1.)
                } else {
                    top.max(game.walker.perch - dt * 5.)
                };
                self.carrier = under
                    .filter(|_| game.walker.down <= 0.)
                    .map(|body| Carrier {
                        key: body.key,
                        position: body.capsule.position,
                        heading: body.capsule.heading,
                    });
                if ground.ready(game.walker.x, game.walker.y) {
                    game.walker_support
                        .track(ground, game.walker.x, game.walker.y);
                }
            } else {
                self.carrier = None
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.fault = Some(e);
            return Err(e);
        }
        self.last_sequence = Some(sequence);
        self.last.updated = true;
        Ok(self.last)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"native_known_person_contacts","fault":self.fault.map(|e|format!("{e:?}")),"sequence":self.last_sequence,"receipt":self.last,"events":self.events.iter().map(|e|format!("{e:?}")).collect::<Vec<_>>(),"mutations":self.mutations.len(),"mutation_records":self.mutations.iter().take(64).collect::<Vec<_>>(),"mutation_records_truncated":self.mutations.len()>64,"carrier":self.carrier.map(|c|key(c.key)),"logical_cpu_bytes":self.retained_bytes(),"missing":["trams_funicular","crews_officers","complete_source_fences"]})
    }
}
fn index(key: Key) -> Result<usize, NetworkError> {
    match key {
        Key::Foreground => Ok(0),
        Key::City(id) if id.slot() < 1024 => Ok(id.slot() as usize + 1),
        _ => Err(NetworkError::Limit("person contact identity slots")),
    }
}
fn key(key: Key) -> u64 {
    match key {
        Key::Foreground => 2,
        Key::City(id) => id.encoded(),
    }
}
