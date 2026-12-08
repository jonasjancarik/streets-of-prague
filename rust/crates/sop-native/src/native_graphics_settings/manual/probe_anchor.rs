//! Accepted paused camera interest survives while the retained canvas is drawn.
use sop_app::persistence::graphics::ManualBoundary;
use sop_world::MapIndex;
use std::sync::{Arc,Weak};
pub(super) struct ProbeAnchor {map:Weak<MapIndex>,point:[f64;2]}
impl ProbeAnchor {
 pub fn new(map:&Arc<MapIndex>,point:[f64;2])->Option<Self>{point.into_iter().all(f64::is_finite).then(||Self{map:Arc::downgrade(map),point})}
 pub fn point(&self,map:&Arc<MapIndex>,held:ManualBoundary,current:ManualBoundary,paused:bool,canvas_current:bool)->Option<[f64;2]>{
  // Cancellation keeps accepted interest during rollback; it never grants
  // publication (the original request's cancelled check remains separate).
  (canvas_current&&self.map.ptr_eq(&Arc::downgrade(map))&&held.check(current,paused,false).is_ok()).then_some(self.point)
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn retained_manual_probe_anchor_keeps_actual_praha_map_and_paused_canvas_only(){
  let public=std::env::var("SOP_NATIVE_PUBLIC").unwrap();
  let raw=std::fs::read(format!("{public}/data/praha_now/index.json")).unwrap();let map=Arc::new(MapIndex::decode(&raw).unwrap());
  let point=[-4191.708683119387,2248.0276864637276];let anchor=ProbeAnchor::new(&map,point).unwrap();
  let held=ManualBoundary{epoch:2,device:0,viewport:[960,640]};
  assert_eq!(anchor.point(&map,held,held,true,true),Some(point),"retained display does not clear genuine donor interest");
  for current in [ManualBoundary{epoch:3,..held},ManualBoundary{device:1,..held},ManualBoundary{viewport:[1280,720],..held}]{assert_eq!(anchor.point(&map,held,current,true,true),None);}
  assert_eq!(anchor.point(&map,held,held,false,true),None);assert_eq!(anchor.point(&map,held,held,true,false),None);
  assert!(held.check(held,true,true).is_err(),"cancellation still forbids publication");
  assert_eq!(anchor.point(&map,held,held,true,true),Some(point),"rollback still owns the accepted interest");
  println!("retained probe anchor header={} optional_header={}",std::mem::size_of::<ProbeAnchor>(),std::mem::size_of::<Option<ProbeAnchor>>());
  let foreign=Arc::new(MapIndex::decode(&raw).unwrap());assert_eq!(anchor.point(&foreign,held,held,true,true),None);
  assert!(ProbeAnchor::new(&map,[f64::NAN,point[1]]).is_none());
 }
}
