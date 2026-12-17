use super::*;
use super::super::{Session,load,restore,tests::{index,progress,root,capture,game}};
use sop_app::persistence::{self,Storage};
use sop_core::play::{Game,Ground};
#[test]
fn loaded_vehicle_replays_paint_and_refit_once_before_population() {
    // Next seeded values from car.ts constructor + refit after 17 draws.
    let mut live = SessionRandom::default();
    for _ in 0..17 { live.draw(); }
    let base = capture(&game());
    let budget = GraphBudget::new(Default::default());
    let check = |kind: &str, model: Option<&str>, rolls: u64| {
        let data = Arc::new(base.patched([
            SavePatch::set(&["car", "type"], serde_json::json!(kind)),
            SavePatch::set(&["car", "variant"], serde_json::json!(model)),
        ]).unwrap());
        let bytes = persistence::encode(&data).unwrap();
        let mut candidate = live;
        let mut resume = restore::Resume::from_data(data.clone(), &index()).unwrap();
        resume.qualify("#a03f3f").unwrap();
        resume.resolve_constructor(&mut candidate, &budget).unwrap();
        resume.resolve_constructor(&mut candidate, &budget).unwrap();
        assert_eq!(candidate.draws(), 17 + rolls, "{kind} {model:?}");
        assert_eq!(candidate.draw(), if rolls == 2 { 0.735264612704173 } else { 0.21757215830384388 });
        drop(resume);
        assert_eq!(live.draws(), 17);
        assert_eq!(persistence::encode(&data).unwrap(), bytes);
        assert_eq!(budget.usage().bytes, 0);
    };
    for kind in ["hatch","sedan","suv","taxi","coupe","pickup","estate","mini","mpv","smallvan","classic"] {
        let model = sop_core::vehicle::profiles()
            .find(|p| p.class.body_key() == kind && p.variant.is_some())
            .unwrap().variant.unwrap().name;
        check(kind, Some(&model), 2);
        check(kind, None, 2);
    }
    for kind in ["van","police","truck","artic","garbage","ambulance","fire","bus","minibus","bike","moto"] {
        check(kind, None, 1);
    }
    let mut foot = game();
    foot.driving = false;
    let mut resume = restore::Resume::from_data(Arc::new(capture(&foot)), &index()).unwrap();
    resume.resolve_constructor(&mut live, &budget).unwrap();
    assert_eq!(live.draws(), 17);
}

#[test]
fn police_source_restore_uses_one_draw_real_livery_ram_and_lossless_selected_auto(){
 for (paint,city,ram) in [(r##""#e9ebe7""##,true,true),(r##""#E9EBE7""##,false,false),(r#""\ud800""#,false,true)]{
  let mut old=game();old.car.knock_dent(old.car.x+0.8,old.car.y+0.5,12.,None).unwrap();
  let data=Arc::new(capture(&old).patched([
   SavePatch::set(&["car","type"],serde_json::json!("police")),SavePatch::from_raw(&["car","paint"],paint),
   SavePatch::from_raw(&["car","variant"],r#""\ud800""#),SavePatch::set(&["car","ram"],serde_json::json!(ram)),
   SavePatch::from_raw(&["car","future"],r#"{"n":1e300,"text":"\ud800"}"#),
  ]).unwrap());
  let raw=persistence::encode(&data).unwrap();let path=root();let budget=GraphBudget::new(Default::default());
  let mut live=SessionRandom::default();for _ in 0..17{live.draw();}let mut candidate=live;
  let mut resume=restore::Resume::from_data(data.clone(),&index()).unwrap();assert_eq!(resume.owned_four_wheel_class(),Some(FourWheelClass::Police));
  resume.resolve_constructor(&mut candidate,&budget).unwrap();assert_eq!(live.draws(),17);assert_eq!(candidate.draws(),18);
  let prepared=load::prepare_owned_four_wheel(resume,Game::default(),progress(),[old.car.x,old.car.y],&Floor).unwrap();
  assert_eq!(prepared.vehicle.car.four_wheel().unwrap().body_style,if city{sop_core::vehicle::BodyStyle::PoliceCity}else{sop_core::vehicle::BodyStyle::Default});
  assert_eq!(prepared.vehicle.car.damage_state().unwrap().ram(),ram);assert!(prepared.vehicle.car.four_wheel().unwrap().variant.is_none());
  let source_paint=if city{sop_core::police::Livery::City.paint()}else{sop_core::police::Livery::Silver.paint()};assert_eq!(prepared.vehicle.paint,source_paint);
  prepared.prepared.auto_job(path.clone()).run().unwrap();assert_eq!(persistence::FileStorage::open(&path).unwrap().get_item("save:auto").unwrap().unwrap(),raw);
  let mut game=prepared.prepared.game;game.car=prepared.vehicle.car;game.driving=true;let mut session=Session::new(Some(path));
  session.install_restored_choice(data.clone(),Some(91),prepared.prepared.constructor_choice).unwrap();
  let snapshot=Session::snapshot_owned_four_wheel(123.,&game,&progress(),super::super::four_wheel::Descriptor{key:91,class:FourWheelClass::Police,paint:source_paint}).unwrap();
  let job=session.begin(index(),snapshot,Some("hand:2".into())).unwrap();let done=job.run();assert!(done.result.is_ok(),"{:?}",done.result.as_ref().err());assert!(session.finish(done).0);
  let captured=session.source_data().unwrap();assert_eq!(captured.field_value(&["car","variant"]).unwrap(),Some(serde_json::Value::Null));
  assert_eq!(captured.field_value(&["car","paint"]).unwrap(),Some(serde_json::json!(source_paint)));let captured_ram=captured.field_value(&["car","ram"]).unwrap();
  assert!(captured_ram.as_ref().is_none_or(serde_json::Value::is_boolean),"Source RAM remains an optional boolean");
  assert_eq!(captured_ram.and_then(|v|v.as_bool()).unwrap_or(false),ram,"compatible explicit false and absence both retain the actual unarmoured body");
  assert_eq!(captured.field_raw(&["car","future"]).unwrap().unwrap().get(),data.field_raw(&["car","future"]).unwrap().unwrap().get());
  assert_eq!(super::super::damage::read(captured).unwrap().blows(),game.car.damage_state().unwrap().blows());
  assert_eq!(persistence::encode(&data).unwrap(),raw);assert_eq!(budget.usage().bytes,0);
 }
}
struct Floor;
impl Ground for Floor{fn height(&self,_:f64,_:f64)->f64{4.}fn solid(&self,_:f64,_:f64)->bool{false}}
#[test]
fn seven_source_null_choices_share_cursor_keep_selected_auto_and_capture_only_actual_name(){
 for model in [serde_json::Value::Null, serde_json::json!("Schade|Retired|Former")] {
 for class in [FourWheelClass::Hatch,FourWheelClass::Sedan,FourWheelClass::Suv,FourWheelClass::Estate,FourWheelClass::Taxi,FourWheelClass::Coupe,FourWheelClass::Pickup]{
  let mut old=game();old.car.knock_dent(old.car.x+0.8,old.car.y+0.5,12.,None).unwrap();
  let data=Arc::new(capture(&old).patched([
   SavePatch::set(&["car","type"],serde_json::json!(class.body_key())),
   SavePatch::set(&["car","variant"],model.clone()),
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
}
#[test]
fn unresolved_choice_cannot_apply_or_forge_a_base_profile(){
 let data=Arc::new(capture(&game()).patched([SavePatch::set(&["car","type"],serde_json::json!("suv")),SavePatch::set(&["car","variant"],serde_json::Value::Null)]).unwrap());
 let resume=restore::Resume::from_data(data,&index()).unwrap();assert!(load::prepare_owned_four_wheel(resume,Game::default(),progress(),[0.,0.],&Floor).is_err());
 assert!(super::super::four_wheel::profile(FourWheelClass::Suv,None).is_err());
 let budget=GraphBudget::new(Default::default());let mut candidate=SessionRandom::default();
 let data=Arc::new(capture(&game()).patched([SavePatch::set(&["car","type"],serde_json::json!("suv")),SavePatch::set(&["car","variant"],serde_json::Value::Null)]).unwrap());
 let mut resume=restore::Resume::from_data(data,&index()).unwrap();resume.resolve_constructor(&mut candidate,&budget).unwrap();assert_eq!(budget.usage().bytes,CHOICE_BYTES);drop(resume);assert_eq!(budget.usage().bytes,0,"cancelled candidate releases the sole receipt");
 println!("constructor receipt: typed={}B +Arc={}B +bounded name/paint={}B +inline={}B, charged={}B; pending={}B vs restored={}B",Choice::receipt_bytes(),2*std::mem::size_of::<usize>(),128+7,INLINE_BYTES,CHOICE_BYTES,std::mem::size_of::<Pending>(),std::mem::size_of::<super::super::four_wheel::Restored>());
}

#[test]
fn unavailable_model_text_and_empty_paint_follow_car_constructor_and_set_variant() {
    let source = capture(&game());
    let budget = GraphBudget::new(Default::default());
    let exact = "Schade|Avanta|1.4 T";
    for (class, variant, model) in [
        (FourWheelClass::Sedan, r#""Schade|Avanta|1.4 T""#, Some(exact)),
        (FourWheelClass::Sedan, r#""\ud800""#, None),
        (FourWheelClass::Van, r#""ignored""#, None),
        (FourWheelClass::Truck, r#""ignored""#, None),
    ] {
        let data = Arc::new(source.patched([
            SavePatch::set(&["car","type"], serde_json::json!(class.body_key())),
            SavePatch::from_raw(&["car","variant"], variant),
            SavePatch::set(&["car","paint"], serde_json::json!("")),
        ]).unwrap());
        let raw = persistence::encode(&data).unwrap();
        let mut candidate = SessionRandom::default();
        let mut expected = candidate;
        let (base, paint) = sop_core::traffic::source_constructor_profile(class, &mut || expected.draw()).unwrap();
        let mut resume = restore::Resume::from_data(data.clone(), &index()).unwrap();
        let target = resume.target;
        resume.resolve_constructor(&mut candidate, &budget).unwrap();
        assert_eq!(candidate.draw(), expected.draw());
        let restored = load::prepare_owned_four_wheel(resume, Game::default(), progress(), target, &Floor).unwrap();
        let actual = &restored.vehicle.car.four_wheel().unwrap().variant;
        let name = model.or_else(|| base.variant.as_ref().map(|v| v.name.as_str()));
        assert_eq!(actual.as_ref().map(|v| v.name.as_str()), name);
        assert_eq!(restored.vehicle.paint, paint);
        assert!(restored.prepared.constructor_choice.unwrap().matches_descriptor(&data, class.body_key(), name, paint));
        assert_eq!(persistence::encode(&data).unwrap(), raw);
    }
}
