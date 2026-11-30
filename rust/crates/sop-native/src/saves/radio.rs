//! Source car.radio is optional finite Number, not a station schema. Invalid
//! remembered numbers cause source selection when that car is actually entered;
//! they remain authoritative raw data until an actual OwnerStation write.
use anyhow::{Context, Result, ensure};
use sop_app::persistence::{SaveData, SavePatch};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum Remembered {
    #[default]
    Missing,
    Station(i32),
    RejectedNumber,
}
impl Remembered {
    /// The private rejected marker exercises the same source allowed(index)
    /// false branch; it must never be serialized into SaveData.
    #[allow(
        dead_code,
        reason = "Typed station seed awaits integration-owner host wiring"
    )]
    pub fn source_value(self) -> Option<i32> {
        match self {
            Self::Missing => None,
            Self::Station(i) => Some(i),
            Self::RejectedNumber => Some(i32::MIN),
        }
    }
}
pub fn read(data: &SaveData) -> Result<Remembered> {
    let car = data.field_raw(&["car"])?;
    if car.as_ref().is_none_or(|v| v.get().trim() == "null") {
        return Ok(Remembered::Missing);
    }
    let Some(value) = data.field_value(&["car", "radio"])? else {
        return Ok(Remembered::Missing);
    };
    let n = value
        .as_f64()
        .filter(|v| v.is_finite())
        .context("validated car radio number")?;
    if n.fract() == 0. && n >= -1. && n < (sop_app::sound::radio::STATIONS.len() as f64) {
        Ok(Remembered::Station(n as i32))
    } else {
        Ok(Remembered::RejectedNumber)
    }
}
pub(super) fn validate_station(station: i32) -> Result<()> {
    ensure!(
        (-1..sop_app::sound::radio::STATIONS.len() as i32).contains(&station),
        "not an actual source station write"
    );
    Ok(())
}
pub(super) fn capture(data: SaveData, station: Option<i32>) -> Result<SaveData> {
    let Some(station) = station else {
        return Ok(data);
    };
    validate_station(station)?;
    ensure!(
        data.field_raw(&["car"])?
            .is_some_and(|v| v.get().trim() != "null"),
        "radio capture requires an actual car"
    );
    Ok(data.patched([SavePatch::set(
        &["car", "radio"],
        serde_json::json!(station),
    )])?)
}
#[cfg(test)]
#[path = "radio_tests.rs"]
mod tests;
