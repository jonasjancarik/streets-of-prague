//! Existing Source .5s population tail. No movement, actors or random draws.
use crate::{native_motion::{self,HostBodies,Key,NativeMotion},native_traffic::{CityLife,NativeTraffic},native_player_vehicle::SourceOriginalRetirement,native_parking_registry::Registry,native_shared_bikes::NativeSharedBikes,native_fire_sources::Sources,native_fires,native_mission_runtime::NativeMissionRuntime,native_physics_main};
use anyhow::{Context,Result,ensure};
use sop_world::MapIndex;
use std::{cell::RefCell,sync::Arc};
use native_motion::loose_life::{Observation,Standing,Removal};
use crate::native_traffic::OriginalRemoval;
pub fn service_references(police:Option<&crate::native_police::State>,medical:Option<&crate::native_medical::State>,fire:Option<&crate::native_fire::State>,refuse:Option<&crate::native_refuse::State>,key:sop_core::fire::Key)->bool{
    fire.is_some_and(|f|f.references(key))||match key{sop_core::fire::Key::Original=>false,sop_core::fire::Key::City(id)=>police.is_some_and(|p|p.references_source_car(id))||medical.is_some_and(|m|m.references_source_car(id))||refuse.is_some_and(|r|r.references(id))}
}
fn referenced(mission:Option<&NativeMissionRuntime>,key:Key)->bool{mission.is_some_and(|m|m.references_source_car(key))}
fn key(id:sop_core::city_identity::CityActorId)->sop_core::fire::Key{sop_core::fire::Key::City(id)}
#[test]
fn arrival_preflights_real_parked_lease_before_resetting_fire_and_traffic() {
    crate::native_traffic::pavement_cache_tests::parked_arrival(|native, graph, ids, id| {
            let mut motion=crate::native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
            let mut game=sop_core::play::Game::default();
            let mut player=crate::native_player_vehicle::NativePlayerVehicle::default();
            let mut base=player.bodies(&mut game);
            let mut fires=crate::native_fires::State::new(graph,1).unwrap();
            let v=native.vehicle(id).unwrap();
            let key=sop_core::fire::Key::City(id);
            let mut body=crate::native_fire_sources::Sources::checked_body(key,&v.car,&v.support).unwrap();
            body.state.damage=90.;
            fires.check(body).unwrap();
            assert!(fires.contains(key));
            let mut fire=crate::native_fire_main::State::default();
            fire.fires=Some(Box::new(fires));
            let mut medical=crate::native_medical_main::State::default();
            let mut refuse=crate::native_refuse_main::State::default();
            let mut release=|n:&mut NativeTraffic,f:&mut crate::native_fire_main::State|
                crate::native_loose_life::release_arrival(n,f,None,&mut medical,&mut refuse,None,&mut motion,&mut base);
            assert!(release(native,&mut fire).is_err());
            assert!(ids.is_live(id) && native.vehicle(id).is_some());
            assert!(fire.fires.as_ref().unwrap().contains(key));
            assert_eq!(native.poses()[0].id,id);
            fire.sources=Some(Box::new(crate::native_fire_sources::Sources::new(graph,1).unwrap()));
            assert_eq!(release(native,&mut fire).unwrap(),1);
            assert!(!fire.fires.as_ref().unwrap().contains(key));
            assert!(fire.sources.as_ref().unwrap().retired().is_empty());

    });
}

/// Source teleportTo: release traffic, reset the four services and clear
/// blazes/debris before the first destination scatter draw. The same callback
/// serves Metro and arrest. It is called once even across scatter holds.
#[allow(clippy::too_many_arguments)]
pub(crate) fn release_arrival(
    traffic: &mut NativeTraffic,
    fire: &mut crate::native_fire_main::State,
    mut police: Option<&mut crate::native_police::State>,
    medical: &mut crate::native_medical_main::State,
    refuse: &mut crate::native_refuse_main::State,
    mission: Option<&NativeMissionRuntime>,
    motion: &mut NativeMotion,
    base: &mut impl HostBodies,
) -> Result<usize> {
    ensure!(fire.credit.is_none() && fire.cannon_credit.is_none() && !fire.birth.pending()
        && fire.fires.as_deref().is_none_or(native_fires::State::arrival_ready)
        && fire.sources.as_deref().is_none_or(|s| s.pending_damage().next().is_none())
        && medical.credit.is_none() && refuse.credit.is_none()
        && refuse.navigation_scope.is_none() && refuse.driver.is_none()
        && refuse.owner.as_deref().is_none_or(|r| !r.pending()),
        "arrival during unfinished service prefix");
    if let Some(p) = police.as_deref() { p.preflight_arrival()?; }
    if let Some(f) = fire.owner.as_deref() { f.preflight_arrival()?; }
    if let Some(m) = medical.owner.as_deref() { m.preflight_arrival()?; }

    // Retain every real reference through the reset boundary. No table
    // growth, replacement leases or rerolls are allowed during publication.
    let mut count = 0;
    let cars = traffic.agents().iter().map(|a| a.vehicle())
        .chain(police.as_deref().into_iter().flat_map(|p| p.cars().iter().map(|c| &c.vehicle)))
        .chain(fire.owner.iter().flat_map(|f| f.rigs().iter().map(|r| &r.vehicle)))
        .chain(medical.owner.iter().flat_map(|m| m.rigs().iter().map(|r| &r.vehicle)));
    for v in cars {
        ensure!(v.has_road_peer_owner(traffic.police_ids()),"arrival foreign road owner");
        let k = key(v.id());
        if service_references(police.as_deref(), medical.owner.as_deref(), fire.owner.as_deref(), refuse.owner.as_deref(), k)
            || referenced(mission, Key::City(v.id())) || fire.fires.as_deref().is_some_and(|f| f.contains(k)) {
            fire.sources.as_deref().context("arrival retained Source storage absent")?.preflight_retire_actual(v.id())?;
            count += 1;
        }
    }
    if let Some(s) = fire.sources.as_deref() { s.preflight_retire_count(count)?; }
    let released = traffic.release_agents_with(|v| {
        let id = v.id();
        let held = service_references(police.as_deref(), medical.owner.as_deref(), fire.owner.as_deref(), refuse.owner.as_deref(), key(id))
            || referenced(mission, Key::City(id));
        if let Some(s) = fire.sources.as_deref_mut() {
            let driven = s.driven(key(id));
            s.retire_source(v, fire.fires.as_deref_mut(), held, driven)?;
        } else if let Some(f) = fire.fires.as_deref_mut() { f.forget_retired(key(id))?; }
        Ok(())
    })?;
    // The remaining service arrays cannot run a simulation step between
    // resets. Mission cars and live fire-map keys still need their leases.
    let mut retire = |v: sop_core::traffic::CityVehicle| {
        let id = v.id();
        if let Some(s) = fire.sources.as_deref_mut() {
            let driven = s.driven(key(id));
            s.retire_source(v, fire.fires.as_deref_mut(), referenced(mission, Key::City(id)), driven)?;
        } else if let Some(f) = fire.fires.as_deref_mut() { f.forget_retired(key(id))?; }
        Ok(())
    };
    if let Some(p) = police.as_deref_mut() { p.reset_for_arrival_with(&mut retire)?; }
    if let Some(f) = fire.owner.as_deref_mut() { f.reset_for_arrival(&mut retire)?; }
    if let Some(m) = medical.owner.as_deref_mut() { m.reset_for_arrival(retire)?; }
    if let (Some(r), Some(s)) = (refuse.owner.as_deref(), fire.sources.as_deref_mut()) {
        r.release_retained_flags(s.retired_mut());
    }
    let mut host = crate::native_police::Bodies::optional(base, police)?;
    if let Some(r) = refuse.owner.as_deref_mut() {
        r.reset_for_arrival(traffic, motion, &mut host)?;
    }
    refuse.waits = Default::default();
    if let Some(f) = fire.fires.as_deref_mut() { f.reset_for_arrival(); }
    if let Some(particles) = fire.particles.as_deref_mut() { particles.reset_debris(); }
    if let Some(s) = fire.sources.as_deref_mut() {
        s.invalidate_arrival();
        s.prune_source_retired(fire.fires.as_deref_mut(), |k| match k {
            sop_core::fire::Key::City(id) => referenced(mission, Key::City(id)),
            sop_core::fire::Key::Original => true,
        })?;
    }
    fire.waits = Default::default();
    medical.waits = Default::default();
    Ok(released)
}

fn decision(motion:&NativeMotion,registry:Option<&Registry>,i:usize,at:[f64;2],offscreen:&mut impl FnMut(f64,f64)->bool)->Result<(Standing,Option<native_motion::loose_life::Removal>,bool)>{
    let v=motion.loose()[i].vehicle();let linked=registry.is_some_and(|r|r.source_linked(v));
    let mut standing=if linked{registry.unwrap().source_standing(v.id())?}else{motion.source_loose_standing(v.id()).map_err(|e|anyhow::anyhow!("Source standing owner: {e:?}"))?};
    let removal=standing.round(Observation::car(&v.car,linked,at,false,offscreen(v.car.x,v.car.y)));
    Ok((standing,removal,linked))
}
/// Actual completed physical step, distinct from the Source life sequence.
/// The exact epoch/sequence remains current through this synchronous borrow.
pub fn retire_scene(physics:&RefCell<&mut native_physics_main::State>,physical:Option<(u64,u64)>,id:Option<sop_core::city_identity::CityActorId>)->Result<()>{
    #[cfg(feature="rapier-physics")]
    if let Some(stamp)=physical{let mut p=physics.borrow_mut();ensure!(p.r2_contacts_stamp()?==stamp,"Source retirement stale actual Scene step");p.retire_r2_car(stamp.0,id)?;}
    #[cfg(not(feature="rapier-physics"))]
    {let _=(physics,id);ensure!(physical.is_none(),"Source physical retirement requires actual R2");}
    Ok(())
}
#[allow(clippy::too_many_arguments,reason="One borrowed Source life/Scene/lease/reference transaction, with no second owner")]
pub fn run<B:HostBodies>(life:&CityLife,index:&Arc<MapIndex>,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,epoch:u32,physical:Option<(u64,u64)>,physics:&RefCell<&mut native_physics_main::State>,bodies:&B,traffic:&mut NativeTraffic,motion:&mut NativeMotion,bridge:&mut crate::native_motion_bridge::NativeMotionBridge,mut registry:Option<&mut Registry>,mut book:Option<&mut NativeSharedBikes>,mut sources:Option<&mut Sources>,mut fires:Option<&mut native_fires::State>,mission:Option<&NativeMissionRuntime>,mut reference:impl FnMut(sop_core::fire::Key)->bool,offscreen:&mut impl FnMut(f64,f64)->bool,prepare_original:&mut impl FnMut()->Result<SourceOriginalRetirement,crate::native_player_vehicle::Error>,dispatch:crate::native_tram_service::blockage::Check<'_>)->Result<Option<(SourceOriginalRetirement,OriginalRemoval)>>{
    if !motion.source_loose_life_ready(life.sequence()).map_err(|e|anyhow::anyhow!("Source loose life receipt: {e:?}"))?{return Ok(None);}
    ensure!(physical.is_none_or(|s|s.0==u64::from(epoch)),"Source loose physical epoch");
    #[cfg(feature="rapier-physics")]
    if let Some(stamp)=physical{ensure!(physics.borrow().r2_contacts_stamp()?==stamp,"Source loose preflight actual Scene step");}
    if let Some(r)=registry.as_deref(){ensure!(r.owns(index,epoch),"Source loose parking map/epoch");}
    let at=bodies.player_air().map(|(_,p)|p).unwrap_or_else(||{let g=bodies.game();if g.driving{[g.car.x,g.car.y]}else{[g.walker.x,g.walker.y]}});
    if let Some(s)=sources.as_deref_mut(){s.prune_source_retired(fires.as_deref_mut(),|k|reference(k)||referenced(mission,match k{sop_core::fire::Key::Original=>Key::Foreground,sop_core::fire::Key::City(id)=>Key::City(id)}))?;}
    if let Some(b)=book.as_deref_mut(){b.begin_loose_life(life,index).map_err(|e|anyhow::anyhow!("Source shared loose prelude: {e:?}"))?;}
    // Freeze a single target for both passes. A linked or referenced
    // actor stays under its existing owner, including a player vehicle.
    let planned = dispatch.plan(epoch, motion, |v| {
        let id = v.id();
        let k = key(id);
        registry.as_deref().is_some_and(|r| r.source_linked(v))
            || bodies.controlled_key() == Key::City(id)
            || reference(k) || referenced(mission, Key::City(id))
            || fires.as_ref().is_some_and(|f| f.contains(k))
    });
    let tow = planned.tow;
    let mut count=0;let mut retained=0;
    for i in (0..motion.loose().len()).rev(){
        let (_,remove,_)=decision(motion,registry.as_deref(),i,at,offscreen)?;
        if remove.is_none() && tow != Some(motion.loose()[i].vehicle().id()){continue;}
        let v=motion.loose()[i].vehicle();traffic.source_loose_retirement_ready(v)?;
        bridge.source_loose_picture_retirement_ready(motion,v.id(),traffic.police_ids()).with_context(||format!("Source loose picture preflight id={:?},epoch={epoch},life={}",v.id(),life.sequence()))?;
        motion.mission_retirement_ready(v.id()).map_err(|e|anyhow::anyhow!("Source loose retirement phase: {e:?}"))?;
        if v.is_source_shared_bike(){book.as_deref().context("actual shared removal owner absent")?.loose_far_ready(life,v).map_err(|e|anyhow::anyhow!("Source shared removal preflight: {e:?}"))?;}
        let k=key(v.id());if reference(k)||referenced(mission,Key::City(v.id()))||fires.as_ref().is_some_and(|f|f.contains(k)){sources.as_deref().context("Source referenced retirement storage absent")?.preflight_retire_actual(v.id())?;retained+=1;}
        count+=1;
    }
    let mut retained_parked=0;
    if let Some(r)=registry.as_deref(){count+=r.preflight_source_logical_life(at,offscreen,&mut|p|{if reference(key(p.id()))||referenced(mission,Key::City(p.id()))||fires.as_ref().is_some_and(|f|f.contains(key(p.id()))){retained_parked+=1;}Ok(traffic.source_parked_retirement_ready(p)?)})?;}
    let parked_memory=if retained_parked>0{sources.as_deref_mut().context("actual retained parked Source store")?.prepare_retired_parked_with_cache(traffic.police_ids(),retained_parked,cache)?}else{None};
    traffic.source_loose_retirement_room(count)?;
    if retained>0{sources.as_deref().unwrap().preflight_retire_count(retained)?;}
    let mut original_standing=motion.source_original_standing();
    let original=if let Some(b)=bodies.body(Key::Foreground){
        let current=bodies.game().driving&&bodies.controlled_key()==Key::Foreground;
        let observation=Observation::car(b.car,false,at,current,offscreen(b.car.x,b.car.y));
        if let Some(reason)=original_standing.round(observation){
            let receipt=OriginalRemoval{
                epoch,life:life.sequence(),scene_step:physical.map(|s|s.1),
                cause:match reason{Removal::Far=>"far",Removal::Towed=>"towed"},
                distance:observation.distance,standing_seconds:original_standing.seconds(),
                offscreen:observation.offscreen,speed:observation.speed,driving_original:current,
                player:at,original:[b.car.x,b.car.y],
            };
            match prepare_original(){Ok(p)=>Some((p,receipt)),Err(crate::native_player_vehicle::Error::InvalidGame)=>None,Err(e)=>anyhow::bail!("Source Original retirement support: {e:?}")}
        }else{None}
    }else{None};
    // All count/ownership destinations were checked before the first splice.
    for i in (0..motion.loose().len()).rev(){
        let (standing,remove,linked)=decision(motion,registry.as_deref(),i,at,offscreen)?;
        let id=motion.loose()[i].vehicle().id();
        if linked{registry.as_deref_mut().unwrap().set_source_standing(id,standing)?;}else{motion.set_source_loose_standing(id,standing).map_err(|e|anyhow::anyhow!("Source standing publication: {e:?}"))?;}
        if remove.is_none() && tow != Some(id){continue;}
        let v=motion.loose()[i].vehicle();
        if v.is_source_shared_bike(){book.as_deref_mut().unwrap().loose_far_removed(life,v).map_err(|e|anyhow::anyhow!("Source shared removal witness: {e:?}"))?;}
        traffic.mark_source_loose_retired(v)?;retire_scene(physics,physical,Some(id))?;
        bridge.retire_source_loose_picture(motion,id,traffic.police_ids()).with_context(||format!("Source loose picture retirement id={id:?},epoch={epoch},life={}",life.sequence()))?;
        let v=motion.retire_mission_loose(id).map_err(|e|anyhow::anyhow!("Source actual loose splice: {e:?}"))?;
        if linked{registry.as_deref_mut().unwrap().taken(id)?;}
        let r=reference(key(id))||referenced(mission,Key::City(id));
        if let Some(s)=sources.as_deref_mut(){let driven=s.driven(key(id));s.retire_source(v,fires.as_deref_mut(),r,driven)?;}else{ensure!(!r&&!fires.as_ref().is_some_and(|f|f.contains(key(id))),"Source retirement references without storage");drop(v);}
    }
    if let Some(r)=registry{r.source_logical_life(at,offscreen,&mut|p|{traffic.mark_source_parked_retired(p)?;retire_scene(physics,physical,Some(p.id()))},&mut|p|{if reference(key(p.id()))||referenced(mission,Key::City(p.id()))||fires.as_ref().is_some_and(|f|f.contains(key(p.id()))){sources.as_deref_mut().unwrap().retain_parked(p,parked_memory.as_ref().context("parked retention prepayment absent")?.clone())?;}else{drop(p);}Ok(())})?;}
    motion.set_source_original_standing(original_standing);
    motion.source_loose_life_complete(life.sequence()).map_err(|e|anyhow::anyhow!("Source loose life completion: {e:?}"))?;
    dispatch.commit(planned);
    Ok(original)
}
