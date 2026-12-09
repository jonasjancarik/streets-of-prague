//! Source main.ts busted()/taken(): only the body actually occupied at busted
//! is kept. A foot arrest never identifies a parked car by proximity or key.
use super::*;
use std::sync::Arc;

/// Private same-owner witness, captured before the genuine Source exit.
#[derive(Debug)]
pub struct KeptVehicle {
    scope: Arc<()>,
    epoch: u64,
    key: Key,
    motion: Option<crate::native_motion::ReturnOwner>,
}
impl KeptVehicle {
    pub fn key(&self) -> Key {
        self.key
    }
}

/// Consumers remove the exact original registry/proxy/pins, then drop this
/// witness. The genuine retired Car remains inert storage in Game.
#[derive(Debug)]
pub struct OriginalRetired {
    epoch: u64,
    scope: Arc<()>,
}
impl OriginalRetired {
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn key(&self) -> Key {
        Key::Foreground
    }
    pub fn owns(&self, player: &NativePlayerVehicle) -> bool {
        Arc::ptr_eq(&self.scope, &player.retirement_scope) && !player.original_present()
    }
}
/// Keeps the actual removed body/lease alive until all consumers have removed
/// that full generation from contacts, rendering and external physics.
#[derive(Debug)]
pub struct CityRetired {
    epoch: u64,
    vehicle: CityVehicle,
}
impl CityRetired {
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn key(&self) -> Key {
        Key::City(self.vehicle.id())
    }
    pub fn vehicle(&self) -> &CityVehicle {
        &self.vehicle
    }
    pub fn vehicle_mut(&mut self)->&mut CityVehicle{&mut self.vehicle}
    pub fn into_vehicle(self)->CityVehicle{self.vehicle}
}
#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "Taken commits without allocation and retains the actual linear body until proxy teardown"
)]
pub enum Retired {
    None,
    Original(OriginalRetired),
    City(CityRetired),
}

/// Read-only same-owner Source loose removal, held only until the immutable
/// Source Frame borrow ends. It cannot be reused after a take, reset or step.
#[derive(Debug)]
pub struct SourceOriginalRetirement {
    epoch: u64,
    scope: Arc<()>,
    elapsed: f64,
    city: Option<CityActorId>,
    phase: Option<ControlPhase>,
    state: [f64; 7],
    pose: sop_core::presentation::Transform,
}
fn original_state(car: &Car) -> [f64; 7] {
    [car.x,car.y,car.h,car.vx,car.vy,car.w,car.damage]
}
impl NativePlayerVehicle {
    fn source_original_retirement_ready(&self, game: &Game) -> Result<(),Error> {
        if !self.original_present() || self.fault.is_some() || self.stranded.is_some()
            || game.boarding.active() || game.driving && self.city.is_none()
            || self.city.is_some()!=self.parked.is_some()
            || self.city.is_some()!=self.return_slot.is_some()
            || self.city.is_some()!=self.phase.is_some()
            || self.return_slot.as_ref().is_some_and(|slot|Some(slot.id())!=self.city_id())
            || self.phase.is_some_and(|p|p!=ControlPhase::Seated) {
            return Err(Error::InvalidGame);
        }
        Ok(())
    }
    /// A genuine Source life decision only. No occupied-vehicle busted witness
    /// is manufactured, and the actual Original stays live until commit.
    pub fn prepare_source_original_retirement(&self,epoch:u64,game:&Game)->Result<SourceOriginalRetirement,Error>{
        if epoch==0 { return Err(Error::InvalidGame); }
        self.source_original_retirement_ready(game)?;
        let car=self.original_storage(game).0;
        let pose=self.retained_transform(Key::Foreground).ok_or(Error::Unready)?;
        Ok(SourceOriginalRetirement{epoch,scope:self.retirement_scope.clone(),elapsed:game.elapsed,
            city:self.city_id(),phase:self.phase,state:original_state(car),pose})
    }
    /// Preflight before the same physical Scene retirement; does not consume.
    pub fn source_original_retirement_current(&self,epoch:u64,game:&Game,p:&SourceOriginalRetirement)->Result<(),Error>{
        self.source_original_retirement_ready(game)?;
        let pose=self.retained_transform(Key::Foreground).ok_or(Error::Unready)?;
        if p.epoch!=epoch || !Arc::ptr_eq(&p.scope,&self.retirement_scope)
            || p.elapsed!=game.elapsed || p.city!=self.city_id() || p.phase!=self.phase
            || p.state!=original_state(self.original_storage(game).0)
            || p.pose.origin!=pose.origin || p.pose.axes!=pose.axes {
            return Err(Error::InvalidGame);
        }
        Ok(())
    }
    /// Synchronous post-Frame commit. Every refusal preserves the witness and
    /// SAME actual body/lease. Inert storage remains for Source fire/save users.
    pub fn retire_source_original(&mut self,epoch:u64,game:&Game,prepared:&mut Option<SourceOriginalRetirement>)->Result<OriginalRetired,Error>{
        let p=prepared.as_ref().ok_or(Error::InvalidGame)?;
        self.source_original_retirement_current(epoch,game,p)?;
        self.original_motion.transform=Some(p.pose);
        self.original_absent=true;
        *prepared=None;
        Ok(OriginalRetired{epoch,scope:self.retirement_scope.clone()})
    }
    /// Called only at the actual busted callback, before leaving. No actor,
    /// reservation, randomness or replacement car is constructed.
    pub fn keep_if_driving(&self, epoch: u64, game: &Game) -> Result<Option<KeptVehicle>, Error> {
        if self.fault.is_some() || !self.current_present() && game.driving {
            return Err(Error::InvalidGame);
        }
        let motion = if game.driving && self.city.is_some() {
            let slot = self.return_slot.as_ref().ok_or(Error::Reservation)?;
            if self.city_id() != Some(slot.id()) {
                return Err(Error::Reservation);
            }
            Some(slot.owner())
        } else {
            None
        };
        Ok(game.driving.then(|| KeptVehicle {
            scope: self.retirement_scope.clone(),
            epoch,
            key: self.controlled_key(),
            motion,
        }))
    }

    /// Preflight all fallible ownership/phase checks before removing anything.
    /// Refusal retains the SAME kept witness and every body/lease. Source exit
    /// and boarding animation must have completed before taken() commits.
    pub fn retire_kept(
        &mut self,
        epoch: u64,
        game: &Game,
        motion: &mut NativeMotion,
        kept: &mut Option<KeptVehicle>,
    ) -> Result<Retired, Error> {
        let Some(k) = kept.as_ref() else {
            return Ok(Retired::None);
        };
        if k.epoch != epoch
            || !Arc::ptr_eq(&k.scope, &self.retirement_scope)
            || self.fault.is_some()
            || game.driving
            || game.boarding.active()
            || self.city.is_some()
            || self.return_slot.is_some()
            || self.parked.is_some()
        {
            return Err(Error::InvalidGame);
        }
        motion.taken_ready().map_err(Error::Motion)?;
        let retired = match k.key {
            Key::Foreground => {
                if !self.original_present() {
                    return Err(Error::InvalidGame);
                }
                if self.original_motion.transform.is_none() {
                    return Err(Error::Unready);
                }
                self.original_absent = true;
                Retired::Original(OriginalRetired {
                    epoch,
                    scope: self.retirement_scope.clone(),
                })
            }
            Key::City(id) => Retired::City(CityRetired {
                epoch,
                vehicle: motion
                    .retire_taken(id, k.motion.as_ref().ok_or(Error::Reservation)?)
                    .map_err(Error::Motion)?,
            }),
        };
        *kept = None;
        Ok(retired)
    }
    /// Actual storage, distinct from a world body. Presentation may retain its
    /// last genuine hidden frame after retirement, without querying terrain.
    pub fn original_storage<'a>(&'a self, game: &'a Game) -> (&'a Car, &'a Support) {
        self.parked
            .as_ref()
            .map_or((&game.car, &game.car_support), |p| (&p.car, &p.support))
    }
    pub fn retired_original_pose(&self) -> Option<sop_core::presentation::Transform> {
        self.original_absent
            .then_some(self.original_motion.transform)
            .flatten()
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    struct World;
    impl sop_core::play::Ground for World {
        fn ready(&self,_:f64,_:f64)->bool{true}
        fn height(&self,_:f64,_:f64)->f64{0.}
        fn solid(&self,_:f64,_:f64)->bool{false}
    }
    fn original()->(NativePlayerVehicle,Game){
        let mut game=Game::default();game.driving=false;
        let mut player=NativePlayerVehicle::default();player.prepare_original(&mut game,&World).unwrap();
        (player,game)
    }
    #[test]
    fn omitted_startup_original_is_not_retired_source_storage(){
        use crate::native_motion::HostBodies;
        let mut game=Game::default();game.driving=false;
        let car=Car::from_profile(sop_core::vehicle::profile(FourWheelClass::Hatch,None).unwrap(),1.,-179.,0.).unwrap();
        let mut player=NativePlayerVehicle::from_source_startup(&mut game,car,[1.,-179.],&World).unwrap();
        assert!(player.original_omitted());
        let mut bodies=player.bodies(&mut game);
        assert!(bodies.keys().iter().all(Option::is_none));
        assert!(bodies.retired_original_storage().is_none());
        assert!(bodies.retired_original_storage_mut().is_none());
        assert!(bodies.source_storage(Key::Foreground).is_none());
        assert!(bodies.source_storage_car_mut(Key::Foreground).is_none());
        let mut visits=0;bodies.visit_source_storage(&mut|_,_,_|{visits+=1;Ok(())}).unwrap();
        assert_eq!(visits,0);
        let (mut player,mut game)=original();
        let mut proof=Some(player.prepare_source_original_retirement(1,&game).unwrap());
        player.retire_source_original(1,&game,&mut proof).unwrap();
        let mut bodies=player.bodies(&mut game);
        assert!(bodies.retired_original_storage().unwrap().1.height.is_some());
        bodies.retired_original_storage_mut().unwrap().damage=0.5;
        assert_eq!(bodies.source_storage(Key::Foreground).unwrap().0.damage,0.5);
        let mut visits=0;bodies.visit_source_storage(&mut|_,_,_|{visits+=1;Ok(())}).unwrap();
        assert_eq!(visits,1);
    }
    #[test]
    fn prepared_source_original_refuses_changed_owner_epoch_or_occupancy_without_consuming(){
        let (mut owner,mut game)=original();
        let mut prepared=Some(owner.prepare_source_original_retirement(1,&game).unwrap());
        assert_eq!(owner.retire_source_original(2,&game,&mut prepared).unwrap_err(),Error::InvalidGame);
        assert!(prepared.is_some()&&owner.original_present());
        game.driving=true;
        assert_eq!(owner.retire_source_original(1,&game,&mut prepared).unwrap_err(),Error::InvalidGame);
        assert!(prepared.is_some()&&owner.original_present());game.driving=false;
        let (mut foreign,_)=original();
        assert_eq!(foreign.retire_source_original(1,&game,&mut prepared).unwrap_err(),Error::InvalidGame);
        assert!(prepared.is_some()&&foreign.original_present());
        game.car.damage+=1.;
        assert_eq!(owner.retire_source_original(1,&game,&mut prepared).unwrap_err(),Error::InvalidGame);
        assert!(prepared.is_some()&&owner.original_present());
        game.car.damage-=1.;
        let proof=owner.retire_source_original(1,&game,&mut prepared).unwrap();
        assert!(proof.owns(&owner)&&!owner.original_present()&&prepared.is_none());
        assert!(owner.retire_source_original(1,&game,&mut prepared).is_err());
    }
    #[test]
    fn parked_original_retires_while_a_different_real_city_car_remains_driven(){
        use sop_core::{network::GraphBudget,city_identity::CityIds};
        let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,2).unwrap();
        let (mut player,mut game)=original();let original_at=[game.car.x,game.car.y];
        let car=Car::from_profile(sop_core::vehicle::profile(FourWheelClass::Van,None).unwrap(),20.,0.,0.).unwrap();
        let mut support=Support::default();support.place(&World,20.,0.,0);
        let city=CityVehicle::from_restored_four_wheel(&budget,&ids,car,support,"#112233").unwrap();let id=city.id();
        let mut motion=NativeMotion::with_graph(crate::native_motion::Limits{loose:2,slots:2,candidates:8,pairs:16,events:32},&budget).unwrap();
        motion.insert_source_loose(city,&ids,&World).unwrap();let transfer=motion.take_for_control(id).unwrap();
        player.take_control(&mut game,transfer,&motion).unwrap();
        assert!(game.driving&&player.city_id()==Some(id));
        let mut prepared=Some(player.prepare_source_original_retirement(1,&game).unwrap());
        let proof=player.retire_source_original(1,&game,&mut prepared).unwrap();
        assert!(proof.owns(&player)&&game.driving&&player.city_id()==Some(id)&&ids.is_live(id));
        assert_eq!([player.original_storage(&game).0.x,player.original_storage(&game).0.y],original_at);
        assert!(player.body(&game,Key::Foreground).is_none());
        let transfer=player.release_control(&mut game,&motion).unwrap();
        assert_eq!(transfer.vehicle().id(),id);assert!(!player.original_present()&&!player.current_present());
        motion.return_controlled(transfer).unwrap();assert_eq!(motion.vehicle(id).unwrap().id(),id);
    }
}
