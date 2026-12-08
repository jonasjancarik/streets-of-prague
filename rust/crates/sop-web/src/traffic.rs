//! Browser adapter to the exact shared Native traffic implementation.
//! No constructor, controller, vehicle selection or population policy is copied.
use anyhow::{Context,Result,ensure};
use sop_core::{city_identity::CityIds,network::DriveGraph,play::Ground,random::SessionRandom,traffic::VehicleNeed};
// Native-only service entry points remain available to their current owner;
// the browser uses the same complete module rather than maintaining a fork.
#[allow(dead_code,reason="The unchanged shared Native module also exposes genuine later transit/service adapters")]
#[path="../../sop-native/src/native_traffic.rs"]
pub(crate) mod shared;

pub(crate) mod roads;
pub(crate) mod assets;
mod ridden;
mod prepare;
mod life;
mod step;
mod boot;
pub(crate) mod people;
mod stock;
mod take;
mod police;
pub(crate) mod picture;
mod population;
mod graph;
pub(crate) use step::{Scope,BirthWorkerScope,PopulationGroundScope};
pub(crate) use population::{Population,Change as PopulationChange};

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
        if self.initialized(){return Ok(true);}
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
pub(crate) const GRAPH_BYTES:usize=graph::BYTES;
pub(crate) struct City{
    pub roads:roads::Roads,pub runtime:Runtime,
    pub bridge:crate::native_motion_bridge::NativeMotionBridge,pub crowd:crate::native_crowd::NativeCrowd,pub contacts:crate::native_motion_bridge::cycles::NativeCycleContacts,pub people:crate::native_person_contacts::NativePersonContacts,pub plan:Box<ridden::State>,pub ids:CityIds,pub graph:sop_core::network::GraphBudget,
    pub take:crate::native_traffic_take::State,pub cycle_take:crate::native_cycle_take::State,pub carried:sop_core::driving::cycle::bags::Carried,pub wanted:crate::police::Law,pub witness_support:Option<[[f64;2];2]>,pub player_exit_support:Option<[[f64;2];2]>,pub pictures:Option<picture::Pictures>,pub view:Option<Box<crate::native_cycle_view::CycleView>>,pub primitives:Option<sop_physics::people_primitives::PeoplePrimitives>,pub coverage:std::sync::Arc<sop_world::streaming::Coverage>,pending:Option<step::Pending>,control:Option<(step::Scope,sop_core::driving::Controls,sop_core::vehicle::RoadConditions)>,pub epoch:u64,pub at:[f64;2],pub held:bool,queued:Option<(super::source::grounds::Key,roads::Metadata,sop_world::streaming::TemporaryCpu)>,metadata:Option<super::source::grounds::Key>,serial:u64,
    pub wait:Option<&'static str>,pub error:Option<String>,_credit:sop_world::streaming::TemporaryCpu,
    pub stock:stock::State,pub buses:Option<Box<crate::scheduled_bus::State>>,arrival:people::Arrival,pub people_support:Option<[[f64;2];2]>,
    _graph_credit:std::sync::Arc<sop_world::streaming::TemporaryCpu>,
    _npc_impact_credit:sop_core::network::GraphMemory,
    pub police_air_seed:u32,police_prefix:bool,police_frozen:bool,
    /// Process-start room and this City's accepted crowd/traffic factors.
    population:Population,
}
impl City{
    pub fn ready(&self)->bool{self.arrival.ready&&self.wanted.police().is_some()}
    pub fn arrival_status(&self)->serde_json::Value{serde_json::json!({"ready":self.ready(),"wait":self.wait,"people":self.crowd.source_population_status(),"cursor":self.arrival.status()})}
    pub fn foot_before(&self)->Option<[f64;2]>{self.control.map(|(scope,_,_)|scope.foot_before)}
    fn topology_sealed(&self)->bool{self.control.is_some()||self.pending.as_ref().is_some_and(|p|p.started)||self.take.preparing()||self.cycle_take.active()||self.arrival.sealed()}
    fn metadata_sealed(&self)->bool{self.topology_sealed()&&!self.post_solve_metadata_barrier()&&!self.cold_bus_metadata_barrier()}
    /// All cold Crowd/Traffic constructors have completed. A selected bus owns
    /// immutable Start edges, never an iterator over newly installed rows.
    /// Permit only append-authenticated metadata before initial scatter starts;
    /// there is no control, Scene step, Population or contact continuation here.
    fn cold_bus_metadata_barrier(&self)->bool{
        self.wait==Some("actual_source_scheduled_bus_initial")
            &&!self.arrival.ready&&self.crowd.source_constructors_complete()
            &&self.runtime.traffic.initial_complete()&&self.control.is_none()&&self.pending.is_none()
            &&self.buses.as_ref().is_some_and(|b|b.owner.initial_left>0)
    }
    /// `population` is the canonical process-start snapshot (first City) or the
    /// accepted snapshot of the City being replaced; it is never reread here.
    pub fn new(cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,index:&std::sync::Arc<sop_world::MapIndex>,coverage:&std::sync::Arc<sop_world::streaming::Coverage>,epoch:u64,population:Population)->Result<Box<Self>>{
        let (graph,credit)=graph::reserve(cache)?;
        Self::with_graph(cache,index,coverage,epoch,graph,credit,population)
    }
    /// The held arrival copies THIS City's exact room and current factors.
    pub fn candidate(&self,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,index:&std::sync::Arc<sop_world::MapIndex>,coverage:&std::sync::Arc<sop_world::streaming::Coverage>,epoch:u64)->Result<Box<Self>>{
        ensure!(epoch!=self.epoch&&cache.owns_temporary_cpu(&self._graph_credit),"candidate same Cache/fresh scene");
        // Two mutable Cities require two real prepaid owners. Sharing the old
        // budget would make a valid atomic load compete with its published roster.
        Self::new(cache,index,coverage,epoch,self.population)
    }
    #[allow(clippy::too_many_arguments,reason="Existing Scene-city owners plus the one accepted population snapshot")]
    fn with_graph(cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,index:&std::sync::Arc<sop_world::MapIndex>,coverage:&std::sync::Arc<sop_world::streaming::Coverage>,epoch:u64,graph:sop_core::network::GraphBudget,graph_credit:std::sync::Arc<sop_world::streaming::TemporaryCpu>,population:Population)->Result<Box<Self>>{
        // Every N-sized owner below reserves from the SAME paid Graph before it
        // allocates, and no constructor ID is issued until boot. A room that
        // does not fit refuses this whole City before any publication.
        Self::with_population(cache,index,coverage,epoch,graph,graph_credit,population).map_err(|e|e.context(format!(
            "browser Source crowd room {} (logical {} people) within the paid {GRAPH_BYTES} B Scene-city Graph",population.room(),population.people())))
    }
    #[allow(clippy::too_many_arguments,reason="Existing Scene-city owners plus the one accepted population snapshot")]
    fn with_population(cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,index:&std::sync::Arc<sop_world::MapIndex>,coverage:&std::sync::Arc<sop_world::streaming::Coverage>,epoch:u64,graph:sop_core::network::GraphBudget,graph_credit:std::sync::Arc<sop_world::streaming::TemporaryCpu>,population:Population)->Result<Box<Self>>{
        let limits=shared::Limits::default();
        let wrapper=shared::NativeTraffic::wrapper_preparation_bytes(limits)?;
        // Catalogue owns its actual Graph allocation. The enclosing immutable
        // Source/Arc header stays Cache-paid through the whole City lifetime;
        // candidates conservatively reserve the same header while sharing it.
        let signal_header=std::mem::size_of::<sop_world::signals::Source>()-std::mem::size_of::<sop_core::signals::Catalogue>()+2*std::mem::size_of::<usize>();
        let credit=cache.reserve_temporary_cpu(wrapper+std::mem::size_of::<Self>()+signal_header).ok_or_else(||anyhow::anyhow!("traffic city wrapper prepayment"))?;
        let ids=CityIds::new_with_crowd_pool(&graph,1024,population.people())?;
        let roads=roads::Roads::new(index,&graph)?;
        let runtime=Runtime::new(&roads.drive,&ids)?;
        let bridge=crate::native_motion_bridge::NativeMotionBridge::new(&graph)?;
        let mut crowd=crate::native_crowd::NativeCrowd::new_source(&roads.walk,ids.clone(),crate::native_crowd::MAX_CIVILIANS,population.crowd())?;
        crowd.set_source_coverage(coverage,index)?;
        let contacts=crate::native_motion_bridge::cycles::NativeCycleContacts::new(&graph)?;
        let people=crate::native_person_contacts::NativePersonContacts::new_population(Default::default(),population.people(),&graph)?;
        let plan=ridden::State::new(&graph)?;
        let wanted=crate::police::Law::cold(&graph,0.)?;
        let police_air_seed=((js_sys::Math::random()*4294967296.)as u32)^((js_sys::Math::random()*4294967296.)as u32).rotate_left(16);
        let stock=stock::State::new(&graph)?;
        let npc_impact_credit=graph.reserve_memory(crate::audio::NPC_IMPACT_BYTES)?;
        // Both components are paid: graph-owned banks once, wrapper-only
        // arrays separately. Vec growth cannot hide behind an idle allowance.
        ensure!(runtime.traffic.wrapper_retained_bytes()<=wrapper,"traffic actual wrapper allocation invoice");
        Ok(Box::new(Self{roads,runtime,bridge,crowd,contacts,people,plan,ids,graph,take:Default::default(),cycle_take:Default::default(),carried:Default::default(),wanted,witness_support:None,player_exit_support:None,pictures:None,view:None,primitives:None,coverage:coverage.clone(),pending:None,control:None,epoch,at:[0.,0.],held:false,queued:None,metadata:None,serial:0,wait:Some("source_streets"),error:None,_credit:credit,stock,buses:None,arrival:Default::default(),people_support:None,_graph_credit:graph_credit,_npc_impact_credit:npc_impact_credit,police_air_seed,police_prefix:false,police_frozen:false,population}))
    }
    pub fn metadata_current(&self,key:super::source::grounds::Key)->bool{key.epoch==self.epoch&&self.metadata==Some(key)}
    pub fn next_metadata(&mut self,coverage:&sop_world::streaming::Coverage)->Result<Option<super::source::grounds::Key>>{
        if self.error.is_some()||self.metadata_sealed()||self.queued.is_some(){return Ok(None);}
        if let Some(key)=self.metadata{return Ok(Some(key));}
        let anchor=if self.ready(){self.at}else{self.stock.metadata_target(self.at)};
        if let Some(police)=self.wanted.police_mut()&&let Some(metadata)=police.metadata.as_mut(){
            let index=self.roads.index()?;
            let tiles=metadata.reconcile(&index,&self.roads,coverage,self.epoch,anchor,&police.owner).context("Source topology Police query current/candidate room")?;
            let bus=self.buses.as_ref().map(|b|b.owner.metadata_tiles()).unwrap_or(&[]);
            self.roads.set_domain(tiles.iter().copied().chain(bus.iter().copied())).context("Source topology complete interest current/candidate room")?;
        }else{self.roads.cold_domain(coverage,anchor)?;}
        if self.roads.retirement_pending&&!self.topology_sealed(){
            self.roads.retire_unborrowed().context("Source topology unborrowed receipt retirement")?;
            self.crowd.sync_graph(&self.roads.walk,self.roads.revision()).context("Source topology Crowd index after retirement")?;
        }
        let bus_next=self.buses.as_ref().map(|b|b.owner.metadata_tiles()).unwrap_or(&[]).iter().copied().find(|tile|!self.roads.tile_ready(*tile));
        let next=if bus_next.is_some(){bus_next}else if self.arrival.ready{self.roads.missing_police_domain()?}else{self.roads.missing_radius(coverage,anchor,380.)?};
        let Some(tile)=next else{return Ok(None);};
        if let Some(key)=self.metadata{return Ok(Some(key));}
        self.serial=self.serial.checked_add(1).ok_or_else(||anyhow::anyhow!("traffic graph serial overflow"))?;
        let key=super::source::grounds::Key{tile,epoch:self.epoch,serial:self.serial};self.metadata=Some(key);Ok(Some(key))
    }
    pub fn receive_metadata(&mut self,index:&std::sync::Arc<sop_world::MapIndex>,key:super::source::grounds::Key,metadata:roads::Metadata,mut permit:sop_world::streaming::TemporaryCpu)->Result<()>{
        ensure!(self.metadata_current(key),"traffic metadata current linear request");
        if self.metadata_sealed(){
            ensure!(self.queued.is_none(),"one retained traffic metadata result");
            let bytes=metadata.bytes();ensure!(bytes<=permit.bytes(),"traffic metadata escaping credit");permit.shrink_to(bytes)?;
            self.queued=Some((key,metadata,permit));return Ok(());
        }
        self.install_metadata(index,key,metadata)?;drop(permit);Ok(())
    }
    pub fn thaw(&mut self,index:&std::sync::Arc<sop_world::MapIndex>)->Result<()>{
        ensure!(!self.topology_sealed(),"traffic topology remains sealed");
        if let Some((key,metadata,permit))=self.queued.take(){self.install_metadata(index,key,metadata)?;drop(permit);}
        Ok(())
    }
    pub fn install_metadata(&mut self,index:&std::sync::Arc<sop_world::MapIndex>,key:super::source::grounds::Key,metadata:roads::Metadata)->Result<()>{
        ensure!(self.metadata_current(key)&&key.tile==metadata.tile,"actual traffic metadata request");
        self.roads.install(index,metadata).with_context(||format!("Source metadata {key:?} graph installation"))?;
        // Metadata publication is outside an active Source callback. Refresh
        // the SAME graph owner before a new nearest/scatter/ejection cursor
        // can select its newly admitted edges. Already frozen cursors retain
        // their own original indexed/adjacent cohort through support holds.
        self.crowd.sync_graph(&self.roads.walk,self.roads.revision()).with_context(||format!("Source metadata {key:?} Crowd index replacement"))?;
        self.metadata=None;Ok(())
    }
    pub fn bytes(&self)->usize{self._credit.bytes()+self.view.as_ref().map_or(0,|v|v.cache_credit_bytes()+v.parked_credit_bytes())+self.pictures.as_ref().map_or(0,|p|p.bytes())+self.queued.as_ref().map_or(0,|(_,_,p)|p.bytes())}
    pub fn graph_bytes(&self)->usize{self._graph_credit.bytes()}
    pub(crate) fn graph_owner(&self)->std::sync::Arc<sop_world::streaming::TemporaryCpu>{self._graph_credit.clone()}
    pub fn status(&self)->serde_json::Value{
        let mut v=serde_json::json!({"epoch":self.epoch,"namespace_capacity":self.ids.namespace_capacity(),"primary_capacity":self.ids.capacity(),"graph":self.graph.usage(),"graph_limit":GRAPH_BYTES,"cpu_bytes":self.bytes(),"metadata_pending":self.metadata,"ready_street_tiles":self.roads.ready_tiles(),"local_navigation":self.wanted.police().and_then(|p|p.metadata.as_ref()).map(|m|m.status()),"wait":self.wait,"error":self.error,"runtime":self.runtime.status()});
        v["police"]=self.wanted.police().map(|p|serde_json::json!({"runtime":p.owner.status(&self.runtime.traffic),"arrest":p.arrest.status(),"air":p.owner.air().map(|a|a.status()),"selected_E":p.pending_take.as_ref().map(|q|serde_json::json!({"epoch":q.epoch,"id":q.id,"car":q.car,"walker":q.walker})),"entry_support":p.take_support,"remaining":["actual global/backend fit","full Native five-star caller qualification"]})).into();
        v["inspector"]=self.wanted.police().and_then(|p|p.inspector.as_deref()).map(|i|i.status()).into();v["inspector_picture"]=self.wanted.police().and_then(|p|p.inspector_view.as_deref()).map(|i|i.status()).into();
        v["areas"]=self.pictures.as_ref().map(|p|p.areas.status()).into();v["cycle_take"]=self.cycle_take.status();v["take"]=self.take.status();v["held"]=self.held.into();v["wanted"]=serde_json::json!({"heat":self.wanted.heat(),"stars":self.wanted.stars(),"reports":self.wanted.reports()});
        v["cycles"]=serde_json::json!(self.view.as_ref().map(|v|v.status()));
        v["startup_stock"]=self.stock.status();v["arrival"]=self.arrival.status();v["crowd"]=self.crowd.status();
        v["population"]=self.population.status();v["population"]["edit_gate"]=self.population_edit_ready().err().into();
        v["actors"]=serde_json::json!(self.runtime.traffic.agents().iter().map(|a|{let v=a.vehicle();serde_json::json!({"id":v.id(),"x":v.car.x,"y":v.car.y,"h":v.car.h,"speed":v.car.speed(),"class":v.car.four_wheel().map(|p|p.class),"two_wheel":v.car.two_wheel().map(|_|format!("{:?}",v.car.kind())),"takeable":self.runtime.traffic.ordinary_driver_candidate(v.id()),"type":v.car.logical_key(),"rider":v.car.cycle_rider(),"courier":v.car.courier})}).collect::<Vec<_>>());
        v["remaining"]=serde_json::json!(["scheduled/service owners", "parked-car source cohort", "wider browser map domains"]);v
    }

}
