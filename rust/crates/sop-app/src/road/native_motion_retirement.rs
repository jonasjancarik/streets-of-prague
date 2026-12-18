//! Private Source taken() splice, used only with the kept-at-busted witness.
use super::*;
impl NativeMotion {
    pub fn mission_retirement_ready(&self,id:CityActorId)->Result<(),Error>{
        if let Some(error)=self.fatal{return Err(error);}
        if self.standing_pending||self.car_cursor.is_some()||self.standing_cursor.is_some()||self.tram_cursor.is_some(){return Err(Error::Sequence);}
        if self.return_slot.load(Ordering::Acquire)==id.encoded(){return Err(Error::Sequence);}
        let i=self.index(id).ok_or(Error::MissingBody)?;if self.loose.get(i).is_none_or(|v|v.vehicle.id()!=id){return Err(Error::MissingBody);}Ok(())
    }
    pub fn retire_mission_loose(&mut self,id:CityActorId)->Result<CityVehicle,Error>{
        self.mission_retirement_ready(id)?;let index=self.index(id).ok_or(Error::MissingBody)?;
        self.retire_external_body(Key::City(id));self.active.retain(|v|*v!=id);let body=self.loose.remove(index);self.indices.remove(&id);
        for (i,b) in self.loose.iter().enumerate().skip(index){self.indices.insert(b.vehicle.id(),i);}Ok(body.vehicle)
    }
    /// Unsealed, acknowledged parked handback has no pending approach/return.
    pub fn parked_handback_ready(&self,id:CityActorId)->Result<(),Error>{
        self.return_phase()?;self.mission_retirement_ready(id)?;
        let body=self.vehicle(id).ok_or(Error::MissingBody)?;
        if !body.source_parked_origin(){return Err(Error::Provider);}Ok(())
    }
    pub fn taken_ready(&self) -> Result<(), Error> {
        self.return_phase()
    }
    pub fn retire_taken(
        &mut self,
        id: CityActorId,
        owner: &ReturnOwner,
    ) -> Result<CityVehicle, Error> {
        if !owner.same(self) {
            return Err(Error::Provider);
        }
        self.return_phase()?;
        if self.return_slot.load(Ordering::Acquire) == id.encoded() {
            return Err(Error::Sequence);
        }
        let index = self.index(id).ok_or(Error::MissingBody)?;
        let body = self.loose.get(index).ok_or(Error::MissingBody)?;
        if body.vehicle.id() != id {
            return Err(Error::MissingBody);
        }
        let body = self.loose.remove(index);
        self.indices.remove(&id);
        for (i, body) in self.loose.iter().enumerate().skip(index) {
            self.indices.insert(body.vehicle.id(),i);
        }
        Ok(body.vehicle)
    }
}
#[cfg(test)]
mod mission_tests {
 use super::*;
 struct World;
 impl Ground for World{fn ready(&self,_:f64,_:f64)->bool{true}fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}}
 #[test]
 fn source_before_contacts_retirement_preserves_same_lease_and_refuses_other_phases(){
  let graph=sop_core::network::DriveGraph::default();let ids=sop_core::city_identity::CityIds::new(graph.budget(),4).unwrap();let mut support=sop_core::support::Support::default();support.place(&World,20.,0.,0);
  let car=sop_core::driving::Car::from_profile(sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Van,None).unwrap(),20.,0.,0.).unwrap();let v=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,support,"#112233").unwrap();let id=v.id();
  let mut m=NativeMotion::with_graph(Limits{loose:4,slots:4,candidates:8,pairs:16,events:32}, &sop_core::network::GraphBudget::new(Default::default())).unwrap();m.insert_source_loose(v,&ids,&World).unwrap();assert!(m.advance_loose_guarded(&World,1./60.,false).unwrap());assert!(m.advanced&&m.active.contains(&id));
  m.standing_pending=true;assert_eq!(m.mission_retirement_ready(id),Err(Error::Sequence));assert!(m.vehicle(id).is_some()&&ids.is_live(id));m.standing_pending=false;
  m.mission_retirement_ready(id).unwrap();let kept=m.retire_mission_loose(id).unwrap();assert_eq!(kept.id(),id);assert!(m.vehicle(id).is_none()&&!m.active.contains(&id));assert!(ids.is_live(id));assert_eq!(m.mission_retirement_ready(id),Err(Error::MissingBody));drop(kept);assert!(!ids.is_live(id));
 }
 #[test]
 fn parked_full_id_above_primary_span_takes_cancels_and_reuses_without_alias(){
  use sop_core::{city_identity::CityIds,network::GraphBudget,support::Support,traffic::ParkedCar,vehicle::FourWheelClass};
  let budget=GraphBudget::new(Default::default());
  let ids=CityIds::new_with_parked_pool(&budget,1024,2416,1).unwrap();let pool=ids.parked_pool().unwrap();
  let create=||{let mut count=pool.reserve_capacity(1).unwrap();let (profile,paint)=sop_core::traffic::source_constructor_profile(FourWheelClass::Hatch,&mut||0.5).unwrap();let car=sop_core::driving::Car::from_profile(profile,20.,0.,0.).unwrap();let mut support=Support::default();support.place(&World,20.,0.,0);ParkedCar::from_prepared(&pool,&mut count,car,support,paint).unwrap()};
  let parked=create();let id=parked.id();assert_eq!(id.slot(),3440);
  let activation=parked.prepare_activation(&budget).unwrap();let vehicle=match parked.activate(activation){Ok(v)=>v,Err(_)=>panic!("actual parked activation")};
  let before=budget.usage().bytes;
  let mut motion=NativeMotion::with_graph(Limits{loose:2,slots:2,candidates:8,pairs:16,events:32},&budget).unwrap();
  assert_eq!(motion.retained_credit_bytes(),NativeMotion::preparation_bytes(motion.limits).unwrap());
  motion.insert_source_loose(vehicle,&pool,&World).unwrap();assert_eq!(motion.vehicle(id).unwrap().id(),id);
  let transfer=motion.take_for_control(id).unwrap();assert!(motion.vehicle(id).is_none());assert_eq!(motion.reserved_returns(),1);
  motion.return_cancelled_entry(transfer).unwrap();assert_eq!(motion.vehicle(id).unwrap().id(),id);assert_eq!(motion.reserved_returns(),0);
  drop(motion.retire_mission_loose(id).unwrap());assert!(!ids.is_live(id));
  let next=create();let new_id=next.id();assert_eq!(new_id.slot(),id.slot());assert_ne!(new_id.generation(),id.generation());
  let activation=next.prepare_activation(&budget).unwrap();let vehicle=match next.activate(activation){Ok(v)=>v,Err(_)=>panic!("same next parked activation")};
  motion.insert_source_loose(vehicle,&pool,&World).unwrap();assert!(motion.vehicle(id).is_none());assert_eq!(motion.vehicle(new_id).unwrap().id(),new_id);
  drop(motion);assert!(!ids.is_live(new_id));assert!(budget.usage().bytes<before);
 }

}
/// Borrow the genuine Source loose owner while its accepted picture is retired.
/// No token survives its actual lease splice; full generation/kind/issuer match.
pub struct LoosePictureRetirement<'a>{vehicle:&'a CityVehicle,_issuer:&'a sop_core::city_identity::CityIds}
impl LoosePictureRetirement<'_>{
    pub fn matches(&self,id:CityActorId)->bool{self.vehicle.id()==id}
    pub fn check(&self,pictures:impl Iterator<Item=(CityActorId,sop_core::driving::VehicleKind,bool)>)->Result<(),Error>{
        Self::check_vehicle(self.vehicle,pictures)
    }
    /// The arrest path already holds the removed vehicle in a CityRetired
    /// receipt. Apply the same identity and picture checks after that splice.
    pub fn check_vehicle(vehicle:&CityVehicle,pictures:impl Iterator<Item=(CityActorId,sop_core::driving::VehicleKind,bool)>)->Result<(),Error>{
        let mut found=false;
        for (n,(id,kind,loose)) in pictures.enumerate(){
            if n==1024{return Err(Error::Limit);}
            if id.slot()==vehicle.id().slot(){
                if id!=vehicle.id()||kind!=vehicle.car.kind()||!loose||found{return Err(Error::Provider);}
                found=true;
            }
        }
        // A genuine owner may retire before its first accepted picture.
        Ok(())
    }
}
impl NativeMotion{
    pub fn loose_picture_retirement<'a>(&'a self,id:CityActorId,ids:&'a sop_core::city_identity::CityIds)->Result<LoosePictureRetirement<'a>,Error>{
        self.return_phase()?;self.mission_retirement_ready(id)?;
        let vehicle=self.vehicle(id).ok_or(Error::MissingBody)?;
        if !vehicle.has_city_owner(ids)&&!ids.parked_pool().is_some_and(|p|vehicle.has_city_owner(&p)){return Err(Error::Provider);}
        if !ids.is_live(id)||ids.source_loose_scope().map_err(|_|Error::Provider)?.position(vehicle.car.source_loose()).map_err(|_|Error::Provider)?.is_none(){return Err(Error::Provider);}
        Ok(LoosePictureRetirement{vehicle,_issuer:ids})
    }
}
