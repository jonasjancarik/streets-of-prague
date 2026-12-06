//! One actual Police patrol Agent retained before physical publication.
use super::*;

pub struct StagedPolice {
    agent: Agent,
    owner: DriveGraphIdentity,
    _memory: crate::network::GraphMemory,
}
impl StagedPolice {
    pub fn vehicle(&self)->&CityVehicle{&self.agent.vehicle}
    pub fn vehicle_mut(&mut self)->&mut CityVehicle{&mut self.agent.vehicle}
    pub fn current(&self,traffic:&Traffic,g:&DriveGraph)->bool{
        g.owns_identity(&self.owner)&&self.agent.vehicle.police_body_key().is_some()
            &&self.agent.vehicle.has_city_owner(&traffic.ids)&&traffic.ids.is_live(self.agent.vehicle.id())
            &&g.owns_edge(self.agent.route.head())&&self.agent.route.legs().iter().all(|l|l.edge().is_none_or(|e|g.owns_edge(e)))
    }
    pub fn defer_first_physical_step(&mut self){self.agent.police_birth_step=true;}
}
#[allow(clippy::large_enum_variant,reason="Retain the exact prepaid non-Clone Source Agent across readiness")]
pub enum PoliceConstruction{Ready(StagedPolice),Blocked{candidate:SpawnCandidate,gate:AdmissionGate}}
pub struct PolicePublishError{pub error:NetworkError,pub staged:StagedPolice}
impl Traffic {
    pub fn stage_police(&mut self,g:&DriveGraph,candidate:SpawnCandidate,ready:&mut impl FnMut()->bool,random:&mut dyn FnMut()->f64)->Result<PoliceConstruction,NetworkError>{
        let memory=g.budget().reserve_memory(std::mem::size_of::<StagedPolice>())?;
        match self.admit_police(g,candidate,ready,random)?{
            SpawnOutcome::Blocked{candidate,gate}=>Ok(PoliceConstruction::Blocked{candidate,gate}),
            SpawnOutcome::Spawned(id)=>{
                let agent=self.agents.pop().ok_or(NetworkError::Invalid("Police actual constructor append"))?;
                if agent.vehicle.id()!=id{return Err(NetworkError::Invalid("Police actual constructor order"));}
                Ok(PoliceConstruction::Ready(StagedPolice{agent,owner:g.identity(),_memory:memory}))
            },
            SpawnOutcome::Empty=>Err(NetworkError::Invalid("Police selected constructor became empty")),
        }
    }
    #[allow(clippy::result_large_err,reason="Refused publication returns the original linear Agent/lease")]
    pub fn publish_police(&mut self,g:&DriveGraph,staged:StagedPolice)->Result<CityActorId,PolicePublishError>{
        let error=if !self.owns_graph(g)||!staged.current(self,g){Some(NetworkError::Invalid("Police staged graph/namespace owner"))}
        else if self.agents.iter().any(|a|a.vehicle.id()==staged.vehicle().id()){Some(NetworkError::Invalid("Police duplicate Agent"))}
        else if self.agents.len()==self.limits.agents{Some(NetworkError::Limit("Police retained Traffic slot"))}else{None};
        if let Some(error)=error{return Err(PolicePublishError{error,staged});}
        let StagedPolice{agent,owner:_,_memory}=staged;let id=agent.vehicle.id();self.agents.push(agent);drop(_memory);Ok(id)
    }
}
