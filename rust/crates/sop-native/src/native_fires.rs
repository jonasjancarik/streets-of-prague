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
pub(crate) enum Admission {
    Ready,
    Deferred,
    Hold,
}
pub(crate) trait Host {
    fn body(&self, key: Key) -> Result<Option<Body>, NetworkError>;
    fn candidates(
        &self,
        visit: &mut dyn FnMut(Body) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError>;
    fn awaited(&self, key: Key) -> Result<bool, NetworkError>;
    fn preflight(
        &mut self,
        body: Body,
        first_ignition: bool,
        explosion: bool,
    ) -> Result<Admission, NetworkError>;
    fn ignite(&mut self, key: Key, random: &mut impl FnMut() -> f64) -> Result<bool, NetworkError>;
    fn burn(&mut self, key: Key, proof: Burn) -> Result<(), NetworkError>;
    fn blast_injury(&mut self, _key: Key) -> Result<f64, NetworkError> { Ok(0.) }
    fn blast(
        &mut self,
        key: Key,
        blamed: bool,
        added: &mut Vec<(Body, bool)>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError>;
    fn spread(
        &mut self,
        key: Key,
        blamed: bool,
        added: &mut Vec<(Body, bool)>,
        random: &mut impl FnMut() -> f64,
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
    /// True only if the last strong Source object was actually dropped.
    fn retired(&mut self, key: Key) -> Result<bool, NetworkError>;
}
struct Entry {
    key: Key,
    blaze: Blaze,
    deferred: bool,
}
#[derive(Clone, Copy, Debug)]
enum Stage {
    Scan,
    Advance,
    Ignite,
    Burn,
    Injury(f64),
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
    pub const fn capacity_bytes(population: usize) -> usize {
        let capacity = population + 1;
        std::mem::size_of::<Self>()
            + capacity
                * (std::mem::size_of::<Entry>()
                    + std::mem::size_of::<Key>()
                    + std::mem::size_of::<(Body, bool)>())
    }
    /// Same accepted namespace union; no actor/contact or Source policy cap.
    /// Existing pending steps retain indices/owned DTOs, never Vec references.
    pub fn prepare_source_union(&mut self,ids:&sop_core::city_identity::CityIds)->Result<(),NetworkError>{
        let count=ids.source_loose_scope()?.limit();if count<=self.entries.capacity(){return Ok(());}
        let bytes=Self::capacity_bytes(count-1);if bytes>RUNTIME_BYTES{return Err(NetworkError::Limit("fire full Source union invoice"));}
        let memory=ids.graph_budget().reserve_memory(bytes)?;
        let mut entries=Vec::new();entries.try_reserve_exact(count).map_err(|_|NetworkError::Limit("fire Source entries allocation"))?;
        let mut blamed=Vec::new();blamed.try_reserve_exact(count).map_err(|_|NetworkError::Limit("fire Source blamed allocation"))?;
        let mut added=Vec::new();added.try_reserve_exact(count).map_err(|_|NetworkError::Limit("fire Source added allocation"))?;
        entries.append(&mut self.entries);blamed.append(&mut self.blamed);added.append(&mut self.added);
        let old_entries=std::mem::replace(&mut self.entries,entries);let old_blamed=std::mem::replace(&mut self.blamed,blamed);let old_added=std::mem::replace(&mut self.added,added);
        let old_memory=std::mem::replace(&mut self._memory,memory);drop(old_entries);drop(old_blamed);drop(old_added);drop(old_memory);Ok(())
    }
    pub fn new(graph: &DriveGraph, population: usize) -> Result<Self, NetworkError> {
        let budget = graph.budget();
        if population == 0 || population > 1024 {
            return Err(NetworkError::Limit("fire actual City population"));
        }
        let capacity = population + 1; // actual shared City union plus Original
        let bytes = Self::capacity_bytes(population);
        if bytes > RUNTIME_BYTES {
            return Err(NetworkError::Limit("fire policy retained invoice"));
        }
        let memory = budget.reserve_memory(bytes)?;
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
            _memory: memory,
        })
    }
    pub fn owns(&self, graph: &DriveGraph) -> bool {
        graph.owns_identity(&self.owner)
    }
    pub(crate) fn arrival_ready(&self) -> bool {
        self.credit.is_none() && self.pending.is_none()
    }
    /// fire.ts reset clears the blaze map. Blame is a WeakSet and survives
    /// for cars still owned after teleportTo, including the player's car.
    pub(crate) fn reset_for_arrival(&mut self) {
        debug_assert!(self.arrival_ready());
        self.entries.clear();
        self.added.clear();
        self.index = 0;
        self.stage = Stage::Scan;
        self.hold = None;
    }
    pub fn finished(&self,stamp:u64)->bool{self.completed==Some(stamp)}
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
    pub fn preflight_new_check(&self)->Result<(),NetworkError>{if self.entries.len()>=self.entries.capacity(){return Err(NetworkError::Limit("fire actual Source map capacity"));}Ok(())}
    pub fn check(&mut self, body: Body) -> Result<(), NetworkError> {
        body.validate()?;
        if body.state.needs_check() && !self.contains(body.key) {
            if self.entries.len() == self.entries.capacity() {
                return Err(NetworkError::Limit("fire actual Source map capacity"));
            }
            self.entries.push(Entry {
                key: body.key,
                blaze: Blaze::default(),
                deferred: false,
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
    // The host needs to reborrow these same fire jobs for mission interruption.
    // Hand off synchronously between burn and crowd effects, never across ticks.
    pub fn take_injury(&mut self, epoch:u32, stamp:u64) -> Result<Option<f64>,NetworkError> {
        let Stage::Injury(points) = self.stage else { return Ok(None); };
        if !self.credit.is_some_and(|c| (c.epoch,c.stamp)==(epoch,stamp)) {
            return Err(NetworkError::Invalid("foreign fire injury"));
        }
        self.stage = Stage::Blast;
        Ok(Some(points))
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
                    self.entries[self.index].deferred = false;
                    if distance <= 700. {
                        match host.preflight(
                            body,
                            !body.state.burnt
                                && body.state.damage >= fire::BURNING
                                && self.entries[self.index].blaze.fuse < 0.,
                            !body.state.burnt
                                && body.state.damage >= fire::BURNING
                                && self.entries[self.index].blaze.fuse >= 0.
                                && self.entries[self.index].blaze.fuse <= dt,
                        )? {
                            Admission::Ready => {}
                            Admission::Hold => {
                                return self.wait("fire_actual_body_support_or_callback");
                            }
                            Admission::Deferred => {
                                self.entries[self.index].deferred = true;
                                self.stage = Stage::Next;
                                continue;
                            }
                        }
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
                        let collected=host.retired(key)?;
                        self.entries.remove(self.index);
                        if collected{self.forget_retired(key)?;}
                        self.pending = None;
                        continue;
                    }
                    self.pending = Some(step);
                    self.stage = Stage::Ignite;
                }
                Stage::Ignite => {
                    if self.pending.unwrap().ignite {
                        if !host.ignite(key, random)? {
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
                        let points = host.blast_injury(key)?;
                        if !points.is_finite() || points < 0. {
                            return Err(NetworkError::Invalid("invalid fire injury"));
                        }
                        if points > 0. {
                            self.stage = Stage::Injury(points);
                            return Ok(false);
                        }
                        self.stage = Stage::Blast;
                    } else {
                        self.stage = Stage::Spread;
                    }
                }
                Stage::Injury(_) => return Err(NetworkError::Invalid("unconsumed fire injury")),
                Stage::Blast => {
                    if !host.blast(key, self.blamed.contains(&key), &mut self.added, random)? {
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
                        host.spread(key, self.blamed.contains(&key), &mut self.added, random)?;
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
        serde_json::json!({"blazes":self.entries.iter().map(|e|serde_json::json!({"key":e.key,"blaze":e.blaze,"blamed":self.blamed.contains(&e.key),"capacity_deferred":e.deferred})).collect::<Vec<_>>(),"pending":self.credit.map(|c|c.stamp),"completed":self.completed,"phase":format!("{:?}",self.stage),"hold":self.hold,"ignitions":self.ignitions,"burns":self.burns,"runtime_bytes":RUNTIME_BYTES})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    struct Callback{body:Body,defer:bool,ready:bool,ignites:usize,particle_steps:usize,collected:bool,events:Vec<&'static str>}
    impl Host for Callback{
        fn body(&self,key:Key)->Result<Option<Body>,NetworkError>{Ok((key==self.body.key).then_some(self.body))}
        fn candidates(&self,visit:&mut dyn FnMut(Body)->Result<(),NetworkError>)->Result<(),NetworkError>{visit(self.body)}
        fn awaited(&self,_:Key)->Result<bool,NetworkError>{Ok(false)}
        fn preflight(&mut self,_:Body,_:bool,_:bool)->Result<Admission,NetworkError>{Ok(if self.defer{Admission::Deferred}else{Admission::Ready})}
        fn ignite(&mut self,_:Key,_:&mut impl FnMut()->f64)->Result<bool,NetworkError>{if self.ready{self.ignites+=1;}Ok(self.ready)}
        fn burn(&mut self,_:Key,_:Burn)->Result<(),NetworkError>{self.events.push("burn");self.body.state.burnt=true;Ok(())}
        fn blast_injury(&mut self,_:Key)->Result<f64,NetworkError>{self.events.push("injury");Ok(100.)}
        fn blast(&mut self,_:Key,_:bool,_:&mut Vec<(Body,bool)>,_:&mut impl FnMut()->f64)->Result<bool,NetworkError>{self.events.push("crowd");Ok(self.ready)}
        fn spread(&mut self,_:Key,_:bool,_:&mut Vec<(Body,bool)>,_:&mut impl FnMut()->f64)->Result<(),NetworkError>{Ok(())}
        fn emit(&mut self,_:Body,_:&mut Blaze,_:f64,_:f64,_:f64,_:&mut impl FnMut()->f64)->Result<(),NetworkError>{Ok(())}
        fn steam(&mut self,_:Body,_:&mut Blaze,_:f64,_:&mut impl FnMut()->f64)->Result<(),NetworkError>{Ok(())}
        fn fireball(&mut self,_:Body,_:&mut impl FnMut()->f64)->Result<(),NetworkError>{self.events.push("particles");Ok(())}
        fn particles(&mut self,_:f64)->Result<(),NetworkError>{self.particle_steps+=1;Ok(())}
        fn retired(&mut self,_:Key)->Result<bool,NetworkError>{Ok(self.collected)}
    }
    #[test]
    fn arrival_clears_the_blaze_and_preserves_a_surviving_cars_blame() {
        let graph=DriveGraph::default();
        let mut state=State::new(&graph,16).unwrap();
        let body=Body{key:Key::Original,point:[0.;2],ground:0.,heading:0.,length:3.9,width:1.75,height:1.5,
            state:fire::Body{damage:90.,burnt:false,pedal_bike:false,driven:true}};
        state.blame(Key::Original).unwrap();
        state.check(body).unwrap();
        assert!(state.contains(Key::Original));
        state.reset_for_arrival();
        assert!(!state.contains(Key::Original));
        assert_eq!(state.blamed, [Key::Original]);
        state.check(body).unwrap();
        assert!(state.contains(Key::Original));
    }
    #[test]
    fn recovery_precedes_crowd_and_cannot_repeat_on_callback_retry() {
        let graph=DriveGraph::default();
        let mut state=State::new(&graph,16).unwrap();
        let mut host=Callback{body:Body{key:Key::Original,point:[0.;2],ground:0.,heading:0.,length:3.9,width:1.75,height:1.5,
            state:fire::Body{damage:95.,burnt:false,pedal_bike:false,driven:true}},defer:false,ready:true,ignites:0,particle_steps:0,collected:false,events:Vec::new()};
        let mut draws=0;
        let mut step=|state:&mut State,host:&mut Callback,stamp|state.update(1,stamp,0.05,[0.;2],40.,host,&mut ||{draws+=1;0.5});
        let stamp=(1..=140).find(|s|!step(&mut state,&mut host,*s).unwrap()).unwrap();
        assert_eq!(host.events,["burn","injury"]);
        assert!(state.take_injury(2,stamp).is_err());
        assert!(state.take_injury(1,stamp+1).is_err());
        assert!(step(&mut state,&mut host,stamp).is_err());
        assert_eq!(state.take_injury(1,stamp).unwrap(),Some(100.));
        assert_eq!(state.take_injury(1,stamp).unwrap(),None);
        host.ready=false;
        assert!(!step(&mut state,&mut host,stamp).unwrap());
        host.ready=true;
        assert!(step(&mut state,&mut host,stamp).unwrap());
        assert_eq!(host.events,["burn","injury","crowd","crowd","particles"]);
        assert_eq!(host.particle_steps as u64,stamp);
        assert_eq!((host.ignites,state.burns,draws),(1,1,2));
    }
    #[test]
    fn driver_capacity_defers_before_fuse_and_chosen_birth_holds_one_prefix(){
        let graph=DriveGraph::default();let mut state=State::new(&graph,1024).unwrap();
        let mut host=Callback{body:Body{key:Key::Original,point:[0.;2],ground:0.,heading:0.,length:3.9,width:1.75,height:1.5,
            state:fire::Body{damage:90.,burnt:false,pedal_bike:false,driven:true}},defer:true,ready:false,ignites:0,particle_steps:0,collected:false,events:Vec::new()};
        let mut draws=0;let mut random=||{draws+=1;0.5};
        assert!(state.update(1,1,1./60.,[0.;2],40.,&mut host,&mut random).unwrap());
        assert_eq!(state.entries[0].blaze.fuse,-1.);assert_eq!(host.particle_steps,1);
        host.defer=false;
        assert!(!state.update(1,2,1./60.,[0.;2],40.,&mut host,&mut random).unwrap());
        assert!(!state.arrival_ready(), "cannot erase a suspended fire callback");
        let fuse=state.entries[0].blaze.fuse;assert!((4. ..=6.).contains(&fuse));
        assert!(!state.update(1,2,1./60.,[0.;2],40.,&mut host,&mut random).unwrap());
        assert_eq!(state.entries[0].blaze.fuse,fuse);assert_eq!(host.particle_steps,1);
        host.ready=true;
        assert!(state.update(1,2,1./60.,[0.;2],40.,&mut host,&mut random).unwrap());
        assert!(state.finished(2));
        assert!(state.arrival_ready());
        assert!(matches!(state.update(1,2,1./60.,[0.;2],40.,&mut host,&mut random),Err(NetworkError::Invalid("fire Source prefix already consumed"))));
        assert_eq!(host.ignites,1);assert_eq!(host.particle_steps,2);
        state.blame(Key::Original).unwrap();host.collected=true;host.body.point=[800.,0.];
        assert!(state.update(1,3,1./60.,[0.;2],40.,&mut host,&mut random).unwrap());
        assert!(state.entries.is_empty()&&state.blamed.is_empty());assert_eq!(draws,1);
    }
}
