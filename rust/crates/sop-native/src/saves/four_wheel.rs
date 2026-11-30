//! Source save fields for the bounded actual controlled Sedan profile. Native
//! ownership/readiness/visible vacancy are separate from save-data acceptance.
#![allow(dead_code, reason = "Owned Sedan host integration lands separately")]
use super::{NativeCar, Session, Snapshot};
use anyhow::{Context, Result, ensure};
use sop_app::{
    persistence::{SaveData, live::RestorePlan},
    progress::Progress,
};
use sop_core::{
    driving::Car,
    play::Game,
    support::Support,
    vehicle::{self, BodyStyle, FourWheelClass, Profile},
};
pub struct Descriptor<'a> {
    pub key: u64,
    pub class: FourWheelClass,
    pub paint: &'a str,
}
pub struct Restored {
    pub car: Car,
    pub support: Support,
    pub paint: String,
}
/// No constructor RNG is invented. None is this explicit native base profile;
/// actual source constructors refit, so this is not natural-spawn parity.
pub fn profile(class: FourWheelClass, name: Option<&str>) -> Result<Profile> {
    ensure!(
        class == FourWheelClass::Sedan,
        "owned four-wheel class is not prepared"
    );
    let p = vehicle::profile(class, name).context("saved Sedan variant is not prepared")?;
    ensure!(
        p.body_style == BodyStyle::Default && p.variant.as_ref().is_none_or(|v| v.id == "sedan"),
        "saved Sedan engine/body is not prepared"
    );
    Ok(p)
}
pub fn qualify(car: &Car, paint: &str) -> Result<()> {
    ensure!(
        super::cycle::supported_paint(paint),
        "saved Sedan paint is not prepared"
    );
    let c = car.four_wheel().context("actual four-wheel body absent")?;
    let p = profile(c.class, c.variant.as_ref().map(|v| v.name.as_str()))?;
    ensure!(
        c.body_style == p.body_style
            && c.variant == p.variant
            && c.physical_spec == p.spec
            && c.axles == p.axles
            && c.toughness == p.toughness
            && car.interaction_geometry.length == p.geometry.length
            && car.interaction_geometry.width == p.geometry.width
            && car.interaction_geometry.doors == p.geometry.doors,
        "actual Sedan profile differs from source catalogue"
    );
    ensure!(car.courier.is_none(), "owned Sedan box is not prepared");
    ensure!(
        car.damage_state().is_some_and(|d| !d.ram()),
        "owned Sedan ram is not prepared"
    );
    ensure!(
        car.bridge().is_some_and(|b| b.fatal().is_none())
            && car
                .physical
                .as_ref()
                .is_none_or(|p| p.fatal_rim().is_none()),
        "owned Sedan failed query state is not prepared"
    );
    sop_core::driving::body_contact::validate(car)
        .map_err(|e| anyhow::anyhow!("owned Sedan body: {e:?}"))?;
    Ok(())
}
pub(super) fn read(
    data: &SaveData,
    plan: &RestorePlan,
    target: [f64; 2],
) -> Result<Option<Restored>> {
    let Some(candidate) = &plan.car else {
        return Ok(None);
    };
    let Some(desc) = &candidate.descriptor else {
        return Ok(None);
    };
    if desc.type_key != "sedan" {
        return Ok(None);
    }
    ensure!(
        data.field_raw(&["car", "box"])?.is_none(),
        "saved Sedan box is not prepared; original retained"
    );
    let p = profile(FourWheelClass::Sedan, desc.model.as_deref())?;
    let mut car = Car::from_profile(p, target[0], target[1], plan.car_heading)
        .context("saved Sedan pose is invalid")?;
    car.damage = candidate.damage;
    car.restore_dents(super::damage::read(data)?)
        .map_err(|e| anyhow::anyhow!("saved Sedan dents: {e:?}"))?;
    qualify(&car, &desc.paint)?;
    Ok(Some(Restored {
        car,
        support: Support::default(),
        paint: desc.paint.clone(),
    }))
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
            car: Some(NativeCar {
                key: owner.key,
                type_key: game.car.logical_key(),
                paint: owner.paint.to_owned(),
                variant_name: c.variant.as_ref().map(|v| v.name.clone()),
                damage: game.car.damage,
                dents: Some(*game.car.damage_state().expect("qualified dent state")),
                courier: None,
                radio: None,
            }),
        })
    }
}
#[cfg(test)]
#[path = "four_wheel/tests.rs"]
mod tests;
