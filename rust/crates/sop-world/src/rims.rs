//! Source TileWorld.rimAt, including its first-sample 1/8-m cache semantics.
//! Hosts must provide complete, ready collision, deck, below and roof evidence.
use sop_core::physical::{Rim, RimError};
use std::collections::HashMap;
const MAX_ENTRIES: usize = 100_000;
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const CLIMB: f64 = 1.5;
const PARAPET: f64 = 1.;
const WIDTH: f64 = 0.35;
const FASCIA: f64 = 1.2;
pub trait RimWorld {
    /// Known absent deck is NaN, distinct from missing/unready evidence.
    fn level_at(&mut self, x: f64, y: f64, level: i32) -> Result<f64, RimError>;
    fn cell_at(&mut self, x: f64, y: f64, level: i32, z: f64) -> Result<u8, RimError>;
    fn below_height(&mut self, x: f64, y: f64, z: f64) -> Result<f64, RimError>;
    /// Known no roof is -Infinity; incomplete generated/landmark roofs are Err.
    fn rooftop_at(&mut self, x: f64, y: f64) -> Result<f64, RimError>;
}
pub struct RimCache {
    values: HashMap<u64, Rim>,
    stamp: Option<f64>,
}
impl RimCache {
    pub fn prepare() -> Result<Self, RimError> {
        let mut values = HashMap::new();
        // Source permits entry 100001 and clears before the following query.
        values
            .try_reserve(MAX_ENTRIES + 1)
            .map_err(|_| RimError::Limit)?;
        let cache = Self {
            values,
            stamp: None,
        };
        if cache.budget_bytes() > MAX_BYTES {
            return Err(RimError::Limit);
        }
        Ok(cache)
    }
    /// Conservative resident charge, including bucket/control/alignment slack.
    pub fn budget_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.values.capacity().next_power_of_two() * (std::mem::size_of::<(u64, Rim)>() + 16)
    }
    pub fn len(&self) -> usize {
        self.values.len()
    }
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
    /// stamp is the actual source terrainRevision*1024+loaded.size expression.
    /// The owner must update it on real source-equivalent joins/retirements.
    pub fn at(
        &mut self,
        x: f64,
        y: f64,
        level: i32,
        z: f64,
        stamp: f64,
        world: &mut impl RimWorld,
    ) -> Result<Rim, RimError> {
        if level <= 0 {
            return Ok(Rim::Clear);
        }
        if ![x, y, z, stamp].iter().all(|v| v.is_finite()) || stamp < 0. {
            return Err(RimError::Invalid);
        }
        // Use source f64 grouping/key aliasing, not a supposedly better grid key.
        let key = ((f64::from(level) + 64.) * 1e6 + (x * 8.).floor() + 5e5) * 1e6
            + (y * 8.).floor()
            + 5e5;
        if !key.is_finite() {
            return Err(RimError::Invalid);
        }
        if self.stamp != Some(stamp) || self.values.len() > MAX_ENTRIES {
            self.values.clear();
            self.stamp = Some(stamp);
        }
        let bits = if key == 0. { 0 } else { key.to_bits() };
        if let Some(rim) = self.values.get(&bits) {
            return Ok(*rim);
        }
        let rim = query(world, x, y, level, z)?;
        self.values.insert(bits, rim);
        Ok(rim)
    }
}
fn drop_at(w: &mut impl RimWorld, x: f64, y: f64, level: i32, z: f64) -> Result<bool, RimError> {
    if w.level_at(x, y, level)?.is_finite() || w.cell_at(x, y, level, z)? == 0 {
        return Ok(false);
    }
    let below = w.below_height(x, y, z)?;
    let roof = w.rooftop_at(x, y)?;
    if !below.is_finite() || roof.is_nan() {
        return Err(RimError::Invalid);
    }
    Ok(below < z - CLIMB && roof < z + PARAPET && roof < below + 1.)
}
/// Sight checks use the same wall geometry without inserting visual samples
/// into a simulation owner's first-sample cache.
pub fn blocks_sight(w:&mut impl RimWorld,x:f64,y:f64,level:i32,from:f64,z:f64)->Result<bool,RimError>{
    Ok(level>0 && matches!(query(w,x,y,level,from)?,Rim::Wall{top,..} if z<top))
}
fn query(w: &mut impl RimWorld, x: f64, y: f64, level: i32, z: f64) -> Result<Rim, RimError> {
    let mut rim = Rim::Clear;
    let (mut nx, mut ny, mut n) = (0., 0., 0);
    let here = w.level_at(x, y, level)?;
    if here.is_finite() && w.cell_at(x, y, level, z)? == 0 {
        for k in 0..8 {
            let a = (k as f64 * std::f64::consts::PI) / 4.;
            let (c, s) = (a.cos(), a.sin());
            if drop_at(w, x + c * WIDTH, y + s * WIDTH, level, z)? {
                nx -= c;
                ny -= s;
                n += 1;
            }
        }
        let l = nx.hypot(ny);
        if n > 0 && l > 1e-6 {
            rim = Rim::Wall {
                top: here + PARAPET,
                foot: here - FASCIA,
                nx: nx / l,
                ny: ny / l,
            };
        }
    } else if drop_at(w, x, y, level, z)? {
        let mut top = f64::NEG_INFINITY;
        for k in 0..8 {
            let a = (k as f64 * std::f64::consts::PI) / 4.;
            let (c, s) = (a.cos(), a.sin());
            let h = w.level_at(x + c * 0.3, y + s * 0.3, level)?;
            if !h.is_finite() || (h - z).abs() > CLIMB {
                continue;
            }
            nx += c;
            ny += s;
            top = top.max(h);
        }
        let l = nx.hypot(ny);
        rim = if top == f64::NEG_INFINITY {
            Rim::Air
        } else if l > 1e-6 {
            Rim::Wall {
                top: top + PARAPET,
                foot: top - FASCIA,
                nx: -nx / l,
                ny: -ny / l,
            }
        } else {
            Rim::Clear
        };
    }
    Ok(rim)
}
