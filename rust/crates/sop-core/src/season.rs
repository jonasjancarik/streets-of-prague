//! Source season.ts sampled properties. Civil-time initialization belongs to the host.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Name {
    Spring,
    Summer,
    Autumn,
    Winter,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Season {
    day: f64,
    pub name: Name,
    pub leaf: f64,
    pub turn: f64,
    pub blossom: f64,
    pub festive: f64,
    pub fresh: f64,
    pub dry: f64,
    pub cold: f64,
    /// Actual SEASONS order: spring, summer, autumn, winter.
    shares: [f64; 4],
}
fn ramp(day: f64, from: f64, to: f64) -> f64 {
    let t = ((day - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Season {
    pub fn day(&self) -> f64 {
        self.day
    }
    pub fn shares(&self) -> [f64; 4] {
        self.shares
    }
    pub fn at(day: f64) -> Option<Self> {
        if !day.is_finite() || !(1. ..=365.).contains(&day) {
            return None;
        }
        let name = if !(60. ..335.).contains(&day) {
            Name::Winter
        } else if day < 152. {
            Name::Spring
        } else if day < 244. {
            Name::Summer
        } else {
            Name::Autumn
        };
        let mut shares = [0.; 4];
        let d = if day < 15. { day + 365. } else { day };
        for (a, from, b, to) in [
            (3, 15., 0, 106.),
            (0, 106., 1, 197.),
            (1, 197., 2, 288.),
            (2, 288., 3, 380.),
        ] {
            if d >= from && d < to {
                let t = (d - from) / (to - from);
                shares[a] += 1. - t;
                shares[b] += t;
            }
        }
        Some(Self {
            day,
            name,
            leaf: ramp(day, 85., 135.) * (1. - ramp(day, 288., 330.)),
            turn: ramp(day, 258., 309.),
            blossom: ramp(day, 103., 113.) * (1. - ramp(day, 124., 136.)),
            festive: if day >= 330. || day <= 6. { 1. } else { 0. },
            fresh: ramp(day, 80., 100.) * (1. - ramp(day, 140., 190.)),
            dry: ramp(day, 182., 235.) * (1. - ramp(day, 245., 275.)),
            cold: ramp(day, 305., 335.).max(1. - ramp(day, 59., 85.)),
            shares,
        })
    }
}
