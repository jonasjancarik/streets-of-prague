//! Immutable, census-paid Source parked DTOs. No Car clone, lease or mover.
use super::{BodyKey,Circle,Snapshot};
use sop_core::{city_identity::{CityActorId,CityIds},driving::Car,network::NetworkError,person_contact::Capsule,support::Support,traffic::{CarKey,CarMode,ExternalCar}};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu}};
use std::{mem::size_of,sync::{Arc,Weak,atomic::{AtomicU64,Ordering}}};
#[path="native_parking_retirement.rs"]
mod retirement;
struct Row{id:CityActorId,source_row:usize,capsule:Capsule,car:ExternalCar}
pub(crate) struct Builder{rows:Vec<Row>,lookup:Vec<(u64,usize)>,retired:Vec<AtomicU64>,snapshot:Snapshot,count:usize,_memory:TemporaryCpu}
pub(crate) struct Bank{epoch:u32,map:Weak<MapIndex>,ids:CityIds,rows:Vec<Row>,lookup:Vec<(u64,usize)>,retired:Vec<AtomicU64>,snapshot:Snapshot,revision:AtomicU64,_memory:TemporaryCpu}
#[derive(Clone)]
pub(crate) struct Frame{bank:Arc<Bank>,revision:u64}
impl Builder{
    pub fn circle_count(car:&Car)->Result<usize,NetworkError>{let d=car.dimensions();Snapshot::car_circle_count(d.length,d.width)}
    pub fn reserve<T>(cache:&Cache<T>,count:usize,circles:usize)->Result<Self,NetworkError>{
        let bytes=size_of::<Self>()+size_of::<Bank>()+2*size_of::<usize>()+count*(size_of::<Row>()+size_of::<(u64,usize)>()+size_of::<AtomicU64>())+circles*size_of::<Circle>();
        let memory=cache.reserve_temporary_cpu(bytes).ok_or(NetworkError::Limit("parked query DTO credit"))?;
        fn vector<T>(n:usize)->Result<Vec<T>,NetworkError>{let mut v=Vec::new();v.try_reserve_exact(n).map_err(|_|NetworkError::Limit("parked query DTO reserve"))?;Ok(v)}
        Ok(Self{rows:vector(count)?,lookup:vector(count)?,retired:vector(count)?,snapshot:Snapshot{circles:vector(circles)?,cap:circles,query_cap:4096},count,_memory:memory})
    }
    pub fn push(&mut self,id:CityActorId,car:&Car,support:&Support)->Result<(),NetworkError>{
        self.push_at(self.rows.len(),id,car,support)
    }
    pub fn push_at(&mut self,source_row:usize,id:CityActorId,car:&Car,support:&Support)->Result<(),NetworkError>{self.push_policy(source_row,id,car,support,false)}
    #[cfg(feature="rapier-physics")]
    pub fn push_stopped_at(&mut self,source_row:usize,id:CityActorId,car:&Car,support:&Support)->Result<(),NetworkError>{self.push_policy(source_row,id,car,support,true)}
    fn push_policy(&mut self,source_row:usize,id:CityActorId,car:&Car,support:&Support,stopped:bool)->Result<(),NetworkError>{
        if self.rows.last().is_some_and(|p|p.source_row>=source_row){return Err(NetworkError::Invalid("parked query source order"));}
        if self.rows.len()==self.count{return Err(NetworkError::Limit("parked query actual census"));}
        let capsule=Capsule::from_car(car,support.height)?;
        if capsule.speed!=0.&&!stopped{return Err(NetworkError::Invalid("parked initial stationary DTO"));}
        self.snapshot.car(car,BodyKey::City(id),support.height,false,true)?;
        self.lookup.push((id.encoded(),self.rows.len()));self.retired.push(AtomicU64::new(0));
        self.rows.push(Row{id,source_row,capsule,car:ExternalCar{key:CarKey(id.encoded()),mode:CarMode::Other,h:car.h,length:car.dimensions().length,working:car.working,bin_round:car.bin_round}});Ok(())
    }
    pub fn finish(mut self,index:&Arc<MapIndex>,epoch:u32,ids:&CityIds)->Result<Arc<Bank>,NetworkError>{
        if epoch==0||self.rows.len()!=self.count||self.rows.iter().any(|r|!ids.is_live(r.id)||!ids.contains(r.id)){return Err(NetworkError::Invalid("parked query actual namespace/epoch"));}
        self.lookup.sort_unstable_by_key(|r|r.0);if self.lookup.windows(2).any(|p|p[0].0==p[1].0){return Err(NetworkError::Invalid("duplicate parked query full ID"));}
        self.snapshot.finish();
        Ok(Arc::new(Bank{epoch,map:Arc::downgrade(index),ids:ids.clone(),rows:self.rows,lookup:self.lookup,retired:self.retired,snapshot:self.snapshot,revision:AtomicU64::new(0),_memory:self._memory}))
    }
}
impl Bank{
    pub(crate) fn prepare_departure(&self,id:CityActorId,source_row:usize,logical:bool)->Result<retirement::Departure<'_>,NetworkError>{
        if !self.ids.contains(id)||!self.ids.is_live(id){return Err(NetworkError::Invalid("pavement departure live full ID"));}
        let row=self.lookup.binary_search_by_key(&id.encoded(),|r|r.0).ok().map(|i|self.lookup[i].1).map(|row|(self.rows[row].source_row,&self.retired[row]));
        retirement::prepare(row,source_row,logical,&self.revision)
    }
    #[cfg(feature="rapier-physics")]
    pub fn visit_near(&self,point:[f64;2],radius:f64,visit:&mut impl FnMut(usize)->anyhow::Result<()>)->anyhow::Result<()>{
        let mut failure=None;
        self.snapshot.visit_combined(&[],point,radius,&mut |circle|{
            let Some(BodyKey::City(id))=circle.body else{return Err(NetworkError::Invalid("parked indexed car ID"));};
            let at=self.lookup.binary_search_by_key(&id.encoded(),|r|r.0).map_err(|_|NetworkError::Invalid("parked indexed row absent"))?;
            if failure.is_none()&&let Err(error)=visit(self.rows[self.lookup[at].1].source_row){failure=Some(error);}Ok(())
        })?;
        if let Some(error)=failure{return Err(error);}Ok(())
    }
    pub fn count(&self)->usize{self.rows.len()}
    /// One ordered walk of a home, including holes left by promotion. Check the
    /// same generation, epoch, namespace and retirement mask as random access.
    pub fn source_rows(&self,epoch:u32,ids:&CityIds)->Result<impl FnMut(usize,CityActorId)->bool+'_,NetworkError>{
        if self.epoch!=epoch || !self.ids.same_namespace(ids){
            return Err(NetworkError::Invalid("Source parked query generation"));
        }
        let mut next=0;
        Ok(move |source,id|{
            while next<self.rows.len() && self.rows[next].source_row<source{next+=1;}
            let Some(row)=self.rows.get(next) else{return false};
            if row.source_row!=source || row.id!=id{return false;}
            let revision=self.revision.load(Ordering::Acquire);
            let retired=self.retired[next].load(Ordering::Acquire);
            next+=1;
            (retired==0||retired>revision) && self.ids.is_live(id)
        })
    }
    /// Current logical row, authenticated against the SAME full-ID live mask.
    pub fn logical_row(self:&Arc<Self>,id:CityActorId)->Result<Option<usize>,NetworkError>{Ok(self.frame().row(id)?.map(|r|r.source_row))}
    pub fn owns(&self,index:&Arc<MapIndex>,epoch:u32,ids:&CityIds)->bool{self.epoch==epoch&&self.map.ptr_eq(&Arc::downgrade(index))&&self.ids.same_namespace(ids)}
    pub fn frame(self:&Arc<Self>)->Frame{Frame{bank:self.clone(),revision:self.revision.load(Ordering::Acquire)}}
    pub fn invalidate(&self,id:CityActorId)->Result<(),NetworkError>{
        let row=self.lookup.binary_search_by_key(&id.encoded(),|r|r.0).map(|i|self.lookup[i].1).map_err(|_|NetworkError::Invalid("parked DTO retirement full ID"))?;
        if self.retired[row].load(Ordering::Acquire)!=0{return Ok(());}
        let revision=self.revision.load(Ordering::Acquire).checked_add(1).ok_or(NetworkError::Limit("parked DTO revision"))?;
        self.retired[row].store(revision,Ordering::Release);self.revision.store(revision,Ordering::Release);Ok(())
    }
}
impl Frame{
    fn row(&self,id:CityActorId)->Result<Option<&Row>,NetworkError>{
        let Ok(at)=self.bank.lookup.binary_search_by_key(&id.encoded(),|r|r.0)else{return Ok(None)};let row=self.bank.lookup[at].1;let retired=self.bank.retired[row].load(Ordering::Acquire);
        if !self.bank.ids.is_live(id){return if retired>0{Ok(None)}else{Err(NetworkError::Invalid("parked DTO live owner absent"))};}
        Ok((retired==0||retired>self.revision).then_some(&self.bank.rows[row]))
    }
    pub fn capsule(&self,id:CityActorId)->Result<Option<Capsule>,NetworkError>{Ok(self.row(id)?.map(|r|r.capsule))}
    pub fn car(&self,key:CarKey)->Option<ExternalCar>{let at=self.bank.lookup.binary_search_by_key(&key.0,|r|r.0).ok()?;let id=self.bank.rows[self.bank.lookup[at].1].id;self.row(id).ok().flatten().map(|r|r.car)}
    fn position(&self,key:CarKey)->Result<Option<[f64;2]>,NetworkError>{
        let Ok(at)=self.bank.lookup.binary_search_by_key(&key.0,|r|r.0)else{return Ok(None)};
        let id=self.bank.rows[self.bank.lookup[at].1].id;
        Ok(self.row(id)?.map(|r|r.capsule.position))
    }
    pub(super) fn visit_cell(&self,key:[i32;2],visit:&mut impl FnMut(&Circle)->Result<(),NetworkError>)->Result<(),NetworkError>{
        let at=self.bank.snapshot.circles.partition_point(|c|c.cell<key);
        for c in &self.bank.snapshot.circles[at..]{if c.cell!=key{break;}let Some(BodyKey::City(id))=c.body else{return Err(NetworkError::Invalid("parked query car identity"))};if self.row(id)?.is_some(){visit(c)?;}}
        Ok(())
    }
}

pub(super) enum QueryCredit{Graph(sop_core::network::GraphMemory),Cache(TemporaryCpu)}
impl QueryCredit{fn bytes(&self)->usize{match self{Self::Graph(p)=>p.bytes(),Self::Cache(p)=>p.bytes()}}}
fn buckets(entries:usize)->Result<usize,NetworkError>{entries.checked_mul(8).map(|n|n.div_ceil(7).max(4)).and_then(usize::checked_next_power_of_two).ok_or(NetworkError::Limit("parked full-ID query table"))}
impl super::QueryMarks{
    pub(super) fn new(budget:&sop_core::network::GraphBudget)->Result<Self,NetworkError>{
        let max=1024;let bound=buckets(max)?;let memory=QueryCredit::Graph(budget.reserve_memory(size_of::<Self>()+bound*(size_of::<CityActorId>()+1)+32)?);
        let mut slots=std::collections::HashSet::new();slots.try_reserve(max).map_err(|_|NetworkError::Limit("car query full-ID reserve"))?;
        if slots.capacity()>bound{return Err(NetworkError::Limit("car query full-ID allocation"));}
        Ok(Self{stamp:0,foreground:0,slots,max,_memory:memory})
    }
    fn grow<T>(&mut self,cache:&Cache<T>,required:usize)->Result<(),NetworkError>{
        if required<=self.max{return Ok(());}
        let bound=buckets(required)?;let credit=cache.reserve_temporary_cpu(size_of::<Self>()+bound*(size_of::<CityActorId>()+1)+32).ok_or(NetworkError::Limit("parked query membership credit"))?;
        let mut slots=std::collections::HashSet::new();slots.try_reserve(required).map_err(|_|NetworkError::Limit("parked query membership reserve"))?;
        if slots.capacity()>bound{return Err(NetworkError::Limit("parked query membership actual allocation"));}
        let old=std::mem::replace(&mut self.slots,slots);drop(old);self.max=required;
        self._memory=QueryCredit::Cache(credit);Ok(())
    }
    pub(super) fn retained_bytes(&self)->usize{size_of::<Self>()+(self.slots.capacity()*8).div_ceil(7).next_power_of_two()*(size_of::<CityActorId>()+1)+32}
}
impl super::NativeTraffic{
    /// Call outside any held prefix. All DTOs already own their census credit;
    /// only the actual complete query-key capacity grows, never body/controller banks.
    pub(crate) fn prepare_parked_count<T>(&mut self,cache:&Cache<T>,count:usize)->Result<(),NetworkError>{self.query.get_mut().grow(cache,count.checked_add(1024).ok_or(NetworkError::Limit("parked query count"))?)}
    pub(crate) fn install_parked_sources<T>(&mut self,cache:&Cache<T>,index:&Arc<MapIndex>,epoch:u32,banks:impl Iterator<Item=Arc<Bank>>)->Result<(),NetworkError>{
        if self.pending_population.is_some(){return Err(NetworkError::Invalid("parked query publication during Population hold"));}
        let mut next:[Option<Arc<Bank>>;49]=std::array::from_fn(|_|None);let mut total=1024usize;
        for (len,bank) in banks.enumerate(){if len==49||!bank.owns(index,epoch,&self.ids){return Err(NetworkError::Invalid("parked query same scene/namespace/home envelope"));}total=total.checked_add(bank.count()).ok_or(NetworkError::Limit("parked query actual census sum"))?;next[len]=Some(bank);}
        self.query.get_mut().grow(cache,total)?;
        self.parking_sources.clear();self.parking_sources.extend(next.into_iter().flatten());
        self.parking_frozen.clear();self.parking_frozen.extend(self.parking_sources.iter().map(|b|b.frame()));Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn parked_handback_ready(&self)->Result<(),NetworkError>{
        if self.fault.is_some()||self.pending_population.is_some()||self.query.try_borrow_mut().is_err(){return Err(NetworkError::Invalid("parked handback Source query phase"));}Ok(())
    }
    pub(crate) fn forget_parked_active_snapshot(&mut self,id:CityActorId){
        self.snapshot.circles.retain(|c|c.body!=Some(BodyKey::City(id)));
        self.external.retain(|c|c.key!=CarKey(id.encoded()));self.external_bodies.retain(|b|b.key!=BodyKey::City(id));self.external_mask.remove(&id);
    }
    pub(crate) fn parked_capsule(&self,id:CityActorId)->Result<Option<Capsule>,NetworkError>{for frame in &self.parking_frozen{if let Some(c)=frame.capsule(id)?{return Ok(Some(c));}}Ok(None)}
    pub(crate) fn parked_velocity(&self,id:CityActorId)->Result<Option<[f64;2]>,NetworkError>{Ok(self.parked_capsule(id)?.map(|c|c.velocity))}
    /// Read only the current authenticated logical owner. A retained frozen
    /// obstacle may predate promotion; its old DTO cannot impersonate the car.
    pub(crate) fn logical_parked_position(&self,key:CarKey)->Result<Option<[f64;2]>,NetworkError>{
        let mut found=None;
        for bank in &self.parking_sources {
            if let Some(point)=bank.frame().position(key)? && found.replace(point).is_some() {
                return Err(NetworkError::Invalid("duplicate logical parked blocker owner"));
            }
        }
        Ok(found)
    }
    pub(crate) fn parked_query_credit_bytes(&self)->usize{self.query.borrow()._memory.bytes()}
}
