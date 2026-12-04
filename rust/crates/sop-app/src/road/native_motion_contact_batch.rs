//! Actual car-only receipt storage/lifetime checks. No simulator or RNG runs here.
use super::*;
use sop_core::{city_identity::CityIds,network::GraphBudget};
fn payload(source:Key,other:Key,n:usize)->CarContact{
    let x=n as f64+0.25;
    CarContact{source,other,response:if n.is_multiple_of(2){ExternalResponse::AlreadySolved}else{ExternalResponse::LegacyRelay},
        contact:Contact{hit:x,point:[x,-x],normal:[1.,0.],impulse:true},impulse:[x*2.,-x],incoming_velocity:[x+3.,x+4.],other_velocity:[x+5.,x+6.]}
}
#[test]
fn full_real_car_id_union_fits_exact_private_tables_and_keeps_order_through_retirement(){
    let budget=GraphBudget::new(Default::default());
    let ids=CityIds::new(&budget,contact_capacity::HOST_CAR_BODIES).unwrap();
    // One foreground, one actual owned City body, all32 road/16 cop and the reserved4medical/4fire slots.
    let mut vehicles:Vec<_>=(0..contact_capacity::HOST_CAR_BODIES-1).map(|i|
        CityVehicle::from_restored_four_wheel(&budget,&ids,sop_core::driving::Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van,None).unwrap(),i as f64*10.,0.,0.).unwrap(),Default::default(),"#123456").unwrap()).collect();
    // The fixture uses genuine canonical Van bodies; the storage contract is class-independent.
    let keys:Vec<_>=std::iter::once(Key::Foreground).chain(vehicles.iter().map(|v|Key::City(v.id()))).collect();
    let mut records=Vec::new();for i in 0..keys.len(){for j in i+1..keys.len(){records.push(payload(keys[i],keys[j],records.len()));}}
    assert_eq!(keys.len(),contact_capacity::HOST_CAR_BODIES);assert_eq!(records.len(),EXTERNAL_CONTACT_CAPACITY);
    let mut motion=NativeMotion::new(Limits{slots:128,loose:contact_capacity::HOST_CAR_BODIES,events:EXTERNAL_CONTACT_CAPACITY,..Default::default()}).unwrap();
    motion.prepare_external_capacity().unwrap();motion.preflight_external_contacts(EXTERNAL_CONTACT_CAPACITY).unwrap();
    let capacities=(motion.external_contacts.capacity(),motion.external_scratch.capacity());
    motion.queue_car_contacts_iter(11,7,records.iter().copied().map(Some)).unwrap();
    assert_eq!(motion.last_external,Some((11,7)));assert!(motion.external_scratch.is_empty());
    assert_eq!((motion.external_contacts.capacity(),motion.external_scratch.capacity()),capacities);
    for (stored,want)in motion.external_contacts.iter().flatten().zip(&records){
        assert_eq!((stored.source,stored.other,stored.contact,stored.impulse,stored.incoming_velocity,stored.other_velocity),
            (want.source,want.other,want.contact,want.impulse,want.incoming_velocity,want.other_velocity));
        assert_eq!(matches!(stored.response,ExternalResponse::AlreadySolved),matches!(want.response,ExternalResponse::AlreadySolved));
    }
    let removed=vehicles.remove(0);let old=removed.id();drop(removed);motion.retire_external_body(Key::City(old));
    assert_eq!(motion.counters.external_retired_before_effects,keys.len()-1);
    let replacement=CityVehicle::from_restored_four_wheel(&budget,&ids,sop_core::driving::Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van,None).unwrap(),0.,20.,0.).unwrap(),Default::default(),"#123456").unwrap();
    assert_eq!(replacement.id().slot(),old.slot());assert_ne!(replacement.id().generation(),old.generation());
    assert!(!motion.external_contacts.iter().flatten().any(|r|r.source==Key::City(replacement.id())||r.other==Key::City(replacement.id())));
    motion.retire_external_body(Key::City(old));assert_eq!(motion.counters.external_retired_before_effects,keys.len()-1);
    assert_eq!(motion.queue_car_contacts_iter(11,8,std::iter::empty()),Err(Error::Sequence));
    assert_eq!(motion.last_external,Some((11,7)));
    for v in vehicles.drain(..){let id=v.id();drop(v);motion.retire_external_body(Key::City(id));}
    assert!(!motion.has_external_contacts());assert_eq!(motion.counters.external_retired_before_effects,records.len());
    assert_eq!(motion.queue_car_contacts_iter(11,7,std::iter::empty()),Err(Error::Sequence));
    motion.queue_car_contacts_iter(11,8,std::iter::once(Some(payload(Key::Foreground,Key::City(replacement.id()),0)))).unwrap();
    assert_eq!(motion.last_external,Some((11,8)));
    let replacement_id=replacement.id();drop(replacement);motion.retire_external_body(Key::City(replacement_id));
    assert!(!motion.has_external_contacts());assert_eq!(ids.available(),contact_capacity::HOST_CAR_BODIES);
    assert_eq!(std::mem::size_of::<Option<CarContact>>(),128);
    eprintln!("production car-only contact payload={} explicit_input={} pairs={} two_tables={} old_conservative={} saved={}",std::mem::size_of::<Option<CarContact>>(),std::mem::size_of::<Option<ExternalContact>>(),EXTERNAL_CONTACT_CAPACITY,
        (capacities.0+capacities.1)*std::mem::size_of::<Option<CarContact>>(),2*2278*192,2*2278*192-(capacities.0+capacities.1)*std::mem::size_of::<Option<CarContact>>());
}
#[test]
fn rejected_stamp_invalid_prefix_and_pending_fall_cannot_replace_sealed_batch(){
    let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,1).unwrap();let lease=ids.allocate().unwrap();let id=lease.id();
    let mut motion=NativeMotion::new(Limits::default()).unwrap();let good=payload(Key::Foreground,Key::City(id),0);
    let explicit=ExternalContact{source:good.source,other:good.other,owner:3,sequence:8,contact:good.contact,impulse:good.impulse,response:good.response,incoming_velocity:good.incoming_velocity,other_velocity:good.other_velocity};
    assert_eq!(motion.queue_external_contacts(3,9,&[Some(explicit)]),Err(Error::Invalid));
    assert!(motion.external_contacts.iter().all(Option::is_none)&&motion.external_scratch.is_empty()&&motion.last_external.is_none());
    let mut bad=good;bad.contact.point[0]=f64::NAN;
    assert_eq!(motion.queue_car_contacts_iter(3,9,[Some(good),Some(bad)].into_iter()),Err(Error::Invalid));
    assert!(motion.external_scratch.is_empty()&&motion.last_external.is_none());
    assert_eq!(motion.queue_car_contacts_iter(3,9,[Some(good),Some(good)].into_iter()),Err(Error::Invalid));
    assert!(motion.external_scratch.is_empty()&&motion.last_external.is_none());
    motion.queue_car_contacts_iter(3,9,std::iter::empty()).unwrap();
    motion.queue_external_falls(3,9,std::iter::once((id,[1.,2.]))).unwrap();
    assert_eq!(motion.queue_car_contacts_iter(3,10,std::iter::empty()),Err(Error::Sequence));
    assert_eq!(motion.last_external,Some((3,9)));assert_eq!(motion.external_falls[0],Some((id,[1.,2.])));
    drop(lease);motion.retire_external_body(Key::City(id));assert!(!motion.has_external_contacts());
    motion.queue_car_contacts_iter(3,10,std::iter::empty()).unwrap();assert_eq!(motion.last_external,Some((3,10)));
}
