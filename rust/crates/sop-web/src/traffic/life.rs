//! Same Source loose maintenance at the genuine CityLife boundary. All body
//! movement and current contacts remain with the existing Scene/Motion owners.
use super::*;
use anyhow::Context;
use crate::native_motion::Key;
use sop_app::road_motion::loose_life::Observation;
use crate::native_player_vehicle::SourceOriginalRetirement;
#[allow(clippy::too_many_arguments,reason="Actual shared Source receipt, existing body owner and sole Scene")]
pub(super) fn run(life:&shared::CityLife,traffic:&mut shared::NativeTraffic,motion:&mut crate::native_motion::NativeMotion,bridge:&mut crate::native_motion_bridge::NativeMotionBridge,player:&crate::native_player_vehicle::NativePlayerVehicle,game:&sop_core::play::Game,scene:&mut sop_physics::Scene,epoch:u64,camera:sop_core::Camera,radius:f64)->Result<Option<SourceOriginalRetirement>>{
    if !motion.source_loose_life_ready(life.sequence()).map_err(|e|anyhow::anyhow!("Source loose life receipt: {e:?}"))?{return Ok(None);}
    let physical=scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("actual loose Scene receipt: {e:?}"))?;
    ensure!(physical.0==epoch,"actual loose Scene epoch");
    let at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
    let offscreen=|x:f64,y:f64|(x-camera.eye[0]).hypot(y+camera.eye[2])>radius;
    let mut count=0;
    for i in (0..motion.loose().len()).rev(){
        let v=motion.loose()[i].vehicle();let mut standing=motion.source_loose_standing(v.id()).map_err(|e|anyhow::anyhow!("actual loose counter: {e:?}"))?;
        if standing.round(Observation::car(&v.car,false,at,false,offscreen(v.car.x,v.car.y))).is_some(){
            // This browser runtime has no station/rental owner. Such a source
            // remains an explicit dependency rather than losing its real book.
            ensure!(!v.is_source_shared_bike(),"actual browser shared-rental retirement owner required");
            traffic.source_loose_retirement_ready(v)?;
            bridge.source_loose_picture_retirement_ready(motion,v.id(),traffic.police_ids()).context("actual Source loose picture preflight")?;
            count+=1;
        }
    }
    traffic.source_loose_retirement_room(count)?;
    let mut original_standing=motion.source_original_standing();
    let original=if let Some((car,_))=player.body(game,Key::Foreground){
        if original_standing.round(Observation::car(car,false,at,game.driving&&player.controlled_key()==Key::Foreground,offscreen(car.x,car.y))).is_some(){
            match player.prepare_source_original_retirement(epoch,game){Ok(p)=>Some(p),Err(crate::native_player_vehicle::Error::InvalidGame)=>None,Err(e)=>anyhow::bail!("actual Source Original support: {e:?}")}
        }else{None}
    }else{None};
    for i in (0..motion.loose().len()).rev(){
        let v=motion.loose()[i].vehicle();let id=v.id();let mut standing=motion.source_loose_standing(id).map_err(|e|anyhow::anyhow!("actual loose counter: {e:?}"))?;
        let remove=standing.round(Observation::car(&v.car,false,at,false,offscreen(v.car.x,v.car.y))).is_some();
        motion.set_source_loose_standing(id,standing).map_err(|e|anyhow::anyhow!("actual loose counter publication: {e:?}"))?;
        if remove{
            ensure!(scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("actual loose Scene: {e:?}"))?==physical,"stale physical Source removal");
            traffic.mark_source_loose_retired(motion.vehicle(id).expect("same checked loose owner"))?;
            scene.retire_r2_car(epoch,Some(id)).map_err(|e|anyhow::anyhow!("actual loose body retirement: {e:?}"))?;
            bridge.retire_source_loose_picture(motion,id,traffic.police_ids()).context("actual Source loose picture retirement")?;
            drop(motion.retire_mission_loose(id).map_err(|e|anyhow::anyhow!("Source actual loose splice: {e:?}"))?);
        }
    }
    motion.set_source_original_standing(original_standing);
    motion.source_loose_life_complete(life.sequence()).map_err(|e|anyhow::anyhow!("Source loose life completion: {e:?}"))?;
    Ok(original)
}
