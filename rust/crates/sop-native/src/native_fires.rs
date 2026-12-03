//! Source insertion-ordered fire map and exact-once post-contact cursor.
//! The application supplies actual car owners and resumable Source callbacks;
//! this never integrates motion, constructs a patient/driver or owns a clock.
use sop_core::{
    fire::{self, Blaze, Burn, Key, Step},
    network::{DriveGraph, DriveGraphIdentity, GraphMemory, NetworkError, Point},
};
const RUNTIME_BYTES: usize = 2 * 1024 * 1024;
#[derive(Clone, Copy)]
pub(crate) struct Body {
    pub key: Key,
    pub point: Point,
    pub ground: f64,
    pub heading: f64,
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub state: fire::Body,
}
impl Body {
    fn validate(self) -> Result<(), NetworkError> {
        if !self
            .point
            .into_iter()
            .chain([
                self.ground,
                self.heading,
                self.length,
                self.width,
                self.height,
                self.state.damage,
            ])
            .all(f64::is_finite)
            || self.length <= 0.
            || self.width <= 0.
            || self.height <= 0.
        {
            return Err(NetworkError::Invalid("fire actual Source body"));
        }
        Ok(())
    }
}
/// A callback returns false only while retaining its own actual-choice cursor.
/// In particular onIgnite/onBlast must never redraw a driver Look/edge on retry.
pub(crate) trait Host {
    fn body(&self, key: Key) -> Result<Option<Body>, NetworkError>;
    fn candidates(
        &self,
        visit: &mut dyn FnMut(Body) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError>;
    fn awaited(&self, key: Key) -> Result<bool,NetworkError>;
    fn preflight(&mut self, body: Body, first_ignition: bool,explosion:bool) -> Result<bool, NetworkError>;
    fn ignite(&mut self, key: Key,random:&mut impl FnMut()->f64) -> Result<bool, NetworkError>;
    fn burn(&mut self, key: Key, proof: Burn) -> Result<(), NetworkError>;
    fn blast(
        &mut self,
        key: Key,
        blamed: bool,
        added: &mut Vec<(Body, bool)>,
        random:&mut impl FnMut()->f64,
    ) -> Result<bool, NetworkError>;
    fn spread(
        &mut self,
        key: Key,
        blamed: bool,
        added: &mut Vec<(Body, bool)>,
        random:&mut impl FnMut()->f64,
    ) -> Result<(), NetworkError>;
    fn emit(
        &mut self,
        body: Body,
        blaze: &mut Blaze,
        dt: f64,
        fire: f64,
        thick: f64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError>;
    fn steam(
        &mut self,
        body: Body,
        blaze: &mut Blaze,
        dt: f64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError>;
    fn fireball(
        &mut self,
        body: Body,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError>;
    fn particles(&mut self, dt: f64) -> Result<(), NetworkError>;
    fn retired(&mut self, key: Key) -> Result<(), NetworkError>;
}
struct Entry {
    key: Key,
    blaze: Blaze,
}
#[derive(Clone, Copy, Debug)]
enum Stage {
    Scan,
    Advance,
    Ignite,
    Burn,
    Blast,
    Fireball,
    Spread,
    Emit,
    Steam,
    Next,
    Finish,
}
#[derive(Clone, Copy, PartialEq)]
struct Credit {
    epoch: u32,
    stamp: u64,
    dt: f64,
    view: Point,
    radius: f64,
}
pub(crate) struct State {
    owner: DriveGraphIdentity,
    entries: Vec<Entry>,
    blamed: Vec<Key>,
    added: Vec<(Body, bool)>,
    credit: Option<Credit>,
    completed: Option<u64>,
    index: usize,
    stage: Stage,
    pending: Option<Step>,
    hold: Option<&'static str>,
    burns: u64,
    ignitions: u64,
    _memory: GraphMemory,
}
impl State {
    pub fn new(graph: &DriveGraph, population: usize) -> Result<Self, NetworkError> {
        let budget = graph.budget();
        if population == 0 || population > 1024 {
            return Err(NetworkError::Limit("fire actual City population"));
        }
        let capacity = population + 1; // actual shared City union plus Original
        let bytes = std::mem::size_of::<Self>()
            + capacity
                * (std::mem::size_of::<Entry>()
                    + std::mem::size_of::<Key>()
                    + std::mem::size_of::<(Body, bool)>());
        if bytes > RUNTIME_BYTES {
            return Err(NetworkError::Limit("fire policy retained invoice"));
        }
        Ok(Self {
            owner: graph.identity(),
            entries: Vec::with_capacity(capacity),
            blamed: Vec::with_capacity(capacity),
            added: Vec::with_capacity(capacity),
            credit: None,
            completed: None,
            index: 0,
            stage: Stage::Scan,
            pending: None,
            hold: None,
            burns: 0,
            ignitions: 0,
            _memory: budget.reserve_memory(RUNTIME_BYTES)?,
        })
    }
    pub fn owns(&self, graph: &DriveGraph) -> bool {
        graph.owns_identity(&self.owner)
    }
    /// Only actual Source object retirement/GC may forget blame. Withdrawing
    /// a fine draw, Scene body or blaze outside700m does not retire the car.
    pub fn forget_retired(&mut self, key: Key) -> Result<(), NetworkError> {
        if self.contains(key) {
            return Err(NetworkError::Invalid(
                "retire car still retained by Source fire map",
            ));
        }
        self.blamed.retain(|k| *k != key);
        Ok(())
    }
    pub fn blame(&mut self, key: Key) -> Result<(), NetworkError> {
        if !self.blamed.contains(&key) {
            if self.blamed.len() == self.blamed.capacity() {
                return Err(NetworkError::Limit("fire actual blamed owner capacity"));
            }
            self.blamed.push(key);
        }
        Ok(())
    }
    pub fn on_fire(&self, key: Key, burnt: bool) -> bool {
        self.entries
            .iter()
            .find(|e| e.key == key)
            .is_some_and(|e| e.blaze.on_fire(burnt))
    }
    pub fn smouldering(&self, key: Key, burnt: bool) -> bool {
        self.entries
            .iter()
            .find(|e| e.key == key)
            .is_some_and(|e| e.blaze.smouldering(burnt))
    }
    pub fn contains(&self, key: Key) -> bool {
        self.entries.iter().any(|e| e.key == key)
    }
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.entries.iter().map(|e| e.key)
    }
    pub fn douse(
        &mut self,
        key: Key,
        body: fire::Body,
        amount: f64,
    ) -> Result<Option<f64>, NetworkError> {
        self.entries
            .iter_mut()
            .find(|e| e.key == key)
            .map(|e| e.blaze.douse(body, amount))
            .transpose()
            .map(Option::flatten)
    }
    pub fn check(&mut self, body: Body) -> Result<(), NetworkError> {
        body.validate()?;
        if body.state.needs_check() && !self.contains(body.key) {
            if self.entries.len() == self.entries.capacity() {
                return Err(NetworkError::Limit("fire actual Source map capacity"));
            }
            self.entries.push(Entry {
                key: body.key,
                blaze: Blaze::default(),
            });
        }
        Ok(())
    }
    fn check_added(&mut self) -> Result<(), NetworkError> {
        // Callbacks already applied real damage/identity changes. Append in
        // their exact Source order; JS Map visits these later in this SAME tick.
        for i in 0..self.added.len() {
            let (body, blamed) = self.added[i];
            if blamed {
                self.blame(body.key)?;
            }
            self.check(body)?;
        }
        self.added.clear();
        Ok(())
    }
    fn wait(&mut self, why: &'static str) -> Result<bool, NetworkError> {
        self.hold = Some(why);
        Ok(false)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One Source epoch/stamp/view credit and separately borrowed actual callbacks/RNG"
    )]
    pub fn update(
        &mut self,
        epoch: u32,
        stamp: u64,
        dt: f64,
        view: Point,
        radius: f64,
        host: &mut impl Host,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        let credit = Credit {
            epoch,
            stamp,
            dt,
            view,
            radius,
        };
        if epoch == 0
            || stamp == 0
            || !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
            || !view.into_iter().chain([radius]).all(f64::is_finite)
            || radius < 0.
        {
            return Err(NetworkError::Invalid("actual fire Source frame credit"));
        }
        if self.completed.is_some_and(|s| s >= stamp) {
            return Err(NetworkError::Invalid("fire Source prefix already consumed"));
        }
        if let Some(old) = self.credit {
            if old != credit {
                return Err(NetworkError::Invalid("fire Source retained prefix changed"));
            }
        } else {
            self.credit = Some(credit);
            self.index = 0;
            self.stage = Stage::Scan;
        }
        self.hold = None;
        loop {
            if matches!(self.stage, Stage::Scan) {
                host.candidates(&mut |b| self.check(b))?;
                self.stage = Stage::Advance;
                continue;
            }
            if self.index == self.entries.len() {
                self.stage = Stage::Finish;
            }
            if matches!(self.stage, Stage::Finish) {
                host.particles(dt)?;
                self.credit = None;
                self.completed = Some(stamp);
                self.pending = None;
                return Ok(true);
            }
            let key = self.entries[self.index].key;
            let body = host.body(key)?.ok_or(NetworkError::Invalid(
                "live Source blaze lost actual body owner",
            ))?;
            body.validate()?;
            let distance = (body.point[0] - view[0]).hypot(body.point[1] - view[1]);
            let seen = distance < radius;
            match self.stage {
                Stage::Advance => {
                    // This is read-only and happens before fuse/timer/RNG.
                    if distance <= 700.
                        && !host.preflight(body, !body.state.burnt&&body.state.damage>=fire::BURNING&&self.entries[self.index].blaze.fuse<0., !body.state.burnt&&body.state.damage>=fire::BURNING&&self.entries[self.index].blaze.fuse>=0.&&self.entries[self.index].blaze.fuse<=dt)?
                    {
                        return self.wait("fire_actual_body_support_or_callback");
                    }
                    let step = self.entries[self.index].blaze.advance(
                        body.state,
                        dt,
                        distance,
                        seen,
                        host.awaited(key)?,
                        random,
                    )?;
                    if step.retire {
                        host.retired(key)?;
                        self.entries.remove(self.index);
                        self.pending = None;
                        continue;
                    }
                    self.pending = Some(step);
                    self.stage = Stage::Ignite;
                }
                Stage::Ignite => {
                    if self.pending.unwrap().ignite {
                        if !host.ignite(key,random)? {
                            return self.wait("fire_actual_source_ignition_driver_birth");
                        }
                        self.ignitions = self
                            .ignitions
                            .checked_add(1)
                            .ok_or(NetworkError::Limit("fire ignition counter"))?;
                    }
                    self.stage = Stage::Burn;
                }
                Stage::Burn => {
                    let step = self.pending.unwrap();
                    if step.explode {
                        let proof = self.entries[self.index]
                            .blaze
                            .take_burn(epoch, key, stamp)?;
                        host.burn(key, proof)?;
                        self.burns = self
                            .burns
                            .checked_add(1)
                            .ok_or(NetworkError::Limit("fire burn counter"))?;
                        self.stage = Stage::Blast;
                    } else {
                        self.stage = Stage::Spread;
                    }
                }
                Stage::Blast => {
                    if !host.blast(key, self.blamed.contains(&key), &mut self.added,random)? {
                        return self.wait("fire_actual_source_blast_callback");
                    }
                    self.check_added()?;
                    self.stage = Stage::Fireball;
                }
                Stage::Fireball => {
                    if seen {
                        host.fireball(body, random)?;
                    }
                    self.stage = Stage::Next;
                }
                Stage::Spread => {
                    if self.pending.unwrap().spread {
                        host.spread(key, self.blamed.contains(&key), &mut self.added,random)?;
                        self.check_added()?;
                    }
                    self.stage = Stage::Emit;
                }
                Stage::Emit => {
                    if let Some(e) = self.pending.unwrap().emission {
                        host.emit(
                            body,
                            &mut self.entries[self.index].blaze,
                            dt,
                            e.fire,
                            e.thick,
                            random,
                        )?;
                    }
                    self.stage = Stage::Steam;
                }
                Stage::Steam => {
                    if self.pending.unwrap().steam {
                        host.steam(body, &mut self.entries[self.index].blaze, dt, random)?;
                    }
                    self.stage = Stage::Next;
                }
                Stage::Next => {
                    self.index += 1;
                    self.pending = None;
                    self.stage = Stage::Advance;
                }
                Stage::Scan | Stage::Finish => unreachable!(),
            }
        }
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"blazes":self.entries.iter().map(|e|serde_json::json!({"key":e.key,"blaze":e.blaze,"blamed":self.blamed.contains(&e.key)})).collect::<Vec<_>>(),"pending":self.credit.map(|c|c.stamp),"completed":self.completed,"phase":format!("{:?}",self.stage),"hold":self.hold,"ignitions":self.ignitions,"burns":self.burns,"runtime_bytes":RUNTIME_BYTES})
    }
}
