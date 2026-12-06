//! Same Native Source SirenVoices, RotorVoices and Sound.shot graphs.
//! Complete actor inputs are borrowed; Source nearest 3/2 is an audio rule,
//! never an actor or picture cut. Noise is shared with the existing engine.
use super::{wave,CONTEXT_SAMPLE_RATE};
use crate::traffic_audio::mixer;
use anyhow::{Result,ensure};
use sop_app::sound::{Gate,EarRight};
use std::sync::Arc;
#[allow(dead_code,reason="Shared Native graph; the browser consumes its typed control/DSP APIs")]
#[path="../../../sop-native/src/audio/siren.rs"] mod siren;
#[allow(dead_code,reason="Shared Native graph; the browser consumes its typed control/DSP APIs")]
#[path="../../../sop-native/src/audio/rotor.rs"] mod rotor;
#[allow(dead_code,reason="Shared Native graph; the browser consumes its typed control/DSP APIs")]
#[path="../../../sop-native/src/audio/gun.rs"] mod gun;
use super::horns::oneshot;
pub(crate) struct Voices{
    siren:siren::Control,siren_dsp:siren::Dsp,rotor:rotor::Control,rotor_dsp:rotor::dsp::Dsp,
    gun:gun::Control,gun_dsp:gun::Dsp,sources:Vec<siren::Input>,last_siren:Option<siren::Submit>,last_rotor:Option<rotor::Submit>,calls:u64,unrendered:u32,shots:u64,
}
impl Voices{
    pub fn retained_bytes_bound()->usize{siren::Control::retained_bytes_bound()+rotor::Control::retained_bytes_bound()+gun::allocation_bytes()+1024*std::mem::size_of::<siren::Input>()+4096*8}
    pub fn retained_bytes(&self)->usize{self.siren.retained_bytes()+self.rotor.retained_bytes()+gun::allocation_bytes()+self.sources.capacity()*std::mem::size_of::<siren::Input>()}
    pub fn new(noise:Arc<[f32]>,random:impl FnMut()->f64)->Result<Self>{
        let(siren,siren_dsp)=siren::Control::new(random).map_err(|e|anyhow::anyhow!("Source siren graph: {e:?}"))?;
        let(rotor,rotor_dsp)=rotor::Control::new(noise.clone()).map_err(|e|anyhow::anyhow!("Source rotor graph: {e:?}"))?;
        let(gun,gun_dsp)=gun::Control::new(noise)?;
        let mut sources=Vec::new();sources.try_reserve_exact(1024)?;
        let out=Self{siren,siren_dsp,rotor,rotor_dsp,gun,gun_dsp,sources,last_siren:None,last_rotor:None,calls:0,unrendered:0,shots:0};
        ensure!(out.retained_bytes()<=Self::retained_bytes_bound(),"actual Source Police audio retained invoice");Ok(out)
    }
    pub fn set_state(&self,gate:Gate){self.siren.set_state(gate);self.rotor.set_state(gate);self.gun.set_state(gate);}
    pub fn begin_epoch(&mut self,epoch:u64){self.siren.begin_epoch(epoch);self.rotor.begin_epoch(epoch);self.gun.begin_epoch(epoch);self.unrendered=0;}
    #[allow(clippy::too_many_arguments,reason="Actual complete actor snapshot, occupied listener, audio clock and independent cosmetic cursor")]
    pub fn update(&mut self,police:&crate::native_police::State,game:&sop_core::play::Game,owned:Option<sop_core::city_identity::CityActorId>,z:f64,right:Option<EarRight>,frame:u64,random:impl FnMut()->f64)->Result<()>{
        if self.unrendered>=16{return Ok(());}
        self.sources.clear();
        for c in police.cars().iter().filter(|c|!c.calm&&!c.wrecked){let v=&c.vehicle;ensure!(self.sources.len()<1024,"complete Source siren car union");self.sources.push(siren::Input{key:v.id().encoded(),kind:siren::Kind::Police,x:v.car.x,y:v.car.y,vx:v.car.vx,vy:v.car.vy});}
        if game.driving&&sop_core::traffic::CityVehicle::supported_police_body(&game.car)&&game.car.beacon==Some(sop_core::driving::Beacon::Siren)&&let Some(id)=owned{ensure!(self.sources.len()<1024&&!self.sources.iter().any(|q|q.key==id.encoded()),"same Source siren primary/controlled union");let c=&game.car;self.sources.push(siren::Input{key:id.encoded(),kind:siren::Kind::Police,x:c.x,y:c.y,vx:c.vx,vy:c.vy});}
        let at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
        self.last_siren=Some(self.siren.submit(siren::Frame{sources:&self.sources,listener:siren::Listener{x:at[0],y:at[1],car_velocity:game.driving.then_some([game.car.vx,game.car.vy]),right,aloft:0.}},frame,random));
        let mut near:[Option<(f64,rotor::Input)>;2]=[None,None];
        if let Some(air)=police.air(){for e in air.entries(){let p=e.aircraft.snapshot();let d=(p.point[0]-at[0]).hypot(p.point[1]-at[1]).hypot(p.z-z);let v=rotor::Input{key:(u128::from(e.key.epoch)<<32)|u128::from(e.key.serial),x:p.point[0],y:p.point[1],z:p.z,vx:p.velocity[0],vy:p.velocity[1],spin:1.,mine:false};if near[0].is_none_or(|(old,_)|d<old){near[1]=near[0];near[0]=Some((d,v));}else if near[1].is_none_or(|(old,_)|d<old){near[1]=Some((d,v));}}}
        let count=near.iter().flatten().count();let zero=rotor::Input{key:0,x:0.,y:0.,z:0.,vx:0.,vy:0.,spin:0.,mine:false};let inputs=near.map(|v|v.map_or(zero,|(_,v)|v));
        if self.unrendered<4{self.last_rotor=Some(self.rotor.submit(rotor::Frame{listener:rotor::Listener{x:at[0],y:at[1],z,occupied_car_velocity:game.driving.then_some([game.car.vx,game.car.vy]),right},sources:&inputs[..count]},||frame));}
        self.calls+=1;self.unrendered+=1;Ok(())
    }
    pub fn shot(&mut self,from:[f64;3],at:[f64;2],right:Option<EarRight>,random:&mut impl FnMut()->f64){let dx=from[0]-at[0];let dy=from[1]-at[1];if self.gun.submit(dx.hypot(dy),dx,dy,right,random){self.shots+=1;}}
    pub fn sample(&mut self)->([f32;2],[[f32;2];2],[f32;2]){(self.siren_dsp.frame(),self.rotor_dsp.frame(),self.gun_dsp.frame())}
    pub fn rendered(&mut self){self.unrendered=0;}
    pub fn status(&self)->serde_json::Value{let r:rotor::Stats=self.rotor.stats();serde_json::json!({"calls":self.calls,"rotor_queue_full":r.queue_full,"rotor_invalid":r.invalid,"shots":self.shots,"dropped_shots":self.gun.dropped(),"siren":self.last_siren.map(|s|format!("{s:?}")),"rotor":self.last_rotor.map(|s|format!("{s:?}")),"retained_bytes":self.retained_bytes(),"bound_bytes":Self::retained_bytes_bound()})}
}
