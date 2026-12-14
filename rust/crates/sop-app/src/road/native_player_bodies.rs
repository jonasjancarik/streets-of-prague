//! Actual original/controlled body references and the one source loose scheduler.
use super::*;
use crate::native_motion::{self, Body, HostBodies};
use sop_core::{
    driving::{cycle::Ride, native_coast},
    play::{Ground, PlayOptions, native_car},
    presentation::{self, Transform},
};

pub struct Bodies<'a> {
    air:Option<(sop_core::helicopter::Key,[f64;2])>,
    pub(super) player: &'a mut NativePlayerVehicle,
    pub(super) game: &'a mut Game,
}
impl ParkedHatch {
    pub fn held(&self) -> bool {
        self.motion.held
    }
    pub fn retained_transform(&self) -> Option<Transform> {
        self.motion.transform
    }
}
fn ready_pose(
    car: &Car,
    support: &Support,
    world: &impl Ground,
) -> Result<(Support, Transform), Error> {
    let mut support = support.clone();
    if support.height.is_none() {
        if !world.ready(car.x, car.y) {
            return Err(Error::Motion(native_motion::Error::Unready));
        }
        support.track(world, car.x, car.y);
    }
    if support.height.is_none_or(|h| !h.is_finite()) {
        return Err(Error::InvalidGame);
    }
    let pose = presentation::car_transform(car, &support, world).map_err(|e| {
        Error::Motion(match e {
            presentation::ExtractError::Unready => native_motion::Error::Unready,
            _ => native_motion::Error::MissingBody,
        })
    })?;
    Ok((support, pose))
}
fn advance_body(
    car: &mut Car,
    support: &mut Support,
    state: &mut ReturnMotionState,
    world: &impl Ground,
    dt: f64,
) -> Result<(), Error> {
    state.active = false;
    if car.external_motion.is_some() {
        state.held=false;
        state.transform=Some(ready_pose(car,support,world)?.1);
        return Ok(()); // The shared Scene already advanced this same body.
    }
    match native_car::readiness(car, world, dt) {
        Ok(()) => (),
        Err(native_car::Error::Unready) => {
            state.held = true;
            car.vx = 0.;
            car.vy = 0.;
            car.w = 0.;
            car.braking = true;
            return Ok(());
        }
        Err(error) => return Err(Error::Motion(native_motion::Error::Motion(error))),
    }
    let resumed = state.held;
    state.held = false;
    let moving = native_coast::moving(car);
    state.active = moving || !state.settled || resumed;
    if state.active {
        state.settled = !moving;
        native_car::advance(car, support, world, None, dt)
            .map_err(|e| Error::Motion(native_motion::Error::Motion(e)))?;
        state.transform = Some(ready_pose(car, support, world)?.1);
    }
    Ok(())
}
impl Bodies<'_> {
    pub fn prepare_source_original_retirement(&self,epoch:u64)->Result<SourceOriginalRetirement,Error>{
        self.player.prepare_source_original_retirement(epoch,self.game)
    }
    pub fn source_original_retirement_current(&self,epoch:u64,prepared:&SourceOriginalRetirement)->Result<(),Error>{
        self.player.source_original_retirement_current(epoch,self.game,prepared)
    }
    pub fn retire_source_original(&mut self,epoch:u64,prepared:&mut Option<SourceOriginalRetirement>)->Result<OriginalRetired,Error>{
        self.player.retire_source_original(epoch,self.game,prepared)
    }
}
impl NativePlayerVehicle {
    pub fn bodies<'a>(&'a mut self, game: &'a mut Game) -> Bodies<'a> {
        Bodies { player: self, game, air:None }
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    pub fn play_options(&self, mut options: PlayOptions) -> PlayOptions {
        options.car_absent = !self.current_present();
        options.actor_local_parked_car = true;
        options.external_parked_car_motion = true;
        options
    }
    /// Prepare a genuine original-hatch pose from its actual ready CPU world.
    /// On cold restore Main may use the retained initial seed world here while
    /// streaming prepares the saved rider's different tile. No ground is invented.
    pub fn prepare_original(&mut self, game: &mut Game, world: &impl Ground) -> Result<(), Error> {
        if self.original_absent {
            return Ok(());
        }
        if let Some(p) = &mut self.parked {
            let (support, pose) = ready_pose(&p.car, &p.support, world)?;
            p.support = support;
            p.motion.transform = Some(pose);
        } else {
            let (support, pose) = ready_pose(&game.car, &game.car_support, world)?;
            game.car_support = support;
            self.original_motion.transform = Some(pose);
        }
        Ok(())
    }
    /// After actual Game tick, before city-loose advance/frozen Traffic snapshot.
    /// Only the real unoccupied original hatch advances here; Game retains the
    /// controlled driving/boarding update. Same native null-control integrator.
    pub fn advance_parked(
        &mut self,
        game: &mut Game,
        world: &impl Ground,
        dt: f64,
    ) -> Result<(), Error> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        if self.original_absent || game.paused || dt == 0. {
            return Ok(());
        }
        if !dt.is_finite() || !(0. ..=0.05).contains(&dt) {
            return Err(Error::InvalidGame);
        }
        let result = if let Some(p) = &mut self.parked {
            advance_body(&mut p.car, &mut p.support, &mut p.motion, world, dt)
        } else if !game.driving && !game.boarding.active() {
            let result = advance_body(
                &mut game.car,
                &mut game.car_support,
                &mut self.original_motion,
                world,
                dt,
            );
            game.car_held = self.original_motion.held;
            result
        } else {
            self.original_motion.active = false;
            Ok(())
        };
        if let Err(error) = result {
            self.fault = Some(error);
        }
        result
    }
    /// Clock only the real parked original, never the current Game target.
    #[allow(
        dead_code,
        reason = "Host installs actual parked-door render clock separately"
    )]
    pub fn advance_parked_doors(
        &mut self,
        dt: f64,
        notify: &mut impl FnMut(native_motion::DoorShut),
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !dt.is_finite() || dt < 0. {
            return Err(Error::InvalidGame);
        }
        if self.original_absent {
            return Ok(());
        }
        if let Some(p) = &mut self.parked {
            native_motion::door_step_ready(&p.car, dt).map_err(Error::Motion)?;
            let count = p.car.swing_doors(dt);
            if count > 0 {
                notify(native_motion::DoorShut {
                    key: Key::Foreground,
                    x: p.car.x,
                    y: p.car.y,
                    count,
                });
            }
        }
        Ok(())
    }
    /// Once per actual render refresh, AFTER the owned presentation preflight.
    /// SELF gets driven cadence and never consumes an NPC rider ordinal.
    pub fn advance_presentation(
        &mut self,
        game: &mut Game,
        dt: f64,
    ) -> Result<Option<Ride>, Error> {
        if let Some(error) = self.fault {
            return Err(error);
        }
        if self.city.is_none() {
            return Ok(None);
        }
        if self.city_kind() != Some(game.car.kind()) {
            return Err(Error::InvalidGame);
        }
        if game.car.four_wheel().is_some() {
            return Ok(None);
        }
        if !game.driving {
            return Err(Error::InvalidGame);
        }
        game.car.rider_seed = None;
        game.car
            .advance_cycle_lean(dt)
            .and_then(|_| game.car.advance_cycle_rider(dt, true))
            .map_err(|_| Error::InvalidGame)
    }
    pub fn retained_transform(&self, key: Key) -> Option<Transform> {
        if key == Key::Foreground && self.original_absent {
            return None;
        }
        if key == Key::Foreground {
            self.parked
                .as_ref()
                .map_or(self.original_motion.transform, |p| p.motion.transform)
        } else if key == self.controlled_key() {
            self.return_motion.transform
        } else {
            None
        }
    }
}
impl Bodies<'_> {
    pub fn game(&self) -> &Game {
        self.game
    }
    fn held(&self, key: Key) -> bool {
        if key == self.player.controlled_key() {
            self.game.car_held
        } else if key == Key::Foreground {
            self.player.parked.as_ref().is_some_and(|p| p.motion.held)
        } else {
            false
        }
    }
}
impl Bodies<'_>{
    pub fn with_player_air(mut self,air:Option<(sop_core::helicopter::Key,[f64;2])>)->Self{self.air=air;self}
    pub fn set_player_air(&mut self,air:Option<(sop_core::helicopter::Key,[f64;2])>){self.air=air;}
}
impl HostBodies for Bodies<'_> {
    fn player_air(&self)->Option<(sop_core::helicopter::Key,[f64;2])>{self.air}
    fn game_mut(&mut self) -> &mut Game {
        self.game
    }
    fn game(&self) -> &Game {
        self.game
    }
    fn controlled_key(&self) -> Key {
        self.player.controlled_key()
    }
    fn keys(&self) -> [Option<Key>; 2] {
        [
            self.player.original_present().then_some(Key::Foreground),
            self.player.city_id().map(Key::City),
        ]
    }
    fn active_keys(&self) -> [Option<Key>; 2] {
        let controlled = (self.game.driving
            || (matches!(
                self.player.phase,
                Some(ControlPhase::Entering | ControlPhase::Exiting)
            ) && !self.game.driving
                && self.player.return_motion.active))
            .then_some(self.controlled_key())
            .filter(|key| self.player.body(self.game, *key).is_some());
        let original = self
            .player
            .parked
            .as_ref()
            .map_or(self.player.original_motion.active, |p| p.motion.active);
        [
            controlled,
            (!self.game.driving || self.player.city.is_some())
                .then_some(Key::Foreground)
                .filter(|_| {
                    self.player.original_present() && original && !self.held(Key::Foreground)
                }),
        ]
    }
    fn borrowed_loose_index(&self, key: Key) -> Option<usize> {
        (matches!(
            self.player.phase,
            Some(ControlPhase::Entering | ControlPhase::Exiting)
        ) && !self.game.driving
            && key == self.controlled_key())
        .then_some(self.player.return_motion.source_index)
        .flatten()
    }
    fn road_peer_owned(&self,key:Key,primary:&sop_core::city_identity::CityIds)->bool{
        self.player.city.as_ref().is_some_and(|owner|key==Key::City(owner.id()) && owner.has_road_peer_owner(primary))
    }
    fn body_paint(&self, key: Key) -> Option<&str> {
        match key {
            Key::Foreground => self.player.original_paint(),
            Key::City(id) if self.player.city_id()==Some(id) => self.player.city_paint(),
            _ => None,
        }
    }
    fn body(&self, key: Key) -> Option<Body<'_>> {
        let (car, support) = self.player.body(self.game, key)?;
        Some(Body {
            car,
            support,
            held: self.held(key),
            transform: self.player.retained_transform(key),
        })
    }
    fn car_mut(&mut self, key: Key) -> Option<&mut Car> {
        if key == Key::Foreground && self.player.original_absent {
            return None;
        }
        if key == self.controlled_key() {
            Some(&mut self.game.car)
        } else if key == Key::Foreground {
            self.player.parked.as_mut().map(|p| &mut p.car)
        } else {
            None
        }
    }
    fn retired_original_storage(&self)->Option<(&Car,&Support)>{
        (self.player.original_absent&&!self.player.original_omitted)
            .then(||self.player.original_storage(self.game))
    }
    fn retired_original_storage_mut(&mut self)->Option<&mut Car>{
        if !self.player.original_absent||self.player.original_omitted{return None;}
        Some(self.player.parked.as_mut().map_or(&mut self.game.car,|p|&mut p.car))
    }
    fn pair_mut(&mut self, a: Key, b: Key) -> Option<(&mut Car, &mut Car)> {
        if self.player.original_absent && (a == Key::Foreground || b == Key::Foreground) {
            return None;
        }
        if a == b {
            return None;
        }
        let controlled = self.controlled_key();
        let parked = self.player.parked.as_mut()?;
        if a == controlled && b == Key::Foreground {
            Some((&mut self.game.car, &mut parked.car))
        } else if b == controlled && a == Key::Foreground {
            Some((&mut parked.car, &mut self.game.car))
        } else {
            None
        }
    }
    fn resume_contact_support(&mut self,key:Key,world:&impl Ground)->Result<(),native_motion::Error>{
        let body=HostBodies::body(self,key).ok_or(native_motion::Error::MissingBody)?;
        if !body.held{return Ok(());}
        if !native_car::ready(body.car,world,0.05){return Err(native_motion::Error::Unready);}
        let (support,pose)=ready_pose(body.car,body.support,world).map_err(|_|native_motion::Error::MissingBody)?;
        if key==self.controlled_key(){
            self.game.car_support=support;self.game.car_held=false;
            let motion=if self.player.city.is_some(){&mut self.player.return_motion}else{&mut self.player.original_motion};
            motion.held=false;motion.transform=Some(pose);
        }else if key==Key::Foreground&&let Some(p)=&mut self.player.parked{p.support=support;p.motion.held=false;p.motion.transform=Some(pose);}
        else{return Err(native_motion::Error::MissingBody);}
        Ok(())
    }
    fn refresh_transform(
        &mut self,
        key: Key,
        world: &impl Ground,
    ) -> Result<(), native_motion::Error> {
        let body = HostBodies::body(self, key).ok_or(native_motion::Error::MissingBody)?;
        if body.held {
            return Ok(());
        }
        let pose = presentation::car_transform(body.car, body.support, world)
            .map_err(|_| native_motion::Error::MissingBody)?;
        if key == self.controlled_key() {
            if self.player.city.is_some() {
                self.player.return_motion.transform = Some(pose)
            } else {
                self.player.original_motion.transform = Some(pose)
            }
        } else if let Some(p) = &mut self.player.parked {
            p.motion.transform = Some(pose)
        } else {
            return Err(native_motion::Error::MissingBody);
        }
        Ok(())
    }
    fn record_impact(&mut self, a: Key, b: Key, hit: f64) {
        if self.controls(a) || self.controls(b) {
            self.game.last_impact = self.game.last_impact.max(hit);
            self.game.collisions = self.game.collisions.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod peer_owner_tests {
    use super::*;
    use sop_core::{city_identity::CityIds,network::GraphBudget,traffic::{ParkedCar,source_constructor_profile}};
    #[test]
    fn actual_taken_parked_peer_keeps_issuer_and_full_id_through_host_and_return(){
        let budget=GraphBudget::new(Default::default());
        let ids=CityIds::new_with_parked_pool(&budget,1,1,1).unwrap();
        let foreign=CityIds::new_with_parked_pool(&budget,1,1,1).unwrap();
        let parked=ids.parked_pool().unwrap();
        let mut player=NativePlayerVehicle::default();let mut game=Game::default();
        let activate=||{
            let mut capacity=parked.reserve_capacity(1).unwrap();
            let (profile,paint)=source_constructor_profile(FourWheelClass::Hatch,&mut||0.5).unwrap();
            let car=Car::from_profile(profile,1.,2.,0.).unwrap();
            let logical=ParkedCar::from_prepared(&parked,&mut capacity,car,Support::default(),paint).unwrap();
            let proof=logical.prepare_activation(&budget).unwrap();
            logical.activate(proof).unwrap_or_else(|_|panic!("actual same-lease activation"))
        };
        let vehicle=activate();let id=vehicle.id();
        player.take_unreserved_control(&mut game,vehicle).unwrap();
        {
            let host=player.bodies(&mut game);
            assert!(host.body(Key::City(id)).is_some());
            assert!(host.road_peer_owned(Key::City(id),&ids));
            assert!(!host.road_peer_owned(Key::City(id),&foreign));
            assert!(!host.road_peer_owned(Key::City(id),&ids.crowd_pool().unwrap()));
            assert!(!host.road_peer_owned(Key::Foreground,&ids));
        }
        let returned=player.release_unreserved_control(&mut game).unwrap();
        assert!(returned.has_road_peer_owner(&ids));assert!(!returned.has_city_owner(&ids));
        assert!(!player.bodies(&mut game).road_peer_owned(Key::City(id),&ids));
        drop(returned);assert!(!ids.is_live(id));
        let reused=activate();assert_eq!(reused.id().slot(),id.slot());assert_ne!(reused.id(),id);
        let next=reused.id();player.take_unreserved_control(&mut game,reused).unwrap();
        let host=player.bodies(&mut game);
        assert!(host.road_peer_owned(Key::City(next),&ids));
        assert!(!host.road_peer_owned(Key::City(id),&ids),"stale full-ID/ABA cannot name the new hosted body");
    }
}
