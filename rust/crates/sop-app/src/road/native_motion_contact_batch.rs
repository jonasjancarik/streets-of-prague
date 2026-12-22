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
    let ids=CityIds::new(&budget,contact_capacity::CARS).unwrap();
    // The full current Source namespace includes the actual owned City car.
    // Its lease is removed from peers, never an additional 1,025th City body.
    let mut vehicles:Vec<_>=(0..contact_capacity::CARS).map(|i|
        CityVehicle::from_restored_four_wheel(&budget,&ids,sop_core::driving::Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van,None).unwrap(),i as f64*10.,0.,0.).unwrap(),Default::default(),"#123456").unwrap()).collect();
    // The fixture uses genuine canonical Van bodies; the storage contract is class-independent.
    let mut motion=NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let owned=vehicles.pop().unwrap();let owned_id=owned.id();
    let transfer=motion.reserve_control_return(owned).unwrap_or_else(|r|panic!("actual City return reservation: {:?}",r.error));
    let keys:Vec<_>=std::iter::once(Key::Foreground).chain(std::iter::once(Key::City(owned_id))).chain(vehicles.iter().map(|v|Key::City(v.id()))).collect();
    assert_eq!(ids.available(),0);assert_eq!(keys.len(),contact_capacity::CARS+1);
    assert_eq!(keys.iter().filter(|k|**k==Key::City(owned_id)).count(),1);
    assert!(vehicles.iter().all(|v|v.id()!=owned_id));
    // Exactly the sparse receipt envelope, with every full ID represented.
    // Original/City spokes precede distinct neighbouring City pairs, in the
    // supplied source order. No full Cartesian body product is materialized.
    let mut records:Vec<_>=keys.iter().skip(1).map(|&key|payload(Key::Foreground,key,0)).collect();
    let extra=EXTERNAL_CONTACT_CAPACITY-records.len();assert!(extra<keys.len()-1);
    for i in 1..=extra{records.push(payload(keys[i],keys[i+1],records.len()));}
    for (n,record) in records.iter_mut().enumerate(){*record=payload(record.source,record.other,n);}
    assert_eq!(records.len(),EXTERNAL_CONTACT_CAPACITY);
    motion.prepare_external_capacity().unwrap();motion.preflight_external_contacts(EXTERNAL_CONTACT_CAPACITY).unwrap();
    let capacities=(motion.external_contacts.capacity(),motion.external_scratch.capacity());
    assert_eq!(capacities,(EXTERNAL_CONTACT_CAPACITY,EXTERNAL_CONTACT_CAPACITY));
    assert_eq!(motion.reserved_returns(),1);
    // The same real owned lease may be loose or reserved; neither phase makes
    // every additional contact consume another City slot.
    motion.return_controlled(transfer).unwrap_or_else(|r|panic!("actual City return: {:?}",r.error));
    assert_eq!(motion.loose.len(),1);assert_eq!(motion.reserved_returns(),0);
    motion.preflight_external_contacts(EXTERNAL_CONTACT_CAPACITY).unwrap();
    let transfer=motion.take_for_control(owned_id).unwrap();
    assert_eq!(motion.loose.len(),0);assert_eq!(motion.reserved_returns(),1);
    motion.preflight_external_contacts(EXTERNAL_CONTACT_CAPACITY).unwrap();
    assert_eq!(motion.preflight_external_contacts(EXTERNAL_CONTACT_CAPACITY+1),Err(Error::Limit));
    let mut smaller=NativeMotion::with_graph(Limits{loose:contact_capacity::CARS-1,..Default::default()}, &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    smaller.prepare_external_capacity().unwrap();
    assert_eq!(smaller.preflight_external_contacts(EXTERNAL_CONTACT_CAPACITY),Err(Error::Limit));
    smaller.preflight_external_contacts(contact_capacity::CARS-1).unwrap();
    drop(smaller);
    motion.queue_car_contacts_iter(11,7,records.iter().copied().map(Some)).unwrap();
    assert_eq!(motion.last_external,Some((11,7)));assert!(motion.external_scratch.is_empty());
    assert_eq!((motion.external_contacts.capacity(),motion.external_scratch.capacity()),capacities);
    let assert_order=|motion:&NativeMotion,retired:Option<Key>|{
        let wanted:Vec<_>=records.iter().filter(|r|retired.is_none_or(|key|r.source!=key&&r.other!=key)).collect();
        assert_eq!(motion.external_contacts.iter().flatten().count(),wanted.len());
        for (stored,want)in motion.external_contacts.iter().flatten().zip(wanted){
            assert_eq!((stored.source,stored.other,stored.contact,stored.impulse,stored.incoming_velocity,stored.other_velocity),
                (want.source,want.other,want.contact,want.impulse,want.incoming_velocity,want.other_velocity));
            assert_eq!(matches!(stored.response,ExternalResponse::AlreadySolved),matches!(want.response,ExternalResponse::AlreadySolved));
        }
    };
    assert_order(&motion,None);
    let removed=vehicles.remove(0);let old=removed.id();drop(removed);motion.retire_external_body(Key::City(old));
    let degree=records.iter().filter(|r|r.source==Key::City(old)||r.other==Key::City(old)).count();
    assert_eq!(degree,3);assert_eq!(motion.counters.external_retired_before_effects,degree);
    assert_order(&motion,Some(Key::City(old)));
    assert_eq!(motion.external_contacts.len(),records.len());
    let replacement=CityVehicle::from_restored_four_wheel(&budget,&ids,sop_core::driving::Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van,None).unwrap(),0.,20.,0.).unwrap(),Default::default(),"#123456").unwrap();
    assert_eq!(replacement.id().slot(),old.slot());assert_ne!(replacement.id().generation(),old.generation());
    assert!(!motion.external_contacts.iter().flatten().any(|r|r.source==Key::City(replacement.id())||r.other==Key::City(replacement.id())));
    motion.retire_external_body(Key::City(old));assert_eq!(motion.counters.external_retired_before_effects,degree);
    assert_eq!(motion.queue_car_contacts_iter(11,8,std::iter::empty()),Err(Error::Sequence));
    assert_eq!(motion.last_external,Some((11,7)));
    for v in vehicles.drain(..){let id=v.id();drop(v);motion.retire_external_body(Key::City(id));}
    assert_eq!(motion.external_contacts.iter().flatten().count(),1);
    drop(transfer);motion.retire_external_body(Key::City(owned_id));
    assert!(!motion.has_external_contacts());assert_eq!(motion.counters.external_retired_before_effects,records.len());
    assert_eq!(motion.queue_car_contacts_iter(11,7,std::iter::empty()),Err(Error::Sequence));
    motion.queue_car_contacts_iter(11,8,std::iter::once(Some(payload(Key::Foreground,Key::City(replacement.id()),0)))).unwrap();
    assert_eq!(motion.last_external,Some((11,8)));
    let replacement_id=replacement.id();drop(replacement);motion.retire_external_body(Key::City(replacement_id));
    assert!(!motion.has_external_contacts());assert_eq!(ids.available(),contact_capacity::CARS);
    assert_eq!((motion.external_contacts.capacity(),motion.external_scratch.capacity()),capacities);
    assert_eq!(std::mem::size_of::<Option<CarContact>>(),128);
    eprintln!("production car-only contact payload={} explicit_input={} pairs={} two_tables={} old_conservative={} saved={}",std::mem::size_of::<Option<CarContact>>(),std::mem::size_of::<Option<ExternalContact>>(),EXTERNAL_CONTACT_CAPACITY,
        (capacities.0+capacities.1)*std::mem::size_of::<Option<CarContact>>(),2*2278*192,2*2278*192-(capacities.0+capacities.1)*std::mem::size_of::<Option<CarContact>>());
}
#[test]
fn rejected_stamp_invalid_prefix_and_pending_fall_cannot_replace_sealed_batch(){
    let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,1).unwrap();let lease=ids.allocate().unwrap();let id=lease.id();
    let mut motion=NativeMotion::with_graph(Limits::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();let good=payload(Key::Foreground,Key::City(id),0);
    let explicit=ExternalContact{source:good.source,other:good.other,owner:3,sequence:8,contact:good.contact,impulse:good.impulse,response:good.response,incoming_velocity:good.incoming_velocity,other_velocity:good.other_velocity};
    assert_eq!(motion.queue_external_contacts(3,9,&[Some(explicit)]),Err(Error::Invalid));
    assert!(motion.external_contacts.iter().all(Option::is_none)&&motion.external_scratch.is_empty()&&motion.last_external.is_none());
    let mut bad=good;bad.contact.point[0]=f64::NAN;
    assert_eq!(motion.queue_car_contacts_iter(3,9,[Some(good),Some(bad)].into_iter()),Err(Error::Invalid));
    assert!(motion.external_scratch.is_empty()&&motion.last_external.is_none());
    assert_eq!(motion.queue_car_contacts_iter(3,9,[Some(good),Some(good)].into_iter()),Err(Error::Invalid));
    assert!(motion.external_scratch.is_empty()&&motion.last_external.is_none());
    motion.queue_car_contacts_iter(3,9,std::iter::empty()).unwrap();
    let base = motion.external_falls.as_ptr();
    motion.queue_external_falls(3, 9, std::iter::empty()).unwrap();
    assert!(motion.external_falls.is_empty());
    assert_eq!(motion.queue_external_falls(3, 9, [(id, [1., 2.]); 2].into_iter()), Err(Error::Limit));
    assert!(!motion.has_external_contacts());
    assert_eq!(motion.queue_external_falls(3, 9, [(id, [f64::NAN, 1.])].into_iter()), Err(Error::Limit));
    assert!(motion.external_falls.is_empty());
    motion.queue_external_falls(3,9,std::iter::once((id,[1.,2.]))).unwrap();
    assert_eq!(motion.external_falls.len(), 1);
    assert_eq!(motion.external_falls.as_ptr(), base);
    assert_eq!(motion.queue_external_falls(3, 9, std::iter::empty()), Err(Error::Sequence));
    assert_eq!(motion.queue_car_contacts_iter(3,10,std::iter::empty()),Err(Error::Sequence));
    assert_eq!(motion.last_external,Some((3,9)));assert_eq!(motion.external_falls[0],Some((id,[1.,2.])));
    drop(lease);motion.retire_external_body(Key::City(id));assert!(!motion.has_external_contacts());
    motion.queue_car_contacts_iter(3,10,std::iter::empty()).unwrap();assert_eq!(motion.last_external,Some((3,10)));
}
