//! Source roadProfiles.ts reader and scalar sampler. Native provider wiring is
//! separate; absence or build mismatch is not a guessed fitted road surface.
use crate::source_math::hypot2;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Distinguish false from numeric zero: source road surfaces use strict false,
/// while the longitudinal profile uses JavaScript truthiness.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Side {
    False,
    True,
    Label(u8),
}
impl Side {
    pub fn truthy(self) -> bool {
        matches!(self, Self::True | Self::Label(1..))
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Profile {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub half: f64,
    pub shoulder: f64,
    pub taper: f64,
    pub elevation: [f64; 4],
    pub cross: f64,
}
impl Profile {
    fn source_valid(&self) -> bool {
        self.from
            .into_iter()
            .chain(self.to)
            .chain(self.elevation)
            .chain([self.half, self.shoulder, self.taper, self.cross])
            .all(f64::is_finite)
            && self.half > 0.
            && self.shoulder > 0.
            && self.taper > 0.
            && self.cross.abs() <= 0.08
            && 2. * self.taper < {
                let dx = self.to[0] - self.from[0];
                let dy = self.to[1] - self.from[1];
                // Finite JSON endpoints can overflow during subtraction. Source
                // Math.hypot returns Infinity; native preparation rejects those
                // coordinates separately rather than changing reader acceptance.
                if dx.is_infinite() || dy.is_infinite() {
                    f64::INFINITY
                } else {
                    hypot2(dx, dy)
                }
            }
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct File {
    pub area: String,
    pub built: String,
    pub tiles: Vec<String>,
    pub profile: Profile,
}
/// Source readRoadProfile shape/build acceptance, separate from native resource
/// admission. Preserve raw tile names (including source-accepted leading zeros).
pub fn read(value: &Value, area: &str, built: Option<&str>) -> Result<Option<File>> {
    let Some(built) = built.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if value.get("version").and_then(Value::as_f64) != Some(1.)
        || value.get("area").and_then(Value::as_str) != Some(area)
        || value.get("built").and_then(Value::as_str) != Some(built)
    {
        return Ok(None);
    }
    let Some(tiles) = value.get("tiles").and_then(Value::as_array) else {
        return Ok(None);
    };
    ensure!(tiles.len() <= 65536, "road profile tile-reference budget");
    if tiles.is_empty()
        || !tiles.iter().all(|v| {
            v.as_str().is_some_and(|s| {
                s.split_once('_').is_some_and(|(a, b)| {
                    !a.is_empty()
                        && !b.is_empty()
                        && a.bytes().chain(b.bytes()).all(|b| b.is_ascii_digit())
                })
            })
        })
    {
        return Ok(None);
    }
    ensure!(
        tiles.iter().all(|v| v.as_str().unwrap().len() <= 128),
        "road profile tile-name budget"
    );
    ensure!(
        area.len() <= 4096 && built.len() <= 128,
        "road profile metadata text budget"
    );
    let Ok(file) = File::deserialize(value) else {
        return Ok(None);
    };
    Ok(file.profile.source_valid().then_some(file))
}
#[derive(Debug,Clone)]
pub struct Prepared {
    profile: Profile,
    length: f64,
    ux: f64,
    uy: f64,
    width: f64,
    reference: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryError<E> {
    Invalid,
    Base(E),
}
impl Prepared {
    pub fn reference(&self) -> f64 {
        self.reference
    }
    pub fn new(profile: Profile, reference: f64) -> Result<Self> {
        ensure!(profile.source_valid(), "invalid source road profile");
        ensure!(
            profile
                .from
                .into_iter()
                .chain(profile.to)
                .chain(profile.elevation)
                .all(|v| v.abs() <= 1e6)
                && [profile.half, profile.shoulder, profile.taper]
                    .into_iter()
                    .all(|v| v <= 100000.)
                && reference.is_finite()
                && reference.abs() <= 1e6,
            "road profile scalar bounds"
        );
        let dx = profile.to[0] - profile.from[0];
        let dy = profile.to[1] - profile.from[1];
        let length = hypot2(dx, dy);
        Ok(Self {
            ux: dx / length,
            uy: dy / length,
            width: profile.half + profile.shoulder,
            length,
            profile,
            reference,
        })
    }
    pub fn bounds(&self) -> [f64; 4] {
        let [x0, y0] = self.profile.from;
        let [x1, y1] = self.profile.to;
        let scale = (self.profile.half + self.profile.shoulder) / hypot2(x1 - x0, y1 - y0);
        let x = ((y1 - y0) * scale).abs();
        let y = ((x1 - x0) * scale).abs();
        [
            x0.min(x1) - x,
            y0.min(y1) - y,
            x0.max(x1) + x,
            y0.max(y1) + y,
        ]
    }
    /// Finite prepared query points only. Base failures propagate at the exact
    /// source call boundary; strength1 must not query an unavailable base.
    pub fn sample<E>(
        &self,
        x: f64,
        y: f64,
        side: Option<Side>,
        mut base: impl FnMut(f64, f64, Option<Side>) -> std::result::Result<f64, E>,
    ) -> std::result::Result<f64, QueryError<E>> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(QueryError::Invalid);
        }
        let mut call = || base(x, y, side).map_err(QueryError::Base);
        // withRoadProfile has no default argument. In particular, omitted
        // (undefined) must reach the base unchanged rather than becoming false.
        if side.is_some_and(Side::truthy) {
            return call();
        }
        let dx = x - self.profile.from[0];
        let dy = y - self.profile.from[1];
        let along = dx * self.ux + dy * self.uy;
        let across = dy * self.ux - dx * self.uy;
        let reach = along.min(self.length - along);
        let room = self.width - across.abs();
        if reach <= 0. || room <= 0. {
            return call();
        }
        let smooth = |v: f64| v * v * (3. - 2. * v);
        let w = smooth((reach / self.profile.taper).min(1.))
            * smooth((room / self.profile.shoulder).min(1.));
        let u = along / self.length;
        let [a, b, c, d] = self.profile.elevation;
        let h = a + u * (b + u * (c + u * d)) + self.profile.cross * across - self.reference;
        if w == 1. {
            Ok(h)
        } else {
            Ok(w * h + (1. - w) * call()?)
        }
    }
}

// withRoadProfile wraps the raw TIN/grid sample before the ordered road
// surface and bridge fits. The two wrappers have different side semantics.
pub(crate) fn terrain(profile:Option<&Prepared>,[x,y]:[f64;2],side:Option<u8>,raw:impl Fn()->f64)->f64 {
    match profile {
        None=>raw(),
        Some(p)=>p.sample(x,y,side.map(Side::Label),|_,_,_|Ok::<_,()>(raw())).unwrap_or(f64::NAN),
    }
}
