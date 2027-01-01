use sop_core::{
    ambulance::*,
    city_identity::*,
    network::*,
    play::Ground,
    police::{Nearby, Network},
    support::Support,
    traffic::{AmbulanceConstructor, CityVehicle},
};
use std::{path::PathBuf, sync::Arc};
struct RoadsData<'a> {
    drive: &'a DriveGraph,
    walk: &'a WalkGraph,
}
impl Nearby for RoadsData<'_> {
    fn drive(
        &mut self,
        _: Point,
        _: f64,
        v: &mut dyn FnMut(&Arc<DriveEdge>),
    ) -> Result<(), NetworkError> {
        for e in self.drive.edges() {
            v(e)
        }
        Ok(())
    }
    fn walk(
        &mut self,
        _: Point,
        _: f64,
        v: &mut dyn FnMut(&Arc<WalkEdge>),
    ) -> Result<(), NetworkError> {
        for e in self.walk.edges() {
            v(e)
        }
        Ok(())
    }
}
struct Plane;
impl Ground for Plane {
    fn height(&self, _: f64, _: f64) -> f64 {
        4.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct ClinicalRoads;
impl Roads for ClinicalRoads {
    fn sees(&mut self, _: Point, _: Point) -> Result<bool, NetworkError> {
        Ok(true)
    }
    fn to_patient(
        &mut self,
        _: &sop_core::driving::Car,
        _: Point,
        _: bool,
    ) -> Result<Replan, NetworkError> {
        Ok(Replan::NoRoadside)
    }
    fn way_out(
        &mut self,
        _: &sop_core::driving::Car,
    ) -> Result<Option<sop_core::police::Way>, NetworkError> {
        Ok(None)
    }
    fn red_against(&mut self, _: Point, _: f64, _: f64) -> Result<bool, NetworkError> {
        Ok(false)
    }
}
#[test]
fn actual_ambulance_factory_keeps_city_crew_capacity_and_real_profile() {
    let b = GraphBudget::new(Default::default());
    let mut d = DriveGraph::with_budget(b.clone());
    let input: serde_json::Value = serde_json::from_slice(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/praha_now/tiles/52_60.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let receipt = d
        .add_batch(serde_json::from_value(input["drive"].clone()).unwrap())
        .unwrap();
    let e = d
        .edges()
        .iter()
        .find(|e| e.raw().id == "25674997>25674996>0")
        .unwrap()
        .clone();
    let ids = CityIds::new(&b, 8).unwrap();
    let before = ids.available();
    let mut pair = [
        ids.reserve_capacity(1).unwrap(),
        ids.reserve_capacity(1).unwrap(),
    ];
    assert_eq!(ids.available(), before - 2);
    let mut draws = 0;
    let c = AmbulanceConstructor::on_source_edge(&d, &e, 5., 0.3, &mut || {
        draws += 1;
        0.5
    })
    .unwrap();
    assert_eq!(draws, 1);
    let mut support = Support::default();
    support.track(&Plane, c.car().x, c.car().y);
    let (mut car, mut crew) = c.adopt(&d, &ids, support).unwrap();
    let car_id = car.id();
    assert_eq!(car.car.mass(), 3200.);
    assert_eq!(car.car.dimensions().length, 6.);
    assert!(!car.empty_source_ambulance());
    assert!(!CityVehicle::supported_player_four_wheel(&car.car));
    assert!(
        car.car
            .interaction_vehicle()
            .geometry
            .doors
            .iter()
            .all(|d| !d.real)
    );
    let a = ids.allocate_reserved(&mut pair[0]).unwrap();
    let z = ids.allocate_reserved(&mut pair[1]).unwrap();
    assert_ne!(a.id(), z.id());
    crew.release(&mut car, [&a, &z]).unwrap();
    assert!(car.empty_source_ambulance());
    assert_eq!(car.id(), car_id);
    crew.board(&mut car).unwrap();
    assert!(!car.empty_source_ambulance());
    assert!(crew.release(&mut car, [&a, &a]).is_err());
    assert!(!car.empty_source_ambulance());
    drop((a, z, pair, car, crew, receipt));
    assert_eq!(ids.available(), before);
}
#[test]
fn an_ambulance_burn_can_retain_only_its_own_seated_crew() {
    use sop_core::fire::{BURNING, Blaze, Body, Key};
    let budget = GraphBudget::new(Default::default());
    let mut drive = DriveGraph::with_budget(budget.clone());
    let data: serde_json::Value = serde_json::from_slice(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/praha_now/tiles/52_60.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let _tile = drive
        .add_batch(serde_json::from_value(data["drive"].clone()).unwrap())
        .unwrap();
    let edge = drive.edges().iter().find(|e| e.raw().id == "25674997>25674996>0").unwrap();
    let ids = CityIds::new(&budget, 8).unwrap();
    let pair = [ids.allocate().unwrap(), ids.allocate().unwrap()];
    for (aboard, own) in [(true, true), (true, false), (false, true)] {
        let c = AmbulanceConstructor::on_source_edge(&drive, edge, 5., 0.3, &mut || 0.5).unwrap();
        let mut support = Support::default();
        support.track(&Plane, c.car().x, c.car().y);
        let (mut rig, mut crew) = c.adopt(&drive, &ids, support).unwrap();
        if !aboard {
            crew.release(&mut rig, [&pair[0], &pair[1]]).unwrap();
        }
        let before = MedicalCar::from_car(rig.id(), &rig.car).unwrap();
        // A flag without the real fire transition never suffices.
        rig.car.burnt = Some(true);
        assert!(MedicalCar::from_car(rig.id(), &rig.car).is_err());
        assert!(crew.board(&mut rig).is_err());
        rig.car.burnt = None;
        rig.car.damage = BURNING;
        let mut blaze = Blaze::default();
        let body = Body { damage: BURNING, burnt: false, pedal_bike: false, driven: true };
        for _ in 0..120 {
            if blaze.advance(body, 0.05, 10., true, false, &mut || 0.5).unwrap().explode {
                break;
            }
        }
        let owner = if own { rig.id() } else { pair[0].id() };
        let burn = blaze.take_burn(1, Key::City(owner), 42).unwrap();
        rig.car.burn_from_source(burn).unwrap();
        // A wreck still has a position. Both the retirement snapshot
        // and medics on foot can need it before the crew comes back.
        let memo = MedicalCar::from_car(rig.id(), &rig.car);
        assert_eq!(memo.is_ok(), own, "{memo:?}, aboard={aboard}, own={own}");
        if let Ok(after) = memo {
            assert_eq!(after.id, before.id);
            assert_eq!(after.point, before.point);
            assert_eq!(after.rear(), before.rear());
            assert!(MedicalCar::from_car(pair[0].id(), &rig.car).is_err());
        }
        for _ in 0..2 {
            assert_eq!(crew.board(&mut rig).is_ok(), aboard && own);
        }
        assert!(!CityVehicle::supported_ambulance_body(&rig.car));
        assert!(!rig.empty_source_ambulance());
        assert!(crew.release(&mut rig, [&pair[0], &pair[1]]).is_err());
    }
}
#[test]
fn actual_ambulance_care_weights_two_medics_and_carries_same_grave_patient() {
    let budget = GraphBudget::new(Default::default());
    let mut drive = DriveGraph::with_budget(budget.clone());
    let walk = WalkGraph::with_budget(budget.clone());
    let data: serde_json::Value = serde_json::from_slice(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/praha_now/tiles/52_60.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let _tile = drive
        .add_batch(serde_json::from_value(data["drive"].clone()).unwrap())
        .unwrap();
    let mut near = RoadsData {
        drive: &drive,
        walk: &walk,
    };
    let network = Network::prepare(&drive, &walk, &mut near).unwrap();
    for grave in [false, true] {
        let ids = CityIds::new(&budget, 8).unwrap();
        let lease = ids.allocate().unwrap();
        let a = ids.allocate().unwrap();
        let z = ids.allocate().unwrap();
        let car = sop_core::driving::Car::from_profile(
            sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Ambulance, None).unwrap(),
            -4180.05,
            1937.3,
            0.,
        )
        .unwrap();
        let car_lease = ids.allocate().unwrap();
        let mut patient = PatientTarget {
            id: lease.id(),
            point: [car.x + 5., car.y],
            heading: 0.,
            hurt: true,
            grave,
        };
        let path = network
            .route_with_foot(
                &drive,
                &walk,
                [-4182., 1936.8],
                [-4280., 1915.5],
                false,
                None,
                &mut near,
            )
            .unwrap()
            .unwrap();
        let mut rig = Rig::new(car_lease.id(), patient, &car, path, false);
        rig.phase = Phase::Work;
        rig.crew_left();
        let mut env = ClinicalRoads;
        let mut crew = CrewObservation {
            treating: 1,
            outside: true,
            bearers: [None, None],
        };
        let mut callbacks = 0;
        for _ in 0..180 {
            let s = rig.drive(&car, patient, crew, 0.05, &mut env).unwrap();
            assert!(s.patient_action.is_none());
        }
        assert!((rig.treated - 4.5).abs() < 1e-8);
        crew.treating = 2;
        if grave {
            crew.bearers = [
                Some(Bearer {
                    id: a.id(),
                    point: [car.x + 4., car.y + 0.5],
                    heading: 0.,
                }),
                Some(Bearer {
                    id: z.id(),
                    point: [car.x + 4., car.y - 0.5],
                    heading: 0.,
                }),
            ];
        }
        for _ in 0..100 {
            let s = rig.drive(&car, patient, crew, 0.05, &mut env).unwrap();
            if let Some(action) = s.patient_action {
                match action {
                    PatientAction::Revive(id) => {
                        assert_eq!(id, patient.id);
                        assert!(!grave);
                        patient.hurt = false;
                        callbacks += 1;
                    }
                    PatientAction::Carry {
                        patient: id,
                        point,
                        heading,
                        take,
                    } => {
                        assert_eq!(id, patient.id);
                        assert!(grave);
                        assert_eq!(heading, Some(std::f64::consts::FRAC_PI_2));
                        assert!(point.is_some());
                        if take {
                            patient.hurt = false;
                            callbacks += 1;
                        } else {
                            assert_eq!(point, Some([car.x + 4., car.y]));
                            crew.bearers
                                .as_mut_slice()
                                .iter_mut()
                                .flatten()
                                .for_each(|b| b.point = [car.x - 4., car.y]);
                        }
                    }
                }
            }
        }
        assert_eq!(callbacks, 1);
        assert!(!patient.hurt);
        assert_eq!(rig.carried, grave);
        assert_eq!(car.speed(), 0.);
        assert_eq!([car.x, car.y], [-4180.05, 1937.3]);
        if grave {
            assert!(rig.carried);
            assert_eq!(rig.load, 0.);
        } else {
            assert!(!rig.carried);
        }
        // The two actual bearer IDs remain distinct from that same patient. No
        // retirement can be redirected to a recycled slot or synthetic replacement.
        assert_ne!(a.id(), patient.id);
        assert_ne!(z.id(), patient.id);
    }
}
