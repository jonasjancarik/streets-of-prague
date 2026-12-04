//! Source Bike/Moto save fields. Runtime identity, rider, velocity, wheels,
//! lean and bag contents are deliberately not part of the source save schema.
#![allow(
    dead_code,
    reason = "Cycle ownership/readiness host wiring is integration-owner work"
)]
use super::{NativeCar, Session, Snapshot};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::value::RawValue;
use sop_app::{
    persistence::{RawObject, SaveData, SavePatch},
    progress::Progress,
};
use sop_core::{
    driving::{Car, CourierColour, VehicleKind},
    play::Game,
    support::Support,
    two_wheel::Kind,
};

/// Caller supplies the actual occupied city owner's lifetime and paint. This
/// descriptor is not derived from the parked original foreground hatch.
pub struct Descriptor<'a> {
    pub key: u64,
    pub paint: &'a str,
}
pub fn supported_paint(paint: &str) -> bool {
    paint.len() == 7
        && paint.starts_with('#')
        && paint.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}
/// No runtime lease or replacement foreground body is allocated here. The
/// host adopts this genuine body through its shared city ownership factory,
/// after real frame/SELF/box/collision and return-slot readiness checks.
pub struct Restored {
    pub car: Car,
    pub support: Support,
    pub paint: String,
}
pub(super) fn read(
    data: &SaveData,
    plan: &sop_app::persistence::live::RestorePlan,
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
            serde_json::from_str::<CourierColour>(raw.get())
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
impl Session {
    pub fn snapshot_cycle(
        at: f64,
        game: &Game,
        progress: &Progress,
        owner: Descriptor<'_>,
    ) -> Result<Snapshot> {
        ensure!(
            game.driving,
            "cycle capture requires actual occupied ownership"
        );
        ensure!(!progress.health.dead(), "cannot save while dead");
        ensure!(
            game.car.burnt != Some(true),
            "burnt cycle requires its actual source exit transition"
        );
        ensure!(
            matches!(game.car.kind(), VehicleKind::TwoWheel(_)),
            "cycle owner does not control a cycle"
        );
        ensure!(
            supported_paint(owner.paint),
            "cycle paint is not prepared for native restore"
        );
        ensure!(
            game.car
                .physical
                .as_ref()
                .is_none_or(|p| p.fatal_rim().is_none()),
            "cycle failed query state is not prepared for capture"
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
                source_owned_hatch:false,
                key: owner.key,
                type_key: game.car.logical_key(),
                paint: owner.paint.to_owned(),
                variant_name: None,
                damage: game.car.damage,
                dents: None,
                courier: game.car.courier,
                radio: None,
                preserved_radio: None,
            }),
        })
    }
}
#[derive(Serialize)]
struct SourceCycle<'a> {
    #[serde(rename = "type")]
    type_key: &'a str,
    paint: &'a str,
    #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
    courier: Option<CourierColour>,
    variant: Option<&'a str>,
    damage: f64,
    broken: u8,
    blows: [u8; 0],
}
pub(super) fn raw(car: &NativeCar) -> serde_json::Result<Box<RawValue>> {
    serde_json::value::to_raw_value(&SourceCycle {
        type_key: car.type_key,
        paint: &car.paint,
        courier: car.courier,
        variant: None,
        damage: car.damage,
        broken: 0,
        blows: [],
    })
}
pub(super) fn patch(data: SaveData, courier: Option<CourierColour>) -> Result<SaveData> {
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

#[cfg(test)]
#[path = "cycle/tests.rs"]
mod tests;
