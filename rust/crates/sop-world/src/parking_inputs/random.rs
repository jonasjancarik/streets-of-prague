//! Source independent per-tile parking stream. Never the session constructor,
//! Traffic, Crowd, driver, policy or gameplay clock/RNG authority.
use crate::{streaming::TileId, tree_instances};
use anyhow::{Result, ensure};
use sop_core::vehicle::FourWheelClass;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ordinary(FourWheelClass),
    Moto,
}
#[derive(Clone, Copy, Debug)]
pub struct Random {
    source: tree_instances::Random,
    draws: u64,
}
impl Random {
    pub fn for_tile(area: &str, tile: TileId) -> Self {
        // geo.ts hash uses JS UTF-16 code units, not UTF-8 bytes.
        let name = format!("{area}/{}_{}", tile.0, tile.1);
        let mut hash = 2166136261u32;
        for unit in name.encode_utf16() {
            hash = (hash ^ u32::from(unit)).wrapping_mul(16777619);
        }
        // Preserve the Source division/multiplication/floor operation order.
        let seed = ((f64::from(hash % 100000) / 100000.) * 1e9).floor() as u32;
        Self {
            source: tree_instances::Random::new(seed),
            draws: 0,
        }
    }
    pub fn draw(&mut self) -> f64 {
        self.draws = self
            .draws
            .checked_add(1)
            .expect("bounded parking random stream");
        self.source.next_unit()
    }
    pub fn draws(self) -> u64 {
        self.draws
    }
}
/// car.ts randomType(weight), in actual TYPES insertion order. Road-traffic
/// weights are deliberately different; bikes/services/heavy bodies have zero.
pub fn kind(random: &mut dyn FnMut() -> f64) -> Result<Kind> {
    const TYPES: [(Kind, f64); 13] = [
        (Kind::Ordinary(FourWheelClass::Hatch), 4.),
        (Kind::Ordinary(FourWheelClass::Sedan), 4.),
        (Kind::Ordinary(FourWheelClass::Coupe), 0.23),
        (Kind::Ordinary(FourWheelClass::Estate), 2.),
        (Kind::Ordinary(FourWheelClass::Suv), 3.),
        (Kind::Ordinary(FourWheelClass::Van), 1.),
        (Kind::Ordinary(FourWheelClass::Taxi), 1.),
        (Kind::Ordinary(FourWheelClass::Pickup), 0.5),
        (Kind::Ordinary(FourWheelClass::Mini), 1.4),
        (Kind::Ordinary(FourWheelClass::Mpv), 1.2),
        (Kind::Ordinary(FourWheelClass::Smallvan), 0.8),
        (Kind::Ordinary(FourWheelClass::Classic), 0.12),
        (Kind::Moto, 0.3),
    ];
    let value = random();
    ensure!(
        value.is_finite() && (0. ..1.).contains(&value),
        "parking actual random sample"
    );
    let mut x = value * TYPES.iter().fold(0., |sum, (_, weight)| sum + weight);
    for (kind, weight) in TYPES {
        x -= weight;
        if x < 0. {
            return Ok(kind);
        }
    }
    Ok(Kind::Ordinary(FourWheelClass::Sedan))
}
