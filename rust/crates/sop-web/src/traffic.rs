//! Browser adapter to the exact shared Native traffic implementation.
//! No constructor, controller, vehicle selection or population policy is copied.
use anyhow::{Result,ensure};
use sop_core::{city_identity::CityIds,network::DriveGraph,play::Ground,random::SessionRandom,traffic::VehicleNeed};
// Native-only service entry points remain available to their current owner;
// the browser uses the same complete module rather than maintaining a fork.
#[allow(dead_code,reason="The unchanged shared Native module also exposes genuine later transit/service adapters")]
#[path="../../sop-native/src/native_traffic.rs"]
pub(crate) mod shared;

pub(super) mod roads;
mod ridden;

pub(crate) struct Runtime {
    pub traffic:shared::NativeTraffic,
    initial:bool,
}
impl Runtime {
    /// Both graph and issuer are supplied by the actual Scene-city owner.
    /// This adapter never constructs another allocator or a substitute body.
    pub fn new(graph:&DriveGraph,ids:&CityIds)->Result<Self>{
        ensure!(ids.capacity()==1024,"shared primary City capacity");
        Ok(Self{traffic:shared::NativeTraffic::new(graph,ids.clone(),shared::Limits::default())?,initial:false})
    }
    pub fn initialized(&self)->bool{self.traffic.initial_complete()}
    pub fn support_region(&self)->Option<[[f64;2];2]>{self.traffic.population_support_region()}
    /// Resume the actual retained initial cursor; no World/clock/step advances
    /// while a chosen constructor awaits real support or its complete picture.
    #[allow(clippy::too_many_arguments,reason="Borrowed existing Native initial-frame contract")]
    pub fn initialize(&mut self,graph:&DriveGraph,ground:&impl Ground,frame:&mut shared::Frame<'_>,random:&mut SessionRandom,admission:shared::VehicleAdmission,ready:&mut impl FnMut(VehicleNeed)->bool,support:&mut impl FnMut([[f64;2];2])->bool)->Result<bool>{
        let readiness=shared::InitialReadiness{admission,ready,support};
        if self.initial{self.traffic.resume_supported_initial_vehicles(graph,ground,frame,&mut||random.draw(),readiness)?;}else{
            self.traffic.initialize_supported_vehicles(graph,ground,frame,&mut||random.draw(),readiness)?;
            self.initial=self.traffic.initialized();
        }
        Ok(self.initialized())
    }
    pub fn status(&self)->serde_json::Value{self.traffic.status()}
}

/// Scene-city CPU reservation. The graph's hard guard is the same amount
/// actually prepaid from Cache; it cannot spend Native's larger allowance.
pub(crate) const GRAPH_BYTES:usize=32*1024*1024;
pub(crate) struct City{
    pub roads:roads::Roads,pub runtime:Runtime,
    pub bridge:crate::native_motion_bridge::NativeMotionBridge,pub crowd:crate::native_crowd::NativeCrowd,pub contacts:crate::native_motion_bridge::cycles::NativeCycleContacts,pub people:crate::native_person_contacts::NativePersonContacts,pub plan:Box<ridden::State>,pub ids:CityIds,pub graph:sop_core::network::GraphBudget,
    pub epoch:u64,pub at:[f64;2],pub held:bool,queued:Option<(super::source::grounds::Key,roads::Metadata,sop_world::streaming::TemporaryCpu)>,metadata:Option<super::source::grounds::Key>,serial:u64,
    pub wait:Option<&'static str>,pub error:Option<String>,_credit:sop_world::streaming::TemporaryCpu,
}
impl City{
    pub fn new(cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,index:&std::sync::Arc<sop_world::MapIndex>,coverage:&std::sync::Arc<sop_world::streaming::Coverage>,epoch:u64)->Result<Box<Self>>{
        let limits=shared::Limits::default();
        let wrapper=shared::NativeTraffic::wrapper_preparation_bytes(limits)?;
        let credit=cache.reserve_temporary_cpu(GRAPH_BYTES+wrapper+std::mem::size_of::<Self>()).ok_or_else(||anyhow::anyhow!("traffic city graph/wrapper prepayment"))?;
        let graph=sop_core::network::GraphBudget::new(sop_core::network::GraphLimits{bytes:GRAPH_BYTES,..Default::default()});
        let ids=CityIds::new_with_crowd_pool(&graph,1024,2416)?;
        let roads=roads::Roads::new(index,&graph)?;
        let runtime=Runtime::new(&roads.drive,&ids)?;
        let bridge=crate::native_motion_bridge::NativeMotionBridge::new(&graph)?;
        let mut crowd=crate::native_crowd::NativeCrowd::new_source(&roads.walk,ids.clone(),crate::native_crowd::MAX_CIVILIANS,Default::default())?;
        crowd.set_source_coverage(coverage,index)?;
        let contacts=crate::native_motion_bridge::cycles::NativeCycleContacts::new(&graph)?;
        let people=crate::native_person_contacts::NativePersonContacts::new_population(Default::default(),2416,&graph)?;
        let plan=ridden::State::new(&graph)?;
        // Both components are paid: graph-owned banks once, wrapper-only
        // arrays separately. Vec growth cannot hide behind an idle allowance.
        ensure!(runtime.traffic.scratch_bytes()<=wrapper+shared::NativeTraffic::r2_mover_reservation_bytes()+ids.namespace_capacity()*std::mem::size_of::<shared::PersonObstacle>(),"traffic actual wrapper allocation invoice");
        Ok(Box::new(Self{roads,runtime,bridge,crowd,contacts,people,plan,ids,graph,epoch,at:[0.,0.],held:false,queued:None,metadata:None,serial:0,wait:Some("source_streets"),error:None,_credit:credit}))
    }
    pub fn metadata_current(&self,key:super::source::grounds::Key)->bool{key.epoch==self.epoch&&self.metadata==Some(key)}
    pub fn next_metadata(&mut self,coverage:&sop_world::streaming::Coverage)->Result<Option<super::source::grounds::Key>>{
        if self.error.is_some()||self.held||self.queued.is_some(){return Ok(None);}
        let Some(tile)=self.roads.missing(coverage,self.at)?else{return Ok(None);};
        if let Some(key)=self.metadata{return Ok(Some(key));}
        self.serial=self.serial.checked_add(1).ok_or_else(||anyhow::anyhow!("traffic graph serial overflow"))?;
        let key=super::source::grounds::Key{tile,epoch:self.epoch,serial:self.serial};self.metadata=Some(key);Ok(Some(key))
    }
    pub fn receive_metadata(&mut self,index:&std::sync::Arc<sop_world::MapIndex>,key:super::source::grounds::Key,metadata:roads::Metadata,mut permit:sop_world::streaming::TemporaryCpu)->Result<()>{
        ensure!(self.metadata_current(key),"traffic metadata current linear request");
        if self.held{
            ensure!(self.queued.is_none(),"one retained traffic metadata result");
            let bytes=metadata.bytes();ensure!(bytes<=permit.bytes(),"traffic metadata escaping credit");permit.shrink_to(bytes)?;
            self.queued=Some((key,metadata,permit));return Ok(());
        }
        self.install_metadata(index,key,metadata)?;drop(permit);Ok(())
    }
    pub fn thaw(&mut self,index:&std::sync::Arc<sop_world::MapIndex>)->Result<()>{
        ensure!(!self.held,"traffic topology remains sealed");
        if let Some((key,metadata,permit))=self.queued.take(){self.install_metadata(index,key,metadata)?;drop(permit);}
        Ok(())
    }
    pub fn install_metadata(&mut self,index:&std::sync::Arc<sop_world::MapIndex>,key:super::source::grounds::Key,metadata:roads::Metadata)->Result<()>{
        ensure!(self.metadata_current(key)&&key.tile==metadata.tile,"actual traffic metadata request");
        self.roads.install(index,metadata)?;self.metadata=None;Ok(())
    }
    pub fn bytes(&self)->usize{self._credit.bytes()+self.queued.as_ref().map_or(0,|(_,_,p)|p.bytes())}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"epoch":self.epoch,"namespace_capacity":self.ids.namespace_capacity(),"primary_capacity":self.ids.capacity(),"graph":self.graph.usage(),"graph_limit":GRAPH_BYTES,"cpu_bytes":self.bytes(),"metadata_pending":self.metadata,"ready_street_tiles":self.roads.ready_tiles(),"wait":self.wait,"error":self.error,"runtime":self.runtime.status()})}
}
