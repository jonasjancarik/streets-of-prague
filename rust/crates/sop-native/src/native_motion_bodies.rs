//! Borrow actual controlled/reserved bodies; roles do not follow numeric keys.
//! Legacy Game supplies its original one-body provider without changing behavior.
use super::*;
use sop_core::{driving::Car, support::Support};
#[derive(Clone, Copy)]
pub struct Body<'a> {
    pub car: &'a Car,
    pub support: &'a Support,
    pub held: bool,
    pub transform: Option<Transform>,
}
pub trait HostBodies {
    fn game(&self) -> &Game;
    fn game_mut(&mut self) -> &mut Game;
    fn controlled_key(&self) -> Key;
    fn keys(&self) -> [Option<Key>; 2] {
        [Some(Key::Foreground), None]
    }
    fn active_keys(&self) -> [Option<Key>; 2];
    /// Hosted entry remains in loose order; hosted exit rejoins at GetIn.left,
    /// before the remaining OutRise animation releases its actual target.
    fn borrowed_loose_index(&self, _key: Key) -> Option<usize> {
        None
    }
    fn body(&self, key: Key) -> Option<Body<'_>>;
    fn car_mut(&mut self, key: Key) -> Option<&mut Car>;
    fn pair_mut(&mut self, a: Key, b: Key) -> Option<(&mut Car, &mut Car)>;
    fn refresh_transform(&mut self, key: Key, world: &impl Ground) -> Result<(), Error>;
    fn record_impact(&mut self, a: Key, b: Key, hit: f64);
    fn controls(&self, key: Key) -> bool {
        self.game().driving && key == self.controlled_key()
    }
}
impl HostBodies for Game {
    fn game_mut(&mut self) -> &mut Game {
        self
    }
    fn game(&self) -> &Game {
        self
    }
    fn controlled_key(&self) -> Key {
        Key::Foreground
    }
    fn active_keys(&self) -> [Option<Key>; 2] {
        [self.driving.then_some(Key::Foreground), None]
    }
    fn body(&self, key: Key) -> Option<Body<'_>> {
        (key == Key::Foreground).then_some(Body {
            car: &self.car,
            support: &self.car_support,
            held: self.car_held,
            transform: None,
        })
    }
    fn car_mut(&mut self, key: Key) -> Option<&mut Car> {
        (key == Key::Foreground).then_some(&mut self.car)
    }
    fn pair_mut(&mut self, _: Key, _: Key) -> Option<(&mut Car, &mut Car)> {
        None
    }
    fn refresh_transform(&mut self, key: Key, world: &impl Ground) -> Result<(), Error> {
        if key != Key::Foreground {
            return Err(Error::MissingBody);
        }
        if !self.car_held {
            presentation::car_transform(&self.car, &self.car_support, world)
                .map_err(|_| Error::MissingBody)?;
        }
        Ok(())
    }
    fn record_impact(&mut self, a: Key, b: Key, hit: f64) {
        if a == Key::Foreground || b == Key::Foreground {
            self.last_impact = self.last_impact.max(hit);
            self.collisions = self.collisions.saturating_add(1);
        }
    }
}
