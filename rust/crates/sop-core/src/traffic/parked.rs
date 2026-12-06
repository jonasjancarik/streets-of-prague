//! A canonical, initially settled Source tile car under its host's paid tile
//! storage. Its ONE actor lease moves with the same Car into CityVehicle when
//! actual queries/interaction require the existing active body owner.
use super::*;
use crate::city_identity::ActorCapacity;
pub struct ParkedCar {
    identity: crate::city_identity::ActorLease,
    ids: CityIds,
    car: Car,
    support: Support,
    paint: &'static str,
    cabin:CabinProvenance,
}
pub struct ParkedActivation {
    id: CityActorId,
    ids: CityIds,
    allocation: OwnedAllocation,
}
pub struct ParkedRejection {
    pub car: Box<ParkedCar>,
    pub error: NetworkError,
    _activation: ParkedActivation,
}
impl ParkedCar {
    pub fn publish_source_loose(&mut self)->Result<(),NetworkError>{
        if self.car.source_loose().is_member(){
            self.ids.source_loose_scope()?.position(self.car.source_loose())?;Ok(())
        }else{self.car.append_source_loose(&self.ids)}
    }
    /// No new randomness/descriptor repair: only the genuine already-prepared
    /// ordinary constructor or bare Moto, before its actual actor allocation.
    pub fn validate(car: &Car, support: &Support, paint: &str) -> Result<(), NetworkError> {
        if car.four_wheel().is_some_and(|p| p.class.ordinary()) {
            CityVehicle::validate_restored_four_wheel(car, support, paint)
        } else if car.kind() == VehicleKind::TwoWheel(crate::two_wheel::Kind::Moto)
            && car.courier.is_none()
        {
            CityVehicle::validate_restored_cycle(car, support, paint)
        } else {
            Err(NetworkError::Invalid(
                "actual parked Source ordinary car or Moto",
            ))
        }
    }
    /// The Native owner must reserve its actual old/new Cache storage BEFORE
    /// this call and retain it until promotion or tile retirement. It must not
    /// issue a lease until the whole accepted cohort and namespace are paid.
    pub fn from_prepared(
        ids: &CityIds,
        capacity: &mut ActorCapacity,
        car: Car,
        support: Support,
        paint: &'static str,
    ) -> Result<Self, NetworkError> {
        if !ids.is_parked_pool() || !ids.owns_capacity(capacity) {
            return Err(NetworkError::Invalid("actual parked actor pool/capacity"));
        }
        Self::validate(&car, &support, paint)?;
        let identity = ids.allocate_reserved(capacity)?;
        Ok(Self {
            identity,
            ids: ids.clone(),
            car,
            support,
            paint,
            cabin:CabinProvenance::SourcePlaced,
        })
    }
    pub fn id(&self) -> CityActorId {
        self.identity.id()
    }
    pub fn car(&self) -> &Car {
        &self.car
    }
    pub fn car_mut(&mut self)->&mut Car{&mut self.car}
    pub fn support(&self) -> &Support {
        &self.support
    }
    pub fn paint(&self) -> &'static str {
        self.paint
    }
    pub fn has_city_owner(&self, ids: &CityIds) -> bool {
        ids.owns(&self.identity)
    }
    /// Existing active-car credit is reserved before detaching this logical
    /// owner, not after a control, effect, Car constructor or identity draw.
    pub fn prepare_activation(
        &self,
        budget: &GraphBudget,
    ) -> Result<ParkedActivation, NetworkError> {
        Ok(ParkedActivation {
            id: self.id(),
            ids: self.ids.clone(),
            allocation: budget.reserve_owned(0, 8192 + 64)?,
        })
    }
    pub fn activation_matches(&self, proof: &ParkedActivation) -> bool {
        proof.id == self.id() && proof.ids.owns(&self.identity)
    }
    /// Only a still-unpublished activation may return to logical storage. No
    /// readback, controller, paint allocation or actor generation is replaced.
    #[allow(clippy::result_large_err,reason="Refusal retains the same canonical car and lease")]
    pub fn restore_unpublished(vehicle:CityVehicle,ids:&CityIds)->Result<Self,CityVehicle>{
        if !ids.is_parked_pool()||!vehicle.has_city_owner(ids)||!vehicle.source_parked_origin()||vehicle.car.physical.is_some()||vehicle.car.external_motion.is_some_and(|m|!vehicle.car.unconsumed_external_stop(Some(vehicle.id()))&&!vehicle.source_parked_readback(m.owner,m.sequence))||!(vehicle.has_empty_cabin()||vehicle.car.two_wheel().is_some()&&vehicle.car.rider.is_none())||!matches!(vehicle.paint,Cow::Borrowed(_)){return Err(vehicle);}
        let CityVehicle{identity,car,support,paint,cabin,_allocation}=vehicle;let Cow::Borrowed(paint)=paint else{unreachable!()};drop(_allocation);
        Ok(Self{identity,ids:ids.clone(),car,support,paint,cabin})
    }
    /// The host must first consume the actual Scene handback witness. The same
    /// private issuer/lease and immutable suspended readback then travel together.
    #[allow(clippy::result_large_err,reason="Refusal keeps the one actual car/lease")]
    pub fn restore_settled(mut vehicle:CityVehicle,ids:&CityIds,epoch:u64,sequence:u64)->Result<Self,CityVehicle>{
        if !Self::settled_ready(&vehicle,ids,epoch,sequence){return Err(vehicle);}
        vehicle.cabin=CabinProvenance::SourceParkedReturned{epoch,sequence};
        let CityVehicle{identity,car,support,paint,cabin,_allocation}=vehicle;let Cow::Borrowed(paint)=paint else{unreachable!()};drop(_allocation);
        Ok(Self{identity,ids:ids.clone(),car,support,paint,cabin})
    }
    pub fn settled_ready(vehicle:&CityVehicle,ids:&CityIds,epoch:u64,sequence:u64)->bool{
        let c=&vehicle.car;
        let ordinary=c.four_wheel().is_some_and(|p|p.class.ordinary())||c.kind()==VehicleKind::TwoWheel(crate::two_wheel::Kind::Moto);
        !(!ids.is_parked_pool()||!vehicle.has_city_owner(ids)||!vehicle.source_parked_origin()||!ordinary||c.physical.is_some()||c.rider.is_some()||!matches!(&vehicle.paint,Cow::Borrowed(_))
            ||c.door.is_some_and(|d|d.into_iter().any(|a|a!=0.))
            ||c.external_motion.is_none_or(|m|m.owner!=epoch||m.sequence!=sequence||!m.sleeping||!m.valid_wheels()||m.linear_velocity!=[0.;3]||m.angular_velocity!=[0.;3])
            ||c.burnt==Some(true)&&!c.source_burn_matches(epoch as u32,crate::fire::Key::City(vehicle.id())) )
    }
    pub fn external_stop_preflight(&self,old:u32,next:u32)->Result<(),NetworkError>{
        if self.car.external_motion.is_some()&&!self.car.requires_external_import()&&!matches!(self.cabin,CabinProvenance::SourceParkedReturned{epoch,sequence} if epoch==u64::from(old)&&self.car.external_motion.is_some_and(|m|m.owner==epoch&&m.sequence==sequence&&m.sleeping&&m.valid_wheels())){return Err(NetworkError::Invalid("parked stopped historical owner"));}
        self.car.external_stop_preflight(Some(self.id()),u64::from(old),u64::from(next))
    }
    pub fn apply_external_stop(&mut self,proof:Option<crate::driving::StoppedExternal>,old:u32,next:u32)->Result<(),NetworkError>{
        self.external_stop_preflight(old,next)?;self.car.apply_external_stop(proof,Some(self.id()),u64::from(old),u64::from(next))?;self.cabin=CabinProvenance::SourcePlaced;Ok(())
    }
    #[allow(clippy::result_large_err,reason="Refusal retains the real same-lease stopped car")]
    pub fn restore_stopped(vehicle:CityVehicle,ids:&CityIds,next:u32)->Result<Self,CityVehicle>{
        let c=&vehicle.car;
        if !vehicle.source_parked_origin()||!vehicle.has_city_owner(ids)||c.physical.is_some()||c.rider.is_some()||c.door.is_some_and(|d|d.into_iter().any(|a|a!=0.))||!matches!(&vehicle.paint,Cow::Borrowed(_))||c.external_motion.is_some()&&!c.stopped_external_matches(Some(vehicle.id()),u64::from(next)){return Err(vehicle);}
        let CityVehicle{identity,car,support,paint,_allocation,..}=vehicle;let Cow::Borrowed(paint)=paint else{unreachable!()};drop(_allocation);
        Ok(Self{identity,ids:ids.clone(),car,support,paint,cabin:CabinProvenance::SourcePlaced})
    }
    pub fn activate(self, proof: ParkedActivation) -> Result<CityVehicle, ParkedRejection> {
        if !self.activation_matches(&proof) {
            return Err(ParkedRejection {
                car: Box::new(self),
                error: NetworkError::Invalid("foreign parked activation identity/pool"),
                _activation: proof,
            });
        }
        Ok(CityVehicle {
            identity: self.identity,
            car: self.car,
            support: self.support,
            paint: Cow::Borrowed(self.paint),
            cabin: self.cabin,
            _allocation: proof.allocation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(ids: &CityIds) -> ParkedCar {
        let p = ids.parked_pool().unwrap();
        let mut count = p.reserve_capacity(1).unwrap();
        let (profile, paint) =
            source_constructor_profile(FourWheelClass::Hatch, &mut || 0.5).unwrap();
        let car = Car::from_profile(profile, 1., 2., 0.).unwrap();
        ParkedCar::from_prepared(&p, &mut count, car, Support::default(), paint).unwrap()
    }
    #[test]
    fn activation_moves_same_canonical_car_and_lease_and_refuses_equal_bits_from_another_issuer() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new_with_parked_pool(&budget, 1, 1, 1).unwrap();
        let other = CityIds::new_with_parked_pool(&budget, 1, 1, 1).unwrap();
        let parked = source(&ids);
        let foreign = source(&other);
        let id = parked.id();
        assert_eq!(id, foreign.id());
        assert!(parked.has_city_owner(&ids.parked_pool().unwrap()));
        let wrong = foreign.prepare_activation(&budget).unwrap();
        let rejected = match parked.activate(wrong) {
            Ok(_) => panic!("foreign parked capability accepted"),
            Err(e) => e,
        };
        assert_eq!(
            rejected.error,
            NetworkError::Invalid("foreign parked activation identity/pool")
        );
        assert!(ids.is_live(id));
        let parked = *rejected.car;
        let identity = parked.car().four_wheel().unwrap() as *const _;
        let paint = parked.paint();
        let proof = parked.prepare_activation(&budget).unwrap();
        let active = match parked.activate(proof) {
            Ok(v) => v,
            Err(_) => panic!("same parked lease refused"),
        };
        assert_eq!(active.id(), id);
        assert_eq!(active.car.four_wheel().unwrap() as *const _, identity);
        assert_eq!(active.paint(), paint);
        assert!(active.has_empty_cabin());
        assert!(active.has_city_owner(&ids.parked_pool().unwrap()));
        assert!(!active.has_city_owner(&ids));
        assert!(active.has_road_peer_owner(&ids),"same-issuer parked car is a real collision peer, never a primary constructor");
        assert!(!active.has_road_peer_owner(&other),"equal numeric full ID cannot authenticate another issuer");
        assert!(!active.has_road_peer_owner(&ids.crowd_pool().unwrap()));
        let (car, support, owner) = active.into_parts();
        assert!(owner.has_road_peer_owner(&ids),"the SAME linear lease remains authenticated during actual player ownership");
        assert!(!owner.has_road_peer_owner(&other));
        let returned = owner.join(car, support);
        assert_eq!(returned.id(), id);
        assert!(returned.has_empty_cabin());
        drop(returned);
        assert!(!ids.is_live(id));
    }
}
