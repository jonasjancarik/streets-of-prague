//! Actual map/model manual consumer; analytic flat support isolates the policy.
//! Ordinary input, terrain, rendering and audio acceptance remains Root-owned.
use super::*;
#[path = "native_tram_crossing_tests.rs"]
mod crossings;
pub(super) struct Flat;
impl sop_core::play::Ground for Flat{
    fn height(&self,_:f64,_:f64)->f64{0.}
    fn solid(&self,_:f64,_:f64)->bool{false}
    fn ready_region(&self,_:[[f64;2];2])->bool{true}
}
pub(super) struct Empty;
impl Scene for Empty{
    fn seen(&self,_:[f64;2])->bool{true}
    fn near(&self,_:[f64;2],_:f64,_:&mut dyn FnMut(sop_core::traffic::Obstacle,[f64;2])->Result<(),NetworkError>)->Result<(),NetworkError>{Ok(())}
    fn car(&self,_:sop_core::traffic::CarKey)->Result<sop_core::trams::CarInfo,NetworkError>{Err(NetworkError::Invalid("analytic scene has no cars"))}
}
#[test]
fn actual_line9_t15_takeover_uses_open_track_same_three_parts_and_rolling_exit(){
    std::thread::Builder::new().name("actual-tram-driver-1MiB".into()).stack_size(1024*1024).spawn(actual_driver).unwrap().join().unwrap();
}
pub(super) fn actual_bank() -> Option<(GraphBudget, Arc<PreparedService>, Arc<PreparedTrams>)> {
    let bank = std::env::var_os("SOP_NATIVE_TRAM_BANK")?;
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let root=public.join("data/praha_now");let budget=GraphBudget::new(Default::default());
    let index=Arc::new(sop_world::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let bytes=std::fs::read(root.join("lines.json")).unwrap();let document=sop_world::timetables::parse_trams(&bytes,Default::default()).unwrap();
    let prepared=PreparedService::prepare_all(index,&document,&bytes,&budget,&||false).unwrap();
    let models=Arc::new(PreparedTrams::decode(&std::fs::read(bank).unwrap(),&std::fs::read(public.join("trams.glb")).unwrap(),&std::fs::read(public.join("car-drivers.glb")).unwrap()).unwrap());
    Some((budget, prepared, models))
}
fn actual_driver(){
    let Some((budget, prepared, models)) = actual_bank() else {
        eprintln!("actual tram driver carrier requires SOP_NATIVE_TRAM_BANK");
        return;
    };
    let mut clock=Clock{t:127303.80063653598,linked_time:false};let mut draws=0;let mut random=sop_core::random::SessionRandom::default();
    for direction in [sop_core::trams::line9::Direction::ToSpojovaci,sop_core::trams::line9::Direction::ToRepy] {
        let dep=sop_core::trams::line9::Departure{direction,minute:485};
        let at=Clock{t:dep.clock_start(),linked_time:false};
        let origin=dep.origin(&prepared.lines,&at).unwrap();
        let mut fleet=State::new(7,1,prepared.clone(),models.clone(),&budget,&at,&mut ||0.39).unwrap();
        fleet.service.dispatch_line9(dep,&mut fleet.ride,&fleet.net,&budget).unwrap();
        let v=fleet.ride.actual(&fleet.service).unwrap();
        assert_eq!(v.halt,direction.first());
        assert_eq!(fleet.service.actors().len(),fleet.constructor_population);
        let full = fleet.status();
        let mut local = fleet.command_status(true);
        assert_eq!(local["actors_total"], fleet.constructor_population);
        let expected = full["actors"].as_array().unwrap().iter().filter(|a| {
            let centre = &a["parts"][1];
            a["rider"] == true || ((centre["x"].as_f64().unwrap() - v.parts[1].x).abs() <= 200.
                && (centre["y"].as_f64().unwrap() - v.parts[1].y).abs() <= 200.)
        }).cloned().collect::<Vec<_>>();
        assert!(!expected.is_empty() && expected.len() < fleet.constructor_population);
        assert_eq!(local["actors"], serde_json::json!(expected));
        local.as_object_mut().unwrap().remove("actors_total");
        local["actors"] = full["actors"].clone();
        assert_eq!(local, full);
        assert!(fleet.driver_frame(&Flat).unwrap().is_some());
        assert!(!fleet.driver_mission_card(),"first frame before the mission producer runs");
        assert!(fleet.mission(7).unwrap().is_none(),"a duty must not be a five-stop free-driving mission");
        assert_eq!(fleet.takeovers,0);
        let point=fleet.service.line_for(v).at(fleet.service.front(v));
        assert!((point.x-origin[0]).hypot(point.y-origin[1])<0.01);
        let id=v.id;
        fleet.leave().unwrap();
        assert_eq!(fleet.service.trip().unwrap().phase,sop_core::trams::line9::Phase::Early);
        assert!(fleet.service.actor(id).unwrap().scheduled());
    }
    let mut owner=State::new(7,1,prepared,models,&budget,&clock,&mut||{draws+=1;random.draw()}).unwrap();
    assert_eq!((owner.net.xy.len(),owner.net.edges()),(11163,12181));
    assert!(owner.models.metadata.kinds.iter().all(|kind|kind.sections[0].driver.is_some()),"all five actual street bodies need their genuine driver anchor");
    let id=owner.service.actors().iter().find(|v|owner.service.lines()[v.line].reference=="9"&&v.kind==sop_core::trams::Kind::T15).unwrap().id;
    // CPU policy fixture starts from the actual source actor already aboard;
    // live boarding remains exclusively the ordinary E/renderer admission path.
    owner.service.actor_mut(id).unwrap().rider=true;owner.ride.vehicle=Some(id);
    let original = owner.service.actor(id).unwrap();
    let (station, speed, dwell, halt, late) = (original.station, original.speed, original.dwell, original.halt, original.late);
    let count = owner.service.actors().len();
    let v = owner.service.actor_mut(id).unwrap();
    v.speed = 0.;
    v.dwell = 5.;
    v.rider=false;
    assert!(owner.service.offers_duty(owner.service.actor(id).unwrap()));
    assert!(!owner.service.can_start_duty(id));
    owner.service.actor_mut(id).unwrap().rider=true;
    assert!(owner.service.can_start_duty(id));
    owner.start_duty(&budget).unwrap();
    assert!(!owner.service.offers_duty(owner.service.actor(id).unwrap()));
    let staffed = owner.service.actor(id).unwrap();
    assert!(staffed.on_duty() && staffed.scheduled());
    assert!(staffed.manual.as_ref().unwrap().t15.unwrap().map_online());
    let mut automatic_braking=false;
    let mut tail_protected=false;
    assert_eq!((staffed.station, staffed.late), (station, late));
    let expected = owner.service.line_for(staffed).at(station+420.);
    let actual = owner.service.path_at(staffed, station+420.);
    assert_eq!((expected.x, expected.y), (actual.x, actual.y));
    // Isolate route following before the first spatial traffic frame. This
    // exercises the actual six-stop stationing, including the river crossing.
    let route = owner.service.lines()[staffed.line].clone();
    assert_eq!(staffed.manual.as_ref().unwrap().duty.as_ref().unwrap().timing.unwrap().call as usize,halt);
    owner.service.leave_manual(id).unwrap();
    let first = route.halts.iter().position(|h|h.name=="Anděl").unwrap();
    let v = owner.service.actor_mut(id).unwrap();
    v.halt = first;
    v.station = route.halts[first].station-sop_core::trams::HALF;
    v.dwell=5.;
    owner.start_duty(&budget).unwrap();
    let booked=owner.service.actor(id).unwrap().manual.as_ref().unwrap().duty.as_ref().unwrap().timing.unwrap().departure_minute;
    for (i,name) in ["Anděl","Arbesovo náměstí","Švandovo divadlo","Újezd","Národní divadlo","Národní třída"].iter().enumerate() {
        let sign = owner.passengers.at_vehicle(&owner.service,id).expect("shared platform must permit door release");
        assert_eq!(owner.passengers.name(&owner.service,sign),*name);
        let v = owner.service.actor_mut(id).unwrap();
        assert_eq!(route.halts[v.halt].name,*name);
        assert!(route.stop_gap(v).abs()<=9. && v.speed==0.);
        let run = v.manual.as_mut().unwrap().duty.as_mut().unwrap();
        assert_eq!(run.missed,0);
        let t=run.timing.unwrap();
        assert_eq!(usize::from(t.call),v.halt);
        assert_eq!(t.departure_minute,(booked+[0,1,2,3,6,8][i])%1440);
        assert_eq!(t.last_delta_s.is_some(),i>0);
        if i==5 {break;}
        if i == 0 {
            // At Biskupcova the rear beam remained occupied after passenger
            // exchange had released the car. Only that doorway stays active.
            run.begin_exchange();
            run.finish_exchange();
            run.advance_doors(1., 1 << 5);
            assert_eq!(run.obstructed, 1 << 5);
            assert!(owner.passengers.vehicle.is_none());
            let warning = |state: &State| {
                state.passengers.door_warning(&state.service, state.ride.vehicle)
            };
            assert_eq!(warning(&owner).unwrap().1, 1 << 5);
            let v = owner.service.actor_mut(id).unwrap();
            let run = v.manual.as_mut().unwrap().duty.as_mut().unwrap();
            run.advance_doors(1., 0);
            assert_eq!(run.served, 1);
            assert!(warning(&owner).is_none());
        } else {
            run.exchanged=true;
            run.served=(i+1) as u32;
        }
        if i==3 {
            // At Újezd a short adjustment after closing must keep the same
            // platform eligible for handover, without a second boarding.
            let start=owner.service.actor(id).unwrap().station;
            for k in 0..250 {
                let movement=if k<80 {1.}else{-1.};
                owner.service.drive_steps(1./60.,Some(id),sop_core::trams::manual::Controls{movement,..Default::default()},&owner.net).unwrap();
            }
            let v=owner.service.actor(id).unwrap();
            let duty=v.manual.as_ref().unwrap().duty.as_ref().unwrap();
            assert!(v.station>start+0.5 && v.speed==0.);
            assert_eq!(v.halt, first+i);
            assert!(route.stop_gap(v).abs()<=9. && v.dwell>0.);
            assert!(duty.exchanged);
            assert_eq!(duty.served,4);
        }
        let marker=route.halts[first+i+1].station;
        for _ in 0..12000 {
            let v=owner.service.actor(id).unwrap();
            let gap = marker-v.station-sop_core::trams::HALF;
            let ctl=v.manual.as_ref().unwrap().t15.unwrap();
            let map=ctl.ema.unwrap();
            let front=v.station+sop_core::trams::HALF;
            let limit=route.consist_limit(front);
            tail_protected |= route.speed_limit(front)>limit;
            automatic_braking |= map.intervention==sop_core::trams::t15::Intervention::Dynamic;
            assert!(v.speed<=limit+0.28,"actual profile {front} speed {} limit {limit} {map:?}",v.speed);
            if gap<8. && v.speed==0. {break;}
            let target=(1.5*(gap-3.)).max(0.).sqrt().min(8.);
            let movement=if v.speed>target || gap<=3. {-1.} else {1.};
            owner.service.drive_steps(1./60.,Some(id),sop_core::trams::manual::Controls{movement,..Default::default()},&owner.net).unwrap();
        }
    }
    assert!(automatic_braking && tail_protected);
    assert_eq!(owner.service.actor(id).unwrap().manual.as_ref().unwrap().duty.as_ref().unwrap().overspeed_s,0.);
    owner.service.leave_manual(id).unwrap();
    assert_eq!(owner.service.actors().len(), count);
    let v = owner.service.actor_mut(id).unwrap();
    assert!(v.manual.is_none() && v.scheduled());
    (v.station, v.speed, v.dwell, v.halt) = (station, speed, dwell, halt);
    let before=owner.service.actor(id).unwrap().parts;
    let (drive,start)=owner.prepare_takeover(&budget).unwrap();owner.commit_takeover(drive,start).unwrap();
    let after=owner.service.actor(id).unwrap();assert_eq!(after.id,id);assert!(after.manual.is_some()&&after.rider);
    for (a,b) in before.into_iter().zip(after.parts){assert!((a.x-b.x).hypot(a.y-b.y)<1e-8);assert!((a.angle-b.angle).sin().abs()<1e-8);}
    let frame=owner.driver_frame(&Flat).unwrap().unwrap();assert!(frame.is_finite() && (frame.determinant()-1.).abs()<1e-8);
    assert!(after.manual.as_ref().unwrap().t15.is_some_and(|c|c.ema.is_none()));
    let initial=after.station;let fixed=1./60.;let mut switches=0;
    // At a platform a prior wait remains visible to the other tram until
    // gapToTram actually runs again. Use real IDs and unmodified track poses.
    let other=owner.service.actors().iter().find(|v|v.id!=id).unwrap().id;
    let cab=owner.service.actor_mut(id).unwrap();
    cab.wait_for=Some(other);
    cab.manual.as_mut().unwrap().locked=true;
    for _ in 0..3 {
        owner.service.reserve_manual_steps().unwrap();
        owner.service.drive_steps(fixed,Some(id),sop_core::trams::manual::Controls{movement:1.,..Default::default()},&owner.net).unwrap();
        let cab=owner.service.actor(id).unwrap();
        assert_eq!((cab.wait_for,cab.station,cab.speed),(Some(other),initial,0.));
    }
    owner.service.actor_mut(id).unwrap().manual.as_mut().unwrap().locked=false;
    owner.service.reserve_manual_steps().unwrap();
    owner.service.drive_steps(fixed,Some(id),Default::default(),&owner.net).unwrap();
    assert_eq!(owner.service.actor(id).unwrap().wait_for,None);
    for _ in 0..900{
        owner.service.reserve_manual_steps().unwrap();
        if let Some(d)=owner.service.actor_mut(id).unwrap().manual.as_mut()&&d.options.len()>1{d.choose(0);switches+=1;}
        clock.t+=fixed;owner.controls=sop_core::trams::manual::Controls{movement:1.,..Default::default()};
        owner.step(&clock,fixed,[-4364.306406795208,2322.3117727721074],430.,&Empty,false,&mut||{draws+=1;random.draw()}).unwrap();
    }
    let actor=owner.service.actor(id).unwrap();assert!(actor.station>initial+20.&&actor.speed>0.2,"actual manual track must advance under normal throttle");
    assert_eq!(actor.manual.as_ref().unwrap().t15.unwrap().handle,1.);
    let at=[actor.parts[1].x,actor.parts[1].y];let source=serde_json::to_value(actor).unwrap();let mut input=crate::native_physics::actors::Inputs::default();
    assert_eq!(owner.prepare_physics(clock.t,&Flat,&|x,y,_|(x-at[0]).abs()<16.&&(y-at[1]).abs()<16.,&mut input,0).unwrap(),None);
    assert_eq!(input.iter().filter(|p|matches!(p.key,crate::native_physics::actors::Key::Tram(key)if key.id()==id)).count(),3);
    assert_eq!(serde_json::to_value(owner.service.actor(id).unwrap()).unwrap(),source,"collision preparation cannot rewrite Source movement");
    let assets=Arc::new(crate::native_physics::bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=crate::native_physics::Scene::new_boxed(7,owner.prepared.index.clone(),assets,crate::native_physics::Limits{shape_bytes:crate::native_physics::R2_SHAPE_BYTES,..Default::default()}).unwrap();
    scene.configure_r2_budget().unwrap();scene.prepare_r2_original(7,None,&input).unwrap();
    let mut riders=Vec::new();scene.run_r2_without_original(7,None,&input,Default::default(),&mut riders).unwrap();
    assert_eq!(scene.steps(),1);assert!(scene.status().owned_bytes<=crate::native_physics::R2_OWNER_RECORD_BYTES);
    let actual=scene.r2_status();
    let drive = scene.r2_tram_drive_status();
    assert_eq!(drive["active"], actual["active"]);
    assert_eq!(drive["tram_readbacks"], actual["tram_readbacks"]);
    let trams: Vec<_> = actual["proxies"].as_array().unwrap().iter()
        .filter(|row| row["key"]["Tram"].is_object()).cloned().collect();
    assert!(trams.len() >= 3);
    assert_eq!(drive["proxies"], serde_json::Value::Array(trams));
    for row in input.iter(){
        let crate::native_physics::actors::Key::Tram(key)=row.key else{continue};
        let body=actual["tram_readbacks"].as_array().unwrap().iter().find(|b|b["key"]["id"]==key.id().0&&b["key"]["part"]==key.part()).unwrap();
        let matrix: [[f64;4];4]=serde_json::from_value(body["matrix"].clone()).unwrap();
        assert!(matrix.into_iter().flatten().zip(row.matrix.into_iter().flatten()).all(|(a,b)|(a-b).abs()<1e-8),"actual rigid proxy must retain its same sealed Source frame");
    }
    let _=scene.take_r2_prop_impacts(7).unwrap();scene.acknowledge_r2(7).unwrap();drop(scene);
    owner.leave().unwrap();assert!(!owner.active());let station=owner.service.actor(id).unwrap().station;
    clock.t+=fixed;owner.controls=Default::default();owner.step(&clock,fixed,at,430.,&Empty,false,&mut||{draws+=1;random.draw()}).unwrap();
    assert!(owner.service.actor(id).unwrap().station>station,"Source rolling E retains the same real detached body");
    eprintln!("actual line9 T15 {id:?}: 37 routes/11163nodes/12181edges, 900 throttle ticks, switch opportunities{switches}, runtime{}B, Graph{}B",owner.retained_bytes(),budget.usage().bytes);
}
