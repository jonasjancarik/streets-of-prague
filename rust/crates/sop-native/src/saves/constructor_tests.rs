use super::*;
use super::super::{Session,load,restore,tests::{index,progress,root,capture,game}};
use sop_app::persistence::{self,Storage};
use sop_core::play::{Game,Ground};
struct Floor;
impl Ground for Floor{fn height(&self,_:f64,_:f64)->f64{4.}fn solid(&self,_:f64,_:f64)->bool{false}}
#[test]
fn five_source_null_choices_share_cursor_keep_selected_auto_and_capture_only_actual_name(){
 for class in [FourWheelClass::Suv,FourWheelClass::Estate,FourWheelClass::Taxi,FourWheelClass::Coupe,FourWheelClass::Pickup]{
  let mut old=game();old.car.knock_dent(old.car.x+0.8,old.car.y+0.5,12.,None).unwrap();
  let data=Arc::new(capture(&old).patched([
   SavePatch::set(&["car","type"],serde_json::json!(class.body_key())),
   SavePatch::set(&["car","variant"],serde_json::Value::Null),
   SavePatch::from_raw(&["car","future"],r#"{"text":"\ud800","n":1e300}"#),
  ]).unwrap());
  let data=if class==FourWheelClass::Taxi{Arc::new(data.patched([SavePatch::from_raw(&["car","paint"],r#""\ud800""#)]).unwrap())}else{data};
  let raw=persistence::encode(&data).unwrap();let path=root();let budget=GraphBudget::new(Default::default());let before=budget.usage().bytes;
  let mut live_random=SessionRandom::default();for _ in 0..17{live_random.draw();}
  let mut candidate_random=live_random;
  let mut resume=restore::Resume::from_data(data.clone(),&index()).unwrap();assert_eq!(resume.owned_four_wheel_class(),Some(class));assert!(resume.needs_constructor());
  resume.qualify("#a03f3f").unwrap();resume.resolve_constructor(&mut candidate_random,&budget).unwrap();
  assert_eq!(live_random.draws(),17,"candidate cannot consume the live stream");assert_eq!(candidate_random.draws(),19,"paint then one weighted variant draw, including requested paint");
  let prepared=load::prepare_owned_four_wheel(resume,Game::default(),progress(),[old.car.x,old.car.y],&Floor).unwrap();
  let chosen=prepared.vehicle.car.four_wheel().unwrap().variant.as_ref().unwrap().name.clone();
  assert_eq!(budget.usage().bytes-before,CHOICE_BYTES);assert!(Arc::ptr_eq(&prepared.prepared.data,&data));
  prepared.prepared.auto_job(path.clone()).run().unwrap();let store=persistence::FileStorage::open(&path).unwrap();assert_eq!(store.get_item("save:auto").unwrap().unwrap(),raw);
  let mut live=prepared.prepared.game;live.car=prepared.vehicle.car;live.driving=true;let key=91;
  let mut session=Session::new(Some(path));let choice=prepared.prepared.constructor_choice.unwrap();
  assert!(session.install_restored_choice(Arc::new((*data).clone()),Some(key),Some(choice.clone())).is_err(),"equal bytes from another document cannot forge choice authority");
  session.install_restored_choice(data.clone(),Some(key),Some(choice)).unwrap();
  let snapshot=Session::snapshot_owned_four_wheel(123.,&live,&progress(),super::super::four_wheel::Descriptor{key,class,paint:&prepared.vehicle.paint}).unwrap();
  let job=session.begin(index(),snapshot,Some("hand:2".into())).unwrap();assert_eq!(budget.usage().bytes-before,CHOICE_BYTES,"write shares the one receipt allocation");
  let written=job.run();assert!(written.result.is_ok(),"{:?}",written.result.as_ref().err());let (ok,_)=session.finish(written);assert!(ok);
  let captured=session.source_data().unwrap();assert_eq!(captured.field_value(&["car","variant"]).unwrap(),Some(serde_json::json!(chosen)));
  assert_eq!(captured.field_raw(&["car","future"]).unwrap().unwrap().get(),data.field_raw(&["car","future"]).unwrap().unwrap().get());
  assert_eq!(captured.field_value(&["car","blows"]).unwrap(),data.field_value(&["car","blows"]).unwrap());
  assert_eq!(persistence::encode(&data).unwrap(),raw,"imported source document is immutable");
  assert_eq!(budget.usage().bytes,before,"successful capture drops the final choice credit");
 }
}
#[test]
fn unresolved_choice_cannot_apply_or_forge_a_base_profile(){
 let data=Arc::new(capture(&game()).patched([SavePatch::set(&["car","type"],serde_json::json!("suv")),SavePatch::set(&["car","variant"],serde_json::Value::Null)]).unwrap());
 let resume=restore::Resume::from_data(data,&index()).unwrap();assert!(load::prepare_owned_four_wheel(resume,Game::default(),progress(),[0.,0.],&Floor).is_err());
 assert!(super::super::four_wheel::profile(FourWheelClass::Suv,None).is_err());
 let budget=GraphBudget::new(Default::default());let mut candidate=SessionRandom::default();
 let data=Arc::new(capture(&game()).patched([SavePatch::set(&["car","type"],serde_json::json!("suv")),SavePatch::set(&["car","variant"],serde_json::Value::Null)]).unwrap());
 let mut resume=restore::Resume::from_data(data,&index()).unwrap();resume.resolve_constructor(&mut candidate,&budget).unwrap();assert_eq!(budget.usage().bytes,CHOICE_BYTES);drop(resume);assert_eq!(budget.usage().bytes,0,"cancelled candidate releases the sole receipt");
 println!("constructor receipt: typed={}B +Arc={}B +bounded name/paint={}B +inline={}B, charged={}B; pending={}B vs restored={}B",std::mem::size_of::<Receipt>(),2*std::mem::size_of::<usize>(),128+7,INLINE_BYTES,CHOICE_BYTES,std::mem::size_of::<Pending>(),std::mem::size_of::<super::super::four_wheel::Restored>());
}
