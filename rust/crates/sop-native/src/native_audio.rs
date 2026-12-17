//! Application-owned event/lifetime boundary. No sample or movement inference.
use crate::audio;
#[path = "native_audio/radio_warm.rs"]
pub(crate) mod radio_warm;
use sop_app::sound::{
    Contact, DoorSpatial, EarRight, EventStamp, FootfallInput, Listener, WalkingGait,
};
use sop_core::{Camera, play::Game};
use std::collections::VecDeque;
const HISTORY: usize = 64;

/// Source main.ts samples continuous voices on the render clock. A paused
/// frame still observes changes at dt=0. A partially solved street has no
/// new listener or vehicle sample at all. Photo keeps its entry clock.
pub(super) fn frame_dt(dt: f64, paused: bool, photo_entry: Option<bool>, retained: bool) -> Option<f64> {
    if retained {
        None
    } else if photo_entry.unwrap_or(paused) {
        Some(0.)
    } else {
        Some(dt.min(0.05))
    }
}

#[cfg(test)]
#[test]
fn continuous_audio_only_sees_whole_street_pictures() {
    assert_eq!(frame_dt(1. / 60., true, None, false), Some(0.));
    assert_eq!(frame_dt(1. / 60., false, None, false), Some(1. / 60.));
    assert_eq!(frame_dt(0.25, true, Some(false), false), Some(0.05));
    assert_eq!(frame_dt(0.05, true, Some(true), false), Some(0.));
    for paused in [true, false] {
        assert_eq!(frame_dt(0.05, paused, None, true), None);
    }
}

// Source px/py and Sound.right. Camera rotation controls stereo only in
// street views. The listener remains at the actor even with a chase camera.
pub fn listener(game: &Game, camera: Option<Camera>, key: u64, aircraft: Option<[f64;2]>) -> audio::PassingListener {
    let (x, y) = if let Some([x,y]) = aircraft {
        (x,y)
    } else if game.driving {
        (game.car.x, game.car.y)
    } else {
        (game.walker.x, game.walker.y)
    };
    let right = (game.view != sop_core::play::View::Overhead)
        .then_some(camera)
        .flatten()
        .and_then(|camera| {
            let forward = glam::DVec3::from(camera.target) - glam::DVec3::from(camera.eye);
            let right = forward
                .cross(glam::DVec3::from(camera.up))
                .try_normalize()?;
            Some(EarRight {
                x: right.x,
                z: right.z,
            })
        });
    audio::PassingListener {
        x,
        y,
        occupied: (game.driving && aircraft.is_none()).then_some(audio::PassingOccupied {
            key,
            vx: game.car.vx,
            vy: game.car.vy,
        }),
        right,
    }
}

#[cfg(feature="rapier-physics")]
fn sweep_sound(material:crate::native_physics::foot_bin::Material)->audio::CrashKind{
    use crate::native_physics::foot_bin::Material;
    match material{
        Material::Furniture(family)=>furniture_sound(family),
        Material::Post=>audio::CrashKind::Post,
        Material::Board=>audio::CrashKind::Timber,
    }
}
#[cfg(feature="rapier-physics")]
pub fn sweep_metal(material:crate::native_physics::foot_bin::Material)->bool{
    !matches!(sweep_sound(material),audio::CrashKind::Timber|audio::CrashKind::Bottles)
}
#[derive(Clone, Copy)]
struct DoorRecord {
    stamp: EventStamp,
    spatial: DoorSpatial,
    result: Option<audio::Submit>,
}
#[derive(Clone, Copy)]
struct FootRecord {
    stamp: EventStamp,
    input: FootfallInput,
    error: Option<sop_world::sound_surface::Error>,
    result: Option<audio::Submit>,
}
#[cfg(feature="rapier-physics")]
fn furniture_sound(family:Option<sop_world::models::furniture_solids::Family>) -> audio::CrashKind {
    use sop_world::models::furniture_solids::Family::*;
    use audio::CrashKind;
    match family {
        None => CrashKind::Bin,
        Some(Bench) => CrashKind::Timber,
        Some(Planter) => CrashKind::Wall,
        Some(BikeStand|Bollard) => CrashKind::Post,
        Some(ParkingMachine) => CrashKind::Rail,
        Some(Glass|ClearGlass)=>CrashKind::Bottles,
        Some(PostBox|Cabinet|Paper|Plastic|Cartons|Metal) => CrashKind::Container,
        Some(PosterCase) => CrashKind::Panel,
    }
}

#[derive(Clone, Copy)]
struct CrashRecord {
    stamp: EventStamp,
    input: audio::CrashInput,
    listener: audio::CrashListener,
    result: Option<audio::CrashSubmission>,
}
struct BoardRecord {key:audio::crash::BoardKey,sequence:u64,speed:f64,mass:f64,point:[f64;3],result:Option<audio::CrashSubmission>}
pub struct Events {
    epoch: u32,
    sequence: u64,
    total: u64,
    recent: VecDeque<DoorRecord>,
    crashes: VecDeque<CrashRecord>,
    crash_total: u64,
    boards:VecDeque<BoardRecord>,
    board_total:u64,
    #[cfg(feature="rapier-physics")]
    prop_sequence: Option<u64>,
    #[cfg(feature="rapier-physics")]
    loose_step: Option<crate::native_physics::prop_impacts::Batch>,
    pub foreground: Option<audio::ForegroundSubmission>,
    /// Source surfaceT latch, shared with the browser host.
    tyre: sop_world::sound_surface::TyreLatch,
    gait: WalkingGait,
    gait_active: bool,
    third: bool,
    contacts: u64,
    foot_calls: u64,
    feet: VecDeque<FootRecord>,
    passage: sop_world::sound_surface::PassageCache,
    shelter: Option<f64>,
    shelter_error: Option<sop_world::sound_surface::Error>,
    horn_held: bool,
    horn_calls: u64,
    horn_last: Option<audio::HornSubmission>,
    weather_calls: u64,
    weather_last: Option<audio::WeatherSubmission>,
    weather_error: Option<&'static str>,
}
impl Default for Events {
    fn default() -> Self {
        Self {
            epoch: 1,
            sequence: 0,
            total: 0,
            recent: VecDeque::with_capacity(HISTORY),
            crashes: VecDeque::with_capacity(HISTORY),
            crash_total: 0,
            boards:VecDeque::with_capacity(16),board_total:0,
            #[cfg(feature="rapier-physics")]
            prop_sequence: None,
            #[cfg(feature="rapier-physics")]
            loose_step: None,
            foreground: None,
            tyre: Default::default(),
            gait: WalkingGait::default(),
            gait_active: false,
            third:false,
            contacts: 0,
            foot_calls: 0,
            feet: VecDeque::with_capacity(HISTORY),
            passage: Default::default(),
            shelter: Some(0.),
            shelter_error: None,
            horn_held: false,
            horn_calls: 0,
            horn_last: None,
            weather_calls: 0,
            weather_last: None,
            weather_error: None,
        }
    }
}
impl Events {
    pub fn shelter(&self) -> Option<f64> {
        self.shelter
    }
    pub fn epoch(&self) -> u64 {
        u64::from(self.epoch)
    }
    /// Fixed foreground slot2, with a genuine host car-lifetime generation.
    pub fn car_key(&self) -> u64 {
        (self.epoch() << 32) | 2
    }
    pub fn reset(&mut self, epoch: u32, sound: Option<&mut audio::Sound>) {
        self.epoch = epoch;
        self.sequence = 0;
        self.recent.clear();
        self.crashes.clear();
        self.boards.clear();self.board_total=0;
        #[cfg(feature="rapier-physics")]
        {self.prop_sequence=None;self.loose_step=None;}
        self.foreground = None;
        self.tyre = Default::default();
        self.gait.reset();
        self.gait_active = false;
        self.feet.clear();
        self.passage.reset();
        self.shelter = Some(0.);
        self.shelter_error = None;
        self.horn_held = false;
        self.horn_last = None;
        self.weather_last = None;
        self.weather_error = None;
        if let Some(sound) = sound {
            sound.begin_epoch(self.epoch());
        }
    }
    pub fn begin_foot_view(&mut self, game: &Game, walking_view: bool, arrested: bool) {
        self.third=game.view==sop_core::play::View::Third;
        self.before_walk(walking_view && !arrested && !game.boarding.active() && game.walker.down <= 0.);
    }
    fn before_walk(&mut self, active: bool) {
        if !active && self.gait_active {
            self.gait.reset();
        }
        self.gait_active = active;
    }
    /// Current owned Weather plus the qualified passage/roof shelter result.
    /// An unavailable shelter is not a dry/open replacement frame.
    pub fn weather(
        &mut self,
        conditions: sop_core::weather::Conditions,
        sound: Option<&mut audio::Sound>,
    ) {
        let frame = match weather_frame(conditions, self.shelter) {
            Ok(frame) => frame,
            Err(error) => {
                self.weather_error = Some(error);
                self.weather_last = None;
                return;
            }
        };
        self.weather_error = None;
        self.weather_last = sound.map(|s| {
            self.weather_calls = self
                .weather_calls
                .checked_add(1)
                .expect("weather audio call count exhausted");
            s.weather(frame)
        });
    }
    pub fn gait_active(&self) -> bool {
        self.gait_active
    }
    pub fn horn_held(&self) -> bool {
        self.horn_held
    }
    pub fn horn(&mut self, on: bool, game: &Game, sound: Option<&mut audio::Sound>) {
        use sop_core::{driving::VehicleKind, two_wheel::Kind};
        // Source hornKind follows canonical spec.heavy, including owned service
        // and lorry bodies; it is independent of whether the sound device exists.
        let kind = if game.driving {
            match game.car.kind() {
                VehicleKind::TwoWheel(Kind::Bike) => audio::HornKind::Bike,
                VehicleKind::TwoWheel(Kind::Moto) => audio::HornKind::Moto,
                VehicleKind::FourWheel(class) => audio::honk::four_wheel(class),
            }
        } else {
            audio::HornKind::Car
        };
        self.horn_held = on && game.driving;
        self.horn_calls = self
            .horn_calls
            .checked_add(1)
            .expect("horn input count exhausted");
        self.horn_last = sound.map(|s| s.horn(self.horn_held, kind));
    }
    pub fn gait_motion(&self) -> [f64; 2] {
        [self.gait.rise(), self.gait.sway()]
    }
    pub fn walk_contact(&mut self, dt: f64, metres: f64, airborne: bool) -> Option<Contact> {
        if !self.gait_active {
            return None;
        }
        let contact = self.gait.advance(dt, metres, airborne);
        if contact.is_some() {
            self.contacts = self
                .contacts
                .checked_add(1)
                .expect("gait contact count exhausted");
        }
        contact
    }
    pub fn refresh_shelter(
        &mut self,
        sample: Option<sop_world::sound_surface::PassageSample>,
        passage: impl FnMut(f64, f64) -> Result<bool, sop_world::sound_surface::Error>,
        roof: impl FnMut(f64, f64) -> Result<f64, sop_world::sound_surface::Error>,
    ) {
        if let Some(sample) = sample {
            match self.passage.sample(sample, passage, roof) {
                Ok(value) => {
                    self.shelter = Some(value);
                    self.shelter_error = None;
                }
                Err(error) => {
                    self.shelter = None;
                    self.shelter_error = Some(error);
                }
            }
        } else {
            self.shelter = Some(0.);
            self.shelter_error = None;
        }
    }
    pub fn footfall(
        &mut self,
        kind: Contact,
        footing: Result<sop_world::sound_surface::Footing, sop_world::sound_surface::Error>,
        sound: Option<&mut audio::Sound>,
    ) {
        use sop_app::sound::Footing;
        use sop_world::sound_surface::Footing as WorldFooting;
        let input = FootfallInput {
            kind,
            strength: self.gait.strength,
            footing: footing.ok().map(|f| match f {
                WorldFooting::Hard => Footing::Hard,
                WorldFooting::Grass => Footing::Grass,
                WorldFooting::Gravel => Footing::Gravel,
                WorldFooting::Snow => Footing::Snow,
            }),
            shelter: self.shelter,
            third:self.third,
            reflections_ready: sound
                .as_ref()
                .is_some_and(|s| s.footfall_reflections_ready()),
        };
        self.sequence = self
            .sequence
            .checked_add(1)
            .expect("native audio event sequence exhausted");
        self.foot_calls = self
            .foot_calls
            .checked_add(1)
            .expect("footfall count exhausted");
        let stamp = EventStamp {
            epoch: self.epoch(),
            sequence: self.sequence,
        };
        let result = sound.map(|s| s.footfall(stamp, input));
        if self.feet.len() == HISTORY {
            self.feet.pop_front();
        }
        self.feet.push_back(FootRecord {
            stamp,
            input,
            error: footing.err(),
            result,
        });
    }
    /// Source render-clock material latch: refresh only when occupied and the
    /// timer is strictly negative. Retired receipts invalidate readiness without
    /// inventing a replacement or advancing the source refresh deadline.
    pub fn material(
        &mut self,
        driving: bool,
        dt: f64,
        revision: Option<u64>,
        query: impl FnOnce() -> Result<
            sop_world::sound_surface::TyreSurface,
            sop_world::sound_surface::Error,
        >,
    ) {
        self.tyre.material(driving, dt, revision, query);
    }
    pub fn surface(&self) -> Option<audio::Surface> {
        use sop_world::sound_surface::TyreSurface;
        Some(match self.tyre.surface()? {
            TyreSurface::Asphalt => audio::Surface::Asphalt,
            TyreSurface::Setts => audio::Surface::Setts,
            TyreSurface::Pavers => audio::Surface::Pavers,
            TyreSurface::Pavement => audio::Surface::Pavement,
        })
    }
    #[cfg(test)]
    fn doors(&mut self, count: u8, game: &Game, camera: Option<Camera>, sound: Option<&mut audio::Sound>) {
        self.doors_at(count, [game.car.x, game.car.y], listener(game, camera, self.car_key(), None), sound);
    }
    pub fn doors_at(
        &mut self,
        count: u8,
        source: [f64; 2],
        ear: audio::PassingListener,
        mut sound: Option<&mut audio::Sound>,
    ) {
        let spatial = DoorSpatial::from_positions(Listener {
            east: ear.x, north: ear.y, right: ear.right,
        }, source);
        // swing_doors returns a COUNT, not a bitmask or manufactured door IDs.
        for _ in 0..count {
            self.sequence = self
                .sequence
                .checked_add(1)
                .expect("native audio event sequence exhausted");
            self.total = self
                .total
                .checked_add(1)
                .expect("native audio count exhausted");
            let stamp = EventStamp {
                epoch: self.epoch(),
                sequence: self.sequence,
            };
            let result = sound.as_deref_mut().map(|s| s.door_shut(stamp, spatial));
            if self.recent.len() == HISTORY {
                self.recent.pop_front();
            }
            self.recent.push_back(DoorRecord {
                stamp,
                spatial,
                result,
            });
        }
    }
    /// Drain the actual successful occupied native step immediately, before
    /// ownership/health/throw transitions. This consumes copied real events,
    /// never reads Game.last_impact or manufactures a missing ground producer.
    #[allow(
        dead_code,
        reason = "Main installs this actual native notification consumer separately"
    )]
    pub fn crashes(
        &mut self,
        impacts: sop_core::play::native_car::Impacts,
        car_key: u64,
        listener: audio::PassingListener,
        mut sound: Option<&mut audio::Sound>,
    ) -> Result<(), &'static str> {
        if car_key == 0 {
            return Err("native impact body key is absent");
        }
        let listener = audio::CrashListener {
            x: listener.x,
            y: listener.y,
            occupied: listener.occupied.map(|c| c.key),
            right: listener.right,
        };
        for impact in impacts.iter() {
            use sop_core::driving::motion::ImpactKind;
            let kind = match impact.kind {
                ImpactKind::Car => audio::CrashKind::Car,
                ImpactKind::Wall => audio::CrashKind::Wall,
                ImpactKind::Post => audio::CrashKind::Post,
                ImpactKind::Fence => audio::CrashKind::Fence,
                ImpactKind::Hedge => audio::CrashKind::Hedge,
                ImpactKind::Rail => audio::CrashKind::Rail,
            };
            let input = audio::CrashInput {
                a: car_key,
                b: None,
                speed: impact.speed,
                kind,
                x: impact.x,
                y: impact.y,
                mass: impact.mass,
            };
            self.sequence = self
                .sequence
                .checked_add(1)
                .expect("native audio event sequence exhausted");
            self.crash_total = self
                .crash_total
                .checked_add(1)
                .expect("native crash count exhausted");
            let stamp = EventStamp {
                epoch: self.epoch(),
                sequence: self.sequence,
            };
            let result = sound.as_deref_mut().map(|s| s.crash(input, listener));
            if self.crashes.len() == HISTORY {
                self.crashes.pop_front();
            }
            self.crashes.push_back(CrashRecord {
                stamp,
                input,
                listener,
                result,
            });
        }
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn bin_kick(&mut self,k:&crate::native_physics::foot_bin::Kick,listener:audio::PassingListener,sound:Option<&mut audio::Sound>){
        let kind=if k.container{audio::CrashKind::Container}else{audio::CrashKind::Bin};
        self.foot_crash(kind,k.speed,k.point,listener,sound);
    }
    #[cfg(feature="rapier-physics")]
    pub fn foot_sweep(&mut self,k:crate::native_physics::foot_bin::Strike,listener:audio::PassingListener,sound:Option<&mut audio::Sound>){
        let kind=sweep_sound(k.material);
        self.foot_crash(kind,k.speed,k.point,listener,sound);
    }
    #[cfg(feature="rapier-physics")]
    fn foot_crash(&mut self,kind:audio::CrashKind,speed:f64,point:[f64;2],listener:audio::PassingListener,sound:Option<&mut audio::Sound>){
        if !audio::crash::source_emits(speed,true){return;}
        // crash(walker, null, ...): standing and loose pieces share the walker key.
        let input=audio::CrashInput{a:(self.epoch()<<32)|1,b:None,kind,
            speed,x:point[0],y:point[1],mass:crate::native_physics::foot_bin::PERSON};
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:None,right:listener.right};
        self.sequence=self.sequence.checked_add(1).expect("native audio event sequence exhausted");
        self.crash_total=self.crash_total.checked_add(1).expect("native crash count exhausted");
        let stamp=EventStamp{epoch:self.epoch(),sequence:self.sequence};
        let result=sound.map(|s|s.crash(input,ears));
        if self.crashes.len()==HISTORY{self.crashes.pop_front();}
        self.crashes.push_back(CrashRecord{stamp,input,listener:ears,result});
    }
    #[cfg(feature="rapier-physics")]
    pub fn loose_cue(&mut self,cue:crate::native_physics::loose_effects::Cue,listener:audio::PassingListener,sound:Option<&mut audio::Sound>){
        let hit=cue.hit;
        if !audio::crash::source_emits(hit.speed,true){return;}
        use crate::native_physics::loose_effects::Target;
        let peer = match cue.target {
            Target::Rail => None,
            Target::Piece(key) => Some(key),
            Target::Car(id) => Some(id.map_or_else(||self.car_key(), |v| v.encoded())),
        };
        let input=audio::CrashInput{a:cue.origin,b:peer,kind:sweep_sound(hit.material),
            speed:hit.speed,x:hit.point[0],y:hit.point[1],mass:cue.mass};
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};
        self.sequence+=1;
        self.crash_total+=1;
        let stamp=EventStamp{epoch:self.epoch(),sequence:self.sequence};
        let result=sound.map(|s|s.loose_crash(input,self.epoch,cue.target,ears));
        if self.crashes.len()==HISTORY{self.crashes.pop_front();}
        self.crashes.push_back(CrashRecord{stamp,input,listener:ears,result});
    }
    #[cfg(feature="rapier-physics")]
    pub fn r2_prop_preflight(&self,epoch:u64)->Result<(),&'static str>{
        if self.loose_step.is_some() { return Err("unconsumed R2 loose effects"); }
        if epoch!=self.epoch()||self.sequence.checked_add(2+crate::native_physics::prop_impacts::CAPACITY as u64+crate::native_physics::npc_prop_impacts::AUDIO_CAPACITY as u64+3*crate::native_physics::NATIVE_R2_PROP_CAPACITY as u64).is_none()||self.crash_total.checked_add(2+crate::native_physics::prop_impacts::CAPACITY as u64+crate::native_physics::npc_prop_impacts::AUDIO_CAPACITY as u64+3*crate::native_physics::NATIVE_R2_PROP_CAPACITY as u64).is_none(){return Err("R2 prop audio owner/capacity");}Ok(())
    }
    /// Actual dynamic owner's landing -> its furniture -> wall, then the other
    /// parked body's furniture. Legacy hosted City intrinsic order is unchanged.
    #[cfg(feature="rapier-physics")]
    #[allow(dead_code, reason="Existing standalone receivers retain the player/owned-only entry point")]
    pub fn crashes_with_r2_props(&mut self,impacts:sop_core::play::native_car::Impacts,occupied_key:u64,batch:crate::native_physics::prop_impacts::Batch,listener:audio::PassingListener,sound:Option<&mut audio::Sound>)->Result<(),&'static str>{
        self.crashes_with_r2_props_and_npcs(impacts,occupied_key,batch,None,listener,sound)
    }
    #[cfg(feature="rapier-physics")]
    pub fn crashes_with_r2_props_and_npcs(&mut self,impacts:sop_core::play::native_car::Impacts,occupied_key:u64,batch:crate::native_physics::prop_impacts::Batch,npcs:Option<crate::native_physics::npc_prop_impacts::Batch>,listener:audio::PassingListener,sound:Option<&mut audio::Sound>)->Result<(),&'static str>{
        self.dispatch_impacts(impacts,occupied_key,batch,npcs,listener,sound,&mut |_,_,_,_|{})
    }
    #[cfg(feature="rapier-physics")]
    #[allow(clippy::too_many_arguments,reason="one validated ordered batch for both Source listeners")]
    pub fn dispatch_impacts(&mut self,impacts:sop_core::play::native_car::Impacts,occupied_key:u64,batch:crate::native_physics::prop_impacts::Batch,npcs:Option<crate::native_physics::npc_prop_impacts::Batch>,listener:audio::PassingListener,mut sound:Option<&mut audio::Sound>,emit:&mut dyn FnMut(ImpactSource,[f64;2],f64,bool))->Result<(),&'static str>{
        let stamp=(batch.epoch(),batch.sequence());
        self.stage_impacts(impacts,occupied_key,batch,npcs,listener,sound.as_deref_mut(),emit)?;
        self.finish_landings(stamp,listener,sound,emit)
    }
    #[cfg(feature="rapier-physics")]
    #[allow(clippy::too_many_arguments,reason="one validated ordered batch for both Source listeners")]
    pub fn stage_impacts(&mut self,impacts:sop_core::play::native_car::Impacts,occupied_key:u64,batch:crate::native_physics::prop_impacts::Batch,npcs:Option<crate::native_physics::npc_prop_impacts::Batch>,listener:audio::PassingListener,mut sound:Option<&mut audio::Sound>,emit:&mut dyn FnMut(ImpactSource,[f64;2],f64,bool))->Result<(),&'static str>{
        self.r2_prop_preflight(batch.epoch())?;
        if self.prop_sequence.is_some_and(|s|batch.sequence()<=s){return Err("stale R2 prop audio step");}
        if npcs.as_ref().is_some_and(|n|n.epoch()!=batch.epoch()||n.sequence()!=batch.sequence()||n.events().any(|e|e.contact.body.is_none())){return Err("foreign R2 NPC prop batch");}
        let send = |emit:&mut dyn FnMut(ImpactSource,[f64;2],f64,bool), source, r:&sop_core::driving::motion::Impact| {
            emit(source,[r.x,r.y],r.speed,r.kind!=sop_core::driving::motion::ImpactKind::Hedge);
        };
        let original_key=self.car_key();
        let occupied_dynamic=occupied_key==original_key||batch.owned_id().is_some_and(|id|id.encoded()==occupied_key);
        let landing=|r:&&sop_core::driving::motion::Impact|occupied_dynamic&&r.kind==sop_core::driving::motion::ImpactKind::Car;
        for r in impacts.iter().filter(landing){send(emit,ImpactSource::Occupied,r);self.crashes(sop_core::play::native_car::Impacts::from_records([Some(*r),None]).map_err(|_|"R2 landing event")?,occupied_key,listener,sound.as_deref_mut())?;}
        if !occupied_dynamic{for r in impacts.iter(){send(emit,ImpactSource::Occupied,r);}self.crashes(impacts,occupied_key,listener,sound.as_deref_mut())?;}
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};
        for phase in 0..2 {
        if phase==1&&occupied_dynamic{for r in impacts.iter().filter(|r|!landing(r)){send(emit,ImpactSource::Occupied,r);self.crashes(sop_core::play::native_car::Impacts::from_records([Some(*r),None]).map_err(|_|"R2 wall event")?,occupied_key,listener,sound.as_deref_mut())?;}}
        for r in batch.records().filter(|r|!r.rule.landing()&&(r.body.map_or(original_key,|id|id.encoded())==occupied_key)==(phase==0)){
            let Some(n)=r.notice else{continue};
            let body_key=r.body.map_or(original_key,|id|id.encoded());
            emit(if n.by_prop{ImpactSource::Prop}else{ImpactSource::Body(r.body)},[r.point[0],-r.point[2]],n.speed,!matches!(furniture_sound(r.furniture),audio::CrashKind::Timber|audio::CrashKind::Bottles));
            if r.spill>0 {emit(ImpactSource::Spill(r.row,r.spill,r.furniture.is_some_and(|f| f.bottles())),[r.point[0],-r.point[2]],r.closing_speed,false);}
            let input=audio::CrashInput{a:if n.by_prop{batch.prop_key(r.row)}else{body_key},b:(!r.rule.landing()&&n.by_prop).then_some(body_key),kind:furniture_sound(r.furniture),speed:n.speed,x:r.point[0],y:-r.point[2],mass:n.mass};
            self.sequence+=1;self.crash_total+=1;
            let stamp=EventStamp{epoch:self.epoch(),sequence:self.sequence};
            let result=sound.as_deref_mut().map(|s|s.crash(input,ears));
            if self.crashes.len()==HISTORY{self.crashes.pop_front();}
            self.crashes.push_back(CrashRecord{stamp,input,listener:ears,result});
        }
        }
        if let Some(npcs)=npcs {
        // Same full-ID body, landing before prop notices and the selected wall.
        for event in npcs.intrinsic(){if let Some(r)=event.records[0]{send(emit,ImpactSource::Body(Some(event.body)),&r);}self.crashes(sop_core::play::native_car::Impacts::from_records([event.records[0],None]).map_err(|_|"R2 NPC landing event")?,event.body.encoded(),listener,sound.as_deref_mut())?;}
        for event in npcs.events(){
            let r=&event.contact;let Some(n)=r.notice else{continue};let body_key=r.body.unwrap().encoded();
            emit(if n.by_prop{ImpactSource::Prop}else{ImpactSource::Body(r.body)},[r.point[0],-r.point[2]],n.speed,!matches!(furniture_sound(r.furniture),audio::CrashKind::Timber|audio::CrashKind::Bottles));
            if r.spill>0 {emit(ImpactSource::Spill(r.row,r.spill,r.furniture.is_some_and(|f| f.bottles())),[r.point[0],-r.point[2]],r.closing_speed,false);}
            let input=audio::CrashInput{a:if n.by_prop{npcs.prop_key(r.row)}else{body_key},b:(!r.rule.landing()&&n.by_prop).then_some(body_key),kind:if r.rule.standing(){audio::CrashKind::Wall}else{furniture_sound(r.furniture)},speed:n.speed,x:r.point[0],y:-r.point[2],mass:n.mass};
            self.sequence+=1;self.crash_total+=1;let stamp=EventStamp{epoch:self.epoch(),sequence:self.sequence};
            let result=sound.as_deref_mut().map(|s|s.crash(input,ears));if self.crashes.len()==HISTORY{self.crashes.pop_front();}self.crashes.push_back(CrashRecord{stamp,input,listener:ears,result});
        }
        for event in npcs.intrinsic(){if let Some(r)=event.records[1]{send(emit,ImpactSource::Body(Some(event.body)),&r);}self.crashes(sop_core::play::native_car::Impacts::from_records([event.records[1],None]).map_err(|_|"R2 NPC wall event")?,event.body.encoded(),listener,sound.as_deref_mut())?;}
        }
        // Keep the paid, linear step receipt across any held city prefix.
        // No detached landing is audible before the walker and tram sweeps.
        self.prop_sequence=Some(batch.sequence());
        self.loose_step=Some(batch);
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn loose_pending(&self)->bool { self.loose_step.is_some() }
    #[cfg(feature="rapier-physics")]
    pub fn finish_landings(&mut self,stamp:(u64,u64),listener:audio::PassingListener,mut sound:Option<&mut audio::Sound>,
        emit:&mut dyn FnMut(ImpactSource,[f64;2],f64,bool))->Result<(),&'static str>{
        if self.loose_step.as_ref().map(|b|(b.epoch(),b.sequence()))!=Some(stamp) || stamp.0!=self.epoch() {
            return Err("stale R2 furniture landing step");
        }
        let batch=self.loose_step.take().unwrap();
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};
        // Source looseFurniture.step spills on a hard landing before the
        // crash listener, also when the sound is below CRASH_MIN.
        use crate::native_physics::prop_impacts::{Falling,Landing};
        for event in batch.landings() {
            let r = match event {
                Landing::Furniture(r) => r,
                Landing::Extra(hit) => {
                    let epoch=self.epoch;
                    let point=hit.point;
                    let speed=hit.speed;
                    let output=sound.as_deref_mut();
                    match &hit.source {
                        Falling::Board(board) => self.board_knock(stamp.1,board,speed,hit.mass,point,listener,output)?,
                        Falling::Lamp(lamp) => self.lamp_post_knock(audio::crash::LampKey{
                            epoch,recipe:lamp.key().recipe,
                        },speed,point,listener,output)?,
                        Falling::Wire(pole) => {
                            let k=pole.key();
                            self.wire_pole_knock(audio::crash::PoleKey{
                                epoch,tile:[k.ticket.tile.0,k.ticket.tile.1],ordinal:k.ordinal,digest:k.source_digest,
                            },speed,point,listener,output)?;
                        }
                        Falling::Sign(post) => {
                            if post.fixed() {return Err("fixed gantry cannot fall");}
                            let k=post.key();
                            self.sign_post_knock(audio::crash::SignInput{
                                key:audio::crash::SignKey{epoch,tile:[k.ticket.tile.0,k.ticket.tile.1],
                                    mesh:post.mesh(),part:post.part(),digest:k.source},
                                speed,mass:hit.mass,x:point[0],y:-point[2],
                            },listener,output)?;
                        }
                    }
                    emit(ImpactSource::Prop,[point[0],-point[2]],speed,!matches!(&hit.source,Falling::Board(_)));
                    continue;
                }
            };
            let at=r.effect_at;
            if r.spill>0 {emit(ImpactSource::Spill(r.row,r.spill,r.furniture.is_some_and(|f| f.bottles())),at,r.closing_speed,false);}
            if let Some(n)=r.notice {
                emit(ImpactSource::Prop,at,n.speed,!matches!(furniture_sound(r.furniture),audio::CrashKind::Timber|audio::CrashKind::Bottles));
                let input=audio::CrashInput{a:batch.prop_key(r.row),b:None,kind:furniture_sound(r.furniture),
                    speed:n.speed,x:at[0],y:at[1],mass:n.mass};
                self.sequence+=1;self.crash_total+=1;
                let stamp=EventStamp{epoch:self.epoch(),sequence:self.sequence};
                let result=sound.as_deref_mut().map(|s|s.crash(input,ears));
                if self.crashes.len()==HISTORY{self.crashes.pop_front();}
                self.crashes.push_back(CrashRecord{stamp,input,listener:ears,result});
            }
        }
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn lamp_post_knock(&mut self,key:audio::crash::LampKey,speed:f64,point:[f64;3],listener:audio::PassingListener,sound:Option<&mut audio::Sound>)->Result<(),&'static str>{
        if u64::from(key.epoch)!=self.epoch()||key.recipe==[0;32]||!speed.is_finite()||speed<0.||!point.into_iter().all(f64::is_finite){return Err("actual Source lamp audio owner");}
        if !audio::crash::source_emits(speed,true){return Ok(());}
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};
        if let Some(sound)=sound{let _=sound.lamp_crash(audio::crash::LampInput{key,speed,x:point[0],y:-point[2]},ears);}Ok(())
    }
    #[allow(clippy::too_many_arguments,reason="Actual sealed Source board invocation, listener and same audio owner")]
    #[cfg(feature="rapier-physics")]
    pub fn wire_pole_knock(&mut self,key:audio::crash::PoleKey,speed:f64,point:[f64;3],listener:audio::PassingListener,sound:Option<&mut audio::Sound>)->Result<(),&'static str>{
        if u64::from(key.epoch)!=self.epoch()||!speed.is_finite()||speed<0.||!point.into_iter().all(f64::is_finite){return Err("actual Source post audio owner");}
        if !audio::crash::source_emits(speed,true){return Ok(());}
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};
        if let Some(sound)=sound{let _=sound.pole_crash(audio::crash::PoleInput{key,speed,x:point[0],y:-point[2]},ears);}Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn sign_post_knock(&mut self,input:audio::crash::SignInput,listener:audio::PassingListener,sound:Option<&mut audio::Sound>)->Result<(),&'static str>{if u64::from(input.key.epoch)!=self.epoch()||(input.key.mesh>2 && !(input.key.mesh==3 && input.mass==80.))||input.key.digest==[0;32]||!input.speed.is_finite()||input.speed<0.||!input.mass.is_finite()||input.mass<=0.{return Err("actual Source sign audio owner");}
        if !audio::crash::source_emits(input.speed,true){return Ok(());}let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};if let Some(sound)=sound{let _=sound.sign_crash(input,ears);}Ok(())}
    #[cfg(feature="rapier-physics")]
    pub fn tree_knock(
        &mut self,
        key: audio::crash::TreeKey,
        speed: f64,
        flat: bool,
        point: [f64; 3],
        listener: audio::PassingListener,
        sound: Option<&mut audio::Sound>,
    ) -> Result<(), &'static str> {
        if !audio::crash::source_emits(speed, true) {
            return Ok(());
        }
        let ears = audio::CrashListener {
            x: listener.x,
            y: listener.y,
            occupied: listener.occupied.map(|c| c.key),
            right: listener.right,
        };
        if let Some(sound) = sound {
            let _ = sound.tree_crash(
                audio::crash::TreeInput {
                    key,
                    speed,
                    flat,
                    x: point[0],
                    y: -point[2],
                },
                ears,
            );
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments,reason="Actual sealed Source board invocation, listener and same audio owner")]
    pub fn board_knock(&mut self,sequence:u64,board:&sop_world::building_close::Board,speed:f64,mass:f64,point:[f64;3],listener:audio::PassingListener,sound:Option<&mut audio::Sound>)->Result<(),&'static str>{
        if !audio::crash::source_emits(speed,true){return Ok(());}
        let source=board.key();let key=audio::crash::BoardKey{epoch:self.epoch,tile:[source.ticket.tile.0,source.ticket.tile.1],wall:source.wall,bay:board.ordinal(),digest:source.digest};
        let input=audio::crash::BoardInput{key,speed,mass,x:point[0],y:-point[2]};
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};
        let result=sound.map(|s|s.board_crash(input,ears));
        if self.boards.len()==16{self.boards.pop_front();}self.board_total=self.board_total.saturating_add(1);
        self.boards.push_back(BoardRecord{key,sequence,speed,mass,point,result});Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub fn shelter_shatter(&mut self,key:audio::crash::ShelterKey,speed:f64,point:[f64;3],listener:audio::PassingListener,sound:Option<&mut audio::Sound>)->Result<Option<audio::CrashSubmission>,&'static str>{
        if u64::from(key.epoch)!=self.epoch()||!speed.is_finite()||speed<6.||!point.into_iter().all(f64::is_finite){return Err("actual Source shelter audio owner");}
        let ears=audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right};
        Ok(sound.map(|s|s.shelter_crash(audio::crash::ShelterInput{key,speed,x:point[0],y:-point[2]},ears)))
    }
    pub fn status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        let mut value = self.base_status(sound);
        #[cfg(feature="rapier-physics")]
        {value["r2_props"]=serde_json::json!({"last_scene_sequence":self.prop_sequence,"scope":"same_keyed_scene_sealed_step_landing_props_wall"});}
        value["crashes"] = serde_json::json!({"scope":"actual_native_occupied_step_notifications","observed":self.crash_total,"capacity":HISTORY,"recent":self.crashes.iter().map(|r|serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,"a":r.input.a,"b":r.input.b,"kind":r.input.kind,"speed":r.input.speed,"point":[r.input.x,r.input.y],"mass":r.input.mass,"listener":{"point":[r.listener.x,r.listener.y],"occupied":r.listener.occupied,"right":r.listener.right.map(|v|[v.x,v.z])},"delivery":r.result.map_or_else(||"no_device".to_owned(),|v|format!("{v:?}"))})).collect::<Vec<_>>()});
        value["boards"]=serde_json::json!({"observed":self.board_total,"capacity":16,"recent":self.boards.iter().map(|r|serde_json::json!({"source":r.key,"sequence":r.sequence,"speed":r.speed,"mass":r.mass,"point":r.point,"delivery":r.result.map(|v|format!("{v:?}"))})).collect::<Vec<_>>()});
        value["horn"] = serde_json::json!({"held":self.horn_held,"calls":self.horn_calls,"last":self.horn_last.map(|v|format!("{v:?}")),"stats":sound.map(|s|{let v=s.horn_stats();serde_json::json!({"queue_full":v.queue_full,"bell_full":v.bell_full,"retired":v.retired})})});
        value["weather"] = serde_json::json!({"calls":self.weather_calls,"last":self.weather_last.map(|v|format!("{v:?}")),"input_error":self.weather_error,"stats":sound.map(|s|{let v=s.weather_stats();serde_json::json!({"queue_full":v.queue_full,"thunder_full":v.thunder_full,"invalid":v.invalid,"retired":v.retired})})});
        value["mix"]=sound.map(|s|{let m=s.mix_stats();serde_json::json!({"queue_full":m.queue_full,"stale":m.stale,"duplicate":m.duplicate,"ducked":m.ducked,"duck_guard":m.duck_guard})}).into();
        value["feet"] = serde_json::json!({"active":self.gait_active,"contacts":self.contacts,"calls":self.foot_calls,"phase":self.gait.phase,"strength":self.gait.strength,"landing":self.gait.landing,"shelter":self.shelter,"shelter_error":self.shelter_error.map(|e|format!("{e:?}")),"recent":self.feet.iter().map(|r|serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,"kind":match r.input.kind{Contact::Step=>"step",Contact::Land=>"land"},"strength":r.input.strength,"footing":r.input.footing,"world_error":r.error.map(|e|format!("{e:?}")),"shelter":r.input.shelter,"delivery":r.result.map_or_else(||"no_device".to_owned(),|s|format!("{s:?}"))})).collect::<Vec<_>>()});
        value
    }
    fn base_status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        let q = audio::Sound::foreground_qualification();
        let stats=sound.map(|s|{let e=s.event_stats();let f=s.foreground_stats();serde_json::json!({"oneshot":{"queue_full":e.queue_full,"voice_full":e.voice_full,"stale":e.stale,"duplicate":e.duplicate,"unready":e.unready,"lifecycle_drop":e.lifecycle_drop},"foreground":{"queue_full":f.queue_full,"voice_full":f.voice_full,"invalid":f.invalid,"unsupported":f.unsupported}})});
        let material = serde_json::json!({"surface":self.tyre.last().and_then(Result::ok),"error":self.tyre.last().and_then(Result::err).map(|e|format!("{e:?}")),"refresh_in":self.tyre.refresh_in(),"revision":self.tyre.revision()});
        serde_json::json!({"device":sound.is_some(),"epoch":self.epoch,"car_key":self.car_key(),"door_events":self.total,"material":material,"samples":sound.map(|s|s.events.ready()),"foreground_submission":self.foreground.map(|s|format!("{s:?}")),"qualification":{"petrol_direct_bus":q.petrol_direct_bus,"tyre_squeal_capability":q.tyre_squeal,"other_engines":q.other_engines,"anc":q.anc,"duck":q.duck,"global_compressor":q.global_compressor},"stats":stats,"recent":self.recent.iter().map(|r|{
            let recipe=if let Some(audio::Submit::Queued(p))=r.result{Some(serde_json::json!({"offset":p.offset,"duration":p.duration,"rate":p.rate,"gain":p.gain,"pan":p.pan,"lowpass":p.lowpass,"q_db":p.q_db}))}else{None};
            serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,"distance":r.spatial.distance,"east":r.spatial.east,"north":r.spatial.north,"right":r.spatial.right.map(|r|[r.x,r.z]),"delivery":r.result.map_or_else(||"no_device".to_owned(),|s|format!("{s:?}")),"recipe":recipe})
        }).collect::<Vec<_>>()})
    }
}

fn weather_frame(
    conditions: sop_core::weather::Conditions,
    shelter: Option<f64>,
) -> Result<audio::WeatherFrame, &'static str> {
    // Shared with the browser host (audio/weather.rs), behaviour unchanged.
    audio::WeatherFrame::from_conditions(conditions, shelter)
}

pub fn foreground(
    game: &Game,
    input: sop_core::driving::Controls,
    key: u64,
    dt: f64,
) -> audio::ForegroundFrame {
    // One mapping shared with the browser host (audio/foreground.rs).
    audio::ForegroundFrame::from_game(game, input.throttle, key, dt)
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(feature="rapier-physics")]
    fn source_furniture_impact_materials() {
        use crate::audio::CrashKind::*;
        let sounds=sop_world::models::furniture_solids::ALL.map(|f|super::furniture_sound(Some(f)));
        assert_eq!(sounds,[Timber,Wall,Post,Rail,Post,Container,Container,Panel,Container,Container,Container,Container,Bottles,Bottles]);
        assert_eq!(super::furniture_sound(None),Bin);
    }
    use super::*;
    #[cfg(feature="rapier-physics")]
    #[test]
    fn foot_bin_uses_walker_identity_and_source_hearing_gate() {
        let mut events=Events::default();
        let listener=crash_listener(events.car_key(),&Game::default());
        let mut k=crate::native_physics::foot_bin::Kick{container:false,row:905,point:[1.,-2.],speed:1.19,centre:[1.,-2.],velocity:[3.,0.],spill:0};
        events.bin_kick(&k,listener,None);
        assert!(events.crashes.is_empty());
        for row in [905,906] {
            k.row=row;
            k.speed=1.2;
            events.bin_kick(&k,listener,None);
        }
        assert_eq!(events.crashes.len(),2);
        for c in &events.crashes {
            assert_eq!(c.input.a,(events.epoch()<<32)|1);
            assert!(c.input.b.is_none() && c.listener.occupied.is_none());
            assert_eq!((c.input.kind,c.input.mass,c.input.speed),(audio::CrashKind::Bin,80.,1.2));
        }
    }
    fn wall_batch(
        kind: Option<sop_core::two_wheel::Kind>,
    ) -> (Game, sop_core::play::native_car::Impacts) {
        struct Wall;
        impl sop_core::play::Ground for Wall {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, x: f64, _: f64) -> bool {
                x > 6.
            }
        }
        let mut game = Game::default();
        game.car = kind.map_or_else(
            || sop_core::driving::Car::new(5.5, 0., 0.),
            |k| sop_core::driving::Car::from_two_wheel(k, 5.5, 0., 0.).unwrap(),
        );
        game.driving = true;
        game.car.vx = 8.;
        game.tick(&Wall, Default::default(), 1. / 60.);
        let batch = game.take_native_impacts();
        assert_eq!(batch.iter().count(), 1);
        (game, batch)
    }
    fn crash_listener(key: u64, game: &Game) -> audio::PassingListener {
        audio::PassingListener {
            x: game.car.x,
            y: game.car.y,
            occupied: Some(audio::PassingOccupied {
                key,
                vx: game.car.vx,
                vy: game.car.vy,
            }),
            right: Some(EarRight { x: 1., z: 0. }),
        }
    }
    #[cfg(feature="rapier-physics")]
    #[test]
    fn r2_npc_intrinsic_receiver_keeps_full_id_landing_wall_order_and_single_drain(){
        use crate::native_physics::{npc_prop_impacts::intrinsic_audio_fixture,prop_impacts::audio_fixture};
        let ids=sop_core::city_identity::CityIds::new(&sop_core::network::GraphBudget::new(Default::default()),1).unwrap();let lease=ids.allocate().unwrap();
        let mut events=Events::default();let game=Game::default();let original=events.car_key();
        events.crashes_with_r2_props_and_npcs(Default::default(),original,audio_fixture(1,1,false),Some(intrinsic_audio_fixture(1,1,lease.id())),crash_listener(original,&game),None).unwrap();
        let intrinsic:Vec<_>=events.crashes.iter().filter(|e|e.input.a==lease.id().encoded()).map(|e|(e.input.kind,e.input.mass)).collect();
        assert_eq!(intrinsic,[(audio::CrashKind::Car,1450.),(audio::CrashKind::Wall,1450.)]);
        let before=events.crash_total;
        assert!(events.crashes_with_r2_props_and_npcs(Default::default(),original,audio_fixture(1,1,false),Some(intrinsic_audio_fixture(1,1,lease.id())),crash_listener(original,&game),None).is_err());
        assert_eq!(events.crash_total,before);
    }
    #[cfg(feature="rapier-physics")]
    #[test]
    fn bench_ground_timber_has_real_prop_key_and_no_invented_car_target(){
        let mut events=Events::default();let game=Game::default();let car=events.car_key();
        let listener=crash_listener(car,&game);
        events.stage_impacts(Default::default(),car,crate::native_physics::prop_impacts::bench_landing_audio_fixture(1,1),None,listener,None,&mut |_,_,_,_|panic!("early landing")).unwrap();
        assert!(events.crashes.is_empty() && events.loose_pending());
        assert!(events.r2_prop_preflight(1).is_err());
        assert!(events.finish_landings((1,2),listener,None,&mut |_,_,_,_|unreachable!()).is_err());
        let mut visuals=0;
        events.finish_landings((1,1),listener,None,&mut |_,_,_,_|visuals+=1).unwrap();
        assert_eq!(visuals,1);
        assert!(events.finish_landings((1,1),listener,None,&mut |_,_,_,_|unreachable!()).is_err());
        let r=events.crashes.back().unwrap();assert_eq!(r.input.kind,audio::CrashKind::Timber);assert_eq!(r.input.a,(1u64<<32)|0x8000_0000|899);assert_eq!(r.input.b,None);assert_eq!(r.input.mass,90.);
    }
    #[cfg(feature="rapier-physics")]
    #[test]
    fn r2_prop_receiver_binds_original_orders_notices_and_refuses_stale_epoch_or_replay(){
        use sop_core::{driving::motion::{Impact,ImpactKind},play::native_car::Impacts,city_identity::CityIds,network::{GraphBudget,GraphLimits}};
        use crate::native_physics::prop_impacts::audio_fixture;
        let intrinsic=||Impacts::from_records([Some(Impact{kind:ImpactKind::Car,speed:3.,x:1.,y:2.,mass:1100.}),Some(Impact{kind:ImpactKind::Wall,speed:4.,x:2.,y:3.,mass:1100.})]).unwrap();
        let game=Game::default();let mut events=Events::default();let original=events.car_key();
        let mut visuals=Vec::new();
        events.dispatch_impacts(intrinsic(),original,audio_fixture(1,1,false),None,crash_listener(original,&game),None,
            &mut |_,p,s,metal|visuals.push((p,s,metal))).unwrap();
        assert_eq!(visuals,events.crashes.iter().map(|r|([r.input.x,r.input.y],r.input.speed,true)).collect::<Vec<_>>());
        assert!(events.dispatch_impacts(intrinsic(),original,audio_fixture(1,1,false),None,crash_listener(original,&game),None,
            &mut |_,_,_,_|panic!("replay must consume no gameplay draws")).is_err());
        let kinds:Vec<_>=events.crashes.iter().map(|r|r.input.kind).collect();
        assert_eq!(kinds,[audio::CrashKind::Car,audio::CrashKind::Bin,audio::CrashKind::Wall]);
        assert_eq!(events.crashes[1].input.a,original);assert_eq!(events.crashes[1].input.b,None);
        let count=events.crash_total;
        assert!(events.crashes_with_r2_props(intrinsic(),original,audio_fixture(1,1,false),crash_listener(original,&game),None).is_err());
        assert!(events.crashes_with_r2_props(intrinsic(),original,audio_fixture(2,2,false),crash_listener(original,&game),None).is_err());
        assert_eq!(events.crash_total,count);
        let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),1).unwrap();let city=ids.allocate().unwrap();
        events.crashes_with_r2_props(intrinsic(),city.id().encoded(),audio_fixture(1,2,true),crash_listener(city.id().encoded(),&game),None).unwrap();
        let prop=events.crashes.back().unwrap();
        assert_eq!(prop.input.kind,audio::CrashKind::Bin);
        assert_eq!(prop.input.a,(1u64<<32)|0x8000_0000|905);
        assert_ne!(prop.input.a,city.id().encoded());assert_ne!(prop.input.a,original);
        assert_eq!(prop.input.b,Some(original));assert_eq!(prop.input.mass,25.);
        assert_eq!(prop.listener.occupied,Some(city.id().encoded()));
        let owned=crate::native_physics::prop_impacts::owned_audio_fixture(1,3,city.id());
        events.crashes_with_r2_props(intrinsic(),city.id().encoded(),owned,crash_listener(city.id().encoded(),&game),None).unwrap();
        let tail:Vec<_>=events.crashes.iter().rev().take(3).rev().map(|r|(r.input.kind,r.input.a)).collect();
        assert_eq!(tail,[(audio::CrashKind::Car,city.id().encoded()),(audio::CrashKind::Bin,city.id().encoded()),(audio::CrashKind::Wall,city.id().encoded())]);
        assert_eq!(events.crashes[events.crashes.len()-2].input.mass,2200.);
        let npc=crate::native_physics::npc_prop_impacts::audio_fixture(1,4,city.id());
        let count=events.crash_total;
        assert!(events.crashes_with_r2_props_and_npcs(Default::default(),original,audio_fixture(1,4,false),Some(crate::native_physics::npc_prop_impacts::audio_fixture(2,4,city.id())),crash_listener(original,&game),None).is_err());
        assert_eq!(events.crash_total,count);
        events.crashes_with_r2_props_and_npcs(Default::default(),original,audio_fixture(1,4,false),Some(npc),crash_listener(original,&game),None).unwrap();
        let last=events.crashes.back().unwrap();assert_eq!(last.input.a,city.id().encoded());assert_eq!(last.input.kind,audio::CrashKind::Bin);assert_eq!(last.input.mass,90.);assert_eq!(events.crash_total,count+2);
        assert!(events.crashes_with_r2_props_and_npcs(Default::default(),original,audio_fixture(1,4,false),Some(crate::native_physics::npc_prop_impacts::audio_fixture(1,4,city.id())),crash_listener(original,&game),None).is_err());
        events.reset(2,None);let old=events.crash_total;
        assert!(events.crashes_with_r2_props(Default::default(),original,audio_fixture(1,3,true),crash_listener(original,&game),None).is_err());
        assert_eq!(events.crash_total,old);assert!(events.crashes.is_empty());
    }
    #[test]
    fn actual_wall_batch_keeps_owned_cycle_identity_after_exit_and_has_bounded_history() {
        use sop_core::{
            city_identity::CityIds,
            network::{GraphBudget, GraphLimits},
        };
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let key = lease.id().encoded();
        let mut events = Events::default();
        events.doors(1, &Game::default(), None, None);
        assert_ne!(key, events.car_key());
        for (i, kind) in [
            None,
            Some(sop_core::two_wheel::Kind::Bike),
            Some(sop_core::two_wheel::Kind::Moto),
        ]
        .into_iter()
        .cycle()
        .take(70)
        .enumerate()
        {
            let (mut game, batch) = wall_batch(kind);
            let original = *batch.iter().next().unwrap();
            let listener = crash_listener(key, &game);
            // Body ownership may change after capture; the consumer never reads
            // the replacement Hatch or aliases this genuine city lease to slot2.
            game.car = sop_core::driving::Car::new(100., 100., 1.);
            game.driving = false;
            events.crashes(batch, key, listener, None).unwrap();
            events
                .crashes(game.take_native_impacts(), key, listener, None)
                .unwrap();
            let record = events.crashes.back().unwrap();
            assert_eq!(record.stamp.sequence, i as u64 + 2);
            assert_eq!(record.input.a, key);
            assert_eq!(record.input.b, None);
            assert_eq!(record.input.kind, audio::CrashKind::Wall);
            assert_eq!(
                [
                    record.input.x,
                    record.input.y,
                    record.input.speed,
                    record.input.mass
                ],
                [original.x, original.y, original.speed, original.mass]
            );
            assert_eq!(record.listener.occupied, Some(key));
            assert_eq!(
                [record.listener.x, record.listener.y],
                [listener.x, listener.y]
            );
            assert!(record.result.is_none());
        }
        assert!(ids.is_live(lease.id()));
        assert_eq!(events.crashes.len(), HISTORY);
        assert_eq!(events.crash_total, 70);
        let status = events.status(None);
        assert_eq!(status["crashes"]["observed"], 70);
        assert_eq!(status["crashes"]["recent"][63]["delivery"], "no_device");
        let (_, batch) = wall_batch(None);
        assert!(
            events
                .crashes(batch, 0, crash_listener(key, &Game::default()), None)
                .is_err()
        );
        assert_eq!(events.sequence, 71);
        assert_eq!(events.crash_total, 70);
        events.reset(2, None);
        assert!(events.crashes.is_empty());
        assert_eq!(events.sequence, 0);
        assert_eq!(events.crash_total, 70);
    }
    #[test]
    fn actual_wall_batch_queues_existing_offline_crash_backend_with_occupied_key() {
        let (game, batch) = wall_batch(Some(sop_core::two_wheel::Kind::Moto));
        let key = 17;
        let listener = crash_listener(key, &game);
        let (mut sound, _voice) = audio::traffic_test_support::context();
        sound.sync_source_state(
            sop_app::sound::Gate {
                running: true,
                on: true,
                playing: false,
            },
            false,
        );
        let mut events = Events::default();
        events
            .crashes(batch, key, listener, Some(&mut sound))
            .unwrap();
        assert!(
            matches!(
                events.crashes[0].result,
                Some(audio::CrashSubmission::Queued { .. })
            ),
            "{:?}",
            events.crashes[0].result
        );
        assert_eq!(events.crashes[0].input.a, key);
        assert_eq!(events.crashes[0].listener.occupied, Some(key));
        assert!(
            events.status(Some(&sound))["crashes"]["recent"][0]["delivery"]
                .as_str()
                .unwrap()
                .starts_with("Queued")
        );
    }

    #[test]
    fn weather_uses_owned_conditions_and_never_fabricates_unavailable_shelter_or_strikes() {
        let mut events = Events::default();
        let clear = sop_core::weather::Conditions::default();
        events.weather(clear, None);
        assert!(events.weather_error.is_none());
        assert_eq!(events.weather_calls, 0); // No device is not a queued callback.
        events.shelter = None;
        events.weather(clear, None);
        assert_eq!(
            events.weather_error,
            Some("source shelter inputs are unavailable")
        );
        assert!(events.weather_last.is_none());
        let real = sop_core::weather::Conditions {
            rain: 0.72,
            snow: 0.13,
            strikes: 19,
            ..Default::default()
        };
        let frame = weather_frame(real, Some(0.42)).unwrap();
        assert_eq!(
            (frame.rain, frame.snow, frame.shelter, frame.strikes),
            (0.72, 0.13, 0.42, Some(19.))
        );
        assert!(
            weather_frame(
                sop_core::weather::Conditions {
                    strikes: 1u64 << 53,
                    ..real
                },
                Some(0.)
            )
            .is_err()
        );
        events.reset(2, None);
        assert!(events.weather_error.is_none());
        assert!(weather_frame(clear, events.shelter).is_ok());
    }
    #[test]
    fn contact_delivery_uses_previous_shelter_and_shared_ordered_event_stamps() {
        use sop_world::sound_surface::{Error, Footing, Missing, PassageSample};
        let mut events = Events::default();
        let game = Game::default();
        events.doors(1, &game, None, None);
        events.before_walk(true);
        let mut contacts = 0;
        for _ in 0..20 {
            if let Some(kind) = events.walk_contact(0.05, 0.3, false) {
                events.footfall(kind, Ok(Footing::Hard), None);
                contacts += 1;
            }
        }
        assert!(contacts > 0);
        assert_eq!(events.foot_calls, contacts);
        assert_eq!(events.feet[0].stamp.sequence, 2);
        assert_eq!(events.feet[0].input.shelter, Some(0.));
        events.refresh_shelter(
            Some(PassageSample {
                x: 0.,
                y: 0.,
                mesh_y: 0.,
                joined: 1,
            }),
            |_, _| Ok(true),
            |_, _| Err(Error::Missing(Missing::RoofCoverage)),
        );
        events.footfall(Contact::Land, Ok(Footing::Hard), None);
        assert_eq!(events.feet.back().unwrap().input.shelter, None);
        events.refresh_shelter(
            None,
            |_, _| panic!("outside FPV must not query passages"),
            |_, _| panic!("outside FPV must not query roofs"),
        );
        for _ in 0..80 {
            events.footfall(
                Contact::Step,
                Err(Error::Missing(Missing::Preparation)),
                None,
            );
        }
        assert_eq!(events.feet.len(), HISTORY);
        assert_eq!(
            events.feet.back().unwrap().error,
            Some(Error::Missing(Missing::Preparation))
        );
        events.before_walk(false);
        assert!(!events.gait_active());
        assert_eq!(events.gait.phase, 0.);
        assert!(events.walk_contact(0.05, 1., false).is_none());
        let total = events.foot_calls;
        events.reset(2, None);
        assert!(events.feet.is_empty());
        assert_eq!(events.foot_calls, total);
        assert_eq!(events.shelter, Some(0.));
        events.footfall(Contact::Step, Ok(Footing::Grass), None);
        assert_eq!(
            events.feet[0].stamp,
            EventStamp {
                epoch: 2,
                sequence: 1
            }
        );
    }
    #[test]
    fn actual_source_material_clock_and_revision_readiness_are_separate() {
        use sop_world::sound_surface::{Error, Missing, TyreSurface};
        let data: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/nearby.json")).unwrap();
        let mut events = Events::default();
        for f in data["material_clock"].as_array().unwrap() {
            let mut queried = 0;
            events.material(
                f["occupied"].as_bool().unwrap(),
                f["dt"].as_f64().unwrap(),
                Some(1),
                || {
                    queried += 1;
                    Ok(TyreSurface::Setts)
                },
            );
            assert_eq!(queried, f["queried"].as_u64().unwrap());
            assert!((events.tyre.refresh_in() - f["timer"].as_f64().unwrap()).abs() < 1e-12);
            if queried > 0 {
                assert_eq!(events.surface(), Some(audio::Surface::Setts));
            }
        }
        // A receipt change invalidates the value immediately, but must not
        // trigger an early source material refresh or a fake asphalt fallback.
        events.material(true, 0.01, Some(1), || Ok(TyreSurface::Setts));
        let before = events.tyre.refresh_in();
        let mut queried = false;
        events.material(true, 0., Some(2), || {
            queried = true;
            Ok(TyreSurface::Setts)
        });
        assert!(!queried);
        assert_eq!(events.tyre.refresh_in(), before);
        assert_eq!(events.surface(), None);
        events.material(true, 0.05, Some(2), || {
            Err(Error::Missing(Missing::GraphCoverage))
        });
        assert_eq!(events.surface(), None);
        events.reset(2, None);
        assert_eq!(events.tyre.refresh_in(), 0.);
        assert_eq!(events.surface(), None);
    }
    #[test]
    fn loose_door_notification_uses_actual_source_not_replacement_game_car() {
        let mut game = Game::default();
        game.car.x = 100.;
        game.car.y = 100.;
        game.walker.x = 1.;
        game.walker.y = 2.;
        let mut events = Events::default();
        events.doors_at(2, [4., 6.], listener(&game, None, 2, None), None);
        assert_eq!(events.total, 2);
        assert_eq!(events.recent.len(), 2);
        for (i, e) in events.recent.iter().enumerate() {
            assert_eq!(e.spatial.distance, 5.);
            assert_eq!([e.spatial.east, e.spatial.north], [3., 4.]);
            assert_eq!(e.stamp.sequence, i as u64 + 1);
        }
        events.doors_at(0, [4., 6.], listener(&game, None, 2, None), None);
        assert_eq!(events.total, 2);
    }
    #[test]
    fn rides_and_arrest_clear_gait_before_walker_distance_or_landing() {
        let mut events = Events::default();
        let mut game = Game::default();
        for (eye, arrested, down) in [(false,false,0.), (true,true,0.), (true,false,1.)] {
            game.walker.down = 0.;
            events.begin_foot_view(&game, true, false);
            events.walk_contact(0.05, 0.3, false);
            assert!(events.gait.strength > 0.);
            events.walk_contact(0.4, 0., true);
            game.walker.down = down;
            events.begin_foot_view(&game, eye, arrested);
            assert!(!events.gait_active());
            assert_eq!(events.walk_contact(0.05, 35., false), None);
            assert_eq!(events.gait.strength, 0.);
            game.walker.down = 0.;
            events.begin_foot_view(&game, true, false);
            assert_eq!(events.walk_contact(0.05, 0., false), None);
        }
    }

    #[test]
    fn overhead_and_free_camera_doors_use_world_pan_and_aircraft_position() {
        let mut game = Game::default();
        let camera = Camera {eye:[1.,2.,3.], target:[1.,2.,0.], up:[0.,1.,0.], fov:55., near:0.1};
        let mut events = Events::default();
        for (view, cam) in [(sop_core::play::View::Overhead, Some(camera)), (sop_core::play::View::Third,None)] {
            game.view = view;
            let ear = listener(&game, cam, 2, Some([17., 34.]));
            events.doors_at(1, [20.,38.], ear, None);
            let d = events.recent.back().unwrap().spatial;
            assert_eq!([d.east, d.north, d.distance], [3.,4.,5.]);
            assert_eq!(d.right, None);
        }
    }

    #[test]
    fn shut_count_is_not_a_mask_and_listener_is_actor_not_camera_eye() {
        let mut game = Game::default();
        game.walker.x = 1.;
        game.walker.y = 2.;
        game.car.x = 4.;
        game.car.y = 6.;
        let camera = Camera {
            eye: [10., 3., 20.],
            target: [10., 3., -20.],
            up: [0., 1., 0.],
            fov: 55.,
            near: 0.1,
        };
        let mut events = Events::default();
        events.doors(3, &game, Some(camera), None);
        assert_eq!(events.total, 3);
        assert_eq!(events.recent.len(), 3);
        for (i, r) in events.recent.iter().enumerate() {
            assert_eq!(r.stamp.sequence, i as u64 + 1);
            assert_eq!(r.spatial.distance, 5.);
            assert_eq!(r.spatial.east, 3.);
            assert_eq!(r.spatial.north, 4.);
            assert_eq!(r.spatial.right, Some(EarRight { x: 1., z: 0. }));
        }
        for _ in 0..40 {
            events.doors(4, &game, Some(camera), None);
        }
        assert_eq!(events.recent.len(), HISTORY);
        assert_eq!(events.recent.back().unwrap().stamp.sequence, 163);
        let old_key = events.car_key();
        events.reset(2, None);
        assert_ne!(events.car_key(), old_key);
        assert!(events.recent.is_empty());
        events.doors(1, &game, Some(camera), None);
        assert_eq!(
            events.recent[0].stamp,
            EventStamp {
                epoch: 2,
                sequence: 1
            }
        );
    }
    #[test]
    fn foreground_copies_actual_car_motion_and_does_not_invent_road_material() {
        let mut game = Game::default();
        game.driving = true;
        game.car.h = 0.;
        game.car.vx = 5.;
        game.car.vy = 3.;
        let f = foreground(
            &game,
            sop_core::driving::Controls {
                throttle: -0.7,
                ..Default::default()
            },
            42,
            1. / 60.,
        );
        let actor = f.actor.unwrap();
        assert_eq!(actor.key, 42);
        assert_eq!(actor.forward_speed, 5.);
        assert_eq!(actor.lateral_slip, 3.);
        assert_eq!(actor.vmax, game.car.vmax());
        assert_eq!(f.surface, None);
        assert_eq!(f.wet, None);
        assert_eq!(f.throttle, -0.7);
        game.driving = false;
        assert!(
            foreground(&game, Default::default(), 42, 0.)
                .actor
                .is_none()
        );
    }
}

#[cfg(feature="rapier-physics")]
#[derive(Clone,Copy)]
pub(crate) enum ImpactSource {
    Occupied,
    Body(Option<sop_core::city_identity::CityActorId>),
    Prop,
    Spill(u32,u8,bool),
}

/// One Source crash per knock, whether the contact came from a Rapier
/// receipt or the ordinary crowd pass. Keep the existing per-pair keys.
pub(super) fn person_crash(
    event: crate::native_person_contacts::Event,
    epoch:u32,
    hatch_key:u64,
    listener:audio::PassingListener,
    sound:Option<&mut audio::Sound>,
    count:&mut u64,
    last:&mut Option<audio::CrashSubmission>,
) {
    let crate::native_person_contacts::Event::PersonCrash{victim,car,point,speed,mass}=event else{return;};
    *count=count.saturating_add(1);
    let Some(sound)=sound else{return;};
    let a=match car {
        crate::native_motion::Key::Foreground=>hatch_key,
        crate::native_motion::Key::City(id)=>id.encoded(),
    };
    *last=Some(sound.crash(
        audio::CrashInput{a,b:Some(victim.map_or((u64::from(epoch)<<32)|1, |id| id.encoded())),speed,kind:audio::CrashKind::Person,x:point[0],y:point[1],mass},
        audio::CrashListener{x:listener.x,y:listener.y,occupied:listener.occupied.map(|c|c.key),right:listener.right},
    ));
}
