//! Source Bags ground/carried/parcel state. No CityId, collider or movement.
use crate::{
    driving::CourierColour,
    interaction::distance,
    network::{GraphBudget, NetworkError, OwnedAllocation},
};
/// A mission parcel is not one of the source traffic courier-box colours.
/// Keep the vehicle catalogue's three-colour type separate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagColour {
    Courier(CourierColour),
    Parcel,
}
// Both car attachments occupy the existing one-byte field; no Scene/Car
// record allowance may silently grow when adding the Source parcel.
const _:()=assert!(std::mem::size_of::<Option<BagColour>>()==std::mem::size_of::<Option<CourierColour>>()&&std::mem::align_of::<Option<BagColour>>()==std::mem::align_of::<Option<CourierColour>>());
impl From<CourierColour> for BagColour {
    fn from(value: CourierColour) -> Self {
        Self::Courier(value)
    }
}
impl BagColour {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Courier(c) => c.as_str(),
            Self::Parcel => "#f2a51a",
        }
    }
    pub const fn hex(self) -> u32 {
        match self {
            Self::Courier(c) => c.hex(),
            Self::Parcel => 0xf2a51a,
        }
    }
    pub const fn courier(self) -> Option<CourierColour> {
        match self {
            Self::Courier(c) => Some(c),
            Self::Parcel => None,
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        if value == "#f2a51a" {
            Some(Self::Parcel)
        } else {
            CourierColour::parse(value).map(Self::Courier)
        }
    }
}
impl serde::Serialize for BagColour {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}
impl<'de> serde::Deserialize<'de> for BagColour {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = <String as serde::Deserialize>::deserialize(deserializer)?;
        Self::parse(&value).ok_or_else(|| serde::de::Error::custom("unsupported native bag colour"))
    }
}
/// Exact Bags.carried/parcel/showBack ownership. One player carries it; there is
/// no independently ticking mission picture or second ground-bag identity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    carried: Option<BagColour>,
    parcel: bool,
}
impl Carried {
    pub fn carried(&self) -> Option<BagColour> {
        self.carried
    }
    pub fn parcel(&self) -> bool {
        self.parcel
    }
    pub fn back(&self) -> Option<BagColour> {
        if self.parcel {
            Some(BagColour::Parcel)
        } else {
            self.carried
        }
    }
    pub fn carry(&mut self, colour: Option<BagColour>) {
        self.carried = colour;
    }
    pub fn carry_parcel(&mut self, on: bool) {
        self.parcel = on;
    }
    /// Source drop first, then carry(null). An unavailable actual ground/drop
    /// consumer must refuse before publishing an ID or changing carried state.
    pub fn put_down(
        &mut self,
        point: [f64; 2],
        heading: f64,
        drop_bag: &mut dyn FnMut([f64; 2], BagColour, f64) -> Result<u64, Error>,
    ) -> Result<Option<u64>, Error> {
        let Some(colour) = self.carried else {
            return Ok(None);
        };
        if !point.into_iter().chain([heading]).all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        let id = drop_bag(point, colour, heading)?;
        self.carry(None);
        Ok(Some(id))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Capacity,
    Unready,
    Provider(NetworkError),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bag {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
    pub height: f64,
    pub colour: BagColour,
    pub age: f64,
}
pub struct Bags {
    list: Vec<Bag>,
    limit: usize,
    next: u64,
    fault: Option<Error>,
    bytes: usize,
    _allocation: OwnedAllocation,
}
impl Bags {
    pub fn new(budget: &GraphBudget, limit: usize) -> Result<Self, NetworkError> {
        if limit == 0 || limit > 128 {
            return Err(NetworkError::Limit("courier bags"));
        }
        let bytes = limit * std::mem::size_of::<Bag>() + 512;
        let allocation = budget.reserve_owned(0, bytes)?;
        let mut list = Vec::new();
        list.try_reserve_exact(limit)
            .map_err(|_| NetworkError::Limit("courier bag allocation"))?;
        Ok(Self {
            list,
            limit,
            next: 1,
            fault: None,
            bytes,
            _allocation: allocation,
        })
    }
    pub fn list(&self) -> &[Bag] {
        &self.list
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn available(&self) -> usize {
        self.limit - self.list.len()
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    pub fn can_drop(&self) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.available() == 0 || self.next == u64::MAX {
            Err(Error::Capacity)
        } else {
            Ok(())
        }
    }
    /// Count-only preflight; actual next ID advances only in drop_at.
    pub fn preflight_drops(&self,count:usize)->Result<(),Error>{
        if let Some(e)=self.fault{return Err(e);}
        if count>self.available()||self.next.checked_add(count as u64).is_none(){Err(Error::Capacity)}else{Ok(())}
    }
    pub fn drop_at(
        &mut self,
        point: [f64; 2],
        colour: impl Into<BagColour>,
        heading: f64,
        height: &mut dyn FnMut(f64, f64) -> Result<f64, Error>,
    ) -> Result<u64, Error> {
        self.can_drop()?;
        if !point.into_iter().chain([heading]).all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        let z = height(point[0], point[1])?;
        if !z.is_finite() {
            return Err(Error::Invalid);
        }
        let id = self.next;
        self.next += 1;
        self.list.push(Bag {
            id,
            x: point[0],
            y: point[1],
            colour: colour.into(),
            heading,
            height: z,
            age: 0.,
        });
        Ok(id)
    }
    /// Source strict reach and first-insertion tie ownership, without copying
    /// the list or accepting an unavailable/failed ground-bag owner.
    pub fn near(&self, point: [f64; 2], radius: f64) -> Result<Option<(&Bag, f64)>, Error> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        if !point.into_iter().chain([radius]).all(f64::is_finite) || radius < 0. {
            return Err(Error::Invalid);
        }
        let mut best = None;
        let mut best_d = radius;
        for bag in &self.list {
            let d = distance(bag.x - point[0], bag.y - point[1]);
            if d < best_d {
                best = Some(bag);
                best_d = d;
            }
        }
        Ok(best.map(|bag| (bag, best_d)))
    }
    pub fn take(&mut self, id: u64, carried: &mut Carried) -> Result<Bag, Error> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        let i = self
            .list
            .iter()
            .position(|b| b.id == id)
            .ok_or(Error::Invalid)?;
        let bag = self.list.remove(i);
        carried.carry(Some(bag.colour));
        Ok(bag)
    }
    pub fn put_down(
        &mut self,
        carried: &mut Carried,
        point: [f64; 2],
        heading: f64,
        height: &mut dyn FnMut(f64, f64) -> Result<f64, Error>,
    ) -> Result<Option<u64>, Error> {
        carried.put_down(point, heading, &mut |point, colour, heading| {
            self.drop_at(point, colour, heading, height)
        })
    }
    /// Source insertion order and strict >183s/>150m retirement. No per-frame
    /// clone/allocation; an unexpected provider failure is fatal, not retryable.
    pub fn update(
        &mut self,
        dt: f64,
        eye: [f64; 2],
        height: &mut dyn FnMut(f64, f64) -> Result<f64, Error>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !dt.is_finite() || dt < 0. || !eye.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        let mut i = 0;
        while i < self.list.len() {
            let b = &mut self.list[i];
            b.age += dt;
            if b.age > 183. || distance(b.x - eye[0], b.y - eye[1]) > 150. {
                self.list.remove(i);
                continue;
            }
            let z = match height(b.x, b.y) {
                Ok(z) if z.is_finite() => z,
                Ok(_) => {
                    self.fault = Some(Error::Invalid);
                    return Err(Error::Invalid);
                }
                Err(e) => {
                    self.fault = Some(e);
                    return Err(e);
                }
            };
            let left = 183. - b.age;
            b.height = z - if left < 3. {
                (1. - left / 3.) * 0.5
            } else {
                0.
            };
            i += 1;
        }
        Ok(())
    }
}
#[cfg(test)]
mod carried_tests {
    use super::*;
    #[test]
    fn actual_shared_ground_ids_strict_reach_ties_and_take_putdown_order() {
        let budget = GraphBudget::new(Default::default());
        let mut bags = Bags::new(&budget, 4).unwrap();
        let mut height = |_: f64, _: f64| Ok(2.);
        let a = bags
            .drop_at([-1., 0.], CourierColour::Pink, 0., &mut height)
            .unwrap();
        let b = bags
            .drop_at([1., 0.], BagColour::Parcel, 0., &mut height)
            .unwrap();
        assert_eq!(bags.near([0., 0.], 1.).unwrap(), None);
        assert_eq!(bags.near([0., 0.], 2.).unwrap().unwrap().0.id, a);
        let mut carried = Carried::default();
        bags.take(a, &mut carried).unwrap();
        assert_eq!(bags.near([0., 0.], 2.).unwrap().unwrap().0.id, b);
        assert_eq!(
            carried.back(),
            Some(BagColour::Courier(CourierColour::Pink))
        );
        carried.carry_parcel(true);
        assert_eq!(carried.back(), Some(BagColour::Parcel));
        let before = carried;
        assert_eq!(
            bags.put_down(&mut carried, [3., 4.], 0.4, &mut |_, _| Err(Error::Unready)),
            Err(Error::Unready)
        );
        assert_eq!(carried, before);
        assert_eq!(bags.list().len(), 1);
        let c = bags
            .put_down(&mut carried, [3., 4.], 0.4, &mut height)
            .unwrap()
            .unwrap();
        assert!(c > b && b > a);
        assert_eq!(bags.list().iter().map(|b| b.id).collect::<Vec<_>>(), [b, c]);
        assert_eq!(carried.carried(), None);
        assert_eq!(carried.back(), Some(BagColour::Parcel));
        carried.carry_parcel(false);
        assert_eq!(carried.back(), None);
        bags.take(b, &mut carried).unwrap();
        assert_eq!(carried.carried(), Some(BagColour::Parcel));
        assert!(bags.take(b, &mut carried).is_err());
        assert_eq!(carried.carried(), Some(BagColour::Parcel));
    }
    #[test]
    fn colour_wire_and_missing_drop_do_not_invent_vehicle_colour_or_publish() {
        for colour in [
            BagColour::Courier(CourierColour::Pink),
            BagColour::Courier(CourierColour::Green),
            BagColour::Courier(CourierColour::Blue),
            BagColour::Parcel,
        ] {
            assert_eq!(
                serde_json::to_string(&colour).unwrap(),
                format!("\"{}\"", colour.as_str())
            );
            assert_eq!(
                serde_json::from_str::<BagColour>(&serde_json::to_string(&colour).unwrap())
                    .unwrap(),
                colour
            );
        }
        assert!(CourierColour::parse(BagColour::Parcel.as_str()).is_none());
        assert!(serde_json::from_str::<BagColour>("\"#123456\"").is_err());
        let mut carried = Carried::default();
        assert_eq!(
            carried.put_down([f64::NAN, 0.], 0., &mut |_, _, _| panic!(
                "Source empty carried does not drop"
            )),
            Ok(None)
        );
        carried.carry(Some(BagColour::Parcel));
        assert_eq!(
            carried.put_down([0., 0.], 0., &mut |_, _, _| Err(Error::Capacity)),
            Err(Error::Capacity)
        );
        assert_eq!(carried.back(), Some(BagColour::Parcel));
    }
}
