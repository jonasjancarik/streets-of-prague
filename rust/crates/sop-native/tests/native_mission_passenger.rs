#[allow(dead_code)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[allow(dead_code)]
#[path = "../src/native_mission_handoff.rs"]
mod native_mission_handoff;
#[allow(dead_code)]
#[path = "../src/native_mission_passenger.rs"]
mod native_mission_passenger;
#[allow(dead_code)]
#[path = "../src/native_mission_ready.rs"]
mod native_mission_ready;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
mod native_player_vehicle { pub use sop_app::road_player::OriginalRetired; }
use native_crowd::NativeCrowd;
use native_mission_passenger::{ActualCar, Context, NativeMissionPassenger, RenderReady};
use native_motion::Key;
use sop_core::{
    city_identity::CityIds,
    crowd::{Person, Wardrobe},
    driving::Car,
    money::{MoneyEvent, Wallet},
    network::{RawStreetEdge, WalkGraph},
    play::Ground,
    taxi_mission::{
        self as tm, Error, Host, Input, Key as JobKey, Outcome, PassengerStep, Place, Places,
        Progress, TaxiMission, Vehicle,
    },
    vehicle::{self, FourWheelClass},
};
use std::{cell::Cell, sync::Arc};
struct World {
    missing: Cell<bool>,
    blocked: Cell<bool>,
}
impl Ground for World {
    fn ready(&self, _: f64, _: f64) -> bool {
        !self.missing.get()
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        assert!(self.ready(x, y));
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        self.blocked.get()
    }
}
struct Ready {
    accept: bool,
    person: bool,
}
impl RenderReady for Ready {
    fn preflight_people(&mut self, required: usize) -> Result<(), Error> {
        self.preflight()?;
        if required > 16 {
            Err(Error::Unready("fixture aggregate picture capacity"))
        } else {
            Ok(())
        }
    }
    fn preflight(&mut self) -> Result<(), Error> {
        if self.accept {
            Ok(())
        } else {
            Err(Error::Unready("real source figure bank"))
        }
    }
    fn person(&mut self, _: &Person) -> bool {
        self.person
    }
}
struct PlanHost(Arc<Places>, Option<sop_core::foot_courier::Walk>);
impl Host<Key> for PlanHost {
    type Dialog = ();
    fn hospitals(&mut self)->Result<Arc<Places>,Error>{Places::new(Vec::new())}
    fn places(&mut self) -> Result<Arc<Places>, Error> {
        Ok(self.0.clone())
    }
    fn rng(&mut self) -> Result<f64, Error> {
        Ok(0.)
    }
    fn pubs_standing(&mut self) -> Result<f64, Error> {
        Ok(0.)
    }
    fn classic_courier(&mut self) -> Result<(), Error> {
        Ok(())
    }
    fn courier_walk(&mut self) -> Result<Option<sop_core::foot_courier::Walk>, Error> {
        Ok(self.1.take())
    }
    fn preflight_accept(&mut self, _: &tm::Plan, _: bool) -> Result<(), Error> {
        Err(Error::Unready("test only prepares plan"))
    }
    fn cargo_burnt(&mut self, _: Key) -> Result<bool, Error> {
        unreachable!()
    }
    fn begin_dialog(&mut self, _: u64, _: &tm::Plan, _: &[&str]) -> Result<(), Error> {
        unreachable!()
    }
    fn dialog_finished(&mut self, _: &()) -> Result<bool, Error> {
        unreachable!()
    }
    fn end_dialog(&mut self, _: ()) -> Result<(), Error> {
        unreachable!()
    }
    fn passenger_tick(
        &mut self,
        _: u64,
        _: PassengerStep,
        _: &tm::Plan,
        _: Option<Key>,
        _: f64,
    ) -> Result<Outcome<Key>, Error> {
        unreachable!()
    }
    fn passenger_end(&mut self, _: u64, _: PassengerStep) -> Result<(), Error> {
        unreachable!()
    }
    fn on_earn(&mut self, _: &Wallet, _: MoneyEvent<'_>, _: Progress) {
        unreachable!()
    }
}
fn plan() -> TaxiMission<Key, ()> {
    let mut m = TaxiMission::new(Progress::default()).unwrap();
    let mut h = PlanHost(
        Places::new(vec![
            Place {
                name: "source test pickup".into(),
                x: 0.,
                y: 0.,
            },
            Place {
                name: "source test destination".into(),
                x: 600.,
                y: 0.,
            },
        ])
        .unwrap(),
        None,
    );
    m.key(
        JobKey::J,
        Input {
            me: [-100., 0.],
            vehicle: Some(Vehicle::Taxi),
            car: Some(tm::Car {
                key: Key::Foreground,
            }),
            busy: false,
            allowed: true,
        },
        &mut h,
    )
    .unwrap();
    m
}
fn graph() -> (WalkGraph, sop_core::network::WalkBatch) {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/crowd.json")).unwrap();
    let raw: Vec<RawStreetEdge> =
        serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap();
    let mut g = WalkGraph::default();
    let b = g.add_batch(raw).unwrap();
    (g, b)
}
fn car() -> Car {
    Car::from_profile(
        vehicle::profile(FourWheelClass::Taxi, Some("Schade|Avanta|1.5 T")).unwrap(),
        8.,
        0.,
        0.,
    )
    .unwrap()
}

#[test]
fn retained_picture_requires_actual_same_cpu_model_parts_and_look_without_opening_gpu_admission() {
    use sop_world::models::{Model, figure_parts::PreparedFigureParts};
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/figures.glb"),
    )
    .unwrap();
    let mut model = Model::decode(&bytes, true).unwrap();
    model.prepare_actions().unwrap();
    let parts = PreparedFigureParts::prepare(&model, &bytes).unwrap();
    let mut foreign = Model::decode(&bytes, true).unwrap();
    foreign.prepare_actions().unwrap();
    let other_parts = PreparedFigureParts::prepare(&foreign, &bytes).unwrap();
    let (g, _batch) = graph();
    let ids = CityIds::new(g.budget(), 32).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&g, ids, 0, 8).unwrap();
    crowd.sync_graph(&g, 1).unwrap();
    let world = World {
        missing: Cell::new(false),
        blocked: Cell::new(false),
    };
    let token = crowd.reserve_contact_mission(&g, 0).unwrap();
    crowd
        .spawn_contact_mission(
            &token,
            &g,
            &world,
            [0., 0.],
            true,
            Wardrobe::default(),
            &mut || 0.5,
            &mut |_| false,
            100000,
        )
        .unwrap();
    let mut person = crowd.pending().unwrap().clone();
    let owner = model.identity();
    let mut pictures = native_mission_ready::Pictures {
        renderer: None,
        model: &model,
        figures: &parts,
    };
    assert!(
        pictures.preflight_people(8).is_err(),
        "CPU identity must never authorize new GPU admission"
    );
    assert!(
        !pictures.person(&person),
        "general person path remains strict"
    );
    assert!(pictures.retained_person(&owner, &person));
    let mut other = native_mission_ready::Pictures {
        renderer: None,
        model: &foreign,
        figures: &other_parts,
    };
    assert!(
        !other.retained_person(&owner, &person),
        "identical source bytes are still a foreign owner"
    );
    let mut wrong = native_mission_ready::Pictures {
        renderer: None,
        model: &model,
        figures: &other_parts,
    };
    assert!(!wrong.retained_person(&owner, &person));
    person.appearance.look.hex[0] = 0x1000000;
    assert!(!pictures.retained_person(&owner, &person));
    crowd.abandon_mission_epoch(&token).unwrap();
}

fn pedestrian_plan(g: &WalkGraph, world: &World) -> TaxiMission<Key, ()> {
    struct Foot<'a>(&'a World);
    impl sop_core::foot_courier::Host for Foot<'_> {
        fn preflight(&mut self, p: [f64; 2], _: f64) -> Result<(), Error> {
            if self.0.ready(p[0], p[1]) {
                Ok(())
            } else {
                Err(Error::Unready("fixture coverage"))
            }
        }
        fn accessible(&mut self, a: [f64; 2], b: [f64; 2], _: i32) -> Result<bool, Error> {
            native_mission_handoff::accessible(self.0, a, b, &mut 100000)
        }
        fn street(&mut self, _: [f64; 2]) -> Result<Option<&str>, Error> {
            panic!("fixture edge is named")
        }
        fn random(&mut self) -> Result<f64, Error> {
            Ok(0.)
        }
    }
    let walk = sop_core::foot_courier::plan(g, g.edges(), [100., 0.], &mut Foot(world))
        .unwrap()
        .unwrap();
    let mut host = PlanHost(Places::new(Vec::new()).unwrap(), Some(walk));
    let mut m = TaxiMission::new(Progress::default()).unwrap();
    m.enable_classic_courier_after_stop(0.).unwrap();
    m.key(
        JobKey::J,
        Input {
            me: [100., 0.],
            vehicle: None,
            car: None,
            busy: false,
            allowed: true,
        },
        &mut host,
    )
    .unwrap();
    m
}
#[test]
#[allow(
    clippy::field_reassign_with_default,
    reason = "Game retains private transient owners; the carrier must start from its real Default constructor"
)]
fn actual_hand_parcel_uses_same_eligibility_overlay_actor_release_and_pending_cleanup() {
    use native_mission_handoff::{Context as ContactContext, NativeMissionHandoff};
    use sop_core::{
        driving::{
            CourierColour,
            cycle::bags::{BagColour, Carried},
        },
        play::{Game, View},
    };
    let mut g = WalkGraph::default();
    let _batch=g.add_batch(serde_json::from_value(serde_json::json!([{"id":"foot","u":"a","v":"b","pts":[[0.,0.],[400.,0.]],"hw":"footway","width":1.,"name":"foot"}])).unwrap()).unwrap();
    let world = World {
        missing: Cell::new(false),
        blocked: Cell::new(false),
    };
    let owner = pedestrian_plan(&g, &world);
    let p = owner.plan().unwrap();
    let ids = CityIds::new(g.budget(), 32).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&g, 1).unwrap();
    let mut game = Game::default();
    game.view = View::Eye;
    game.walker = sop_core::player::Walker {
        x: 100.,
        y: 0.,
        h: 0.,
        ..Default::default()
    };
    let mut ready = Ready {
        accept: true,
        person: false,
    };
    let draws = Cell::new(0);
    let mut rng = || {
        draws.set(draws.get() + 1);
        0.5
    };
    let mut h = NativeMissionHandoff::new();
    let mut carried = Carried::default();
    carried.carry(Some(BagColour::Courier(CourierColour::Blue)));
    macro_rules! ctx {
        () => {
            ContactContext {
                graph: &g,
                ground: &world,
                crowd: &mut crowd,
                game: &game,
                me: if game.driving { [game.car.x, game.car.y] } else { [game.walker.x, game.walker.y] },
                busy: false,
                wardrobe: Wardrobe::default(),
                random: &mut rng,
                render: &mut ready,
                protected: Ok(2),
            }
        };
    }
    h.reserve(p, &mut ctx!()).unwrap();
    assert_eq!(
        h.tick(1, PassengerStep::Pickup, p, &mut ctx!()).unwrap(),
        Outcome::Pending
    );
    let appearance = crowd.pending().unwrap().appearance;
    let before = draws.get();
    assert!(matches!(
        h.preflight_end(&mut ctx!()),
        Err(Error::Unready(_))
    ));
    assert_eq!(draws.get(), before);
    assert_eq!(appearance.look.hex[0], 0xdf921e);
    assert!(matches!(
        h.end_step(1, PassengerStep::Pickup, &mut ctx!(), &mut carried),
        Err(Error::Unready(_))
    ));
    assert!(h.owns());
    assert_eq!(draws.get(), before);
    ready.person = true;
    h.preflight_end(&mut ctx!()).unwrap();
    assert_eq!(draws.get(), before);
    h.tick(1, PassengerStep::Pickup, p, &mut ctx!()).unwrap();
    assert_eq!(draws.get(), before);
    assert!(crowd.pending().is_none());
    game.walker.x = p.from().x - 1.5;
    game.walker.y = p.from().y;
    game.walker.h = std::f64::consts::PI;
    assert!(
        !h.availability(PassengerStep::Pickup, p, &game, &world, &crowd, false)
            .unwrap()
            .near
    );
    game.walker.h = 0.;
    let a = h
        .availability(PassengerStep::Pickup, p, &game, &world, &crowd, false)
        .unwrap();
    assert!(a.near);
    let sender = a.person.unwrap();
    world.blocked.set(true);
    assert!(
        !h.availability(PassengerStep::Pickup, p, &game, &world, &crowd, false)
            .unwrap()
            .near
    );
    world.blocked.set(false);
    world.missing.set(true);
    assert!(matches!(
        h.availability(PassengerStep::Pickup, p, &game, &world, &crowd, false),
        Err(Error::Unready(_))
    ));
    world.missing.set(false);
    assert!(
        h.exchange(1, PassengerStep::Pickup, p, &mut ctx!(), &mut carried)
            .unwrap()
    );
    assert!(carried.parcel());
    assert_eq!(
        carried.carried(),
        Some(BagColour::Courier(CourierColour::Blue))
    );
    assert_eq!(carried.back(), Some(BagColour::Parcel));
    let a = h
        .availability(PassengerStep::Pickup, p, &game, &world, &crowd, false)
        .unwrap();
    assert!(!a.near && a.exchanged);
    let released = a.last_release.unwrap();
    assert_eq!(released.person, sender);
    assert_eq!(
        (released.state, released.time),
        (sop_core::crowd::State::Flee, 0.)
    );
    assert_eq!(released.look, appearance.look);
    assert!(
        !h.exchange(1, PassengerStep::Pickup, p, &mut ctx!(), &mut carried)
            .unwrap()
    );
    assert_eq!(
        h.tick(1, PassengerStep::Pickup, p, &mut ctx!()).unwrap(),
        Outcome::Done { cargo: None }
    );
    game.walker.x = p.to().x - 1.5;
    game.walker.y = p.to().y;
    assert_eq!(
        h.tick(1, PassengerStep::Dropoff, p, &mut ctx!()).unwrap(),
        Outcome::Pending
    );
    let recipient = h
        .availability(PassengerStep::Dropoff, p, &game, &world, &crowd, false)
        .unwrap()
        .person
        .unwrap();
    assert_ne!(sender, recipient);
    assert!(
        h.exchange(1, PassengerStep::Dropoff, p, &mut ctx!(), &mut carried)
            .unwrap()
    );
    assert!(!carried.parcel());
    assert_eq!(carried.back(), carried.carried());
    h.end_step(1, PassengerStep::Pickup, &mut ctx!(), &mut carried)
        .unwrap();
    h.end_step(1, PassengerStep::Dropoff, &mut ctx!(), &mut carried)
        .unwrap();
    h.release(&mut crowd).unwrap();
    assert!(!h.owns());
    assert_eq!(crowd.poses().len(), 2);
    assert!(ids.is_live(sender) && ids.is_live(recipient));
    drop(crowd);
    assert_eq!(ids.available(), 32);
}

#[test]
fn two_contact_obligations_retain_exact_pending_look_and_protected_ejection() {
    let (g, _batch) = graph();
    let ids = CityIds::new(g.budget(), 32).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&g, 1).unwrap();
    let world = World {
        missing: Cell::new(false),
        blocked: Cell::new(false),
    };
    assert!(crowd.reserve_contact_mission(&g, 7).is_err());
    assert_eq!(ids.available(), 32);
    let token = crowd.reserve_contact_mission(&g, 6).unwrap();
    assert_eq!(ids.available(), 30);
    assert_eq!(crowd.spare_ejections(), 6);
    let draws = Cell::new(0);
    let mut r = || {
        draws.set(draws.get() + 1);
        0.5
    };
    assert!(
        crowd
            .spawn_contact_mission(
                &token,
                &g,
                &world,
                [0., 0.],
                true,
                Wardrobe::default(),
                &mut r,
                &mut |_| false,
                100000
            )
            .unwrap()
            .is_none()
    );
    let pending = crowd.pending().unwrap().appearance;
    assert_eq!(pending.look.hex[0], 0xdf921e);
    let before = draws.get();
    assert!(
        crowd
            .spawn_contact_mission(
                &token,
                &g,
                &world,
                [0., 0.],
                true,
                Wardrobe::default(),
                &mut r,
                &mut |_| false,
                100000
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(draws.get(), before);
    assert!(
        crowd
            .spawn_contact_mission(
                &token,
                &g,
                &world,
                [1., 0.],
                true,
                Wardrobe::default(),
                &mut r,
                &mut |_| false,
                100000
            )
            .is_err()
    );
    assert_eq!(crowd.pending().unwrap().appearance, pending);
    let mut foreign = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    assert!(foreign.release_contact_mission(&token).is_err());
    assert_eq!(ids.available(), 30);

    // Same existing real throwRider definition as the Taxi pending regression.
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/throw-rider.json")).unwrap();
    let recorded = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["definition"]["kind"] == "bike" && v["definition"]["box"] == false)
        .unwrap();
    let mut bike = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 4., 0., 0.4).unwrap();
    let look = &recorded["person"]["look"];
    bike.rider = Some(sop_core::crowd::Look {
        hex: ["shirt", "trousers", "skin", "hair"].map(|key| {
            u32::from_str_radix(look[key].as_str().unwrap().trim_start_matches('#'), 16).unwrap()
        }),
        sleeves: look["sleeves"].as_bool().unwrap(),
    });
    bike.rider_seed = recorded["definition"]["seed"].as_u64();
    let mut eject = sop_core::driving::cycle::ejection::ThrowRider::default();
    let mut bags = sop_core::driving::cycle::bags::Bags::new(g.budget(), 128).unwrap();
    let ejected = crowd
        .throw_cycle_rider(
            &world,
            &mut bike,
            [8., 2.],
            0,
            &mut native_crowd::EjectionInput {
                graph: &g,
                owner: &mut eject,
                bags: &mut bags,
                wardrobe: Wardrobe::default(),
                random: &mut r,
                ready: &mut |_| true,
            },
        )
        .unwrap()
        .unwrap()
        .person;
    assert!(ids.is_live(ejected));
    assert_eq!(crowd.spare_ejections(), 5);
    let before = draws.get();
    let sender = crowd
        .spawn_contact_mission(
            &token,
            &g,
            &world,
            [0., 0.],
            true,
            Wardrobe::default(),
            &mut r,
            &mut |_| true,
            100000,
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        draws.get(),
        before,
        "pending courier Look/constructor rerolled after real ejection"
    );
    crowd
        .hold_contact_mission(&token, [0.1, 0.2], [1., 0.2], &world)
        .unwrap();
    let release = crowd.release_contact_mission(&token).unwrap().unwrap();
    assert_eq!(release.id, sender);
    assert_eq!(
        (release.state, release.time),
        (sop_core::crowd::State::Flee, 0.)
    );
    assert_eq!(release.look, pending.look);
    assert_eq!(crowd.spare_ejections(), 5);
    assert!(crowd.ensure_contact_capacity(&token, &g, 1, 5).unwrap());
    let recipient = crowd
        .spawn_contact_mission(
            &token,
            &g,
            &world,
            [10., 0.],
            false,
            Wardrobe::default(),
            &mut r,
            &mut |_| true,
            100000,
        )
        .unwrap()
        .unwrap();
    assert_ne!(sender, recipient);
    assert_eq!(
        crowd.mission_person(&token).unwrap().unwrap().look.hex[0],
        0x31858c
    );
    crowd
        .hold_contact_mission(&token, [10., 0.], [9., 0.], &world)
        .unwrap();
    let released = crowd.release_contact_mission(&token).unwrap().unwrap();
    assert_eq!(released.id, recipient);
    assert_eq!(released.time, 0.);
    crowd.finish_mission(&token).unwrap();
    assert_eq!(crowd.poses().len(), 3);
    assert!(ids.is_live(sender) && ids.is_live(recipient) && ids.is_live(ejected));
    drop(crowd);
    assert_eq!(ids.available(), 32);
}

#[test]
fn real_spawn_flee_board_retire_true_cargo_new_dropoff_and_capacity() {
    let (g, _batch) = graph();
    let ids = CityIds::new(g.budget(), 32).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&g, 1).unwrap();
    let world = World {
        missing: Cell::new(false),
        blocked: Cell::new(false),
    };
    let mut r = Ready {
        accept: true,
        person: true,
    };
    let mut provider = NativeMissionPassenger::new();
    assert!(provider.reserve(&mut crowd, &g, 8, &mut r).is_err());
    assert_eq!(ids.available(), 32);
    provider.reserve(&mut crowd, &g, 0, &mut r).unwrap();
    assert_eq!(ids.available(), 31);
    assert_eq!(crowd.spare_ejections(), 7);
    assert!(crowd.poses().is_empty());
    let owner = plan();
    let p = owner.plan().unwrap();
    let mut body = car();
    let mut draws = 0;
    let mut random = || {
        draws += 1;
        0.5
    };
    let mut tick = |step,
                    cargo,
                    body: &Car,
                    crowd: &mut NativeCrowd,
                    provider: &mut NativeMissionPassenger| {
        provider
            .tick(
                1,
                step,
                p,
                cargo,
                0.1,
                &mut Context {
                    graph: &g,
                    ground: &world,
                    crowd,
                    me: [0., 0.],
                    car: Some(ActualCar {
                        key: Key::Foreground,
                        car: body,
                    }),
                    wardrobe: Wardrobe::default(),
                    random: &mut random,
                    render: &mut r,
                },
            )
            .unwrap()
    };
    assert_eq!(
        tick(
            PassengerStep::Pickup,
            None,
            &body,
            &mut crowd,
            &mut provider
        ),
        Outcome::Pending
    );
    let original = crowd.poses()[0].id;
    let serial = crowd.poses()[0].appearance.person;
    assert!(ids.is_live(original));
    assert_eq!(crowd.poses()[0].state, sop_core::crowd::State::Flee);
    let mut result = Outcome::Pending;
    let mut moving_target = false;
    for _ in 0..60 {
        crowd.test_advance_existing_flee(&g, &world, 0.1).unwrap();
        let actual = crowd.poses().iter().find(|p| p.id == original).unwrap();
        let target = provider
            .step_at(PassengerStep::Pickup, p, &crowd)
            .unwrap()
            .unwrap();
        assert_eq!(target, [actual.x, actual.y]);
        moving_target |= target != [p.from().x, p.from().y];
        result = tick(
            PassengerStep::Pickup,
            None,
            &body,
            &mut crowd,
            &mut provider,
        );
        if !matches!(result, Outcome::Pending) {
            break;
        }
    }
    assert_eq!(
        result,
        Outcome::Done {
            cargo: Some(Key::Foreground)
        }
    );
    assert!(crowd.poses().is_empty());
    assert!(moving_target);
    assert!(!ids.is_live(original));
    assert_eq!(ids.available(), 31);
    assert_eq!(crowd.spare_ejections(), 7);
    body.x = 600.;
    let other_body = ids.allocate().unwrap();
    assert_eq!(
        tick(
            PassengerStep::Dropoff,
            Some(Key::City(other_body.id())),
            &body,
            &mut crowd,
            &mut provider
        ),
        Outcome::Pending
    );
    assert_eq!(
        tick(
            PassengerStep::Dropoff,
            Some(Key::Foreground),
            &body,
            &mut crowd,
            &mut provider
        ),
        Outcome::Done { cargo: None }
    );
    let departed = crowd.poses()[0].id;
    assert_ne!(departed, original);
    assert!(crowd.poses()[0].appearance.person > serial);
    provider
        .end_step(
            1,
            PassengerStep::Pickup,
            &mut Context {
                graph: &g,
                ground: &world,
                crowd: &mut crowd,
                me: [600., 0.],
                car: Some(ActualCar {
                    key: Key::Foreground,
                    car: &body,
                }),
                wardrobe: Wardrobe::default(),
                random: &mut random,
                render: &mut r,
            },
        )
        .unwrap();
    provider.release(&mut crowd).unwrap();
    assert!(ids.is_live(departed));
    assert_eq!(crowd.poses().len(), 1);
    assert!(draws > 0);
}

#[test]
fn appearance_pending_not_ambient_cancel_epoch_and_foreign_owner() {
    let (g, _batch) = graph();
    let ids = CityIds::new(g.budget(), 32).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&g, 1).unwrap();
    let world = World {
        missing: Cell::new(false),
        blocked: Cell::new(false),
    };
    let mut ready = Ready {
        accept: false,
        person: false,
    };
    let mut p = NativeMissionPassenger::new();
    assert!(p.reserve(&mut crowd, &g, 0, &mut ready).is_err());
    assert_eq!(ids.available(), 32);
    ready.accept = true;
    p.reserve(&mut crowd, &g, 0, &mut ready).unwrap();
    let owner = plan();
    let plan = owner.plan().unwrap();
    let b = car();
    let draws = Cell::new(0);
    let mut r = || {
        draws.set(draws.get() + 1);
        0.5
    };
    let run = |p: &mut NativeMissionPassenger,
               crowd: &mut NativeCrowd,
               ready: &mut Ready,
               r: &mut dyn FnMut() -> f64| {
        p.tick(
            3,
            PassengerStep::Pickup,
            plan,
            None,
            0.1,
            &mut Context {
                graph: &g,
                ground: &world,
                crowd,
                me: [0., 0.],
                car: Some(ActualCar {
                    key: Key::Foreground,
                    car: &b,
                }),
                wardrobe: Wardrobe::default(),
                random: r,
                render: ready,
            },
        )
    };
    world.missing.set(true);
    assert_eq!(
        run(&mut p, &mut crowd, &mut ready, &mut r).unwrap(),
        Outcome::Pending
    );
    assert_eq!(draws.get(), 0);
    assert!(crowd.pending().is_none());
    world.missing.set(false);
    assert_eq!(
        run(&mut p, &mut crowd, &mut ready, &mut r).unwrap(),
        Outcome::Pending
    );
    let count = draws.get();
    let appearance = crowd.pending().unwrap().appearance;
    assert!(
        crowd
            .admit(&world, &mut |_| panic!(
                "ambient cannot steal mission candidate"
            ))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        run(&mut p, &mut crowd, &mut ready, &mut r).unwrap(),
        Outcome::Pending
    );
    assert_eq!(draws.get(), count);
    assert_eq!(crowd.pending().unwrap().appearance, appearance);
    assert!(
        crowd.preflight_cycle_ejection(&g).is_ok(),
        "a retained mission candidate must not block a protected real ejection"
    );
    // Interleave the ACTUAL native/core throwRider path, using an existing
    // source-recorded rider case. No surrogate event or alternate movement.
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/throw-rider.json")).unwrap();
    let recorded = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["definition"]["kind"] == "bike" && v["definition"]["box"] == false)
        .unwrap();
    let mut bike = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 4., 0., 0.4).unwrap();
    let look = &recorded["person"]["look"];
    bike.rider = Some(sop_core::crowd::Look {
        hex: ["shirt", "trousers", "skin", "hair"].map(|key| {
            u32::from_str_radix(look[key].as_str().unwrap().trim_start_matches('#'), 16).unwrap()
        }),
        sleeves: look["sleeves"].as_bool().unwrap(),
    });
    bike.rider_seed = recorded["definition"]["seed"].as_u64();
    let mut eject = sop_core::driving::cycle::ejection::ThrowRider::default();
    let mut bags = sop_core::driving::cycle::bags::Bags::new(g.budget(), 128).unwrap();
    let ejected = crowd
        .throw_cycle_rider(
            &world,
            &mut bike,
            [8., 2.],
            0,
            &mut native_crowd::EjectionInput {
                graph: &g,
                owner: &mut eject,
                bags: &mut bags,
                wardrobe: Wardrobe::default(),
                random: &mut r,
                ready: &mut |_| true,
            },
        )
        .unwrap()
        .unwrap()
        .person;
    assert!(bike.rider.is_none());
    assert!(ids.is_live(ejected));
    crowd.refresh(&world).unwrap();
    assert_eq!(crowd.pending().unwrap().appearance, appearance);
    let count = draws.get(); // only the genuine ejection consumed its own source RNG
    assert!(matches!(
        p.end_step(
            3,
            PassengerStep::Pickup,
            &mut Context {
                graph: &g,
                ground: &world,
                crowd: &mut crowd,
                me: [0., 0.],
                car: None,
                wardrobe: Wardrobe::default(),
                random: &mut r,
                render: &mut ready,
            }
        ),
        Err(Error::Unready(_))
    ));
    assert_eq!(draws.get(), count);
    assert_eq!(crowd.pending().unwrap().appearance, appearance);
    let mut foreign = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    assert!(p.reset_epoch(&mut foreign).is_err());
    assert_eq!(ids.available(), 30);
    ready.person = true;
    p.end_step(
        3,
        PassengerStep::Pickup,
        &mut Context {
            graph: &g,
            ground: &world,
            crowd: &mut crowd,
            me: [0., 0.],
            car: None,
            wardrobe: Wardrobe::default(),
            random: &mut r,
            render: &mut ready,
        },
    )
    .unwrap();
    let id = crowd
        .poses()
        .iter()
        .find(|p| p.appearance == appearance)
        .unwrap()
        .id;
    let (_, actual, _) = crowd
        .contact_people()
        .find(|(key, _, _)| *key == id)
        .unwrap();
    assert_eq!(actual.state, sop_core::crowd::State::Flee);
    assert_eq!(actual.time, 0.);
    p.release(&mut crowd).unwrap();
    assert!(ids.is_live(id));
    assert_eq!(crowd.poses().len(), 2);
    assert!(ids.is_live(ejected));
    let mut p = NativeMissionPassenger::new();
    p.reserve(&mut crowd, &g, 0, &mut ready).unwrap();
    ready.person = false;
    run(&mut p, &mut crowd, &mut ready, &mut r).unwrap();
    assert!(crowd.pending().is_some());
    p.reset_epoch(&mut crowd).unwrap();
    assert!(crowd.pending().is_none());
    assert_eq!(ids.available(), 30);
    drop(crowd);
    assert_eq!(ids.available(), 32);
}

#[test]
fn ambulance_patient_dropoff_uses_same_actual_city_body_and_source_thirty_metre_radius(){
    let (g,_batch)=graph();let ids=CityIds::new(g.budget(),32).unwrap();
    let mut crowd=NativeCrowd::new_with_capacity(&g,ids.clone(),0,8).unwrap();crowd.sync_graph(&g,1).unwrap();
    let world=World{missing:Cell::new(false),blocked:Cell::new(false)};let mut ready=Ready{accept:true,person:true};
    let mut support=sop_core::support::Support::default();support.place(&world,625.,0.,0);
    let vehicle=sop_core::traffic::CityVehicle::from_restored_four_wheel(g.budget(),&ids,Car::from_profile(vehicle::profile(FourWheelClass::Ambulance,None).unwrap(),625.,0.,0.).unwrap(),support,sop_core::traffic::CityVehicle::SOURCE_AMBULANCE_PAINT).unwrap();
    assert!(vehicle.empty_source_ambulance());let key=Key::City(vehicle.id());let other=ids.allocate().unwrap();
    let mut provider=NativeMissionPassenger::new();provider.reserve(&mut crowd,&g,0,&mut ready).unwrap();
    let points=Places::new(vec![Place{name:"patient".into(),x:0.,y:0.},Place{name:"fallback hospital".into(),x:600.,y:0.}]).unwrap();
    let mut host=PlanHost(points,None);let mut scheduler=TaxiMission::new(Progress::default()).unwrap();scheduler.replace_ambulance_after_stop(Some(1.)).unwrap();
    scheduler.key(JobKey::J,Input{me:[-100.,0.],vehicle:Some(Vehicle::Ambulance),car:Some(tm::Car{key}),busy:false,allowed:true},&mut host).unwrap();
    let plan=scheduler.plan().unwrap();assert_eq!(plan.to().x,600.);assert_eq!(plan.dropoff_radius(),30.);
    let mut rng=||0.5;
    let mut context=Context{graph:&g,ground:&world,crowd:&mut crowd,me:[625.,0.],car:Some(ActualCar{key,car:&vehicle.car}),wardrobe:Wardrobe::default(),random:&mut rng,render:&mut ready};
    assert_eq!(provider.tick(1,PassengerStep::Dropoff,plan,Some(Key::City(other.id())),0.1,&mut context).unwrap(),Outcome::Pending,"a nearby different full ID cannot deliver");
    assert_eq!(provider.tick_at(1,PassengerStep::Dropoff,[600.,0.],Some(key),0.1,&mut context).unwrap(),Outcome::Pending,"legacy Taxi/tour radius stays14m");
    assert_eq!(provider.tick(1,PassengerStep::Dropoff,plan,Some(key),0.1,&mut context).unwrap(),Outcome::Done{cargo:None});
    assert_eq!(context.crowd.poses().len(),1);assert!(ids.is_live(vehicle.id()));
    assert_eq!(context.crowd.poses()[0].state,sop_core::crowd::State::Flee);
    let patient_id = context.crowd.poses()[0].id;
    let [patient] = context.crowd.pre_traffic() else { panic!("expected one departing patient") };
    assert_eq!(patient.id, patient_id);
    assert_eq!([patient.vx, patient.vy], [0., -1.6]);
    provider.release(context.crowd).unwrap();assert!(ids.is_live(vehicle.id()),"passenger cleanup cannot retire the actual ambulance");
}
