//! Exact Source Bike/Moto codec shared with Native and browser ownership.
//! No lease, actor, movement, storage or RNG is allocated here.
pub use super::four_wheel::supported_paint;
use super::{RawObject, SaveData, SavePatch};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::value::RawValue;
use sop_core::{
    driving::{Car, cycle::bags::BagColour},
    support::Support,
    two_wheel::Kind,
};
/// No runtime lease or replacement foreground body is allocated here. The
/// host adopts this genuine body through its shared city ownership factory,
/// after real frame/SELF/box/collision and return-slot readiness checks.
pub struct Restored {
    pub car: Car,
    pub support: Support,
    pub paint: String,
}
pub fn read(
    data: &SaveData,
    plan: &super::live::RestorePlan,
    target: [f64; 2],
) -> Result<Option<Restored>> {
    let Some(candidate) = &plan.car else {
        return Ok(None);
    };
    let Some(descriptor) = &candidate.descriptor else {
        return Ok(None);
    };
    let kind = match descriptor.type_key.as_str() {
        "bike" => Kind::Bike,
        "moto" => Kind::Moto,
        _ => return Ok(None),
    };
    ensure!(
        descriptor.model.is_none(),
        "saved cycle variant is not prepared; original retained"
    );
    ensure!(
        supported_paint(&descriptor.paint),
        "saved cycle paint is not prepared; original retained"
    );
    let dents = super::damage::read(data)?;
    ensure!(
        dents.broken() == 0 && dents.blows().is_empty(),
        "saved cycle lamp/dent state is not prepared; original retained"
    );
    let courier = match data.field_raw(&["car", "box"])? {
        None => None,
        Some(raw) if raw.get() == "null" => None,
        Some(raw) => Some(
            serde_json::from_str::<BagColour>(raw.get())
                .context("saved cycle courier colour is not prepared; original retained")?,
        ),
    };
    let mut car = Car::from_two_wheel(kind, target[0], target[1], plan.car_heading)
        .context("saved cycle pose is invalid")?;
    car.damage = candidate.damage;
    car.courier = courier;
    ensure!(
        sop_core::driving::body_contact::validate(&car).is_ok(),
        "saved cycle body is invalid; original retained"
    );
    Ok(Some(Restored {
        car,
        support: Support::default(),
        paint: descriptor.paint.clone(),
    }))
}
#[derive(Serialize)]
struct SourceCycle<'a> {
    #[serde(rename = "type")]
    type_key: &'a str,
    paint: &'a str,
    #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
    courier: Option<BagColour>,
    variant: Option<&'a str>,
    damage: f64,
    broken: u8,
    blows: [u8; 0],
}
pub fn raw(
    type_key: &str,
    paint: &str,
    courier: Option<BagColour>,
    damage: f64,
) -> serde_json::Result<Box<RawValue>> {
    serde_json::value::to_raw_value(&SourceCycle {
        type_key,
        paint,
        courier,
        variant: None,
        damage,
        broken: 0,
        blows: [],
    })
}
pub fn patch(data: SaveData, courier: Option<BagColour>) -> Result<SaveData> {
    // Same-car source knock/dent/landed return before changing cycle dents.
    // Preserve unowned compatible metadata; only an actual carried box changes.
    match courier {
        Some(colour) => {
            Ok(data.patched([SavePatch::set(&["car", "box"], serde_json::json!(colour))])?)
        }
        None => {
            let raw = data.field_raw(&["car"])?.expect("qualified occupied car");
            let car = RawObject::parse(&raw)?.without("box")?;
            Ok(data.patched([SavePatch::from_raw(&["car"], car.get())])?)
        }
    }
}
