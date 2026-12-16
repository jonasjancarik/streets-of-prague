use super::super::{
    WriteJob, load, restore,
    tests::{index, progress},
};
use super::*;
use sop_app::persistence::SavePatch;
use std::{path::PathBuf, sync::Arc};
struct Floor;
impl sop_core::play::Ground for Floor {
    fn height(&self, _: f64, _: f64) -> f64 {
        4.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn actual_heavy_source_capture_restore_keeps_dents_fields_and_private_vacancy() {
    for class in [FourWheelClass::Truck, FourWheelClass::Artic, FourWheelClass::Garbage] {
        let paint=if class==FourWheelClass::Garbage{"#e8701e"}else{"#12AbEF"};
        let mut game = Game::default();
        game.driving = true;
        game.car = Car::from_profile(profile(class, None).unwrap(), 1., -179., 0.7).unwrap();
        game.car.damage = 8.5;
        // Actual R26 Source bus save failed after its rear contact dent, even
        // though the same undented class already restored. Preserve the dent
        // and broken lamp through decoding AND genuine private owner creation.
        game.car.restore_dents(sop_core::damage::DentState::from_saved(Some(&[sop_core::damage::Blow{
            x:-game.car.dimensions().length/2.,y:0.5,z:0.5965636552880746,dx:0.9999963233026395,dy:0.,dz:0.0027117118583781397,depth:0.18697399880830962,r:0.8987364956778927,landed:false,
        }]),8,false).unwrap()).unwrap();
        let dents=*game.car.damage_state().unwrap();
        let capture = |game: &Game, base: Option<Arc<SaveData>>| {
            WriteJob {
                create_new: false,
                root: PathBuf::new(),
                index: index(),
                base_car_key: base.as_ref().map(|_| 91),
        constructor_choice:None,
                base,
                snapshot: Session::snapshot_owned_four_wheel(
                    123.,
                    game,
                    &progress(),
                    Descriptor {
                        key: 91,
                        class,
                        paint,
                    },
                )
                .unwrap(),
                slot: "hand:1".into(),
            }
            .capture()
            .unwrap()
        };
        let data = capture(&game, None);
        assert_eq!(
            data.field_value(&["car", "type"]).unwrap(),
            Some(serde_json::json!(class.body_key()))
        );
        assert_eq!(
            data.field_value(&["car", "variant"]).unwrap(),
            Some(serde_json::json!(null))
        );
        for field in ["line", "bus", "id", "vx", "physical", "ram"] {
            assert!(data.field_raw(&["car", field]).unwrap().is_none());
        }
        let data = Arc::new(
            data.patched([SavePatch::from_raw(
                &["car", "future"],
                r#"{"text":"\ud800"}"#,
            )])
            .unwrap(),
        );
        let saved = capture(&game, Some(data));
        assert_eq!(
            saved.field_raw(&["car", "future"]).unwrap().unwrap().get(),
            r#"{"text":"\ud800"}"#
        );
        let mut resume = restore::Resume::from_data(Arc::new(saved.clone()), &index()).unwrap();
        let constructor_budget=sop_core::network::GraphBudget::new(Default::default());
        let mut random=sop_core::random::SessionRandom::default();
        resume.resolve_constructor(&mut random,&constructor_budget).unwrap();
        assert_eq!(random.draws(),1,"actual Source heavy paint roll, including explicit/fixed paint");
        assert_eq!(resume.owned_four_wheel_class(), Some(class));
        let target = resume.target;
        let loaded=load::prepare_owned_four_wheel(resume,Game::default(),progress(),target,&Floor).unwrap();
        assert_eq!(loaded.vehicle.paint,paint);
        assert_eq!(saved.field_value(&["car","paint"]).unwrap(),Some(serde_json::json!(paint)));
        assert_eq!(loaded.vehicle.car.four_wheel().unwrap().class, class);
        assert_eq!(loaded.vehicle.car.damage, 8.5);
        assert_eq!(loaded.vehicle.car.damage_state(),Some(&dents));
        assert!(loaded.vehicle.car.physical.is_none());
        let budget = sop_core::network::GraphBudget::new(Default::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 4).unwrap();
        let car = loaded.vehicle.car;
        assert!(!CityVehicle::supported_player_four_wheel(&car));
        let city = CityVehicle::from_restored_four_wheel(
            &budget,
            &ids,
            car,
            loaded.vehicle.support,
            &loaded.vehicle.paint,
        )
        .unwrap();
        assert!(!city.empty_source_bus());
        assert!(!city.pending_bus_driver());
        assert!(city.has_empty_cabin());
        assert!(CityVehicle::supported_heavy_road_body(&city.car));
        assert_eq!(city.car.damage_state(),Some(&dents));
    }
}
