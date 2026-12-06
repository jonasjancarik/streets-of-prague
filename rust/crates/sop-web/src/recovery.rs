//! The single Source foreground recovery owner and existing death actions.
//! Physics, Source contacts and ordinary player transitions remain their owners.
#[allow(dead_code,reason="Unchanged Native foreground wrappers remain available to their Native host")]
#[path="../../sop-native/src/recovery.rs"]
mod native;
pub(crate) use native::Recovery;

/// Reuses the actual physical sequence for a held pre-solve Source prefix.
/// No timer, Scene, actor or worker is introduced by this receipt.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Sequence {Scene{epoch:u64,sequence:u64},Foreground{step:u64}}
#[derive(Clone,Copy,Debug)]
pub(crate) struct Prefix {pub sequence:Sequence,pub frozen:bool}

/// The already retained four-line Source HUD now follows its sole foreground
/// owner, including ordinary Source games without the Police adapter.
pub(crate) fn rows<'a>(rows:&'a mut [String;4],recovery:&Recovery,police:Option<&crate::police::Police>,language:sop_app::persistence::preferences::Lang)->&'a [String]{
    use std::fmt::Write;let cs=language==sop_app::persistence::preferences::Lang::Cs;
    for row in rows.iter_mut(){row.clear();}
    if recovery.state.wasted_t>0.{rows[0].push_str(if cs{"ZTRACEN"}else{"WASTED"});}
    else if let Some(p)=police{
        if p.arrest.active(){rows[0].push_str(if cs{"DOPADEN"}else{"BUSTED"});rows[1].push_str(if cs{"Policie vas odvadi na stanici."}else{"The police are taking you to the station."});}
        else if p.owner.wanted.stars()>0{let _=write!(rows[0],"{} {}",if cs{"HLEDAN"}else{"WANTED"},"*****".get(..usize::from(p.owner.wanted.stars())).expect("actual Source five stars"));rows[1].push_str(match(cs,p.owner.wanted.seen()){(true,true)=>"Policie vas vidi.",(true,false)=>"Policie vas hleda.",(false,true)=>"The police can see you.",(false,false)=>"The police are searching for you."});}
        else{return &[];}
    }else{return &[];}rows
}

/// Read-only status never creates or consumes a random stream.
pub(crate) fn status(recovery:&Recovery)->serde_json::Value {
 serde_json::json!({"frozen":recovery.state.frozen,"wasted_in":recovery.state.wasted_t,"wasted":recovery.wasted,"killed_events":recovery.killed_events,"hospital":recovery.pending.map(|h|serde_json::json!({"id":h.id,"name":h.name,"target":h.local}))})
}

/// Every generic contact/landing/cycle outcome describes the actual on-foot
/// player. Occupied-car shots keep their existing qualified ScriptReturn path.
/// This callback runs even with sound disabled or without an AudioContext.
#[allow(clippy::too_many_arguments,reason="Borrowed existing foreground/Inspector/Police owners; no secondary death state") ]
pub(crate) fn hurt_foot(
 recovery:&mut Recovery,game:&mut sop_core::play::Game,progress:&mut sop_app::progress::Progress,
 points:f64,mut police:Option<&mut crate::native_police::State>,
 mut inspector:Option<&mut crate::native_police::inspector::Inspector>,
 random:&mut dyn FnMut()->f64,
)->anyhow::Result<bool>{
 use sop_app::recovery::{Capabilities,Context};
 if points<=0.{return Ok(false);}
 anyhow::ensure!(!game.driving,"generic Source injury must follow actual on-foot contact/exit");
 let before=recovery.wasted;
 let context=Context{mission:false,funicular:false,ferry:false,bus:false,boat:false,helicopter:None,car:false,inspector:inspector.as_ref().is_some_and(|i|i.core.phase!=sop_core::inspector::Phase::Off),police:police.is_some(),arrest:false};
 let caps=Capabilities{inspector:true,police:true,..Default::default()};
 recovery.hurt_live(&mut progress.health,points,context,caps,random,&mut|action,_,_|{
  foot_action(action,game,police.as_deref_mut(),inspector.as_deref_mut())
 })?;
 Ok(recovery.wasted!=before)
}
/// Same Source death effects are used by generic injury and Police gunfire.
/// Car exit is deliberately left to the existing qualified owner transaction.
pub(crate) fn foot_action(action:sop_app::recovery::Action,game:&mut sop_core::play::Game,police:Option<&mut crate::native_police::State>,inspector:Option<&mut crate::native_police::inspector::Inspector>)->Result<(),sop_core::network::NetworkError>{
 use sop_app::recovery::Action;
 match action{
  Action::MissionWasted{active:false}|Action::ClearBoat{active:false}|Action::ResetInspector{active:false}|Action::PoliceForgive{live:false}|Action::ShowWalker|Action::ShowWastedBanner=>{},
  Action::ResetInspector{active:true}|Action::ClearInspectorOwed=>{if let Some(i)=inspector{i.wasted();}},
  Action::Knock{east,north}=>game.walker.knock(east,north),
  Action::Down(t)=>game.walker.down=t,
  Action::PoliceForgive{live:true}=>police.ok_or(sop_core::network::NetworkError::Invalid("Source injury lost actual Police owner"))?.forgive()?,
  _=>return Err(sop_core::network::NetworkError::Invalid("Source injury unqualified active dependency")),
 }Ok(())
}

pub(crate) fn hurt_city(recovery:&mut Recovery,game:&mut sop_core::play::Game,progress:&mut sop_app::progress::Progress,points:f64,law:&mut crate::police::Law,random:&mut dyn FnMut()->f64)->anyhow::Result<bool>{
 if let Some(p)=law.police_mut(){hurt_foot(recovery,game,progress,points,Some(&mut p.owner),p.inspector.as_deref_mut(),random)}
 else{hurt_foot(recovery,game,progress,points,None,None,random)}
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn actual_generic_injury_clears_inspector_debt_once_and_keeps_source_recovery_draws(){
  use sop_core::{city_identity::CityIds,network::GraphBudget,random::SessionRandom};
  let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,32).unwrap();
  let mut inspector=crate::native_police::inspector::Inspector::new(ids.clone(),&budget,1).unwrap();
  inspector.core.start(sop_core::inspector::Where::Street,[1.,2.]).unwrap();inspector.core.owed=sop_core::money::FINE;
  let mut game=sop_core::play::Game::default();
  let mut progress=sop_app::progress::Progress::new(sop_core::clock::PragueTime{day:0,seconds:0.},1.).unwrap();
  let money=progress.wallet.balance;let mut random=SessionRandom::default();let mut recovery=Recovery::default();
  assert!(!hurt_foot(&mut recovery,&mut game,&mut progress,60.,None,Some(&mut inspector),&mut||random.draw()).unwrap());
  assert_eq!(progress.health.value,40.);assert_eq!(inspector.core.owed,sop_core::money::FINE);assert_eq!(random.draws(),0);
  assert!(hurt_foot(&mut recovery,&mut game,&mut progress,45.,None,Some(&mut inspector),&mut||random.draw()).unwrap());
  assert_eq!((progress.health.value,inspector.core.owed,random.draws(),recovery.wasted,recovery.killed_events),(0.,0.,2,1,1));
  assert_eq!(game.walker.down,99.);assert_eq!(ids.available(),32,"injury cannot manufacture an actor");
  let state=recovery.state;let knock=[game.walker.vx,game.walker.vy];
  assert!(!hurt_foot(&mut recovery,&mut game,&mut progress,100.,None,Some(&mut inspector),&mut||random.draw()).unwrap());
  assert_eq!(recovery.state,state);assert_eq!([game.walker.vx,game.walker.vy],knock);assert_eq!(random.draws(),2);
  let index=sop_world::MapIndex::decode(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../../public/data/ujezd_now/index.json"))).unwrap();
  let before=progress.clock.t;
  recovery.after_arrest(&mut game,&mut progress,&mut random,&index,Default::default(),3.).unwrap();
  assert_eq!(progress.health.value,100.);assert_eq!(game.walker.down,0.);assert_eq!(random.draws(),3);assert_eq!(progress.wallet.balance,money);
  assert!((4.*3600. ..=12.*3600.).contains(&(progress.clock.t-before)));
  let clock=progress.clock.t;recovery.after_arrest(&mut game,&mut progress,&mut random,&index,Default::default(),0.).unwrap();
  assert_eq!(progress.clock.t,clock);assert_eq!(random.draws(),3);assert_eq!(recovery.wasted,1);
 }
}
