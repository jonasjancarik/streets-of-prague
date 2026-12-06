//! Source roadblock.ts geometry/policy. No vehicle, lease or movement authority.
use crate::network::{NetworkError, Point};
use serde::Serialize;
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Spot {
    pub point: Point,
    pub heading: f64,
    pub right: f64,
    pub left: f64,
    pub distance: f64,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Placed {
    pub point: Point,
    pub heading: f64,
}
/// Source ahead walks at most40 edges, resetting its10m sampling at each
/// junction. Across <=330m there are <=34 interior samples +40 boundary samples.
pub const AHEAD_CAPACITY: usize = 74;
pub struct Ahead {
    pub(crate) rows: [Option<Spot>; AHEAD_CAPACITY],
    pub(crate) len: usize,
}
impl Default for Ahead {
    fn default() -> Self {
        Self {
            rows: [None; AHEAD_CAPACITY],
            len: 0,
        }
    }
}
impl Ahead {
    pub fn spots(&self) -> impl Iterator<Item = &Spot> {
        self.rows[..self.len].iter().flatten()
    }
}
pub struct Layout {
    rows: [Option<Placed>; Self::CAPACITY],
    len: usize,
}
impl Layout {
    pub const CAPACITY: usize = 4;
    pub fn cars(&self) -> impl Iterator<Item = &Placed> {
        self.rows[..self.len].iter().flatten()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
fn span(length: f64, width: f64, turn: f64) -> f64 {
    length * turn.cos() + width * turn.sin()
}
fn turn_for(reach: f64, length: f64, width: f64, mut low: f64, mut high: f64) -> f64 {
    for _ in 0..20 {
        let mid = (low + high) * 0.5;
        if span(length, width, mid) > reach {
            low = mid
        } else {
            high = mid
        }
    }
    low
}
pub fn layout(
    spot: Spot,
    right: f64,
    left: f64,
    gap: f64,
    most: usize,
    length: f64,
    width: f64,
) -> Result<Option<Layout>, NetworkError> {
    if !spot
        .point
        .into_iter()
        .chain([spot.heading, right, left, gap, length, width])
        .all(f64::is_finite)
        || right < 0.
        || left < 0.
        || gap <= 0.
        || length <= 0.
        || width <= 0.
        || !matches!(most, 2 | 4)
    {
        return Err(NetworkError::Invalid("Source roadblock layout"));
    }
    let centre = (left - right) * 0.5;
    let arm = (left + right - gap) * 0.5;
    let widest = width.atan2(length);
    let wide = span(length, width, widest);
    let mut extra = 0usize;
    while arm - extra as f64 * (wide + 0.3) > wide + 1.2 {
        extra += 1;
        if 2 + 2 * extra > most {
            return Ok(None);
        }
    }
    let each = if extra > 0 {
        ((arm - wide) / extra as f64 - 0.3).min(wide).max(width)
    } else {
        0.
    };
    let reach = if extra > 0 {
        arm - extra as f64 * (each + 0.3)
    } else {
        arm
    };
    if reach < span(length, width, 1.4) {
        return Ok(None);
    }
    let turn = turn_for(reach, length, width, widest, 1.4);
    let outer = if extra > 0 {
        turn_for(each, length, width, widest, std::f64::consts::FRAC_PI_2)
    } else {
        0.
    };
    let ca = spot.heading.cos();
    let sa = spot.heading.sin();
    let mut offset = gap * 0.5 + span(length, width, turn) * 0.5;
    let mut result = Layout {
        rows: [None; 4],
        len: 0,
    };
    for index in 0..=extra {
        let angle = if index > 0 { outer } else { turn };
        let along = -width * 0.5 * angle.cos() + length * 0.5 * angle.sin();
        for side in [-1., 1.] {
            let across = centre + side * offset;
            let p = Placed {
                point: [
                    spot.point[0] + along * ca - across * sa,
                    spot.point[1] + along * sa + across * ca,
                ],
                heading: spot.heading - side * (std::f64::consts::FRAC_PI_2 + angle),
            };
            result.rows[result.len] = Some(p);
            result.len += 1;
        }
        offset += span(length, width, angle) * 0.5 + 0.3 + span(length, width, outer) * 0.5;
    }
    Ok(Some(result))
}
#[derive(Clone, Copy)]
pub struct Tier {
    pub rest: f64,
    pub gap: f64,
    pub cars: usize,
}
pub fn tier(stars: u8) -> Result<Tier, NetworkError> {
    if !(3..=5).contains(&stars) {
        return Err(NetworkError::Invalid("Source roadblock heat tier"));
    }
    let i = stars as usize;
    Ok(Tier {
        rest: [0., 0., 0., 30., 22., 15.][i],
        gap: [0., 0., 0., 3., 2.7, 2.4][i],
        cars: [0, 0, 0, 2, 4, 4][i],
    })
}
pub fn clears(point: Point, heading: f64, elapsed: f64, heat: f64, target: Point) -> bool {
    let dx = target[0] - point[0];
    let dy = target[1] - point[1];
    let d = dx.hypot(dy);
    let past = dx * heading.cos() + dy * heading.sin();
    heat <= 0. || past > 20. && d > 25. || d >= 450. || elapsed > 90. && d > 150.
}

use crate::{
    city_identity::CityActorId,
    driving::Car,
    vehicle::{self, FourWheelClass},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Key {
    pub epoch: u32,
    pub serial: u32,
}
/// Private transient Source provenance, not a save field or a general mass setter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    key: Key,
    id: CityActorId,
    profile: u16,
}
pub struct Stand {
    identity: Identity,
}
pub struct Release {
    identity: Identity,
}
/// Linear proof of the actual Source Stand/Clear on this same canonical car.
/// The backend receives no writable mass value or general-purpose setter.
pub struct MassEffect {
    identity: Identity,
    parked: bool,
}
impl MassEffect {
    pub fn owner(&self) -> (Key, CityActorId) {
        self.identity.owner()
    }
    pub fn authenticates(&self, car: &Car) -> bool {
        self.identity.profile_matches(car)
            && if self.parked {
                car.source_roadblock == Some(self.identity)
            } else {
                car.source_roadblock.is_none()
            }
    }
    pub fn parked(&self) -> bool {
        self.parked
    }
}
pub struct Block {
    key: Key,
    pub spot: Spot,
    pub elapsed: f64,
    members: [Option<Identity>; 4],
    closed: bool,
}
impl Identity {
    pub(crate) fn rebind(mut self,car:&Car,old:u32,next:u32,id:CityActorId)->Result<Self,NetworkError>{if self.key.epoch!=old||self.id!=id||!self.profile_matches(car)||old.checked_add(1)!=Some(next){return Err(NetworkError::Invalid("stopped Source block owner"));}self.key.epoch=next;Ok(self)}
    fn profile_matches(self, car: &Car) -> bool {
        car.four_wheel()
            .is_some_and(|c| c.class == FourWheelClass::Police)
            && vehicle::canonical_profile_stamp(car) == Some(self.profile)
    }
    pub(crate) fn effective_mass(self, car: &Car) -> f64 {
        if self.profile_matches(car) {
            car.four_wheel().unwrap().physical_spec.mass * 1.6
        } else {
            f64::NAN
        }
    }
    pub fn owner(self) -> (Key, CityActorId) {
        (self.key, self.id)
    }
}
impl Block {
    pub fn can_rebind_epoch(&self,old:u32,next:u32)->bool{self.key.epoch==old&&old.checked_add(1)==Some(next)&&self.members.iter().flatten().all(|m|m.key.epoch==old)}
    pub fn rebind_epoch(&mut self,old:u32,next:u32)->Result<(),NetworkError>{if !self.can_rebind_epoch(old,next){return Err(NetworkError::Invalid("stopped Source block lifecycle"));}self.key.epoch=next;for m in self.members.iter_mut().flatten(){m.key.epoch=next;}Ok(())}
    pub fn new(key: Key, spot: Spot) -> Result<Self, NetworkError> {
        if key.epoch == 0
            || key.serial == 0
            || !spot
                .point
                .into_iter()
                .chain([spot.heading])
                .all(f64::is_finite)
        {
            return Err(NetworkError::Invalid("Source block identity/position"));
        }
        Ok(Self {
            key,
            spot,
            elapsed: 0.,
            members: [None; 4],
            closed: false,
        })
    }
    pub fn key(&self) -> Key {
        self.key
    }
    pub fn ids(&self) -> impl Iterator<Item = CityActorId> + '_ {
        self.members.iter().flatten().map(|m| m.id)
    }
    pub fn stand(&mut self, car: &Car, id: CityActorId) -> Result<Stand, NetworkError> {
        if self.closed
            || car.source_roadblock.is_some()
            || self.ids().any(|old| old == id)
            || car.burnt == Some(true)
            || !car
                .four_wheel()
                .is_some_and(|c| c.class == FourWheelClass::Police)
        {
            return Err(NetworkError::Invalid("Source block canonical chassis"));
        }
        let profile = vehicle::canonical_profile_stamp(car)
            .ok_or(NetworkError::Invalid("Source block actual profile"))?;
        let slot = self
            .members
            .iter_mut()
            .find(|m| m.is_none())
            .ok_or(NetworkError::Limit("Source block layout car count"))?;
        let identity = Identity {
            key: self.key,
            id,
            profile,
        };
        *slot = Some(identity);
        Ok(Stand { identity })
    }
    pub fn advance(&mut self, dt: f64, heat: f64, target: Point) -> Result<bool, NetworkError> {
        if !dt.is_finite()
            || dt <= 0.
            || dt > 0.05
            || !heat.is_finite()
            || !target.into_iter().all(f64::is_finite)
        {
            return Err(NetworkError::Invalid("Source block actual frame"));
        }
        self.elapsed += dt;
        self.closed |= clears(
            self.spot.point,
            self.spot.heading,
            self.elapsed,
            heat,
            target,
        );
        Ok(self.closed)
    }
    pub fn release(&mut self, id: CityActorId) -> Result<Release, NetworkError> {
        if !self.closed {
            return Err(NetworkError::Invalid("Source block still active"));
        }
        let slot = self
            .members
            .iter_mut()
            .find(|m| m.is_some_and(|m| m.id == id))
            .ok_or(NetworkError::Invalid("Source block release full ID"))?;
        Ok(Release {
            identity: slot.take().unwrap(),
        })
    }
}
impl Car {
    pub fn park_from_roadblock(&mut self, proof: Stand) -> Result<MassEffect, NetworkError> {
        if self.source_roadblock.is_some() || !proof.identity.profile_matches(self) {
            return Err(NetworkError::Invalid("Source block park profile/owner"));
        }
        self.source_roadblock = Some(proof.identity);
        Ok(MassEffect {
            identity: proof.identity,
            parked: true,
        })
    }
    pub fn clear_from_roadblock(&mut self, proof: Release) -> Result<MassEffect, NetworkError> {
        if self.source_roadblock != Some(proof.identity) || !proof.identity.profile_matches(self) {
            return Err(NetworkError::Invalid("Source block clear profile/owner"));
        }
        self.source_roadblock = None;
        Ok(MassEffect {
            identity: proof.identity,
            parked: false,
        })
    }
    pub fn source_roadblock_owner(&self) -> Option<(Key, CityActorId)> {
        self.source_roadblock.map(Identity::owner)
    }
}
