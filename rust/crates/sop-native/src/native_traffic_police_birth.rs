//! Full-Source patrol publication after the frame's sole physical solve.
use super::*;
pub(super) struct Birth{pub id:CityActorId,credit:Reservation,waiting:bool}
struct Reservation{epoch:u64,sequence:u64,step:u64,_memory:sop_core::network::GraphMemory}
pub(crate) struct Staged{actual:traffic::StagedPolice,birth:Reservation}
impl Staged{pub fn vehicle(&self)->&CityVehicle{self.actual.vehicle()}pub fn vehicle_mut(&mut self)->&mut CityVehicle{self.actual.vehicle_mut()}}
#[allow(clippy::large_enum_variant,reason="Actual linear Source Agent/lease remains paid while its physical readiness waits")]
pub(crate) enum Construction{Ready(Staged),Blocked{candidate:SpawnCandidate,gate:AdmissionGate}}
pub(crate) struct PublishError{pub error:NetworkError,pub staged:Staged}
impl NativeTraffic{
    /// An actual post-solve publication may need the NEXT real Scene sequence;
    /// an empty cold owner has no birth boundary to release.
    #[cfg(any(target_arch="wasm32",test))]
    pub(crate) fn police_birth_pending(&self)->bool{self.police_birth.is_some()}
    #[cfg(target_arch="wasm32")]
    pub(crate) fn police_birth_region(&self)->Result<Option<[[f64;2];2]>,NetworkError>{self.police_birth.as_ref().and_then(|b|self.vehicle(b.id)).map(|v|sop_core::play::native_car::readiness_region(&v.car,0.).map_err(|_|NetworkError::Invalid("Police actual patrol birth bounds"))).transpose()}
    // Only the already-published, held patrol owns this demand. It is
    // dropped with the birth, before the next physical step is admitted.
    pub(crate) fn waiting_patrol(&self) -> Option<[f64; 2]> {
        let birth = self.police_birth.as_ref().filter(|b| b.waiting)?;
        let car = &self.vehicle(birth.id)?.car;
        Some([car.x, car.y])
    }
    pub(crate) fn police_birth_scope(&self,id:CityActorId)->Option<(u64,u64)>{self.police_birth.as_ref().filter(|birth|birth.id==id).map(|birth|(birth.credit.epoch,birth.credit.sequence))}
    pub(crate) fn stage_source_police(&mut self,graph:&DriveGraph,candidate:SpawnCandidate,scope:(u64,u64),ready:&mut impl FnMut()->bool,random:&mut dyn FnMut()->f64)->Result<Construction,NetworkError>{
        if self.fault.is_some()||self.pending_population.is_some()||self.police_birth.is_some()||scope.0==0||scope.1==0||self.r2_movers.frame!=Some(scope){return Err(NetworkError::Invalid("Police actual sealed constructor phase"));}
        if self.events.len()==self.limits.events{return Err(NetworkError::Limit("Police actual Traffic event room before constructor"));}
        let birth=Reservation{epoch:scope.0,sequence:scope.1,step:self.steps,_memory:graph.budget().reserve_memory(std::mem::size_of::<Birth>()+std::mem::size_of::<Option<Box<Birth>>>())?};
        match self.traffic.stage_police(graph,candidate,ready,random)?{
            traffic::PoliceConstruction::Ready(actual)=>Ok(Construction::Ready(Staged{actual,birth})),
            traffic::PoliceConstruction::Blocked{candidate,gate}=>Ok(Construction::Blocked{candidate,gate}),
        }
    }
    #[allow(clippy::result_large_err,reason="Refusal preserves the original exact non-Clone Agent/lease")]
    pub(crate) fn publish_source_police(&mut self,graph:&DriveGraph,mut staged:Staged)->Result<CityActorId,PublishError>{
        if self.fault.is_some()||self.pending_population.is_some()||self.police_birth.is_some()||self.r2_movers.frame!=Some((staged.birth.epoch,staged.birth.sequence))||self.steps!=staged.birth.step||!staged.actual.current(&self.traffic,graph){return Err(PublishError{error:NetworkError::Invalid("Police current sole birth frame"),staged});}
        if self.events.len()==self.limits.events{return Err(PublishError{error:NetworkError::Limit("Police actual Traffic event room"),staged});}
        staged.actual.defer_first_physical_step();
        let Staged{actual,birth}=staged;
        match self.traffic.publish_police(graph,actual){
            Ok(id)=>{self.police_birth=Some(Box::new(Birth{id,credit:birth,waiting:false}));self.event(Event::Spawned(id)).expect("prepaid event room");Ok(id)},
            Err(error)=>Err(PublishError{error:error.error,staged:Staged{actual:error.staged,birth}}),
        }
    }
    pub(super) fn current_police_birth(&self,id:CityActorId)->bool{self.police_birth.as_ref().is_some_and(|birth|birth.id==id)}
    #[cfg(any(feature="rapier-physics",target_arch="wasm32"))]
    pub(crate) fn release_police_birth(&mut self,world:&impl Ground,epoch:u64,next_sequence:u64)->Result<Option<[f64;2]>,NetworkError>{
        let Some(birth)=&mut self.police_birth else{return Ok(None)};
        if birth.credit.epoch!=epoch||birth.credit.sequence>=next_sequence||birth.credit.step.checked_add(1)!=Some(self.steps){return Err(NetworkError::Invalid("Police next sole physical birth boundary"));}
        let id=birth.id;
        if let Some(vehicle)=self.traffic.vehicle_mut(id){
            if vehicle.police_body_key().is_none(){return Err(NetworkError::Invalid("Police physical birth role/full ID"));}
            if !traffic_footprint_ready(world,&vehicle.car){
                birth.waiting = true;
                return Ok(Some([vehicle.car.x,vehicle.car.y]));
            }
            vehicle.support.track(world,vehicle.car.x,vehicle.car.y);
            if vehicle.support.height.is_none_or(|h|!h.is_finite()){return Err(NetworkError::Invalid("Police actual next-step support"));}
        }
        if !self.bus_navigation.as_ref().is_some_and(|guard|guard.holds(id)){
            self.held_mask.retain(|held|*held!=Some(id));self.held_actors.retain(|held|*held!=id);
        }
        self.police_birth=None;Ok(None)
    }
}
