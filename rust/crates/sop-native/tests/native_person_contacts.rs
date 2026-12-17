#[allow(dead_code)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_funicular_passenger.rs"]
mod native_funicular_passenger;
#[allow(dead_code)]
#[path = "../src/native_person_contacts.rs"]
mod native_person_contacts;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
use native_crowd::NativeCrowd;
use native_motion::NativeMotion;
use native_person_contacts::{Event, NativePersonContacts};
use native_traffic::{Candidates, Density, Frame, NativeTraffic, Profile};
use serde_json::{Value, json};
use sop_core::{
    city_identity::CityIds,
    crowd::Wardrobe,
    driving::Car,
    network::{DriveGraph, WalkGraph},
    play::{Game, Ground},
};
struct Grid {
    blocked: bool,
    upper: Option<f64>,
}
#[test]
fn external_person_same_actor_receives_source_knock_crime_push_once() {
    use native_person_contacts::{ExternalKey,ExternalOwner,ExternalPeople,ExternalPerson,Mutation};
    use sop_core::{city_identity::ActorLease,network::NetworkError};
    struct Officer { lease:ActorLease, person:ExternalPerson, order:Vec<&'static str> }
    impl Officer {
        fn key(&self)->ExternalKey{ExternalKey{id:self.lease.id(),owner:ExternalOwner::Officer}}
        fn owns(&self,key:ExternalKey)->Result<(),NetworkError>{if key==self.key(){Ok(())}else{Err(NetworkError::Invalid("foreign officer"))}}
    }
    impl ExternalPeople for Officer {
        fn visit(&self,f:&mut dyn FnMut(ExternalKey)->Result<(),NetworkError>)->Result<(),NetworkError>{f(self.key())}
        fn person(&self,key:ExternalKey)->Option<ExternalPerson>{(key==self.key()).then_some(self.person)}
        fn knock(&mut self,key:ExternalKey,v:[f64;2])->Result<(),NetworkError>{self.owns(key)?;assert_eq!(v,[4.5,2.]);self.person.down=3.;self.order.push("knock");Ok(())}
        fn hit_by_player(&mut self,key:ExternalKey,_:[f64;2],_:&NativeCrowd)->Result<(),NetworkError>{self.owns(key)?;assert_eq!(self.person.down,3.);self.order.push("crime");Ok(())}
        fn push(&mut self,key:ExternalKey,to:[f64;2])->Result<(),NetworkError>{self.owns(key)?;self.person.point=to;self.order.push("push");Ok(())}
    }
    let ground=Grid{blocked:false,upper:None};
    let drive=DriveGraph::default();let ids=CityIds::new(drive.budget(),1024).unwrap();
    let walk=WalkGraph::with_budget(drive.budget().clone());
    let mut crowd=NativeCrowd::new(&walk,ids.clone(),8).unwrap();
    let mut game=Game::default();game.car=Car::new(0.,0.,0.);game.car.vx=5.;game.driving=true;game.refresh_support(&ground);
    let mut traffic=NativeTraffic::new(&drive,ids.clone(),Default::default()).unwrap();let mut off=|_,_|false;
    traffic.initialize(&drive,&ground,&mut frame(&game,&[],&mut off,true),&mut ||0.5,&mut |_|true).unwrap();
    let receipt=traffic.step(&drive,&ground,&mut frame(&game,&[],&mut off,true),&mut ||0.5,&mut |_|true).unwrap();assert!(receipt.updated);
    let motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    let mut officer=Officer{lease:ids.allocate().unwrap(),person:ExternalPerson{point:[0.,0.5],height:0.,down:0.,held:false},order:vec![]};
    let key=officer.key();
    let foreign=ExternalKey{owner:ExternalOwner::Inspector,..key};
    assert!(officer.push(foreign,[99.,99.]).is_err());assert!(officer.order.is_empty());
    let mut small=NativePersonContacts::new(native_person_contacts::Limits{records:2,..Default::default()}).unwrap();
    assert!(small.step_owned_with_people(&mut crowd,&mut game,&traffic,&motion,&ground,1./60.,true,&mut ||panic!("contact is not random"),&mut officer).is_err());
    assert!(officer.order.is_empty());assert_eq!(officer.person.point,[0.,0.5]);
    let mut contacts=NativePersonContacts::new(Default::default()).unwrap();
    contacts.step_owned_with_people(&mut crowd,&mut game,&traffic,&motion,&ground,1./60.,true,&mut ||panic!("contact is not random"),&mut officer).unwrap();
    assert_eq!(officer.order,["knock","crime","push"]);
    assert!(matches!(contacts.events().iter().copied().collect::<Vec<_>>().as_slice(),[Event::PersonCrash{victim:Some(id),car:native_motion::Key::Foreground,point:[0.,0.5],speed:5.,..}] if *id==key.id));
    assert!(matches!(contacts.mutations().iter().copied().collect::<Vec<_>>().as_slice(),[Mutation::ExternalKnock{person,..},Mutation::ExternalPush{..}] if *person==key));
    assert!(ids.is_live(key.id));
    assert!(contacts.step_owned_with_people(&mut crowd,&mut game,&traffic,&motion,&ground,1./60.,true,&mut ||0.5,&mut officer).is_err());
    assert_eq!(officer.order,["knock","crime","push"]);
}
impl Ground for Grid {
    fn height(&self, _: f64, y: f64) -> f64 {
        if y < -0.5 {
            self.upper.unwrap_or(0.)
        } else {
            0.
        }
    }
    fn solid(&self, _: f64, y: f64) -> bool {
        self.blocked && y.abs() > 1.15
    }
}
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-8,
            "{path}: {a}!={b}"
        ),
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (k, v) in a {
                compare(v, &b[k], &format!("{path}.{k}"))
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"))
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn person(p: &sop_core::crowd::Person) -> Value {
    json!({"x":p.x,"y":p.y,"h":p.heading,"vx":p.vx,"vy":p.vy,"z":p.z,"perch":null,"down":null,"state":p.state,"t":p.time,"anim":p.animation})
}
fn walker(game: &Game) -> Value {
    let p = &game.walker;
    json!({"x":p.x,"y":p.y,"h":p.h,"vx":p.vx,"vy":p.vy,"z":p.z,"perch":p.perch,"down":p.down,"state":null,"t":null,"anim":p.animation})
}
fn frame<'a>(
    game: &'a Game,
    edges: &'a [std::sync::Arc<sop_core::network::DriveEdge>],
    off: &'a mut dyn FnMut(f64, f64) -> bool,
    quiet: bool,
) -> Frame<'a> {
    Frame {
        game,
        dt: 1. / 60.,
        clock: 0.,
        density: Density {
            graphics: if quiet {
                0.
            } else {
                1. / f64::from(sop_core::traffic::traffic_wanted(0.).unwrap())
            },
            country: 1.,
            quiet,
        },
        edges: Candidates::Ready(edges),
        offscreen: off,
        profile: Profile::NativeKnownActors,
    }
}
#[test]
fn actual_source_person_pass_matches_leap_push_player_knock_perch_carry_and_throw() {
    let fixture: Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/person-contact.json"
    ))
    .unwrap();
    let traffic_fixture: Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let def = &case["definition"];
        let name = def["name"].as_str().unwrap();
        let npc = def["npc"] == true;
        let ai = def["mode"] == "traffic";
        let ground = Grid {
            blocked: def["blocked"] == true,
            upper: def["gz"].as_f64(),
        };
        let mut drive = DriveGraph::default();
        let _db = drive
            .add_batch(serde_json::from_value(traffic_fixture["raws"].clone()).unwrap())
            .unwrap();
        let edges = vec![drive.edges()[0].clone()];
        let ids = CityIds::new(drive.budget(), 1024).unwrap();
        let mut traffic = NativeTraffic::new(&drive, ids.clone(), Default::default()).unwrap();
        let mut game = Game::default();
        game.car = Car::new(0., 0., 0.);
        game.walker.x = 0.;
        game.walker.y = 0.;
        game.driving = npc && !ai;
        game.refresh_support(&ground);
        let selected = traffic_fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["kind"] == "hatch" && c["mode"] == "ordinary")
            .unwrap();
        let mut draws = 0;
        let mut rng = || {
            let v = selected["random"][draws].as_f64().unwrap_or(0.5);
            draws += 1;
            v
        };
        let mut off = |_, _| false;
        traffic
            .initialize(
                &drive,
                &ground,
                &mut frame(&game, &edges, &mut off, !ai),
                &mut rng,
                &mut |_| true,
            )
            .unwrap();
        let mut walk = WalkGraph::with_budget(drive.budget().clone());
        let _wb=walk.add_batch(serde_json::from_value(json!([{"id":"w","u":"a","v":"b","hw":"footway","width":4,"pts":[[-5,0],[5,0]]}])).unwrap()).unwrap();
        let mut crowd = NativeCrowd::new(&walk, ids.clone(), 1).unwrap();
        if npc {
            crowd
                .prepare_first(&walk, &ground, [0., 0.], Wardrobe::default(), &mut || 0.7)
                .unwrap();
            crowd.admit(&ground, &mut |_| true).unwrap();
        }
        let motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        let mut contacts = NativePersonContacts::new(Default::default()).unwrap();
        for (i, f) in case["frames"].as_array().unwrap().iter().enumerate() {
            let c = &f["car"];
            if !ai {
                game.car.x = c["x"].as_f64().unwrap();
                game.car.y = c["y"].as_f64().unwrap();
                game.car.h = c["h"].as_f64().unwrap();
                game.car.vx = c["vx"].as_f64().unwrap();
                game.car.vy = c["vy"].as_f64().unwrap();
            }
            if i == 0 {
                if npc {
                    let id = crowd.contact_people().next().unwrap().0;
                    crowd
                        .push_contact(
                            id,
                            [
                                f["initial"]["x"].as_f64().unwrap(),
                                f["initial"]["y"].as_f64().unwrap(),
                            ],
                        )
                        .unwrap();
                } else {
                    let p = &f["initial"];
                    game.walker.x = p["x"].as_f64().unwrap();
                    game.walker.y = p["y"].as_f64().unwrap();
                    game.walker.h = p["h"].as_f64().unwrap();
                    game.walker.z = p["z"].as_f64().unwrap();
                    game.walker.down = p["down"].as_f64().unwrap();
                    game.walker.animation = serde_json::from_value(p["anim"].clone()).unwrap();
                }
            }
            let receipt = traffic
                .step(
                    &drive,
                    &ground,
                    &mut frame(&game, &edges, &mut off, !ai),
                    &mut rng,
                    &mut |_| true,
                )
                .unwrap();
            assert!(receipt.updated);
            if ai {
                let id = traffic.agents()[0].vehicle().id();
                let v = traffic.vehicle_mut(id).unwrap();
                v.car.x = c["x"].as_f64().unwrap();
                v.car.y = c["y"].as_f64().unwrap();
                v.car.h = c["h"].as_f64().unwrap();
                v.car.vx = c["vx"].as_f64().unwrap();
                v.car.vy = c["vy"].as_f64().unwrap();
                game.car.x = 500.;
                game.car.y = 500.;
            }
            let r = contacts
                .step(
                    &mut crowd,
                    &mut game,
                    &traffic,
                    &motion,
                    &ground,
                    1. / 60.,
                    true,
                    &mut || 0.7,
                )
                .unwrap();
            assert!(r.updated);
            if npc {
                compare(
                    &person(crowd.contact_people().next().unwrap().1),
                    &f["final"],
                    name,
                );
            } else {
                compare(&walker(&game), &f["final"], name);
                let expected = f["events"].as_array().unwrap();
                let actual: Vec<_> = contacts
                    .events()
                    .iter()
                    .filter_map(|e| match e {
                        Event::PlayerHurt { points } => {
                            Some(json!({"kind":"hurt","points":points}))
                        }
                        Event::PersonCrash {
                            point, speed, mass, ..
                        } => Some(json!({"kind":"crash","speed":speed,"point":point,"mass":mass})),
                        _ => None,
                    })
                    .collect();
                assert_eq!(actual.len(), expected.len(), "{name}");
                for (a, e) in actual.iter().zip(expected) {
                    compare(a, e, name)
                }
                let shake = contacts
                    .events()
                    .iter()
                    .filter_map(|e| {
                        if let Event::Shake { amount } = e {
                            Some(*amount)
                        } else {
                            None
                        }
                    })
                    .next_back()
                    .unwrap_or(0.);
                assert_eq!(shake, f["shake"].as_f64().unwrap(), "{name}");
            }
        }
    }
}
#[test]
fn held_civilian_keeps_lease_and_partial_record_failure_is_fatal_without_replay() {
    let ground = Grid {
        blocked: false,
        upper: None,
    };
    let drive = DriveGraph::default();
    let ids = CityIds::new(drive.budget(), 1024).unwrap();
    let mut walk = WalkGraph::with_budget(drive.budget().clone());
    let receipt = walk
        .add_batch(
            serde_json::from_value(
                json!([{"id":"w","u":"a","v":"b","hw":"footway","width":4,"pts":[[-5,0],[5,0]]}]),
            )
            .unwrap(),
        )
        .unwrap();
    let mut game = Game::default();
    game.driving = true;
    game.car = Car::new(0., 0., 0.);
    game.car.vx = 6.;
    game.refresh_support(&ground);
    let mut crowd = NativeCrowd::new(&walk, ids.clone(), 1).unwrap();
    crowd
        .prepare_first(&walk, &ground, [0., 0.], Wardrobe::default(), &mut || 0.7)
        .unwrap();
    let id = crowd.admit(&ground, &mut |_| true).unwrap().unwrap();
    let mut traffic = NativeTraffic::new(&drive, ids.clone(), Default::default()).unwrap();
    let mut off = |_, _| false;
    traffic
        .initialize(
            &drive,
            &ground,
            &mut frame(&game, &[], &mut off, true),
            &mut || 0.5,
            &mut |_| true,
        )
        .unwrap();
    traffic
        .step(
            &drive,
            &ground,
            &mut frame(&game, &[], &mut off, true),
            &mut || 0.5,
            &mut |_| true,
        )
        .unwrap();
    let motion = NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
    struct Missing;
    impl Ground for Missing {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("no unavailable floor sampling")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            true
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    crowd.prepare_frame(&Missing).unwrap();
    let before = person(crowd.contact_people().next().unwrap().1);
    let mut held = NativePersonContacts::new(Default::default()).unwrap();
    let receipt_held = held
        .step(
            &mut crowd,
            &mut game,
            &traffic,
            &motion,
            &ground,
            1. / 60.,
            true,
            &mut || panic!("held actors consume no random"),
        )
        .unwrap();
    assert_eq!(receipt_held.held, 1);
    assert!(held.mutations().is_empty());
    assert_eq!(person(crowd.contact_people().next().unwrap().1), before);
    assert!(ids.is_live(id));
    crowd
        .update(
            &walk,
            &ground,
            &game,
            &traffic,
            &motion,
            1. / 60.,
            false,
            1.,
            false,
            &mut || panic!("false receipt random"),
            &mut |_, _| true,
        )
        .unwrap();
    crowd.prepare_frame(&ground).unwrap();
    let mut contacts = NativePersonContacts::new(native_person_contacts::Limits {
        records: 1,
        ..Default::default()
    })
    .unwrap();
    let mut draws = 0;
    let mut random = || {
        draws += 1;
        0.7
    };
    assert!(
        contacts
            .step(
                &mut crowd,
                &mut game,
                &traffic,
                &motion,
                &ground,
                1. / 60.,
                true,
                &mut random
            )
            .is_err()
    );
    assert!(contacts.fault().is_some());
    assert_eq!(contacts.mutations().len(), 1);
    assert!(
        matches!(contacts.mutations()[0],native_person_contacts::Mutation::CivilianLeap{person,..}if person==id)
    );
    assert_eq!(
        person(crowd.contact_people().next().unwrap().1)["y"],
        before["y"]
    );
    assert!(
        contacts
            .step(
                &mut crowd,
                &mut game,
                &traffic,
                &motion,
                &ground,
                1. / 60.,
                true,
                &mut || panic!("poisoned pass never retries")
            )
            .is_err()
    );
    assert_eq!(draws, 1);
    assert!(ids.is_live(id));
    walk.release(receipt).unwrap();
}

#[test]
fn rail_self_contact_uses_source_radius_knock_hurt_and_same_owner_without_rng(){
    use native_person_contacts::{PeopleHost,ExternalKey,ExternalPerson,Mutation};
    use native_motion::trams::{TramKey,TramBody};
    use sop_core::{network::NetworkError,trams::{Part,TramId}};
    struct Owner(Game);
    impl PeopleHost for Owner{
        type Host=Game;fn host(&self)->&Game{&self.0}fn host_mut(&mut self)->&mut Game{&mut self.0}
        fn visit(&self,_:&mut dyn FnMut(ExternalKey)->Result<(),NetworkError>)->Result<(),NetworkError>{Ok(())}
        fn person(&self,_:ExternalKey)->Option<ExternalPerson>{None}
        fn knock(&mut self,_:ExternalKey,_:[f64;2])->Result<(),NetworkError>{panic!("no external person")}
        fn push(&mut self,_:ExternalKey,_:[f64;2])->Result<(),NetworkError>{panic!("no external person")}
        fn hit_by_player(&mut self,_:ExternalKey,_:[f64;2],_:&NativeCrowd,_:&mut dyn FnMut()->f64)->Result<(),NetworkError>{panic!("no crime from passenger tram")}
    }
    let ground=Grid{blocked:false,upper:None};let drive=DriveGraph::default();let ids=CityIds::new(drive.budget(),32).unwrap();let walk=WalkGraph::with_budget(drive.budget().clone());let mut crowd=NativeCrowd::new(&walk,ids.clone(),8).unwrap();
    let mut game=Game::default();game.car=Car::new(100.,100.,0.);game.walker.x=0.;game.walker.y=0.5;game.refresh_support(&ground);
    let mut traffic=NativeTraffic::new(&drive,ids,Default::default()).unwrap();let mut off=|_,_|false;
    traffic.initialize(&drive,&ground,&mut frame(&game,&[],&mut off,true),&mut||0.5,&mut|_|true).unwrap();traffic.step(&drive,&ground,&mut frame(&game,&[],&mut off,true),&mut||0.5,&mut|_|true).unwrap();
    let motion=NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();let scope=std::sync::Arc::new(());let parts=[-10.45,0.,10.45].map(|x|Part{x,y:0.,angle:0.});
    let bodies=[TramBody{key:TramKey::new(scope.clone(),3,TramId(4)),point:[0.,0.],velocity:[0.,4.],height:Some(0.),circles:[[0.;2];21],parts,heights:[Some(0.);3],shove:[None;64],shove_count:0}];
    let mut owner=Owner(game);let mut small=NativePersonContacts::new(native_person_contacts::Limits{records:2,..Default::default()}).unwrap();let before=serde_json::to_value(&owner.0).unwrap();
    assert!(small.step_owner_with_trams(&mut crowd,&mut owner,&traffic,&motion,&ground,1./60.,true,&mut||panic!("tram contact draws no RNG"),Some(native_motion::trams::Frame::new(&scope,3,1,&bodies,None))).is_err());assert_eq!(serde_json::to_value(&owner.0).unwrap(),before);
    let mut contacts=NativePersonContacts::new(Default::default()).unwrap();contacts.step_owner_with_trams(&mut crowd,&mut owner,&traffic,&motion,&ground,1./60.,true,&mut||panic!("tram contact draws no RNG"),Some(native_motion::trams::Frame::new(&scope,3,1,&bodies,None))).unwrap();
    assert_eq!([owner.0.walker.x,owner.0.walker.y],[0.,1.6]);assert!(owner.0.walker.down>0.);assert!(matches!(contacts.events().iter().copied().collect::<Vec<_>>().as_slice(),[Event::PlayerHurt{points:15.},Event::Shake{amount:0.8}]));assert!(matches!(contacts.mutations().iter().copied().collect::<Vec<_>>().as_slice(),[Mutation::TramPlayerPush{tram:TramId(4),..},Mutation::TramPlayerKnock{tram:TramId(4),velocity:[0.,6.]}]));
}
