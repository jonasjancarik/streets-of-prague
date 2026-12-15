use super::*;
use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits},support::Support,vehicle::{self,FourWheelClass}};

fn previous<'a,I:Iterator<Item=ContactCandidate<'a>>>(plan:&mut Plan,sources:impl Fn()->I,owned:Option<CityActorId>,primaries:[Option<(&Car,f64)>;2],mut select:impl FnMut(&mut Plan,ContactCandidate<'a>)->Result<(),&'static str>)->Result<(),&'static str>{
    for candidate in sources(){
        if Some(candidate.vehicle.id())==owned||plan.contains(candidate.vehicle.id()){continue;}
        if primaries.into_iter().flatten().any(|(car,height)|contact_reachable(car,Some(height),&candidate.vehicle.car,candidate.vehicle.support.height)){select(plan,candidate)?;}
    }
    let mut head=0;
    while head<plan.len(){
        let id=plan.values[head].ok_or("actual_finite_closure_order")?.id;
        let finite=sources().find(|c|c.vehicle.id()==id).ok_or("actual_finite_closure_owner")?.vehicle;
        for candidate in sources(){let other=candidate.vehicle.id();if Some(other)==owned||plan.contains(other){continue;}
            if contact_reachable(&finite.car,finite.support.height,&candidate.vehicle.car,candidate.vehicle.support.height){select(plan,candidate)?;}
        }head+=1;
    }Ok(())
}
#[derive(Clone,Copy,Debug)]
enum Change{Append,ChooseNext,Clear,Replace,Hole,Reverse,Generation,Noop,MutateErr,SecondErr}
#[derive(Debug,PartialEq)]
struct Outcome{result:Result<(),&'static str>,values:Vec<Option<CityActorId>>,retired:Vec<Option<CityActorId>>,events:Vec<(u8,CityActorId)>}
fn run(change:Change,indexed:bool)->Outcome{ run_roster(change,indexed,false) }
fn run_roster(change:Change,indexed:bool,resident:bool)->Outcome{
    let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&graph,16).unwrap();
    let cars=(0..3).map(|i|{
        let car=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,None).unwrap(),f64::from(i),0.,0.).unwrap();
        let mut support=Support::default();support.height=Some(0.);support.level=Some(0);
        CityVehicle::from_restored_four_wheel(&graph,&ids,car,support,"#123456").unwrap()
    }).collect::<Vec<_>>();
    let old=ids.allocate().unwrap();let old_id=old.id();drop(old);let next=ids.allocate().unwrap();assert_eq!(next.id().slot(),old_id.slot());assert_ne!(next.id(),old_id);
    let mut plan=Plan::default();plan.values[0]=Some(Planned{id:cars[0].id(),intent:None});plan.retired[CAPACITY-1]=Some(old_id);
    let events=std::cell::RefCell::new(Vec::new());let calls=std::cell::Cell::new(0usize);
    let sources=||cars.iter().map(|vehicle|ContactCandidate{vehicle,intent:None,loose:false}).inspect(|c|events.borrow_mut().push((0,c.vehicle.id())));
    let select=|plan:&mut Plan,c:ContactCandidate<'_>|->Result<(),&'static str>{
        events.borrow_mut().push((1,c.vehicle.id()));calls.set(calls.get()+1);
        match change{
            Change::Append=>{let i=plan.len();plan.values[i]=Some(Planned{id:c.vehicle.id(),intent:None});}
            Change::ChooseNext=>{plan.values.fill(None);plan.values[0]=Some(Planned{id:cars[2].id(),intent:None});}
            Change::Clear=>plan.values.fill(None),
            Change::Replace=>{*plan=Plan::default();plan.values[0]=Some(Planned{id:c.vehicle.id(),intent:None});}
            Change::Hole=>{plan.values.fill(None);plan.values[CAPACITY-1]=Some(Planned{id:c.vehicle.id(),intent:None});}
            Change::Reverse=>{let i=plan.len();plan.values[i]=Some(Planned{id:c.vehicle.id(),intent:None});plan.values[..i+1].reverse();}
            Change::Generation=>{plan.values.fill(None);plan.values[0]=Some(Planned{id:next.id(),intent:None});}
            Change::Noop=>{},
            Change::MutateErr=>{plan.values[0]=Some(Planned{id:c.vehicle.id(),intent:None});plan.retired[0]=Some(next.id());return Err("actual_source_refusal");}
            Change::SecondErr=>{let i=plan.len();plan.values[i]=Some(Planned{id:c.vehicle.id(),intent:None});if calls.get()==2{return Err("actual_second_source_refusal");}}
        }Ok(())
    };
    let primary=Car::new(0.,0.,0.);
    let result=if resident{plan.admit_resident_contacts(sources,None,[Some((&primary,0.)),None],select)}else if indexed{plan.admit_contacts(sources,None,[Some((&primary,0.)),None],select)}else{previous(&mut plan,sources,None,[Some((&primary,0.)),None],select)};
    Outcome{result,values:plan.values.iter().map(|v|v.map(|p|p.id)).collect(),retired:plan.retired.to_vec(),events:events.into_inner()}
}
#[test]
fn arbitrary_success_and_error_callbacks_keep_complete_plan_and_source_order(){
    for change in [Change::Append,Change::ChooseNext,Change::Clear,Change::Replace,Change::Hole,Change::Reverse,Change::Generation,Change::Noop,Change::MutateErr,Change::SecondErr]{
        assert_eq!(run(change,false),run(change,true),"callback {change:?}");
        let mut expected = run(change,false);
        let mut snapshot = run_roster(change,false,true);
        // Pure providers are enumerated once. Compare every actual callback.
        expected.events.retain(|(kind,_)| *kind == 1);
        snapshot.events.retain(|(kind,_)| *kind == 1);
        assert_eq!(expected,snapshot,"immutable roster {change:?}");
    }
    assert_eq!(run(Change::Hole,true).result,Err("actual_finite_closure_order"));
    assert_eq!(run(Change::Generation,true).result,Err("actual_finite_closure_owner"));
    assert_eq!(run(Change::MutateErr,true).result,Err("actual_source_refusal"));
}
fn mixed_roster(count:usize)->Vec<CityVehicle>{
    let graph=GraphBudget::new(GraphLimits::default());
    let ids=CityIds::new(&graph,count.max(1)).unwrap();
    (0..count).map(|i|{
        let x=(i%32) as f64 * if i<32 {5.}else{14.};
        let y=(i/32) as f64 * 8.;
        let mut support=Support::default();
        support.height=Some(if i%11==7 {12.}else{0.});
        support.level=Some(0);
        let mut v=if i%3==2{
            let car=Car::from_two_wheel(sop_core::two_wheel::Kind::Moto,x,y,0.).unwrap();
            CityVehicle::from_restored_cycle(&graph,&ids,car,support,"#123456").unwrap()
        }else{
            let car=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,None).unwrap(),x,y,0.).unwrap();
            CityVehicle::from_restored_four_wheel(&graph,&ids,car,support,"#123456").unwrap()
        };
        v.car.vx=(i%8) as f64 * 4.;
        v.car.w=(i%5) as f64 * 0.3;
        if i%7==1 {
            v.car.origin[2]=if i%2==1 {15.}else{0.};
            v.car.external_motion=Some(sop_core::driving::ExternalMotion{
                owner:1,sequence:1,linear_velocity:[-12.,4.,5.],angular_velocity:[1.,2.,3.],
                wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[false;4],
                suspension_length:[0.;4],up:1.,sleeping:false,wheel_count:if i%3==2{2}else{4}
            });
        }
        if i%13==6 { v.support.height=None; }
        v
    }).collect()
}
#[test]
fn resident_sweeps_match_scalar_order_across_heights_speeds_and_overflow(){
    let cars=mixed_roster(513);
    let primary=Car::new(0.,0.,0.);
    let other=Car::new(35.,0.,0.);
    for n in [0,1,16,128,512,513]{
        let sources=||cars[..n].iter().enumerate().map(|(i,vehicle)|ContactCandidate{
            vehicle,intent:if i%3==0{Some(Intent::Police(Some(Controls{throttle:i as f64/513.,..Default::default()})))}else{None},loose:i%2==0});
        let run=|cached:bool|{
            let mut plan=Plan::default();
            let mut order=Vec::new();
            for v in cars[..n].iter().skip(11).step_by(7) {
                let slot=plan.len();plan.values[slot]=Some(Planned{id:v.id(),intent:None});
            }
            let select=|plan:&mut Plan,c:ContactCandidate<'_>|->Result<(),&'static str>{
                let throttle=match c.intent {
                    Some(Intent::Police(Some(input)))=>Some(input.throttle.to_bits()),
                    None=>None,
                    _=>panic!("contact intent changed"),
                };
                order.push((c.vehicle.id(),c.loose,throttle));
                let i=plan.len();
                plan.values[i]=Some(Planned{id:c.vehicle.id(),intent:None});
                Ok(())
            };
            let primaries=[Some((&primary,0.)),Some((&other,12.))];
            let owned=Some(cars[17].id());
            if cached{plan.admit_resident_contacts(sources,owned,primaries,select)}
            else{plan.admit_contacts(sources,owned,primaries,select)}.unwrap();
            if n>1 {assert!(!order.is_empty());}
            (order,plan.ids().collect::<Vec<_>>())
        };
        assert_eq!(run(true),run(false),"resident count {n}");
    }
}
#[test]
fn index_record_invoice_and_actual_cache_boundary_are_unchanged_ceiling(){
    use super::super::{Limits,Scene,R2_OWNER_RECORD_BYTES,NATIVE_R2_PROP_CAPACITY,NATIVE_R2_SOURCE_CHUNKS};
    use sop_world::streaming::{Budget,Cache};
    assert_eq!(CONTACT_MEMBERSHIP_SCRATCH_BYTES,8192 + roster::SCRATCH);
    let shared=Scene::r2_record_capacity_bytes(Limits::default());
    let native=Scene::r2_record_capacity_bytes(Limits{props:NATIVE_R2_PROP_CAPACITY,chunks:NATIVE_R2_SOURCE_CHUNKS,..Default::default()});
    assert!(shared<R2_OWNER_RECORD_BYTES&&native<R2_OWNER_RECORD_BYTES);
    #[cfg(target_pointer_width="64")]
    {
        // 257 u16 car chain heads consume 512 extra bytes after alignment.
        // The prepaid rider Vec retains the same payload. R2's inline
        // header additionally owns the used length and physical capacity.
        let header = 2 * std::mem::size_of::<usize>();
        assert_eq!(header, 16);
        // 32 additional event slots and 32 native query plus pin entries.
        let events = 32 * 104;
        let native_extra = events + 32 * 112;
        // Post-R479 measured R2 layouts. Keep the prior ledger and 19 MiB cap.
        let crowd_revisions=22_576-384;
        let foot_sweep=5_120;
        let loose_cues=11_520;
        let inline_and_contact_growth=8_712;
        // R639 added a world-space fixing bound to each dynamic pair row.
        let fixing_bounds = (super::super::actors::CAPACITY + 2)
            * size_of::<super::super::backend::FixingBounds>();
        assert_eq!(fixing_bounds, 35_968);
        let added=crowd_revisions+foot_sweep+loose_cues+inline_and_contact_growth+fixing_bounds;
        // Exact boxed drains replace the growing wall/intrinsic vectors.
        // On 64-bit, shared saves 350144 bytes. Every additional paid prop
        // has live + drained space for three chassis/landing and two NPC rows.
        let exact_drains = 350_144;
        let per_prop = 2 * (3 * size_of::<Option<super::super::prop_impacts::Receipt>>()
            + 2 * size_of::<Option<super::super::npc_prop_impacts::Event>>());
        assert_eq!(per_prop, 2144);
        let native_rows = (NATIVE_R2_PROP_CAPACITY - super::super::BASE_PROP_CAPACITY) * per_prop;
        assert_eq!(shared, 19_216_401 + roster::SCRATCH + header + events + added - exact_drains);
        assert_eq!(native, 19_227_153 + roster::SCRATCH + header + native_extra + added - exact_drains + native_rows);
        // Keep the entire previously measured auxiliary owner allocation.
        let aggregate = 19_738_124 - 19_231_625 + native;
        assert_eq!(aggregate, 19_733_652 + roster::SCRATCH + header + native_extra + added - exact_drains + native_rows);
        assert!(aggregate < R2_OWNER_RECORD_BYTES);
    }
    let cache=Cache::<()>::new(Budget{cpu_bytes:CONTACT_MEMBERSHIP_SCRATCH_BYTES,..Default::default()}).unwrap();
    let blocker=cache.reserve_temporary_cpu(1).unwrap();assert!(cache.reserve_temporary_cpu(CONTACT_MEMBERSHIP_SCRATCH_BYTES).is_none());drop(blocker);
    let loan=cache.reserve_temporary_cpu(CONTACT_MEMBERSHIP_SCRATCH_BYTES).unwrap();assert_eq!(cache.counts().cpu_bytes,CONTACT_MEMBERSHIP_SCRATCH_BYTES);
    assert_eq!(run(Change::Replace,false),run(Change::Replace,true));drop(loan);assert_eq!(cache.counts().cpu_bytes,0);
}
#[test]
fn actual_contact_closure_and_callback_rebuilds_fit_one_mib_stack(){
    std::thread::Builder::new().name("contact-index-1MiB".into()).stack_size(1024*1024).spawn(||{
        for change in [Change::Append,Change::Replace,Change::Hole,Change::Noop,Change::MutateErr]{assert_eq!(run(change,false),run(change,true));}
    }).unwrap().join().unwrap();
}
