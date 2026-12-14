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
    fn body_paint(&self, _key: Key) -> Option<&str> { None }
    fn mission_stars(&self)->Option<u8>{None}
    fn mission_wanted(&mut self,_stars:u8)->Result<(),Error>{Err(Error::Unready)}
    /// Actual player aircraft is a separate Source owner, not a hidden Walker.
    fn player_air(&self)->Option<(sop_core::helicopter::Key,[f64;2])>{None}
    fn retired_before_contacts(&self,_id:CityActorId)->bool{false}
    fn game(&self) -> &Game;
    fn game_mut(&mut self) -> &mut Game;
    fn controlled_key(&self) -> Key;
    /// Actual Source arrest owns player pose/contact exclusion this step.
    fn player_scripted(&self) -> bool {
        false
    }
    fn keys(&self) -> [Option<Key>; 2] {
        [Some(Key::Foreground), None]
    }
    fn active_keys(&self) -> [Option<Key>; 2];
    /// Actual responder-owned City bodies, separate from player and Source
    /// loose ownership. Default wrappers have no additional bodies. The same
    /// body/car_mut/pair_mut methods must resolve every returned full key.
    fn external_count(&self) -> usize {
        0
    }
    fn external_key(&self, _index: usize) -> Option<Key> {
        None
    }
    /// Source threatList has a distinct service order from the contact pass.
    fn crowd_responder_key(&self, index: usize) -> Option<Key> {
        self.external_key(index)
    }
    fn external_active(&self, _key: Key) -> bool {
        false
    }
    /// Genuine Source chasing/responder siren role; ordinary/parked cars false.
    fn external_emergency(&self, _key: Key) -> bool {
        false
    }
    /// Hosted entry remains in loose order; hosted exit rejoins at GetIn.left,
    /// before the remaining OutRise animation releases its actual target.
    fn borrowed_loose_index(&self, _key: Key) -> Option<usize> {
        None
    }
    fn body(&self, key: Key) -> Option<Body<'_>>;
    /// Authenticate the SAME hosted body's linear primary/parked lease.
    /// A numeric City key alone cannot prove its issuer or current generation.
    fn road_peer_owned(&self,_key:Key,_primary:&sop_core::city_identity::CityIds)->bool{false}
    /// Logical rental references may outlive genuine world-body retirement.
    /// They are NEVER enumerated for movement, contacts, support or rendering.
    fn logical_car(&self,key:Key)->Option<&Car>{self.body(key).map(|b|b.car)}
    /// Source fire/call references to the SAME confiscated Original storage.
    /// These are never keys/bodies, movers, contacts or collider/support pins.
    fn retired_original_storage(&self)->Option<(&Car,&Support)>{None}
    fn retired_original_storage_mut(&mut self)->Option<&mut Car>{None}
    fn source_storage(&self,key:Key)->Option<(&Car,&Support)>{
        (key==Key::Foreground).then(||self.retired_original_storage()).flatten()
    }
    fn source_storage_car_mut(&mut self,key:Key)->Option<&mut Car>{
        if key==Key::Foreground{self.retired_original_storage_mut()}else{None}
    }
    fn visit_source_storage(&self,visit:&mut dyn FnMut(Key,&Car,&Support)->Result<(),sop_core::network::NetworkError>)->Result<(),sop_core::network::NetworkError>{
        if let Some((car,support))=self.retired_original_storage(){visit(Key::Foreground,car,support)?;}
        Ok(())
    }
    fn car_mut(&mut self, key: Key) -> Option<&mut Car>;
    fn pair_mut(&mut self, a: Key, b: Key) -> Option<(&mut Car, &mut Car)>;
    /// Called only after the actual retained contact has authenticated current
    /// full support. Other ownership/parking flags are untouched.
    fn resume_contact_support(&mut self,key:Key,world:&impl Ground)->Result<(),Error>{
        let body=self.body(key).ok_or(Error::MissingBody)?;
        if body.held||!native_car::ready(body.car,world,0.05){return Err(Error::Unready);}
        Ok(())
    }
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
    fn resume_contact_support(&mut self,key:Key,world:&impl Ground)->Result<(),Error>{
        if key!=Key::Foreground{return Err(Error::MissingBody);}
        if !native_car::ready(&self.car,world,0.05){return Err(Error::Unready);}
        presentation::car_transform(&self.car,&self.car_support,world).map_err(|_|Error::MissingBody)?;
        self.car_held=false;Ok(())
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
