//! One Source-prefix target view, with sealed damage-only publication. No
//! position, velocity, controller or actor lease is copied into another mover.
use crate::{
    native_fire, native_fires,
    native_motion::{HostBodies, Key as CarKey, NativeMotion},
    native_traffic::NativeTraffic,
};
use sop_core::{
    brigade::Target,
    driving::{Car, VehicleKind},
    fire::{self, Key},
    network::{DriveGraph, GraphMemory, NetworkError},
    support::Support,
    traffic::CityVehicle,
    two_wheel::Kind as TwoWheelKind,
};
const BYTES: usize = 2 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all="snake_case")]
pub(crate) enum CreditPool { Cache, Graph }
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct CreditWait {
    pub(crate) pool: CreditPool,
    pub(crate) needed_bytes: usize,
    pub(crate) available_bytes: usize,
}
fn graph_room(graph:&DriveGraph,needed_bytes:usize)->Result<(),CreditWait>{
    let available_bytes=graph.budget().limits().bytes.saturating_sub(graph.budget().usage().bytes);
    if needed_bytes<=available_bytes{Ok(())}else{Err(CreditWait{pool:CreditPool::Graph,needed_bytes,available_bytes})}
}
fn graph_wait(graph:&DriveGraph,needed_bytes:usize)->CreditWait{
    CreditWait{pool:CreditPool::Graph,needed_bytes,available_bytes:graph.budget().limits().bytes.saturating_sub(graph.budget().usage().bytes)}
}
fn cache_room(cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,needed_bytes:usize)->Result<sop_world::streaming::TemporaryCpu,CreditWait>{
    cache.reserve_temporary_cpu(needed_bytes).ok_or_else(||CreditWait{pool:CreditPool::Cache,needed_bytes,available_bytes:cache.cpu_headroom()})
}
/// A restored candidate owns its bank before the auto writer can start. A
/// credit refusal is retryable; invalid ownership is still a real error.
#[derive(Default)]
pub(crate) struct Candidate {
    bank:Option<Box<Sources>>,
    // Drop the actual bank before its candidate bookkeeping credit. Fresh's
    // inactive field is paid by its existing sizeof(MenuCandidate) invoice.
    header:Option<(sop_core::network::DriveGraphIdentity,GraphMemory,sop_world::streaming::TemporaryCpu)>,
    ready:bool,
    wait:Option<CreditWait>,
}
impl Candidate {
    pub(crate) fn ready(&self)->bool{self.ready}
    pub(crate) fn wait(&self)->Option<CreditWait>{self.wait}
    pub(crate) fn header_wait(graph:&DriveGraph,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Option<CreditWait>{
        let needed_bytes=std::mem::size_of::<Self>();let available_bytes=cache.cpu_headroom();
        if needed_bytes>available_bytes{Some(CreditWait{pool:CreditPool::Cache,needed_bytes,available_bytes})}
        else{graph_room(graph,needed_bytes).err()}
    }
    /// Also used on the stack BEFORE allocating the restored MenuCandidate.
    /// A refusal needs only the already-owned Resume/placement result to retry.
    pub(crate) fn prepay_header(&mut self,graph:&DriveGraph,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<bool,NetworkError>{
        if self.header.is_none(){
            let bytes=std::mem::size_of::<Self>();
            let credit=match cache_room(cache,bytes){Ok(p)=>p,Err(wait)=>{self.wait=Some(wait);return Ok(false);}};
            if let Err(wait)=graph_room(graph,bytes){self.wait=Some(wait);return Ok(false);}
            let memory=match graph.budget().reserve_memory(bytes){
                Ok(m)=>m,
                Err(NetworkError::Limit("retained graph budget"))=>{self.wait=Some(graph_wait(graph,bytes));return Ok(false);},
                Err(e)=>return Err(e),
            };
            self.header=Some((graph.identity(),memory,credit));
        }
        if !self.header.as_ref().is_some_and(|(owner,_,p)|owner.same_graph(&graph.identity())&&cache.owns_temporary_cpu(p)){
            return Err(NetworkError::Invalid("candidate semantic header owner changed"));
        }
        self.wait=None;Ok(true)
    }
    pub(crate) fn not_requested(&mut self)->Result<bool,NetworkError>{
        self.ready=false;self.wait=None;
        if self.bank.is_some(){return Err(NetworkError::Invalid("candidate semantic request changed"));}
        self.ready=true;self.wait=None;Ok(true)
    }
    pub(crate) fn prepay(&mut self,requested:bool,graph:&DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<bool,NetworkError>{
        self.ready=false;self.wait=None;
        if !ids.graph_budget().same_owner(graph.budget()){
            return Err(NetworkError::Invalid("Source semantic namespace changed before scene commit"));
        }
        if !self.prepay_header(graph,cache)?{return Ok(false);}
        if !requested{return self.not_requested();}
        if self.bank.is_none(){
            match Sources::try_new_primary_with_cache(graph,ids.capacity(),cache)?{
                Ok(mut bank)=>{bank.issuer=Some(ids.clone());self.bank=Some(Box::new(bank));},
                Err(wait)=>{self.ready=false;self.wait=Some(wait);return Ok(false);}
            }
        }
        match self.bank.as_mut().unwrap().try_prepare_cache_room_for_parked(graph,ids,cache,0)?{
            Ok(())=>{self.ready=true;self.wait=None;Ok(true)},
            Err(wait)=>{self.ready=false;self.wait=Some(wait);Ok(false)}
        }
    }
    pub(crate) fn validate(&self,graph:&DriveGraph,ids:Option<&sop_core::city_identity::CityIds>,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<(),NetworkError>{
        if !self.ready{return Err(NetworkError::Invalid("candidate semantic prepayment incomplete"));}
        if self.header.as_ref().is_some_and(|(owner,m,p)|!owner.same_graph(&graph.identity())||m.bytes()!=std::mem::size_of::<Self>()||!cache.owns_temporary_cpu(p)||p.bytes()!=std::mem::size_of::<Self>()){
            return Err(NetworkError::Invalid("candidate semantic prepaid header changed"));
        }
        if let Some(bank)=&self.bank{bank.validate_prepaid(graph,ids.ok_or(NetworkError::Invalid("candidate semantic issuer absent"))?,cache)?;}Ok(())
    }
    pub(crate) fn take(&mut self)->Result<Option<Box<Sources>>,NetworkError>{
        if !self.ready{return Err(NetworkError::Invalid("candidate semantic prepayment incomplete"));}
        self.ready=false;self.wait=None;Ok(self.bank.take())
    }
}
pub(crate) type Retirement<'a> = crate::native_traffic::SourceRetirement<'a>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    PlayerAir,
    Brigade,
    Cannon,
    Fires,
}
/// Query the complete armed-car effect catchment before the sole solve. Fuse
/// time is deliberately irrelevant: restored/already armed fires can explode
/// on the very next Source step. Inert references have no swept motion.
#[cfg(feature="rapier-physics")]
pub(crate) fn armed_blast_relevant(origin:&Car,floor:&Support,inert:bool,car:&Car,height:Option<f64>)->bool{
    if origin.damage<fire::BURNING||origin.burnt==Some(true)||sop_core::driving::body_contact::apart(floor.height,height){return false;}
    let d=origin.dimensions();let sphere=(d.length*d.length/4.+d.width*d.width/4.+d.height*d.height).sqrt();
    let swept=if inert{0.}else{(crate::native_physics::driver::contact_radius(origin)-sphere).max(0.)};
    let reach=fire::BLAST.max(d.length/2.+fire::BLAST_IGNITION_GAP+2.)+swept+crate::native_physics::driver::contact_radius(car);
    (car.x-origin.x).hypot(car.y-origin.y)<=reach
}
#[derive(Clone,Copy)]
pub(crate) struct Entry {
    body: native_fires::Body,
    level: i32,
    kind: &'static str,
    canonical: Option<u16>,
    baseline: f64,
    reserved: bool,
    source_live: bool,
}
struct RetainedParked {owner:sop_core::traffic::ParkedCar,_memory:std::sync::Arc<RetainedParkedCredit>}
pub(crate) struct RetainedParkedCredit{_graph:GraphMemory,_cache:Option<sop_world::streaming::TemporaryCpu>}
pub(crate) struct Sources {
    owner:sop_core::network::DriveGraphIdentity,
    issuer:Option<sop_core::city_identity::CityIds>,
    stamp: Option<(u32, u64, Phase)>,
    complete: bool,
    near: Vec<Key>,
    entries: Vec<Entry>,
    // JS fire/call references retain the same actual retired Source object.
    // These are not loose actors and never receive a movement phase.
    retired: Vec<CityVehicle>,
    retired_driven: Vec<bool>,
    retired_parked: Vec<RetainedParked>,
    _parked_memory: Option<GraphMemory>,
    _dto_memory:GraphMemory,
    _memory: GraphMemory,
    // Same Source Cache pays this concrete bank independently of Graph limits.
    cache_credit:Option<sop_world::streaming::TemporaryCpu>,
}
impl Sources {
    pub const fn capacity_bytes(population: usize) -> usize {
        std::mem::size_of::<Self>()
            + (population + 1) * (std::mem::size_of::<Entry>() + std::mem::size_of::<Key>())
            + population * (std::mem::size_of::<CityVehicle>()+std::mem::size_of::<bool>())
    }
    pub fn new(graph: &DriveGraph, population: usize) -> Result<Self, NetworkError> {
        if population == 0 || population > 1024 {
            return Err(NetworkError::Limit("Fire actual Source population"));
        }
        let bytes = Self::capacity_bytes(population);
        if bytes > BYTES {
            return Err(NetworkError::Limit(
                "Fire target and retained-object invoice",
            ));
        }
        let dto_bytes=(population+1)*(std::mem::size_of::<Entry>()+std::mem::size_of::<Key>());
        let memory = graph.budget().reserve_memory(bytes-dto_bytes)?;
        let dto_memory=graph.budget().reserve_memory(dto_bytes)?;
        Ok(Self {
            owner:graph.identity(),issuer:None,cache_credit:None,
            stamp: None,
            complete: false,
            near: Vec::with_capacity(population + 1),
            entries: Vec::with_capacity(population + 1),
            retired: Vec::with_capacity(population),
            retired_driven: Vec::with_capacity(population),
            retired_parked:Vec::new(),_parked_memory:None,
            _dto_memory:dto_memory,
            _memory: memory,
        })
    }
    /// Bootstrap the common Source semantic owner even without Fire visuals.
    /// Both current and prospective owners retain their own real Cache loans.
    pub(crate) fn new_with_cache(graph:&DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<Option<Self>,NetworkError>{
        let Some(mut sources)=Self::new_primary_with_cache(graph,ids.capacity(),cache)?else{return Ok(None);};
        if !sources.prepare_cache_room(graph,ids,cache)?{return Ok(None);}Ok(Some(sources))
    }
    pub(crate) fn new_primary_with_cache(graph:&DriveGraph,primary:usize,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<Option<Self>,NetworkError>{
        Ok(Self::try_new_primary_with_cache(graph,primary,cache)?.ok())
    }
    fn try_new_primary_with_cache(graph:&DriveGraph,primary:usize,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<Result<Self,CreditWait>,NetworkError>{
        if primary==0||primary>1024{return Err(NetworkError::Limit("Fire actual Source population"));}
        let bytes=Self::capacity_bytes(primary);
        if bytes>BYTES{return Err(NetworkError::Limit("Fire target and retained-object invoice"));}
        let credit=match cache_room(cache,bytes){Ok(p)=>p,Err(wait)=>return Ok(Err(wait))};
        if let Err(wait)=graph_room(graph,bytes){return Ok(Err(wait));}
        let mut sources=match Self::new(graph,primary){
            Ok(s)=>s,
            Err(NetworkError::Limit("retained graph budget"))=>return Ok(Err(graph_wait(graph,bytes))),
            Err(e)=>return Err(e),
        };sources.cache_credit=Some(credit);Ok(Ok(sources))
    }
    pub(crate) fn prepare_cache_room(&mut self,graph:&DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<bool,NetworkError>{
        self.prepare_cache_room_for_parked(graph,ids,cache,0)
    }
    pub(crate) fn prepare_cache_room_for_parked(&mut self,graph:&DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,required:usize)->Result<bool,NetworkError>{
        Ok(self.try_prepare_cache_room_for_parked(graph,ids,cache,required)?.is_ok())
    }
    fn try_prepare_cache_room_for_parked(&mut self,graph:&DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,required:usize)->Result<Result<(),CreditWait>,NetworkError>{
        if !ids.graph_budget().same_owner(graph.budget())||self.issuer.as_ref().is_some_and(|old|!old.same_pool(ids)){return Err(NetworkError::Invalid("Source semantic namespace changed before scene commit"));}
        if !self.owner.same_graph(&graph.identity()){return Err(NetworkError::Invalid("Source semantic graph changed before scene commit"));}
        let count=ids.source_loose_scope_for_parked(required)?.limit();
        if self.cache_credit.as_ref().is_none_or(|p|!cache.owns_temporary_cpu(p)){
            let credit=match cache_room(cache,self.actual_bytes()){Ok(p)=>p,Err(wait)=>return Ok(Err(wait))};
            // Funding is acquired before the exact retained bank changes Cache.
            let old=self.cache_credit.replace(credit);drop(old);
        }
        if count>self.entries.capacity(){
            let new_bytes=count.checked_mul(std::mem::size_of::<Entry>()+std::mem::size_of::<Key>()).ok_or(NetworkError::Limit("Source semantic DTO invoice"))?;
            if self.actual_bytes().checked_add((count-self.entries.capacity())*(std::mem::size_of::<Entry>()+std::mem::size_of::<Key>())).is_none_or(|n|n>BYTES){return Err(NetworkError::Limit("Source live union family invoice"));}
            if let Err(wait)=graph_room(graph,new_bytes){return Ok(Err(wait));}
            let mut staging=match cache_room(cache,new_bytes){Ok(p)=>p,Err(wait)=>return Ok(Err(wait))};
            let old_bytes=self.entries.capacity()*std::mem::size_of::<Entry>()+self.near.capacity()*std::mem::size_of::<Key>();
            match self.grow_live_room_to(ids,count){
                Ok(())=>{},
                Err(NetworkError::Limit("retained graph budget"))=>return Ok(Err(graph_wait(graph,new_bytes))),
                Err(e)=>return Err(e),
            }
            // grow_live_room drops OLD vectors before this contraction.
            let current=self.cache_credit.as_mut().unwrap();current.shrink_to(current.bytes()-old_bytes).map_err(|_|NetworkError::Invalid("Source semantic DTO credit contraction"))?;
            staging.move_bytes_to(current,new_bytes).map_err(|_|NetworkError::Invalid("Source semantic DTO same-Cache transfer"))?;
        }
        if self.issuer.is_none(){self.issuer=Some(ids.clone());}
        Ok(Ok(()))
    }
    fn validate_prepaid(&self,graph:&DriveGraph,ids:&sop_core::city_identity::CityIds,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<(),NetworkError>{
        if !self.owner.same_graph(&graph.identity())||!ids.graph_budget().same_owner(graph.budget())||!self.issuer.as_ref().is_some_and(|old|old.same_pool(ids)){
            return Err(NetworkError::Invalid("candidate semantic prepaid owner changed"));
        }
        if !self.cache_credit.as_ref().is_some_and(|p|cache.owns_temporary_cpu(p)&&p.bytes()>=self.actual_bytes())||ids.source_loose_scope()?.limit()>self.entries.capacity(){
            return Err(NetworkError::Invalid("candidate semantic prepaid capacity changed"));
        }Ok(())
    }
    pub(crate) fn cache_bytes(&self)->Option<usize>{self.cache_credit.as_ref().map(sop_world::streaming::TemporaryCpu::bytes)}
    /// Prepay true old/new DTO storage before any Source callback changes cars.
    pub(crate) fn ensure_live_room(&mut self,ids:&sop_core::city_identity::CityIds)->Result<(),NetworkError>{
        if self.cache_credit.is_some()&&ids.source_loose_scope()?.limit()>self.entries.capacity(){return Err(NetworkError::Invalid("Source semantic DTO growth must preflight before mutation"));}
        self.grow_live_room(ids)
    }
    fn grow_live_room(&mut self,ids:&sop_core::city_identity::CityIds)->Result<(),NetworkError>{
        self.grow_live_room_to(ids,ids.source_loose_scope()?.limit())
    }
    fn grow_live_room_to(&mut self,ids:&sop_core::city_identity::CityIds,count:usize)->Result<(),NetworkError>{
        if count<ids.source_loose_scope()?.limit(){return Err(NetworkError::Invalid("Source semantic DTO stale namespace preflight"));}
        if count<=self.entries.capacity(){return Ok(());}
        let bytes=self.actual_bytes().checked_add((count-self.entries.capacity())*std::mem::size_of::<Entry>()+(count-self.near.capacity())*std::mem::size_of::<Key>()).ok_or(NetworkError::Limit("Source live union bytes"))?;
        if bytes>BYTES{return Err(NetworkError::Limit("Source live union family invoice"));}
        let memory=ids.graph_budget().reserve_memory(count*(std::mem::size_of::<Entry>()+std::mem::size_of::<Key>()))?;
        let mut entries=Vec::new();entries.try_reserve_exact(count).map_err(|_|NetworkError::Limit("Source live entries allocation"))?;
        let mut near=Vec::new();near.try_reserve_exact(count).map_err(|_|NetworkError::Limit("Source live near allocation"))?;
        if entries.capacity()!=count||near.capacity()!=count{return Err(NetworkError::Limit("Source live exact DTO allocation"));}
        entries.extend_from_slice(&self.entries);near.extend_from_slice(&self.near);
        let old_entries=std::mem::replace(&mut self.entries,entries);let old_near=std::mem::replace(&mut self.near,near);
        let old_memory=std::mem::replace(&mut self._dto_memory,memory);drop(old_entries);drop(old_near);drop(old_memory);Ok(())
    }
    pub fn retained_body(&self,id:sop_core::city_identity::CityActorId)->Option<(&Car,&Support)>{
        self.retired.iter().find(|v|v.id()==id).map(|v|(&v.car,&v.support)).or_else(||self.retired_parked.iter().find(|p|p.owner.id()==id).map(|p|(p.owner.car(),p.owner.support())))
    }
    pub fn retained_car_mut(&mut self,id:sop_core::city_identity::CityActorId)->Option<&mut Car>{
        if let Some(v)=self.retired.iter_mut().find(|v|v.id()==id){Some(&mut v.car)}else{self.retired_parked.iter_mut().find(|p|p.owner.id()==id).map(|p|p.owner.car_mut())}
    }
    /// Real Source references retain the same tile owner. The existing active
    /// car payload allowance pays its escaping Box/profile storage before any
    /// tile credit can disappear; no active body/controller is constructed.
    #[cfg(test)]
    pub fn prepare_retired_parked(&mut self,ids:&sop_core::city_identity::CityIds,count:usize)->Result<Option<std::sync::Arc<RetainedParkedCredit>>,NetworkError>{self.prepare_retired_parked_in(ids,count,None)}
    pub(crate) fn prepare_retired_parked_with_cache(&mut self,ids:&sop_core::city_identity::CityIds,count:usize,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<Option<std::sync::Arc<RetainedParkedCredit>>,NetworkError>{self.prepare_retired_parked_in(ids,count,Some(cache))}
    fn prepare_retired_parked_in(&mut self,ids:&sop_core::city_identity::CityIds,count:usize,cache:Option<&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>>)->Result<Option<std::sync::Arc<RetainedParkedCredit>>,NetworkError>{
        if count==0{return Ok(None);}
        if self.cache_credit.as_ref().is_some_and(|credit|cache.is_none_or(|c|!c.owns_temporary_cpu(credit))){return Err(NetworkError::Invalid("retained parked foreign/unfunded Cache"));}
        let capacity=self.retired_parked.len().checked_add(count).ok_or(NetworkError::Limit("Source retained parked count"))?;
        let budget=ids.graph_budget();
        let payload_bytes=count.checked_mul(8192+64).and_then(|n|n.checked_add(std::mem::size_of::<RetainedParkedCredit>()+2*std::mem::size_of::<usize>())).ok_or(NetworkError::Limit("Source retained parked payload"))?;
        let payload_credit=if self.cache_credit.is_some(){Some(cache.ok_or(NetworkError::Invalid("paid parked retirement requires same Cache preflight"))?.reserve_temporary_cpu(payload_bytes).ok_or(NetworkError::Limit("Source retained parked Cache payload credit"))?)}else{None};
        let owned=std::sync::Arc::new(RetainedParkedCredit{_graph:budget.reserve_memory(payload_bytes)?,_cache:payload_credit});
        if capacity>self.retired_parked.capacity(){
            let bytes=capacity.checked_mul(std::mem::size_of::<RetainedParked>()).ok_or(NetworkError::Limit("Source retained parked bytes"))?;
            if self.actual_bytes().checked_add(bytes).is_none_or(|n|n>BYTES){return Err(NetworkError::Limit("Source retained parked family invoice"));}
            let mut cache_staging=if self.cache_credit.is_some(){Some(cache.ok_or(NetworkError::Invalid("paid parked row Cache absent"))?.reserve_temporary_cpu(bytes).ok_or(NetworkError::Limit("Source retained parked Cache row credit"))?)}else{None};
            let old_bytes=self.retired_parked.capacity()*std::mem::size_of::<RetainedParked>();
            let memory=budget.reserve_memory(bytes)?;
            let mut rows=Vec::new();rows.try_reserve_exact(capacity).map_err(|_|NetworkError::Limit("Source retained parked allocation"))?;
            rows.append(&mut self.retired_parked);let old=std::mem::replace(&mut self.retired_parked,rows);drop(old);
            self._parked_memory=Some(memory);
            if let Some(staging)=&mut cache_staging{let current=self.cache_credit.as_mut().unwrap();current.shrink_to(current.bytes()-old_bytes).map_err(|_|NetworkError::Invalid("Source parked Cache contraction"))?;staging.move_bytes_to(current,bytes).map_err(|_|NetworkError::Invalid("Source parked Cache transfer"))?;}
        }
        Ok(Some(owned))
    }
    pub fn retain_parked(&mut self,mut owner:sop_core::traffic::ParkedCar,memory:std::sync::Arc<RetainedParkedCredit>)->Result<(),NetworkError>{
        if self.retired_parked.len()==self.retired_parked.capacity()||self.retained_body(owner.id()).is_some(){return Err(NetworkError::Invalid("Source parked retention not prepaid"));}
        owner.car_mut().remove_source_loose();self.retired_parked.push(RetainedParked{owner,_memory:memory});Ok(())
    }
    pub fn begin(&mut self, epoch: u32, stamp: u64, phase: Phase) -> Result<bool, NetworkError> {
        if epoch == 0 || stamp == 0 {
            return Err(NetworkError::Invalid("Fire actual Source prefix"));
        }
        if self.stamp == Some((epoch, stamp, phase)) && self.complete {
            return Ok(false);
        }
        if self
            .entries
            .iter()
            .any(|e| e.body.state.damage != e.baseline)
        {
            return Err(NetworkError::Invalid("Fire unflushed Source damage"));
        }
        self.entries.clear();
        self.complete = false;
        self.stamp = Some((epoch, stamp, phase));
        Ok(true)
    }
    pub fn insert(
        &mut self,
        key: Key,
        car: &Car,
        support: &Support,
        driven: bool,
        reserved: bool,
    ) -> Result<(), NetworkError> {
        if self.stamp.is_none() {
            return Err(NetworkError::Invalid("Fire target without Source prefix"));
        }
        self.push(Self::entry(key, car, support, driven, reserved)?)
    }
    fn insert_reference(&mut self,key:Key,car:&Car,support:&Support,reserved:bool)->Result<(),NetworkError>{
        let mut entry=Self::entry(key,car,support,false,reserved)?;
        entry.source_live=false;self.push(entry)
    }
    pub(crate) fn checked_body(key:Key,car:&Car,support:&Support)->Result<native_fires::Body,NetworkError>{Ok(Self::entry(key,car,support,false,true)?.body)}
    pub(crate) fn preflight_retire_count(&self,count:usize)->Result<(),NetworkError>{if count>self.retired.capacity()-self.retired.len(){return Err(NetworkError::Limit("actual Source retained retirement cohort"));}Ok(())}
    pub(crate) fn preflight_retire_actual(&self,id:sop_core::city_identity::CityActorId)->Result<(),NetworkError>{if self.retired.iter().any(|v|v.id()==id)||self.retired.len()>=self.retired.capacity(){return Err(NetworkError::Limit("actual Source retirement destination"));}Ok(())}
    fn entry(
        key: Key,
        car: &Car,
        support: &Support,
        driven: bool,
        reserved: bool,
    ) -> Result<Entry, NetworkError> {
        let dimensions = car.dimensions();
        let height = support
            .height
            .filter(|h| h.is_finite())
            .ok_or(NetworkError::Invalid("Fire target actual support"))?;
        let level = support
            .level
            .ok_or(NetworkError::Invalid("Fire target actual level"))?;
        let body = native_fires::Body {
            key,
            point: [car.x, car.y],
            ground: height,
            heading: car.h,
            length: dimensions.length,
            width: dimensions.width,
            height: dimensions.height,
            state: fire::Body {
                damage: car.damage,
                burnt: car.burnt == Some(true),
                pedal_bike: matches!(car.kind(), VehicleKind::TwoWheel(TwoWheelKind::Bike)),
                driven,
            },
        };
        if !body
            .point
            .into_iter()
            .chain([
                body.ground,
                body.heading,
                body.length,
                body.width,
                body.height,
                car.damage,
            ])
            .all(f64::is_finite)
        {
            return Err(NetworkError::Invalid("Fire target finite Source fields"));
        }
        Ok(Entry {
            body,
            level,
            kind: car.logical_key(),
            canonical: sop_core::vehicle::canonical_profile_stamp(car),
            baseline: car.damage,
            reserved,
            source_live: true,
        })
    }
    fn push(&mut self, entry: Entry) -> Result<(), NetworkError> {
        if let Some(old) = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == entry.body.key)
        {
            if old.kind != entry.kind
                || old.canonical != entry.canonical
                || old.body.point != entry.body.point
                || old.body.ground != entry.body.ground
                || old.body.heading != entry.body.heading
                || old.baseline != entry.baseline
                || old.body.state.burnt != entry.body.state.burnt
            {
                return Err(NetworkError::Invalid("Fire duplicate Source target owner"));
            }
            old.reserved |= entry.reserved;
            old.source_live |= entry.source_live;
            return Ok(());
        }
        if self.entries.len() == self.entries.capacity() {
            return Err(NetworkError::Limit("Fire complete Source target union"));
        }
        self.entries.push(entry);
        Ok(())
    }
    /// Only actual non-Clone Registry/inert leases enter this path. They are
    /// disjoint from hosted/Traffic/Motion owners; preserve their append order
    /// without rechecking every prior DTO (public push still checks aliases).
    fn push_unique_parked(&mut self,entry:Entry)->Result<(),NetworkError>{
        if self.entries.len()==self.entries.capacity(){return Err(NetworkError::Limit("Fire complete Source parked union"));}
        self.entries.push(entry);Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual linear Source body owners remain separately borrowed"
    )]
    pub fn collect(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        host: &impl HostBodies,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        driven: impl Fn(CarKey) -> bool,
        reserved: impl Fn(CarKey) -> bool,
    ) -> Result<(), NetworkError> {
        self.collect_with_parked(epoch,stamp,phase,host,traffic,motion,driven,reserved,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same Source union borrows the actual logical parked owner")]
    pub fn collect_with_parked(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        host: &impl HostBodies,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        driven: impl Fn(CarKey) -> bool,
        reserved: impl Fn(CarKey) -> bool,
        parked:Option<&crate::native_parking_registry::Registry>,
    ) -> Result<(), NetworkError> {
        self.ensure_live_room(traffic.police_ids())?;
        if !self.begin(epoch, stamp, phase)? {
            return Ok(());
        }
        for key in host
            .keys()
            .into_iter()
            .flatten()
            .chain((0..host.external_count()).filter_map(|i| host.external_key(i)))
        {
            let b = host
                .body(key)
                .ok_or(NetworkError::Invalid("Fire actual hosted Source body"))?;
            self.insert(
                source_key(key),
                b.car,
                b.support,
                driven(key),
                reserved(key),
            )?;
        }
        for a in traffic.agents() {
            let v = a.vehicle();
            let key = CarKey::City(v.id());
            self.insert(source_key(key), &v.car, &v.support, false, reserved(key))?;
        }
        host.visit_source_storage(&mut |key,car,support|self.insert_reference(source_key(key),car,support,reserved(key)))?;
        for loose in motion.loose() {
            let v = loose.vehicle();
            let key = CarKey::City(v.id());
            self.insert(
                source_key(key),
                &v.car,
                &v.support,
                driven(key),
                reserved(key),
            )?;
        }
        if let Some(parked)=parked{parked.visit_source_members(traffic.police_ids(),u64::from(epoch),&mut|p,cache|{
            // Logical parked cars have one private owner. Reuse its validated
            // immutable fields, sampling mission reservation at this phase.
            let mut entry=if let Some(saved)=cache.get(){
                *saved
            }else{
                let fresh=Self::entry(Key::City(p.id()),p.car(),p.support(),false,false)?;
                *cache.get_or_init(||fresh)
            };
            entry.reserved=reserved(CarKey::City(p.id()));
            self.push_unique_parked(entry)
        })?;}
        for i in 0..self.retired_parked.len(){let p=&self.retired_parked[i].owner;let ids=traffic.police_ids().parked_pool().ok_or(NetworkError::Invalid("retained parked issuer absent"))?;if !p.has_city_owner(&ids)||!ids.is_live(p.id())||p.car().source_loose().is_member(){return Err(NetworkError::Invalid("retained parked true inert lease"));}let mut entry=Self::entry(Key::City(p.id()),p.car(),p.support(),false,reserved(CarKey::City(p.id())))?;entry.source_live=false;self.push_unique_parked(entry)?;}
        for i in 0..self.retired.len() {
            let v = &self.retired[i];
            let key = CarKey::City(v.id());
            let mut entry = Self::entry(source_key(key), &v.car, &v.support, self.retired_driven[i], reserved(key))?;
            entry.source_live=false;
            self.push(entry)?;
        }
        self.complete = true;
        Ok(())
    }
    pub fn retire_unreferenced(&mut self, key: Key, referenced: bool)->bool {
        if !referenced && let Key::City(id) = key
            && let Some(i)=self.retired.iter().position(|v|v.id()==id){
                self.retired.remove(i);
                self.retired_driven.remove(i);
            return true;
        }
        if !referenced&&let Key::City(id)=key&&let Some(i)=self.retired_parked.iter().position(|p|p.owner.id()==id){self.retired_parked.remove(i);return true;}
        false
    }
    pub fn prune_retired(&mut self,fires:&mut native_fires::State,referenced:impl FnMut(Key)->bool)->Result<(),NetworkError>{self.prune_source_retired(Some(fires),referenced)}
    pub fn prune_source_retired(&mut self,mut fires:Option<&mut native_fires::State>,mut referenced:impl FnMut(Key)->bool)->Result<(),NetworkError>{
        for i in (0..self.retired.len()).rev(){
            let key=Key::City(self.retired[i].id());
            if !fires.as_ref().is_some_and(|f|f.contains(key))&&!referenced(key){
                if let Some(fires)=fires.as_deref_mut(){fires.forget_retired(key)?;}
                self.retired.remove(i);
                self.retired_driven.remove(i);
            }
        }
        for i in (0..self.retired_parked.len()).rev(){let key=Key::City(self.retired_parked[i].owner.id());if !fires.as_ref().is_some_and(|f|f.contains(key))&&!referenced(key){if let Some(f)=fires.as_deref_mut(){f.forget_retired(key)?;}self.retired_parked.remove(i);}}
        Ok(())
    }
    pub fn retired(&self) -> &[CityVehicle] {
        &self.retired
    }
    pub fn retired_mut(&mut self) -> &mut [CityVehicle] {
        &mut self.retired
    }
    // Source leaveCar changes mode to loose immediately. A later entry in
    // this same ordered update can still inspect the released car.
    pub fn player_left(&mut self, key: CarKey) -> Result<(),NetworkError> {
        let entry=self.entries.iter_mut().find(|e| e.body.key==source_key(key))
            .ok_or(NetworkError::Invalid("released fire vehicle absent"))?;
        entry.body.state.driven=false;
        Ok(())
    }
    pub fn driven(&self,key:Key)->bool{self.entries.iter().find(|e|e.body.key==key).is_some_and(|e|e.body.state.driven)}
    /// Actual owner's synchronous retirement, before a City refill may reuse
    /// its slot. Only strong Source references keep this SAME leased object.
    pub fn retire_actual(&mut self,vehicle:CityVehicle,fires:&mut native_fires::State,referenced:bool,driven:bool)->Result<(),NetworkError>{
        let key=Key::City(vehicle.id());
        if fires.contains(key)||referenced{
            native_fire::Targets::retain_retired(self,vehicle,true,driven)
        }else{
            fires.forget_retired(key)?;
            drop(vehicle);
            Ok(())
        }
    }
    /// Same inert leased object, including a real mission reference with Fire
    /// disabled. Capacity was paid before this actual Source removal.
    pub fn retire_source(&mut self,vehicle:CityVehicle,fires:Option<&mut native_fires::State>,referenced:bool,driven:bool)->Result<(),NetworkError>{
        if self.issuer.as_ref().is_some_and(|ids|!vehicle.has_road_peer_owner(ids)){return Err(NetworkError::Invalid("Source semantic retirement foreign vehicle lease"));}
        let key=Key::City(vehicle.id());
        if referenced||fires.as_ref().is_some_and(|f|f.contains(key)){
            native_fire::Targets::retain_retired(self,vehicle,true,driven)
        }else{
            if let Some(fires)=fires{fires.forget_retired(key)?;}
            drop(vehicle);Ok(())
        }
    }
    pub(crate) fn invalidate_arrival(&mut self) {
        debug_assert!(self.pending_damage().next().is_none());
        self.stamp = None;
        self.complete = false;
        self.entries.clear();
        self.near.clear();
    }
    pub fn pending_damage(&self) -> impl Iterator<Item = (Key, f64)> + '_ {
        self.entries
            .iter()
            .filter(|e| e.baseline != e.body.state.damage)
            .map(|e| (e.body.key, e.body.state.damage))
    }
    pub fn flush_one(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        key: Key,
        car: &mut Car,
    ) -> Result<(), NetworkError> {
        if self.stamp != Some((epoch, stamp, phase)) {
            return Err(NetworkError::Invalid("Fire stale Source damage flush"));
        }
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == key)
            .ok_or(NetworkError::Invalid("Fire damage target full ID"))?;
        Self::apply(entry, car)
    }
    fn apply(entry: &mut Entry, car: &mut Car) -> Result<(), NetworkError> {
        Self::validate(entry, car)?;
        car.damage = entry.body.state.damage;
        entry.baseline = car.damage;
        Ok(())
    }
    fn validate(entry: &Entry, car: &Car) -> Result<(), NetworkError> {
        let d = car.dimensions();
        let b = entry.body;
        if car.logical_key() != entry.kind
            || sop_core::vehicle::canonical_profile_stamp(car) != entry.canonical
            || [d.length, d.width, d.height] != [b.length, b.width, b.height]
            || car.damage != entry.baseline
            || (car.burnt == Some(true)) != b.state.burnt
            || [car.x, car.y] != b.point
            || car.h != b.heading
        {
            return Err(NetworkError::Invalid(
                "Fire changed Source damage baseline/profile",
            ));
        }
        Ok(())
    }
    pub fn flush(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        host: &mut impl HostBodies,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
    ) -> Result<(), NetworkError> {
        self.flush_with_parked(epoch,stamp,phase,host,traffic,motion,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same Source union borrows the actual logical parked owner")]
    pub fn flush_with_parked(
        &mut self,
        epoch: u32,
        stamp: u64,
        phase: Phase,
        host: &mut impl HostBodies,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        mut parked:Option<&mut crate::native_parking_registry::Registry>,
    ) -> Result<(), NetworkError> {
        if self.stamp != Some((epoch, stamp, phase)) {
            return Err(NetworkError::Invalid("Fire stale Source damage flush"));
        }
        // Validate ALL actual baselines before writing the first callback
        // result; the complete Source prefix remains linear while held.
        for entry in self
            .entries
            .iter()
            .filter(|e| e.baseline != e.body.state.damage)
        {
            let key = car_key(entry.body.key);
            let car = host
                .body(key)
                .map(|b| b.car)
                .or_else(||host.source_storage(key).map(|b|b.0))
                .or_else(|| match key {
                    CarKey::City(id) => traffic
                        .vehicle(id)
                        .or_else(|| motion.vehicle(id))
                        .or_else(|| self.retired.iter().find(|v| v.id() == id))
                        .map(|v| &v.car),
                    _ => None,
                })
                .or_else(||match key{CarKey::City(id)=>parked.as_deref().and_then(|p|p.mission_body(id)).map(|b|b.car).or_else(||self.retired_parked.iter().find(|p|p.owner.id()==id).map(|p|p.owner.car())),_=>None})
                .ok_or(NetworkError::Invalid("Fire Source flush body disappeared"))?;
            Self::validate(entry, car)?;
        }
        for i in 0..self.entries.len() {
            if self.entries[i].baseline == self.entries[i].body.state.damage {
                continue;
            }
            let key = car_key(self.entries[i].body.key);
            if host.body(key).is_some()||host.source_storage(key).is_some() {
                Self::apply(
                    &mut self.entries[i],
                    if host.body(key).is_some(){host.car_mut(key)}else{host.source_storage_car_mut(key)}
                        .ok_or(NetworkError::Invalid("Fire hosted damage body"))?,
                )?;
            } else if let CarKey::City(id) = key {
                let car = if traffic.vehicle(id).is_some() {
                    traffic.vehicle_mut(id).map(|v|&mut v.car)
                } else if motion.vehicle(id).is_some() {
                    motion.vehicle_mut(id).map(|v|&mut v.car)
                } else if let Some(v)=self.retired.iter_mut().find(|v|v.id()==id){Some(&mut v.car)
                }else if let Some(p)=self.retired_parked.iter_mut().find(|p|p.owner.id()==id){Some(p.owner.car_mut())
                }else{parked.as_deref_mut().and_then(|p|p.mission_car_mut(id))}
                .ok_or(NetworkError::Invalid("Fire actual damage body"))?;
                Self::apply(&mut self.entries[i], car)?;
            } else {
                return Err(NetworkError::Invalid("Fire Original Source storage absent"));
            }
        }
        Ok(())
    }
    pub fn near(
        &mut self,
        traffic: &NativeTraffic,
        point: [f64; 2],
        radius: f64,
    ) -> Result<(), NetworkError> {
        self.near.clear();
        traffic.frozen_cars_near(point, radius, &mut |k| {
            let key = match k {
                crate::native_traffic::BodyKey::Foreground => Key::Original,
                crate::native_traffic::BodyKey::City(id) => Key::City(id),
            };
            if self.entries.iter().any(|e| e.body.key == key) {
                if self.near.len() == self.near.capacity() {
                    return Err(NetworkError::Limit("Fire actual frozen candidate union"));
                }
                self.near.push(key);
            }
            Ok(())
        })
    }
    pub fn near_key(&self, i: usize) -> Option<Key> {
        self.near.get(i).copied()
    }
    pub fn car<'a>(
        &'a self,
        key: Key,
        host: &'a impl HostBodies,
        traffic: &'a NativeTraffic,
        motion: &'a NativeMotion,
    ) -> Option<&'a Car> {
        self.car_with_parked(key,host,traffic,motion,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same Source union borrows the actual logical parked owner")]
    pub fn car_with_parked<'a>(
        &'a self,
        key: Key,
        host: &'a impl HostBodies,
        traffic: &'a NativeTraffic,
        motion: &'a NativeMotion,
        parked:Option<&'a crate::native_parking_registry::Registry>,
    ) -> Option<&'a Car> {
        let k = car_key(key);
        host.body(k).map(|b| b.car).or_else(||host.source_storage(k).map(|b|b.0)).or_else(|| {
            if let CarKey::City(id) = k {
                traffic
                    .vehicle(id)
                    .or_else(|| motion.vehicle(id))
                    .or_else(|| self.retired.iter().find(|v| v.id() == id))
                    .map(|v| &v.car)
            } else {
                None
            }
        }).or_else(||match k{CarKey::City(id)=>parked.and_then(|p|p.mission_body(id)).map(|b|b.car).or_else(||self.retired_parked.iter().find(|p|p.owner.id()==id).map(|p|p.owner.car())),_=>None})
    }
    pub fn source_live_at(&self,i:usize)->bool{self.entries.get(i).is_some_and(|e|e.source_live)}
    pub fn body_at(&self, i: usize) -> Option<native_fires::Body> {
        self.entries.get(i).map(|e| e.body)
    }
    pub fn body(&self, key: Key) -> Option<native_fires::Body> {
        self.entries
            .iter()
            .find(|e| e.body.key == key)
            .map(|e| e.body)
    }
    pub fn bodies(&self) -> impl Iterator<Item = native_fires::Body> + '_ {
        self.entries.iter().filter(|e|e.source_live).map(|e| e.body)
    }
    pub fn level(&self, key: Key) -> Option<i32> {
        self.entries
            .iter()
            .find(|e| e.body.key == key)
            .map(|e| e.level)
    }
    /// Refresh only after a synchronous Source callback on this same actual
    /// object. The initial collection/flush still validates every baseline.
    pub fn refresh(&mut self, key: Key, car: &Car) -> Result<(), NetworkError> {
        let e = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == key)
            .ok_or(NetworkError::Invalid("Fire callback target full ID"))?;
        if car.logical_key() != e.kind
            || sop_core::vehicle::canonical_profile_stamp(car) != e.canonical
            || [car.x, car.y] != e.body.point
            || car.h != e.body.heading
        {
            return Err(NetworkError::Invalid(
                "Fire callback changed actual body profile/pose",
            ));
        }
        e.body.state.damage = car.damage;
        e.body.state.burnt = car.burnt == Some(true);
        e.baseline = car.damage;
        Ok(())
    }
    pub fn mutate<R>(
        &mut self,
        key: Key,
        host: &mut impl HostBodies,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        callback: impl FnOnce(&mut Car) -> Result<R, NetworkError>,
    ) -> Result<R, NetworkError> {
        self.mutate_with_parked(key,host,traffic,motion,callback,None)
    }
    #[allow(clippy::too_many_arguments,reason="Same Source union borrows the actual logical parked owner")]
    pub fn mutate_with_parked<R>(
        &mut self,
        key: Key,
        host: &mut impl HostBodies,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        callback: impl FnOnce(&mut Car) -> Result<R, NetworkError>,
        parked:Option<&mut crate::native_parking_registry::Registry>,
    ) -> Result<R, NetworkError> {
        let k = car_key(key);
        let car = if host.body(k).is_some() {
            host.car_mut(k)
        }else if host.source_storage(k).is_some(){
            host.source_storage_car_mut(k)
        } else if let CarKey::City(id) = k {
            if traffic.vehicle(id).is_some() {traffic.vehicle_mut(id).map(|v|&mut v.car)
            } else if motion.vehicle(id).is_some() {motion.vehicle_mut(id).map(|v|&mut v.car)
            }else if let Some(v)=self.retired.iter_mut().find(|v|v.id()==id){Some(&mut v.car)
            }else if let Some(p)=self.retired_parked.iter_mut().find(|p|p.owner.id()==id){Some(p.owner.car_mut())
            }else{parked.and_then(|p|p.mission_car_mut(id))}
        } else {
            None
        }
        .ok_or(NetworkError::Invalid(
            "Fire callback actual Source owner absent",
        ))?;
        let result = callback(car)?;
        // Split fields: a retained car and its DTO never represent two movers.
        let e = self
            .entries
            .iter_mut()
            .find(|e| e.body.key == key)
            .ok_or(NetworkError::Invalid("Fire callback target absent"))?;
        if car.logical_key() != e.kind
            || sop_core::vehicle::canonical_profile_stamp(car) != e.canonical
            || [car.x, car.y] != e.body.point
            || car.h != e.body.heading
        {
            return Err(NetworkError::Invalid("Fire callback changed profile/pose"));
        }
        e.body.state.damage = car.damage;
        e.body.state.burnt = car.burnt == Some(true);
        e.baseline = car.damage;
        Ok(result)
    }
    pub fn actual_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.near.capacity() * std::mem::size_of::<Key>()
            + self.entries.capacity() * std::mem::size_of::<Entry>()
            + self.retired.capacity() * std::mem::size_of::<CityVehicle>()
            + self.retired_driven.capacity()*std::mem::size_of::<bool>()
            + self.retired_parked.capacity()*std::mem::size_of::<RetainedParked>()
    }
    pub fn is_reserved(&self, key: Key) -> bool {
        self.entries.iter().any(|e| e.body.key == key && e.reserved)
    }
}
pub(crate) fn source_key(key: CarKey) -> Key {
    match key {
        CarKey::Foreground => Key::Original,
        CarKey::City(id) => Key::City(id),
    }
}
pub(crate) fn car_key(key: Key) -> CarKey {
    match key {
        Key::Original => CarKey::Foreground,
        Key::City(id) => CarKey::City(id),
    }
}
impl native_fire::Targets for Sources {
    fn target(&self, key: Key) -> Result<Option<(Target, fire::Body)>, NetworkError> {
        Ok(self.entries.iter().find(|e| e.body.key == key).map(|e| {
            let b = e.body;
            (
                Target {
                    key,
                    point: b.point,
                    ground: b.ground,
                    level: e.level,
                    length: b.length,
                    height: b.height,
                    on_fire: false,
                    smouldering: false,
                },
                b.state,
            )
        }))
    }
    fn reserved(&self, key: Key) -> bool {
        self.is_reserved(key)
    }
    fn douse(
        &mut self,
        fires: &mut native_fires::State,
        key: Key,
        amount: f64,
    ) -> Result<(), NetworkError> {
        let e =
            self.entries
                .iter_mut()
                .find(|e| e.body.key == key)
                .ok_or(NetworkError::Invalid(
                    "Fire hose target actual Source owner",
                ))?;
        if let Some(damage) = fires.douse(key, e.body.state, amount)? {
            if !damage.is_finite() {
                return Err(NetworkError::Invalid("Fire nonfinite Source douse damage"));
            }
            e.body.state.damage = damage;
        }
        Ok(())
    }
    fn retain_retired(
        &mut self,
        vehicle: CityVehicle,
        referenced: bool,
        driven: bool,
    ) -> Result<(), NetworkError> {
        if referenced {
            if self.retired.len() == self.retired.capacity()
                || self.retired.iter().any(|v| v.id() == vehicle.id())
            {
                return Err(NetworkError::Limit(
                    "Fire real retained Source object union",
                ));
            }
            let mut vehicle=vehicle;vehicle.car.remove_source_loose();
            self.retired.push(vehicle);
            self.retired_driven.push(driven);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds, vehicle::{self,FourWheelClass}};
    #[test]
    fn candidate_credit_refusal_blocks_writer_then_retries_with_independent_owner(){
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),1024).unwrap();
        let cache=sop_world::streaming::Cache::new(sop_world::streaming::Budget{cpu_bytes:8*1024*1024,..Default::default()}).unwrap();
        let old=Sources::new_with_cache(&graph,&ids,&cache).unwrap().unwrap();
        let old_bytes=cache.counts().cpu_bytes;let old_graph=graph.budget().usage().bytes;
        let mut candidate=Candidate::default();assert!(!candidate.ready());assert!(candidate.take().is_err());
        let blocker=cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
        assert!(!candidate.prepay(true,&graph,&ids,&cache).unwrap());
        assert!(!candidate.ready(),"the actual Main writer gate remains closed");
        assert!(candidate.take().is_err(),"unfunded candidate cannot publish");
        assert_eq!(candidate.wait(),Some(CreditWait{pool:CreditPool::Cache,needed_bytes:std::mem::size_of::<Candidate>(),available_bytes:0}));
        assert_eq!(graph.budget().usage().bytes,old_graph);drop(blocker);
        assert!(candidate.prepay(true,&graph,&ids,&cache).unwrap());
        candidate.validate(&graph,Some(&ids),&cache).unwrap();
        assert_eq!(cache.counts().cpu_bytes,old_bytes+candidate.bank.as_ref().unwrap().actual_bytes()+std::mem::size_of::<Candidate>());
        let prepaid=std::ptr::from_ref(&**candidate.bank.as_ref().unwrap());let usage=(cache.counts().cpu_bytes,graph.budget().usage().bytes);
        assert!(candidate.prepay(true,&graph,&ids,&cache).unwrap());assert_eq!(usage,(cache.counts().cpu_bytes,graph.budget().usage().bytes));
        let published=candidate.take().unwrap().unwrap();assert_eq!(prepaid,std::ptr::from_ref(&*published));
        assert!(!candidate.ready());assert!(candidate.take().is_err());drop((published,candidate));
        assert_eq!(cache.counts().cpu_bytes,old_bytes,"candidate cancellation/retirement refunds only its independent bank");
        assert_eq!(graph.budget().usage().bytes,old_graph);drop(old);assert_eq!(cache.counts().cpu_bytes,0);
    }
    #[test]
    fn candidate_graph_wait_and_invalid_ownership_are_distinct(){
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),1024).unwrap();
        let cache=sop_world::streaming::Cache::new(Default::default()).unwrap();
        let needed=std::mem::size_of::<Candidate>();let available=needed-1;
        let blocker=graph.budget().reserve_memory(graph.budget().limits().bytes-graph.budget().usage().bytes-available).unwrap();
        let mut candidate=Candidate::default();assert!(!candidate.prepay(true,&graph,&ids,&cache).unwrap());
        assert_eq!(candidate.wait(),Some(CreditWait{pool:CreditPool::Graph,needed_bytes:needed,available_bytes:available}));
        assert_eq!(cache.counts().cpu_bytes,0,"failed graph funding drops its tentative Cache loan");drop(blocker);
        assert!(candidate.prepay_header(&graph,&cache).unwrap());
        let bank_bytes=Sources::capacity_bytes(1024);
        let blocker=graph.budget().reserve_memory(graph.budget().limits().bytes-graph.budget().usage().bytes-bank_bytes+1).unwrap();
        assert!(!candidate.prepay(true,&graph,&ids,&cache).unwrap());
        assert_eq!(candidate.wait(),Some(CreditWait{pool:CreditPool::Graph,needed_bytes:bank_bytes,available_bytes:bank_bytes-1}));
        assert_eq!(cache.counts().cpu_bytes,std::mem::size_of::<Candidate>(),"bank refusal keeps only the exact header loan");drop(blocker);
        assert!(candidate.prepay(true,&graph,&ids,&cache).unwrap());
        let foreign=CityIds::new(graph.budget(),1024).unwrap();
        assert!(candidate.validate(&graph,Some(&foreign),&cache).is_err());
        assert!(candidate.prepay(true,&graph,&foreign,&cache).is_err());assert!(!candidate.ready());assert_eq!(candidate.wait(),None);
        assert!(candidate.take().is_err());drop(candidate);assert_eq!(cache.counts().cpu_bytes,0);
        let mut absent=Candidate::default();assert!(absent.not_requested().unwrap());assert!(absent.take().unwrap().is_none());
    }
    #[test]
    fn candidate_retains_primary_through_dto_wait_and_rejects_stale_capacity(){
        let graph=DriveGraph::default();let ids=CityIds::new_with_parked_pool(graph.budget(),1024,2416,3000).unwrap();
        let cache=sop_world::streaming::Cache::new(sop_world::streaming::Budget{cpu_bytes:Sources::capacity_bytes(1024)+std::mem::size_of::<Candidate>(),..Default::default()}).unwrap();
        let mut candidate=Candidate::default();assert!(!candidate.prepay(true,&graph,&ids,&cache).unwrap());
        let bank=candidate.bank.as_ref().unwrap();assert_eq!(cache.counts().cpu_bytes,bank.actual_bytes()+std::mem::size_of::<Candidate>());
        let wait=candidate.wait().unwrap();assert_eq!(wait.pool,CreditPool::Cache);assert_eq!(wait.available_bytes,0);
        assert_eq!(wait.needed_bytes,(1024+3000+1)*(std::mem::size_of::<Entry>()+std::mem::size_of::<Key>()));
        let foreign=CityIds::new_with_parked_pool(graph.budget(),1024,2416,3000).unwrap();
        assert!(candidate.prepay(true,&graph,&foreign,&cache).is_err(),"a partially funded bank already owns its exact issuer");
        assert!(!candidate.ready());assert!(candidate.take().is_err());drop(candidate);assert_eq!(cache.counts().cpu_bytes,0);
        let cache=sop_world::streaming::Cache::new(Default::default()).unwrap();
        let mut candidate=Candidate::default();assert!(candidate.prepay(true,&graph,&ids,&cache).unwrap());
        let held=ids.parked_pool().unwrap().reserve_capacity(3000).unwrap();ids.ensure_parked_available(1).unwrap();
        assert!(candidate.validate(&graph,Some(&ids),&cache).is_err(),"commit never allocates for a changed namespace");
        assert!(candidate.prepay(true,&graph,&ids,&cache).unwrap());candidate.validate(&graph,Some(&ids),&cache).unwrap();drop((held,candidate));
        assert_eq!(cache.counts().cpu_bytes,0);
        eprintln!("Candidate header={}B CreditWait={}B; Sources={}B invoice is sizeof-derived",std::mem::size_of::<Candidate>(),std::mem::size_of::<CreditWait>(),std::mem::size_of::<Sources>());
    }
    #[test]
    #[cfg(feature="rapier-physics")]
    fn armed_blast_catchment_includes_immediate_fuse_neighbors_and_keeps_real_height(){
        let profile=vehicle::profile(FourWheelClass::Sedan,None).unwrap();
        let mut origin=Car::from_profile(profile.clone(),0.,0.,0.).unwrap();origin.damage=95.;
        let mut car=Car::from_profile(profile,8.,0.,0.).unwrap();
        let mut floor=Support::default();floor.height=Some(3.);
        assert!(armed_blast_relevant(&origin,&floor,true,&car,Some(3.)));
        assert!(!armed_blast_relevant(&origin,&floor,true,&car,Some(30.)));
        car.x=100.;assert!(!armed_blast_relevant(&origin,&floor,true,&car,Some(3.)));
        car.x=8.;origin.burnt=Some(true);assert!(!armed_blast_relevant(&origin,&floor,true,&car,Some(3.)));
        origin.burnt=None;origin.damage=fire::BURNING-1.;assert!(!armed_blast_relevant(&origin,&floor,true,&car,Some(3.)));
    }
    #[test]
    fn exit_changes_only_the_released_cars_mode_in_the_live_picture() {
        let graph=DriveGraph::default();
        let ids=CityIds::new(graph.budget(),2).unwrap();
        let lease=ids.allocate().unwrap();
        let mut sources=Sources::new(&graph,2).unwrap();
        let mut car=Car::from_profile(vehicle::profile(FourWheelClass::Ambulance,None).unwrap(),10.,10.,0.).unwrap();
        car.damage=95.;
        let mut support=Support::default();
        support.height=Some(0.);
        support.level=Some(0);
        let city=Key::City(lease.id());
        assert!(sources.begin(1,1,Phase::Fires).unwrap());
        sources.insert(city,&car,&support,true,false).unwrap();
        sources.insert(Key::Original,&car,&support,true,false).unwrap();
        sources.player_left(CarKey::City(lease.id())).unwrap();
        assert!(!sources.driven(city) && sources.driven(Key::Original));
        let b=sources.body(city).unwrap();
        assert_eq!((b.point,b.state.damage),([10.,10.],95.));
        assert!(ids.is_live(lease.id()));
    }
    #[test]
    fn ambulance_contact_damage_uses_the_service_mode_at_ignition() {
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let key = Key::City(lease.id());
        let profile = vehicle::profile(FourWheelClass::Ambulance, None).unwrap();
        let mut car = Car::from_profile(profile, 10., 10., 0.).unwrap();
        let mut support = Support::default();
        support.height = Some(0.);
        support.level = Some(0);
        // main.ts runs ambulance policy before contacts, Fires.update after.
        // Contact damage can cross both thresholds before the next policy tick.
        car.damage = fire::BURNING;
        for (wrecked, end, spreads) in [(false, 301, 2), (true, 3601, 29)] {
            let mut blaze = fire::Blaze::default();
            let mut draws = 0;
            let mut count = 0;
            for tick in 1..=end {
                let driven = car.service_driven(wrecked || tick > 1);
                let body = Sources::entry(key, &car, &support, driven, false).unwrap().body;
                let step = blaze.advance(body.state, 1./60., 10., false, false,
                    &mut || { draws += 1; 0.5 }).unwrap();
                assert_eq!(step.ignite, tick == 1);
                assert_eq!(step.explode, tick == end);
                if step.spread {
                    count += 1;
                    if count <= 2 { assert_eq!(tick, count * 120 + 1); }
                }
            }
            assert_eq!(count, spreads);
            assert_eq!(draws, 2);
        }
    }

    #[test]
    fn logical_parked_reference_keeps_same_lease_data_and_last_reference_credit() {
        let graph=DriveGraph::default();
        let ids=CityIds::new_with_parked_pool(graph.budget(),1,1,1).unwrap();
        let pool=ids.parked_pool().unwrap();let mut room=pool.reserve_capacity(1).unwrap();
        let mut car=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,None).unwrap(),30.,0.,0.).unwrap();
        car.damage=95.;let mut support=Support::default();support.level=Some(0);support.height=Some(0.);
        let mut parked=sop_core::traffic::ParkedCar::from_prepared(&pool,&mut room,car,support,"#ffffff").unwrap();
        parked.publish_source_loose().unwrap();let id=parked.id();
        let primary=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,Car::from_profile(vehicle::profile(FourWheelClass::Sedan,None).unwrap(),1.,0.,0.).unwrap(),Support::default(),"#ffffff").unwrap();
        assert_ne!(primary.id(),id);assert!(!primary.has_city_owner(&pool));assert!(!parked.has_city_owner(&ids));
        let baseline=graph.budget().usage().bytes;
        let mut sources=Sources::new(&graph,1).unwrap();sources.ensure_live_room(&ids).unwrap();
        let memory=sources.prepare_retired_parked(&ids,1).unwrap().unwrap();
        sources.retain_parked(parked,memory).unwrap();
        assert!(ids.is_live(id));assert_eq!(sources.retained_body(id).unwrap().0.damage,95.);
        assert!(!sources.retained_body(id).unwrap().0.source_loose().is_member());
        sources.retained_car_mut(id).unwrap().damage=12.;
        assert_eq!(sources.retained_body(id).unwrap().0.damage,12.,"lookup reads the same retained object");
        assert!(!sources.retire_unreferenced(Key::City(id),true));
        sources.prune_source_retired(None,|key|key==Key::City(id)).unwrap();assert!(ids.is_live(id));
        sources.prune_source_retired(None,|_|false).unwrap();assert!(!ids.is_live(id));
        drop(sources);assert_eq!(graph.budget().usage().bytes,baseline);
    }
    #[test]
    fn actual_retirement_keeps_one_lease_only_for_real_source_references() {
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),1).unwrap();
        let mut sources=Sources::new(&graph,1).unwrap();let mut fires=native_fires::State::new(&graph,1).unwrap();
        let mut previous=None;
        for generation in 1..=8 {
            let car=Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),1.,2.,0.).unwrap();
            let vehicle=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,Support::default(),"#123456").unwrap();
            let id=vehicle.id();assert_eq!(id.generation(),generation);if let Some(old)=previous {assert_ne!(id,old);}
            fires.blame(Key::City(id)).unwrap();
            sources.retire_actual(vehicle,&mut fires,generation%2==0,false).unwrap();
            if generation%2==0 {
                assert!(ids.is_live(id));assert_eq!(sources.retired().len(),1);assert_eq!(sources.retired()[0].id(),id);
                sources.prune_retired(&mut fires,|_|true).unwrap();assert!(ids.is_live(id));
                sources.prune_retired(&mut fires,|_|false).unwrap();
            }
            assert!(!ids.is_live(id));assert!(sources.retired().is_empty());previous=Some(id);
        }
        assert!(sources.actual_bytes()<=Sources::capacity_bytes(1));
    }
    #[test]
    fn complete_primary_reference_store_and_candidate_are_prepaid() {
        let graph=DriveGraph::default();let quoted=Sources::capacity_bytes(1024);
        assert!(quoted<=BYTES);
        let mut current=Sources::new(&graph,1024).unwrap();
        let mut candidate=Sources::new(&graph,1024).unwrap();
        assert!(current.actual_bytes()<=quoted&&candidate.actual_bytes()<=quoted);
        let ids=CityIds::new_with_parked_pool(graph.budget(),1024,2416,1317).unwrap();
        current.ensure_live_room(&ids).unwrap();candidate.ensure_live_room(&ids).unwrap();
        assert_eq!(current.entries.capacity(),2342);assert!(current.actual_bytes()<=BYTES&&candidate.actual_bytes()<=BYTES);
        eprintln!("Source accepted1317 full live union={}B current+candidate={}B",current.actual_bytes(),current.actual_bytes()+candidate.actual_bytes());
        eprintln!("Source retained-reference Entry={}B align={} live_offset={} full={}B current+candidate={}B",std::mem::size_of::<Entry>(),std::mem::align_of::<Entry>(),std::mem::offset_of!(Entry,source_live),quoted,2*quoted);
        drop((current,candidate));
        let cache=sop_world::streaming::Cache::new(sop_world::streaming::Budget{cpu_bytes:8*1024*1024,..Default::default()}).unwrap();
        let ids=CityIds::new_with_parked_pool(graph.budget(),1024,2416,3000).unwrap();
        let parked=ids.parked_pool().unwrap();let held=parked.reserve_capacity(3000).unwrap();
        let mut current=Sources::new_with_cache(&graph,&ids,&cache).unwrap().unwrap();
        let mut candidate=Sources::new_with_cache(&graph,&ids,&cache).unwrap().unwrap();
        let prior=(current.actual_bytes(),candidate.actual_bytes(),cache.counts().cpu_bytes,ids.namespace_capacity());
        let blocker=cache.reserve_temporary_cpu(cache.cpu_limit()-cache.counts().cpu_bytes).unwrap();
        assert!(!current.prepare_cache_room_for_parked(&graph,&ids,&cache,93).unwrap());
        assert_eq!((current.actual_bytes(),candidate.actual_bytes(),ids.namespace_capacity()),(prior.0,prior.1,prior.3));drop(blocker);
        assert_eq!(cache.counts().cpu_bytes,prior.2);
        assert!(candidate.prepare_cache_room_for_parked(&graph,&ids,&cache,93).unwrap());
        assert_eq!(ids.namespace_capacity(),prior.3,"candidate allocation never mutates the namespace");
        drop(candidate);assert_eq!(cache.counts().cpu_bytes,current.cache_bytes().unwrap(),"cancel drops actual candidate vectors before its credit");
        let foreign=CityIds::new(graph.budget(),1024).unwrap();
        let paid=cache.counts().cpu_bytes;assert!(current.prepare_cache_room_for_parked(&graph,&foreign,&cache,93).is_err());assert_eq!(cache.counts().cpu_bytes,paid);
        assert!(current.prepare_cache_room_for_parked(&graph,&ids,&cache,93).unwrap());
        let future=ids.source_loose_scope_for_parked(93).unwrap().limit();assert_eq!(current.entries.capacity(),future);
        ids.ensure_parked_available(93).unwrap();current.ensure_live_room(&ids).unwrap();
        assert_eq!(current.cache_bytes(),Some(current.actual_bytes()));assert!(current.actual_bytes()<=BYTES);
        drop((held,current));assert_eq!(cache.counts().cpu_bytes,0,"last real owner refunds its own retained DTO bank");
    }
    #[test]
    fn retained_source_data_is_lookup_only_until_genuine_live_membership() {
        let graph=DriveGraph::default();let ids=CityIds::new(graph.budget(),1).unwrap();
        let mut sources=Sources::new(&graph,1).unwrap();sources.begin(1,1,Phase::Fires).unwrap();
        let mut support=Support::default();support.height=Some(0.);support.level=Some(0);
        let car=Car::new(1.,2.,0.);
        sources.insert_reference(Key::Original,&car,&support,true).unwrap();
        assert!(sources.body(Key::Original).is_some());assert_eq!(sources.bodies().count(),0);
        assert!(!sources.source_live_at(0));assert!(sources.body_at(0).is_some());
        let car=Car::from_profile(vehicle::profile(FourWheelClass::Van,None).unwrap(),5.,2.,0.).unwrap();
        let v=CityVehicle::from_restored_four_wheel(graph.budget(),&ids,car,support,"#123456").unwrap();
        sources.insert(Key::City(v.id()),&v.car,&v.support,false,false).unwrap();
        assert_eq!(sources.bodies().count(),1);assert!(sources.source_live_at(1));
        assert!(sources.body(Key::Original).is_some());
        assert!(sources.actual_bytes()<=Sources::capacity_bytes(1));
    }

}
