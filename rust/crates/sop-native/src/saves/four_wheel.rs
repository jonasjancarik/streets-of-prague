//! Source save fields for the admitted actual controlled four-wheel profiles. Native
//! ownership/readiness/visible vacancy are separate from save-data acceptance.
#![allow(dead_code, reason = "Owned Sedan host integration lands separately")]
use super::{NativeCar, Session, Snapshot};
use anyhow::{Result, ensure};
use sop_app::{
    persistence::{SaveData, SavePatch},
    progress::Progress,
};
use sop_core::{
    play::Game,
    traffic::CityVehicle,
    vehicle::FourWheelClass,
};
pub struct Descriptor<'a> {
    pub key: u64,
    pub class: FourWheelClass,
    pub paint: &'a str,
}
pub use sop_app::persistence::four_wheel::{Restored,profile,qualify};
pub(super) use sop_app::persistence::four_wheel::{source_optionals,read_with_hatch_paint};
#[cfg(test)] use sop_app::persistence::four_wheel::read;
#[cfg(test)] use sop_core::driving::Car;
/// Called only for a matching actual captured car lifetime. Keep the generic
/// adapter's descriptor checks intact: normalize ONLY the ignored source Taxi
/// paint after exact baseline+qualified actual Taxi type/variant checks.
pub(super) fn taxi_capture_baseline(
    data: &SaveData,
    descriptor: sop_app::persistence::live::QualifiedCarDescriptor<'_>,
) -> Result<SaveData> {
    ensure!(
        descriptor.type_key == "taxi"
            && descriptor.paint == CityVehicle::PLAYER_TAXI_PAINT
            && descriptor.model.is_some() && profile(FourWheelClass::Taxi,descriptor.model).is_ok(),
        "actual Taxi descriptor is not qualified"
    );
    ensure!(
        data.field_value(&["car", "type"])? == Some(serde_json::json!("taxi"))
            && data.field_value(&["car", "variant"])?
                == Some(serde_json::json!(descriptor.model)),
        "Taxi normalization cannot repair a foreign baseline descriptor"
    );
    Ok(data.patched([SavePatch::set(
        &["car", "paint"],
        serde_json::json!(CityVehicle::PLAYER_TAXI_PAINT),
    )])?)
}
impl Session {
    /// Actual driving role controls capture: during timed entry the source saves
    /// the Walker/car:null; during exit it retains the car until driving ends.
    pub fn snapshot_owned_four_wheel(
        at: f64,
        game: &Game,
        progress: &Progress,
        owner: Descriptor<'_>,
    ) -> Result<Snapshot> {
        if !game.driving {
            return Session::snapshot(at, game, progress, owner.paint, owner.key);
        }
        ensure!(!progress.health.dead(), "cannot save while dead");
        qualify(&game.car, owner.paint)?;
        let c = game.car.four_wheel().expect("qualified four-wheel body");
        ensure!(
            c.class == owner.class,
            "saved descriptor belongs to another class"
        );
        Ok(Snapshot {
            at,
            pose: super::LocalPose {
                east: game.car.x,
                north: game.car.y,
                heading: game.car.h,
            },
            progress: progress.clone(),
            mission: None,
            police_heat:None,
            car: Some(NativeCar {
                source_owned_hatch:c.class==FourWheelClass::Hatch,
                key: owner.key,
                type_key: game.car.logical_key(),
                paint: owner.paint.to_owned(),
                variant_name: c.variant.as_ref().map(|v| v.name.clone()),
                damage: game.car.damage,
                dents: Some(*game.car.damage_state().expect("qualified dent state")),
                courier: None,
                radio: None,
                preserved_radio: None,
            }),
        })
    }
}
#[cfg(test)]
#[path="four_wheel/hatch_tests.rs"]
mod hatch_tests;
#[cfg(test)]
#[path = "four_wheel/named_tests.rs"]
mod named_tests;
#[cfg(test)]
#[path = "four_wheel/taxi_tests.rs"]
mod taxi_tests;
#[cfg(test)]
#[path = "four_wheel/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "four_wheel/van_tests.rs"]
mod van_tests;

#[cfg(test)]
#[path="four_wheel/bus_tests.rs"]
mod bus_tests;

pub(super) fn bus_capture_baseline(data:&SaveData,descriptor:sop_app::persistence::live::QualifiedCarDescriptor<'_>)->Result<SaveData>{
    ensure!(matches!(descriptor.type_key,"bus"|"minibus")&&descriptor.paint==CityVehicle::SOURCE_BUS_PAINT&&descriptor.model.is_none(),"actual Bus descriptor is not qualified");
    ensure!(data.field_raw(&["car","type"])?.is_some_and(|r|serde_json::from_str::<String>(r.get()).is_ok_and(|v|v==descriptor.type_key)),"Bus normalization cannot repair a foreign baseline");
    Ok(data.patched([SavePatch::set(&["car","paint"],serde_json::json!(CityVehicle::SOURCE_BUS_PAINT)),SavePatch::set(&["car","variant"],serde_json::json!(null))])?)
}
pub(super) fn ambulance_capture_baseline(data:&SaveData,descriptor:sop_app::persistence::live::QualifiedCarDescriptor<'_>)->Result<SaveData>{
    ensure!(descriptor.type_key=="ambulance"&&descriptor.paint==CityVehicle::SOURCE_AMBULANCE_PAINT&&descriptor.model.is_none(),"actual ambulance descriptor is not qualified");
    ensure!(data.field_raw(&["car","type"])?.is_some_and(|r|serde_json::from_str::<String>(r.get()).is_ok_and(|v|v=="ambulance")),"ambulance normalization cannot repair a foreign baseline");
    Ok(data.patched([SavePatch::set(&["car","paint"],serde_json::json!(CityVehicle::SOURCE_AMBULANCE_PAINT)),SavePatch::set(&["car","variant"],serde_json::json!(null))])?)
}

#[cfg(test)]
#[path="four_wheel/ambulance_tests.rs"]
mod ambulance_tests;

pub(super) fn fire_capture_baseline(data:&SaveData,descriptor:sop_app::persistence::live::QualifiedCarDescriptor<'_>)->Result<SaveData>{
    ensure!(descriptor.type_key=="fire"&&descriptor.paint==CityVehicle::SOURCE_FIRE_PAINT&&descriptor.model.is_none(),"actual fire descriptor is not qualified");
    ensure!(data.field_raw(&["car","type"])?.is_some_and(|r|serde_json::from_str::<String>(r.get()).is_ok_and(|v|v=="fire")),"fire normalization cannot repair a foreign baseline");
    Ok(data.patched([SavePatch::set(&["car","paint"],serde_json::json!(CityVehicle::SOURCE_FIRE_PAINT)),SavePatch::set(&["car","variant"],serde_json::json!(null))])?)
}

#[cfg(test)]
#[path="four_wheel/heavy_tests.rs"]
mod heavy_tests;
