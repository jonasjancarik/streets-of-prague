//! Private Source taken() splice, used only with the kept-at-busted witness.
use super::*;
impl NativeMotion {
    pub(crate) fn mission_retirement_ready(&self,id:CityActorId)->Result<(),Error>{
        if let Some(error)=self.fatal{return Err(error);}
        if self.standing_pending||self.car_cursor.is_some()||self.standing_cursor.is_some()||self.tram_cursor.is_some(){return Err(Error::Sequence);}
        if self.return_slot.load(Ordering::Acquire)==id.encoded(){return Err(Error::Sequence);}
        let i=self.index(id).ok_or(Error::MissingBody)?;if self.loose.get(i).is_none_or(|v|v.vehicle.id()!=id){return Err(Error::MissingBody);}Ok(())
    }
    pub(crate) fn retire_mission_loose(&mut self,id:CityActorId)->Result<CityVehicle,Error>{
        self.mission_retirement_ready(id)?;let index=self.index(id).ok_or(Error::MissingBody)?;
        self.retire_external_body(Key::City(id));self.active.retain(|v|*v!=id);let body=self.loose.remove(index);self.indices[id.slot() as usize]=None;
        for (i,b) in self.loose.iter().enumerate().skip(index){self.indices[b.vehicle.id().slot() as usize]=Some(i);}Ok(body.vehicle)
    }
    pub(crate) fn taken_ready(&self) -> Result<(), Error> {
        self.return_phase()
    }
    pub(crate) fn retire_taken(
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
        self.indices[id.slot() as usize] = None;
        for (i, body) in self.loose.iter().enumerate().skip(index) {
            self.indices[body.vehicle.id().slot() as usize] = Some(i);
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
  let mut m=NativeMotion::new(Limits{loose:4,slots:4,candidates:8,pairs:16,events:32}).unwrap();m.insert_source_loose(v,&ids,&World).unwrap();assert!(m.advance_loose_guarded(&World,1./60.,false).unwrap());assert!(m.advanced&&m.active.contains(&id));
  m.standing_pending=true;assert_eq!(m.mission_retirement_ready(id),Err(Error::Sequence));assert!(m.vehicle(id).is_some()&&ids.is_live(id));m.standing_pending=false;
  m.mission_retirement_ready(id).unwrap();let kept=m.retire_mission_loose(id).unwrap();assert_eq!(kept.id(),id);assert!(m.vehicle(id).is_none()&&!m.active.contains(&id));assert!(ids.is_live(id));assert_eq!(m.mission_retirement_ready(id),Err(Error::MissingBody));drop(kept);assert!(!ids.is_live(id));
 }
}
