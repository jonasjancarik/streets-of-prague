//! Source Bike/Moto save fields. Runtime identity, rider, velocity, wheels,
//! lean and bag contents are deliberately not part of the source save schema.
#![allow(
    dead_code,
    reason = "Cycle ownership/readiness host wiring is integration-owner work"
)]
use super::{NativeCar, Session, Snapshot};
use anyhow::{Result, ensure};

use serde_json::value::RawValue;
use sop_app::progress::Progress;
#[cfg(test)]
use sop_core::driving::cycle::bags::BagColour;
use sop_core::{driving::VehicleKind,play::Game};

/// Caller supplies the actual occupied city owner's lifetime and paint. This
/// descriptor is not derived from the parked original foreground hatch.
pub struct Descriptor<'a> {
    pub key: u64,
    pub paint: &'a str,
}
pub use sop_app::persistence::four_wheel::supported_paint;
pub use sop_app::persistence::cycle::Restored;
pub(super) use sop_app::persistence::cycle::{Staged,patch};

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
        if !Session::captures_car(game) {
            return Session::snapshot(at, game, progress, owner.paint, owner.key);
        }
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
            street: None,
            at,
            pose: super::LocalPose {
                east: game.car.x,
                north: game.car.y,
                heading: game.car.h,
            },
            progress: progress.clone(),
            mission: None,
            police_heat:None,
            metro:None,
            car: Some(NativeCar {
                returning_source: None,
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
pub(super) fn raw(car:&NativeCar)->serde_json::Result<Box<RawValue>>{sop_app::persistence::cycle::raw(car.type_key,&car.paint,car.courier,car.damage)}

#[cfg(test)]
#[path = "cycle/tests.rs"]
mod tests;
