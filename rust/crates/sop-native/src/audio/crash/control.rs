//! Source Sound.crash control: impacts.ts gate, crashMix, listener/cooldown/
//! voice admission and the transactional Pending. Moved verbatim from crash.rs
//! (visibility only) so the browser host compiles this same file via #[path].
use super::recipe;
use sop_app::sound::{EarRight, Gate, source_pan};
use sop_core::interaction::distance;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Wall,
    Post,
    Fence,
    Rail,
    Hedge,
    Car,
    Tram,
    Person,
    Bin,
    Container,
    Timber,
    Bottles,
    Panel,
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub a: u64,
    pub b: Option<u64>,
    pub speed: f64,
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub mass: f64,
}
/// Actual Source board identity, disjoint from car/bin scalar cooldown keys.
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct BoardKey {pub epoch:u32,pub tile:[i32;2],pub wall:u32,pub bay:u32,pub digest:[u8;32]}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct LampKey {pub epoch:u32,pub recipe:[u8;32]}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct PoleKey {pub epoch:u32,pub tile:[i32;2],pub ordinal:u32,pub digest:[u8;32]}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct SignKey {pub epoch:u32,pub tile:[i32;2],pub mesh:u8,pub part:u32,pub digest:[u8;32]}
#[derive(Clone,Copy,Debug)]
pub struct SignInput {pub key:SignKey,pub speed:f64,pub x:f64,pub y:f64,pub mass:f64}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct TreeKey {pub epoch:u32,pub tile:[i32;2],pub ordinal:usize,pub digest:[u8;32]}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
pub struct ShelterKey{pub epoch:u32,pub tile:[i32;2],pub row:u32,pub digest:[u8;32]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(in super::super) enum SourceKey {Loose{epoch:u32,tram:bool},LooseCar{epoch:u32},Sign(SignKey),Board(BoardKey),Tree(TreeKey),Pole(PoleKey),Lamp(LampKey),Shelter(ShelterKey)}
#[derive(Clone,Copy,Debug)]
pub struct ShelterInput{pub key:ShelterKey,pub speed:f64,pub x:f64,pub y:f64}
#[derive(Clone,Copy,Debug)]
pub struct LampInput{pub key:LampKey,pub speed:f64,pub x:f64,pub y:f64}
#[derive(Clone,Copy,Debug)]
pub struct PoleInput{pub key:PoleKey,pub speed:f64,pub x:f64,pub y:f64}
#[derive(Clone,Copy,Debug)]
pub struct TreeInput {pub key:TreeKey,pub speed:f64,pub x:f64,pub y:f64,pub flat:bool}
#[derive(Clone,Copy,Debug)]
pub struct BoardInput {pub key:BoardKey,pub speed:f64,pub mass:f64,pub x:f64,pub y:f64}
#[derive(Clone,Copy)]
pub(super) struct BoardRecent {pub(super) key:SourceKey,time:f64,speed:f64}
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub x: f64,
    pub y: f64,
    pub occupied: Option<u64>,
    pub right: Option<EarRight>,
}
/// impacts.ts's delivery gate, separate from directly invoking Sound.crash.
pub fn source_emits(speed: f64, has_listeners: bool) -> bool {
    speed >= 1.2 && has_listeners
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Mix {
    pub kind: Kind,
    pub hit: f64,
    pub thud: f64,
    pub crunch: f64,
    pub ring: f64,
    pub glass: f64,
    pub rustle: f64,
    pub hz: f64,
    pub decay: f64,
    pub dull: bool,
    pub length: f64,
    pub hard: f64,
    pub pitch: f64,
    pub duck: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    ClockReversed,
    RecentFull,
    EventSlotsFull,
    PartsFull,
    Random,
}
pub fn mix(speed: f64, kind: Kind, mass: f64) -> Result<Mix, Error> {
    if !speed.is_finite() || speed < 0.0 || !mass.is_finite() || mass <= 0.0 {
        return Err(Error::Invalid);
    }
    let (thud, crunch, ring, hz, decay, glass, rustle, dull, glass_from) = match kind {
        Kind::Wall => (1.2, 0.9, 0.35, 520.0, 0.25, 0.8, 0.0, false, 8.0),
        Kind::Post => (0.7, 0.5, 1.3, 260.0, 1.1, 0.5, 0.0, false, 8.0),
        Kind::Fence => (0.45, 0.8, 0.5, 900.0, 0.3, 0.15, 0.5, false, 8.0),
        Kind::Rail => (0.6, 1.0, 1.0, 380.0, 0.6, 0.3, 0.0, false, 8.0),
        Kind::Hedge => (0.3, 0.15, 0.0, 0.0, 0.0, 0.0, 0.8, true, 8.0),
        Kind::Car => (1.0, 1.1, 0.7, 640.0, 0.35, 1.0, 0.0, false, 8.0),
        Kind::Tram => (1.3, 1.0, 1.1, 330.0, 0.7, 0.9, 0.0, false, 8.0),
        Kind::Person => (0.65, 0.1, 0.0, 0.0, 0.0, 0.0, 0.25, true, 8.0),
        Kind::Bin => (0.5, 0.5, 0.9, 480.0, 0.5, 0.0, 0.3, false, 8.0),
        Kind::Container => (0.9, 0.6, 0.7, 170.0, 0.6, 0.0, 0.2, false, 8.0),
        Kind::Timber => (0.55, 0.45, 0.15, 300.0, 0.3, 0.0, 0.0, true, 8.0),
        Kind::Bottles => (0.6, 0.3, 0.2, 320.0, 0.3, 2.4, 0.0, false, 2.0),
        Kind::Panel => (0.45, 0.6, 0.5, 720.0, 0.4, 1.4, 0.0, false, 4.0),
    };
    let hard = ((speed - 1.2) / 13.8).clamp(0.0, 1.0);
    let cr = ((speed - 2.5) / 8.0).clamp(0.0, 1.0).powf(1.2);
    let ri = ((speed - 2.0) / 10.0).clamp(0.0, 1.0);
    let gl = ((speed - glass_from) / 6.0).clamp(0.0, 1.0);
    let pitch = (1400.0 / mass.max(60.0)).powf(0.15).clamp(0.7, 1.45);
    let weight = (mass / 1400.0).powf(0.2).clamp(0.6, 1.4);
    Ok(Mix {
        kind,
        hit: (0.3 + 0.7 * hard.powf(0.8)) * weight,
        thud: (0.12 + 0.5 * hard.powf(0.7)) * thud * weight,
        crunch: 0.55 * cr * crunch * weight,
        ring: 0.12 * ri * ring,
        glass: 0.35 * gl * glass,
        rustle: (0.08 + 0.3 * hard) * rustle,
        hz: hz * pitch,
        decay: decay * (0.6 + 0.7 * hard),
        dull,
        length: 0.15 + 0.75 * hard,
        hard,
        pitch,
        duck: 0.5 * ((hard - 0.25) / 0.6).clamp(0.0, 1.0),
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suppressed {
    Held,
    Distance,
    Quiet,
    Cooldown,
    SourceVoices,
}
#[derive(Clone, Copy)]
pub(super) struct Recent {
    pub(super) key: u64,
    // Preserve full tram IDs and loose-body release serials. The nonzero
    // namespace fits in the former Option discriminant (same 32-byte slot).
    scope: std::num::NonZeroU64,
    pub(super) time: f64,
    pub(super) speed: f64,
}
#[derive(Clone, Copy)]
pub(super) struct State {
    pub(super) recent: [Option<Recent>; 512],
    pub(super) boards:[Option<BoardRecent>;sop_world::building_close::MAX_FRONTAGE_BOARDS],
    pub(super) ends: [Option<f64>; 16],
    last_time: f64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            recent: [None; 512],
            boards:[None;sop_world::building_close::MAX_FRONTAGE_BOARDS],
            ends: [None; 16],
            last_time: 0.0,
        }
    }
}
pub struct Control {
    pub(super) state: State,
    gate: Gate,
}
impl Default for Control {
    fn default() -> Self {
        Self {
            state: State::default(),
            gate: Gate {
                running: false,
                on: false,
                playing: false,
            },
        }
    }
}
#[allow(
    clippy::large_enum_variant,
    reason = "Fixed transactional state avoids allocation in the event submission path"
)]
pub enum Inspection<'a> {
    Suppressed(Suppressed),
    Ready(Pending<'a>),
}
pub struct Pending<'a> {
    owner: &'a mut Control,
    next: State,
    pub mix: Mix,
    pub loud: f64,
    pub top: f64,
    pub pan: f64,
    pub time: f64,
}
impl Control {
    pub fn set_state(&mut self, gate: Gate) {
        self.gate = gate;
    }
    pub fn begin_epoch(&mut self, _epoch: u64) {self.state.boards.fill(None);} // actual context/actor lifetimes own this state
    pub fn inspect(&mut self,input:Input,listener:Listener,clock:impl FnMut()->f64)->Result<Inspection<'_>,Error>{self.inspect_keyed(input,listener,clock,None)}
    pub(super) fn inspect_keyed(&mut self,input:Input,listener:Listener,mut clock:impl FnMut()->f64,board:Option<SourceKey>)->Result<Inspection<'_>,Error>{
        if ![
            input.x,
            input.y,
            listener.x,
            listener.y,
            input.speed,
            input.mass,
        ]
        .into_iter()
        .all(f64::is_finite)
            || input.speed < 0.0
            || input.mass <= 0.0
            || listener
                .right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
        {
            return Err(Error::Invalid);
        }
        let dx = input.x - listener.x;
        let dy = input.y - listener.y;
        let d = distance(dx, dy);
        if !self.gate.running || !self.gate.on {
            return Ok(Inspection::Suppressed(Suppressed::Held));
        }
        if d > 150.0 {
            return Ok(Inspection::Suppressed(Suppressed::Distance));
        }
        let t = clock();
        if !t.is_finite() || t < 0.0 {
            return Err(Error::Invalid);
        }
        if t < self.state.last_time {
            return Err(Error::ClockReversed);
        }
        let loose_car = matches!(board, Some(SourceKey::LooseCar { .. }));
        let mine = listener.occupied.is_some_and(|k| {
            (board.is_none() && (k == input.a || input.b == Some(k)))
                || (loose_car && input.b == Some(k))
        });
        let mut loud = if mine {
            1.0
        } else {
            (20.0 / (20.0 + d)) * (1.0 - d / 150.0).clamp(0.0, 1.0)
        };
        let m = mix(input.speed, input.kind, input.mass)?;
        if loud * (m.thud + m.crunch) < 0.01 {
            return Ok(Inspection::Suppressed(Suppressed::Quiet));
        }
        let mut next = self.state;
        let scope=match board {
            Some(SourceKey::LooseCar{epoch})=>std::num::NonZeroU64::new((u64::from(epoch)<<2) | 3).unwrap(),
            Some(SourceKey::Loose{epoch,tram})=>std::num::NonZeroU64::new((u64::from(epoch)<<2) | if tram{2}else{3}).unwrap(),
            _=>std::num::NonZeroU64::MIN,
        };
        if let Some(key)=board.filter(|key|!matches!(key,SourceKey::Loose{..}|SourceKey::LooseCar{..})) {
            for entry in &mut next.boards {if entry.is_some_and(|e|t-e.time>=1.){*entry=None;}}
            if let Some(last)=next.boards.iter().flatten().find(|e|e.key==key){
                if t-last.time<0.3&&input.speed<last.speed*1.5{return Ok(Inspection::Suppressed(Suppressed::Cooldown));}
                if t-last.time<1.&&input.speed<last.speed*1.5{loud*=0.6;}
            }
            let slot=next.boards.iter().position(|e|e.is_some_and(|e|e.key==key)).or_else(||next.boards.iter().position(Option::is_none)).ok_or(Error::RecentFull)?;
            next.boards[slot]=Some(BoardRecent{key,time:t,speed:input.speed});
        }else{
        for entry in &mut next.recent {
            if entry.is_some_and(|e| t - e.time >= 1.0) {
                *entry = None;
            }
        }
        // against() has one released body and one ordinary vehicle.
        // Equal numeric keys in different identity spaces stay independent.
        let peer_scope = if loose_car { std::num::NonZeroU64::MIN } else { scope };
        let keys = [(input.a, scope), (input.b.unwrap_or_default(), peer_scope)];
        let keys = &keys[..1 + usize::from(input.b.is_some())];
        for &(key, scope) in keys {
            if let Some(last) = next.recent.iter().flatten().find(|e| e.key == key && e.scope==scope) {
                if t - last.time < 0.3 && input.speed < last.speed * 1.5 {
                    return Ok(Inspection::Suppressed(Suppressed::Cooldown));
                }
                if t - last.time < 1.0 && input.speed < last.speed * 1.5 {
                    loud *= 0.6;
                }
            }
        }
        for &(key, scope) in keys {
            let slot = next
                .recent
                .iter()
                .position(|e| e.is_some_and(|e| e.key == key && e.scope==scope))
                .or_else(|| next.recent.iter().position(Option::is_none))
                .ok_or(Error::RecentFull)?;
            next.recent[slot] = Some(Recent {
                key,scope,
                time: t,
                speed: input.speed,
            });
        }
        }
        let mut kept = 0;
        for end in next.ends.into_iter().flatten() {
            if end > t {
                next.ends[kept] = Some(end);
                kept += 1;
            }
        }
        next.ends[kept..].fill(None);
        next.last_time = t;
        let count = next.ends.iter().flatten().count();
        if count >= 6 && !mine {
            self.state = next;
            return Ok(Inspection::Suppressed(Suppressed::SourceVoices));
        }
        if count >= 16 {
            return Err(Error::EventSlotsFull);
        }
        let pan = if mine {
            0.0
        } else {
            source_pan(dx, dy, d, 30.0, listener.right, 0.85)
        };
        if !pan.is_finite() {
            return Err(Error::Invalid);
        }
        Ok(Inspection::Ready(Pending {
            owner: self,
            next,
            mix: m,
            loud,
            top: 12000.0 - d.min(150.0) * 60.0,
            pan,
            time: t,
        }))
    }
}
impl Pending<'_> {
    pub fn recipe(
        &self,
        durations: &[Option<f64>; 13],
        random: impl FnMut() -> f64,
    ) -> Result<recipe::Recipe, Error> {
        recipe::build(self.mix, self.loud, self.top, self.time, durations, random)
    }
    /// Future transport reserves capacity before recipe RNG, publishes its complete
    /// numeric payload, then commits. Dropping Pending rolls back native failures.
    pub fn commit(mut self, end: f64) -> Result<(), Error> {
        if !end.is_finite() || end < self.time {
            return Err(Error::Invalid);
        }
        let slot = self
            .next
            .ends
            .iter()
            .position(Option::is_none)
            .ok_or(Error::EventSlotsFull)?;
        self.next.ends[slot] = Some(end);
        self.owner.state = self.next;
        Ok(())
    }
}
