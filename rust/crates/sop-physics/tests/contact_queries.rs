//! Focused real Source geometry/query contracts; no game/device qualification.
use sop_physics::driver::{contact_radius,contact_reachable,contact_query_reachable};
use sop_core::{driving::Car,vehicle::{self,FourWheelClass}};

#[test]
fn source_circle_query_keeps_its_dormant_owner_across_vertical_rigid_motion(){
    use sop_core::driving::{ExternalMotion,body_contact};
    // Existing R1981076/1077 Source profiles/XY/headings. The vertical
    // readback variants isolate the query contract; they are not the
    // unidentified pair from the historical3032-tick failure.
    let mut a=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,Some("Schade|Regia|2.0 T")).unwrap(),-4192.136836468716,2240.7588303204534,-0.062318787974713574).unwrap();
    let mut b=Car::from_profile(vehicle::profile(FourWheelClass::Hatch,Some("Hanbit|Dalia|1.4")).unwrap(),-4189.955582437952,2238.828299085592,-0.05717939982919919).unwrap();
    a.external_motion=Some(ExternalMotion{owner:2,sequence:853,linear_velocity:[0.;3],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[false;4],suspension_length:[0.;4],up:1.,sleeping:false,wheel_count:4});
    a.origin=[a.x,a.y,0.];
    assert!(body_contact::touching(&a.collision_circles().unwrap(),&b.collision_circles().unwrap()));
    assert!(contact_reachable(&a,Some(0.),&b,Some(0.)));
    a.origin[2]=12.;
    for car in [&a,&b] {
        let d=car.dimensions();let r=(d.length*d.length/4.+d.width*d.width/4.+d.height*d.height).sqrt();
        let spin=car.external_motion.map_or(car.w.abs(),|v|glam::DVec3::from_array(v.angular_velocity).length());
        let speed=car.external_motion.map_or(car.speed(),|v|glam::DVec3::from_array(v.linear_velocity).length());
        let previous=r+(2.5*speed+spin*r)/60.+0.05;assert_eq!(contact_radius(car).to_bits(),previous.to_bits(),"physical radius arithmetic order remains exact");
    }
    let before=(serde_json::to_value(&a).unwrap(),serde_json::to_value(&b).unwrap());
    assert!(!contact_reachable(&a,Some(0.),&b,Some(0.)),"separate live 3D bodies do not invent a physical contact");
    assert!(!body_contact::apart(Some(0.),Some(0.)));
    assert!(body_contact::touching(&a.collision_circles().unwrap(),&b.collision_circles().unwrap()),"the actual legacy Source query still touches");
    assert!(contact_query_reachable(&a,Some(0.),&b,Some(0.)),"admit the queried canonical owner before its strict dormant guard");
    assert!(contact_query_reachable(&b,Some(0.),&a,Some(0.)));
    assert!(contact_query_reachable(&a,None,&b,Some(0.)),"unknown query floor stays conservative");
    assert!(!contact_query_reachable(&a,Some(0.),&b,Some(-12.)),"actual different floors and distant 3D bodies still separate");
    assert!(contact_query_reachable(&a,Some(0.),&b,Some(12.)),"a real 3D contact survives different legacy floor hints");
    assert_eq!((serde_json::to_value(&a).unwrap(),serde_json::to_value(&b).unwrap()),before);
    b.x=a.x+contact_radius(&a)+contact_radius(&b)-0.01;b.y=a.y;
    assert!(!body_contact::touching(&a.collision_circles().unwrap(),&b.collision_circles().unwrap()));
    assert!(!contact_query_reachable(&a,Some(0.),&b,Some(0.)),"separate Source footprints must not form a flattened-sphere chain");
    b.x=a.x+(a.dimensions().length+b.dimensions().length)/2.+0.15;b.y=a.y;
    assert!(!contact_query_reachable(&a,Some(0.),&b,Some(0.)),"stationary separated Source queries stay separate");
    a.external_motion.as_mut().unwrap().linear_velocity=[12.,0.,0.];
    assert!(contact_query_reachable(&a,Some(0.),&b,Some(0.)),"a real fixed-step sweep still protects an approaching query");
    a.external_motion.as_mut().unwrap().linear_velocity=[0.;3];
    b.x+=100.;assert!(!contact_query_reachable(&a,Some(0.),&b,Some(0.)),"far bodies retain the cheap broad rejection");
}

#[test]
fn pitched_readback_can_leave_a_held_heading_in_one_step() {
    use sop_core::driving::{ExternalMotion,body_contact};
    let mut a=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,Some("Schade|Regia|2.0 T")).unwrap(),0.,0.,0.).unwrap();
    let mut b=Car::from_profile(vehicle::profile(FourWheelClass::Hatch,Some("Hanbit|Dalia|1.4")).unwrap(),0.,0.,0.).unwrap();
    b.y=a.dimensions().length/2.+b.collision_radius()-0.05;
    a.origin=[0.,0.,12.];
    // Forward was vertical. Its horizontal projection now points north,
    // but the last reliable heading remains east until it exceeds 0.15.
    a.pitch=0.149_f64.acos();
    a.external_motion=Some(ExternalMotion{owner:2,sequence:2293,linear_velocity:[0.;3],angular_velocity:[-0.3,0.,0.],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[false;4],suspension_length:[0.;4],up:0.,sleeping:false,wheel_count:4});
    assert!(!body_contact::touching(&a.collision_circles().unwrap(),&b.collision_circles().unwrap()));
    assert!(!contact_reachable(&a,Some(0.),&b,Some(0.)));
    assert!(contact_query_reachable(&a,Some(0.),&b,Some(0.)));
    assert!(contact_query_reachable(&b,Some(0.),&a,Some(0.)));
    assert!(!contact_query_reachable(&a,Some(0.),&b,Some(-4.)));
    a.pitch-=0.3/60.;
    assert!(a.pitch.cos()>0.15);
    a.h=std::f64::consts::FRAC_PI_2;
    assert!(body_contact::touching(&a.collision_circles().unwrap(),&b.collision_circles().unwrap()));
}
