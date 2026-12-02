//! Borrowed union of actual player/reserved bodies and responder-owned cars.
//! No CityVehicle or actor lease is cloned, and no car is also Source loose.
use super::*;
use native_motion::{Body, Error, Key};
use sop_core::play::Game;
pub struct Bodies<'a, H: HostBodies> {
    pub base: &'a mut H,
    pub police: Option<&'a mut State>,
}
impl<'a, H: HostBodies> Bodies<'a, H> {
    pub fn new(base: &'a mut H, police: &'a mut State) -> Result<Self, NetworkError> {
        if base.external_count() + police.cars.len() > 1024 {
            return Err(NetworkError::Limit("police aggregate body table"));
        }
        for car in &police.cars {
            if base.body(Key::City(car.vehicle.id())).is_some() {
                return Err(NetworkError::Invalid("duplicate actual police/player body"));
            }
        }
        Ok(Self {
            base,
            police: Some(police),
        })
    }
    pub fn optional(base: &'a mut H, police: Option<&'a mut State>) -> Result<Self, NetworkError> {
        match police {
            Some(police) => Self::new(base, police),
            None => Ok(Self { base, police: None }),
        }
    }
    fn cars(&self) -> &[Chase] {
        self.police.as_deref().map_or(&[], |p| p.cars.as_slice())
    }
    fn cars_mut(&mut self) -> &mut [Chase] {
        match self.police.as_deref_mut() {
            Some(p) => p.cars.as_mut_slice(),
            None => &mut [],
        }
    }
    fn index(&self, key: Key) -> Option<usize> {
        match key {
            Key::City(id) => self.cars().iter().position(|c| c.vehicle.id() == id),
            _ => None,
        }
    }
}
impl<H: HostBodies> HostBodies for Bodies<'_, H> {
    fn retired_before_contacts(&self,id:CityActorId)->bool{self.base.retired_before_contacts(id)||self.police.as_ref().is_some_and(|p|p.retired_before_contacts(id))}
    fn game(&self) -> &Game {
        self.base.game()
    }
    fn game_mut(&mut self) -> &mut Game {
        self.base.game_mut()
    }
    fn controlled_key(&self) -> Key {
        self.base.controlled_key()
    }
    fn player_scripted(&self) -> bool {
        self.police.as_ref().is_some_and(|p| p.arresting) || self.base.player_scripted()
    }
    fn keys(&self) -> [Option<Key>; 2] {
        self.base.keys()
    }
    fn active_keys(&self) -> [Option<Key>; 2] {
        self.base.active_keys()
    }
    fn borrowed_loose_index(&self, key: Key) -> Option<usize> {
        self.base.borrowed_loose_index(key)
    }
    fn external_count(&self) -> usize {
        self.base.external_count() + self.cars().len()
    }
    fn external_key(&self, index: usize) -> Option<Key> {
        let n = self.base.external_count();
        if index < n {
            self.base.external_key(index)
        } else {
            self.cars()
                .get(index - n)
                .map(|c| Key::City(c.vehicle.id()))
        }
    }
    fn external_active(&self, key: Key) -> bool {
        self.index(key)
            .map_or_else(|| self.base.external_active(key), |i| !self.cars()[i].held || self.cars()[i].vehicle.car.external_motion.is_some())
    }
    fn external_emergency(&self, key: Key) -> bool {
        self.index(key).map_or_else(
            || self.base.external_emergency(key),
            |i| {
                let c = &self.cars()[i];
                !c.calm && !c.wrecked && self.police.as_ref().is_some_and(|p| p.wanted.heat() > 0.)
            },
        )
    }
    fn body(&self, key: Key) -> Option<Body<'_>> {
        if let Some(i) = self.index(key) {
            let c = &self.cars()[i];
            Some(Body {
                car: &c.vehicle.car,
                support: &c.vehicle.support,
                held: c.held && c.vehicle.car.external_motion.is_none(),
                transform: Some(c.transform),
            })
        } else {
            self.base.body(key)
        }
    }
    fn logical_car(&self, key: Key) -> Option<&Car> {
        self.body(key)
            .map(|b| b.car)
            .or_else(|| {
                self.police.as_deref().and_then(|p| {
                    p.retired_logical.iter().find_map(|r| match r {
                        crate::native_player_vehicle::Retired::City(c) if c.key() == key => {
                            Some(&c.vehicle().car)
                        }
                        _ => None,
                    })
                })
            })
            .or_else(|| self.base.logical_car(key))
    }
    fn car_mut(&mut self, key: Key) -> Option<&mut Car> {
        if let Some(i) = self.index(key) {
            Some(&mut self.cars_mut()[i].vehicle.car)
        } else {
            self.base.car_mut(key)
        }
    }
    fn pair_mut(&mut self, a: Key, b: Key) -> Option<(&mut Car, &mut Car)> {
        if a == b {
            return None;
        }
        match (self.index(a), self.index(b)) {
            (Some(i), Some(j)) => {
                if i < j {
                    let (l, r) = self.cars_mut().split_at_mut(j);
                    Some((&mut l[i].vehicle.car, &mut r[0].vehicle.car))
                } else {
                    let (l, r) = self.cars_mut().split_at_mut(i);
                    Some((&mut r[0].vehicle.car, &mut l[j].vehicle.car))
                }
            }
            (Some(i), None) => Some((
                &mut self.police.as_deref_mut()?.cars[i].vehicle.car,
                self.base.car_mut(b)?,
            )),
            (None, Some(j)) => Some((
                self.base.car_mut(a)?,
                &mut self.police.as_deref_mut()?.cars[j].vehicle.car,
            )),
            (None, None) => self.base.pair_mut(a, b),
        }
    }
    fn refresh_transform(&mut self, key: Key, world: &impl Ground) -> Result<(), Error> {
        if let Some(i) = self.index(key) {
            let c = &mut self.cars_mut()[i];
            if !c.held {
                c.transform =
                    presentation::car_transform(&c.vehicle.car, &c.vehicle.support, world)
                        .map_err(|_| Error::Unready)?;
            }
            Ok(())
        } else {
            self.base.refresh_transform(key, world)
        }
    }
    fn record_impact(&mut self, a: Key, b: Key, hit: f64) {
        self.base.record_impact(a, b, hit)
    }
}
