//! Source dropped courier pictures. No CityId, collision body or physics.
use crate::{
    driving::CourierColour,
    interaction::distance,
    network::{GraphBudget, NetworkError, OwnedAllocation},
};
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
    pub colour: CourierColour,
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
    pub fn drop_at(
        &mut self,
        point: [f64; 2],
        colour: CourierColour,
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
            colour,
            heading,
            height: z,
            age: 0.,
        });
        Ok(id)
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
