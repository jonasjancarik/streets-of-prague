//! Immutable, census-paid Source parked DTOs. No Car clone, lease or mover.
use super::{BodyKey,Circle,Snapshot};
use sop_core::{city_identity::{CityActorId,CityIds},driving::Car,network::NetworkError,person_contact::Capsule,support::Support,traffic::{CarKey,CarMode,ExternalCar}};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu}};
use std::{mem::size_of,sync::{Arc,Weak,atomic::{AtomicU64,Ordering}}};
#[path="native_parking_retirement.rs"]
mod retirement;
struct Row{id:CityActorId,source_row:usize,capsule:Capsule,car:ExternalCar}
pub(crate) struct Builder{rows:Vec<Row>,lookup:Vec<(u64,usize)>,retired:Vec<AtomicU64>,snapshot:Snapshot,count:usize,_memory:TemporaryCpu}
pub(crate) struct Bank{cells:[[i32;2];2],epoch:u32,map:Weak<MapIndex>,ids:CityIds,rows:Vec<Row>,lookup:Vec<(u64,usize)>,retired:Vec<AtomicU64>,snapshot:Snapshot,revision:AtomicU64,_memory:TemporaryCpu}
#[derive(Clone)]
pub(crate) struct Frame{bank:Arc<Bank>,revision:u64}

// One bit per home, in the same order as the published parking banks.
// A bucket covers eight 10 m cells. Aliases every 2,560 m only add work
// because each candidate still checks its exact two-dimensional bounds.
// This fixed 512-byte table is part of the prepaid NativeTraffic header.
pub(super) struct Frozen {
    rows: Vec<Frame>,
    axes: [[u64; 32]; 2],
}
impl Frozen {
    const EMPTY: Self = Self { rows: Vec::new(), axes: [[0; 32]; 2] };

    pub(super) fn new() -> Result<Self, NetworkError> {
        let mut frozen = Self::EMPTY;
        frozen.rows.try_reserve_exact(49)
            .map_err(|_| NetworkError::Limit("parked frozen references"))?;
        Ok(frozen)
    }

    pub(super) fn capacity(&self) -> usize { self.rows.capacity() }
    pub(super) fn frames(&self) -> &[Frame] { &self.rows }

    // Ranges wider than the table touch each bucket just once. The empty
    // bank sentinel has reversed bounds and visits no bucket.
    fn buckets(lo: i32, hi: i32) -> impl Iterator<Item = usize> {
        let start = lo.div_euclid(8);
        let last = hi.div_euclid(8).min(start + 31);
        (start..=last).map(|i| (i as usize) & 31)
    }

    pub(super) fn publish(&mut self, frames: impl Iterator<Item = Frame>) {
        self.rows.clear();
        self.rows.extend(frames);
        self.axes = [[0; 32]; 2];
        if self.rows.len() > u64::BITS as usize { return; }
        for (i, row) in self.rows.iter().enumerate() {
            let [lo, hi] = row.bank.cells;
            for (dim, axis) in self.axes.iter_mut().enumerate() {
                for k in Self::buckets(lo[dim], hi[dim]) {
                    axis[k] |= 1 << i;
                }
            }
        }
    }

    pub(super) fn homes(&self, lo: [i32; 2], hi: [i32; 2]) -> u64 {
        let mut candidates = u64::MAX;
        for (dim, axis) in self.axes.iter().enumerate() {
            candidates &= Self::buckets(lo[dim], hi[dim])
                .fold(0, |bits, i| bits | axis[i]);
            if candidates == 0 { return 0; }
        }
        let mut exact = 0;
        while candidates != 0 {
            let i = candidates.trailing_zeros() as usize;
            candidates &= candidates - 1;
            if self.rows[i].overlaps(lo, hi) {
                exact |= 1 << i;
            }
        }
        exact
    }
}

impl Builder{
    pub fn circle_count(car:&Car)->Result<usize,NetworkError>{let d=car.dimensions();Snapshot::car_circle_count(d.length,d.width)}
    pub fn reserve<T>(cache:&Cache<T>,count:usize,circles:usize)->Result<Self,NetworkError>{
        let bytes=size_of::<Self>()+size_of::<Bank>()+2*size_of::<usize>()+count*(size_of::<Row>()+size_of::<(u64,usize)>()+size_of::<AtomicU64>())+circles*size_of::<Circle>();
        let memory=cache.reserve_temporary_cpu(bytes).ok_or(NetworkError::Limit("parked query DTO credit"))?;
        fn vector<T>(n:usize)->Result<Vec<T>,NetworkError>{let mut v=Vec::new();v.try_reserve_exact(n).map_err(|_|NetworkError::Limit("parked query DTO reserve"))?;Ok(v)}
        Ok(Self{rows:vector(count)?,lookup:vector(count)?,retired:vector(count)?,snapshot:Snapshot{circles:vector(circles)?,live_budget:None,cap:circles,query_cap:4096},count,_memory:memory})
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
        let start = self.snapshot.circles.len();
        self.snapshot.car(car,BodyKey::City(id),support.height,false,true)?;
        let row = u32::try_from(self.rows.len()).map_err(|_| NetworkError::Limit("parked circle index"))?;
        for c in &mut self.snapshot.circles[start..] { c.parked_row = row; }
        self.lookup.push((id.encoded(),self.rows.len()));self.retired.push(AtomicU64::new(0));
        // parking.ts marks every accepted parked car loose. This is
        // controller metadata only. The bank retains ownership until retirement.
        self.rows.push(Row{id,source_row,capsule,car:ExternalCar{key:CarKey(id.encoded()),mode:CarMode::Loose,h:car.h,length:car.dimensions().length,working:car.working,bin_round:car.bin_round}});Ok(())
    }
    pub fn finish(mut self,index:&Arc<MapIndex>,epoch:u32,ids:&CityIds)->Result<Arc<Bank>,NetworkError>{
        if epoch==0||self.rows.len()!=self.count||self.rows.iter().any(|r|!ids.is_live(r.id)||!ids.contains(r.id)){return Err(NetworkError::Invalid("parked query actual namespace/epoch"));}
        self.lookup.sort_unstable_by_key(|r|r.0);if self.lookup.windows(2).any(|p|p[0].0==p[1].0){return Err(NetworkError::Invalid("duplicate parked query full ID"));}
        self.snapshot.finish();
        // Include every actual circle, including the ends of long vehicles
        // and settled cars which have moved across their home tile edge.
        // Retirement only removes rows so this bound stays conservative
        // for every frozen revision of the same bank.
        let mut cells = [[i32::MAX; 2], [i32::MIN; 2]];
        for circle in &self.snapshot.circles {
            for (i, value) in circle.cell.coords().into_iter().enumerate() {
                cells[0][i] = cells[0][i].min(value);
                cells[1][i] = cells[1][i].max(value);
            }
        }
        Ok(Arc::new(Bank{cells,epoch,map:Arc::downgrade(index),ids:ids.clone(),rows:self.rows,lookup:self.lookup,retired:self.retired,snapshot:self.snapshot,revision:AtomicU64::new(0),_memory:self._memory}))
    }
}
impl Bank{
    pub(crate) fn prepare_departure(&self,id:CityActorId,source_row:usize,logical:bool)->Result<retirement::Departure<'_>,NetworkError>{
        if !self.ids.contains(id)||!self.ids.is_live(id){return Err(NetworkError::Invalid("pavement departure live full ID"));}
        let row=self.lookup.binary_search_by_key(&id.encoded(),|r|r.0).ok().map(|i|self.lookup[i].1).map(|row|(self.rows[row].source_row,&self.retired[row]));
        retirement::prepare(row,source_row,logical,&self.revision)
    }
    fn circle_row(&self, circle: &Circle) -> Result<(usize, &Row), NetworkError> {
        let i = circle.parked_row as usize;
        let row = self.rows.get(i).ok_or(NetworkError::Invalid("parked indexed row absent"))?;
        if circle.body != Some(BodyKey::City(row.id)) {
            return Err(NetworkError::Invalid("parked query car identity"));
        }
        Ok((i, row))
    }
    #[cfg(feature="rapier-physics")]
    pub fn visit_near(&self,point:[f64;2],radius:f64,visit:&mut impl FnMut(usize)->anyhow::Result<()>)->anyhow::Result<()>{
        let [lo,hi]=self.snapshot.query_cells(point,radius)?;
        if !self.overlaps(lo,hi) {return Ok(());}
        let mut failure=None;
        self.snapshot.visit_combined(&Frozen::EMPTY,point,radius,&mut |circle|{
            let (_, row) = self.circle_row(circle)?;
            if failure.is_none()&&let Err(error)=visit(row.source_row){failure=Some(error);}Ok(())
        })?;
        if let Some(error)=failure{return Err(error);}Ok(())
    }
    fn overlaps(&self,lo:[i32;2],hi:[i32;2])->bool{
        let [min,max]=self.cells;
        min[0]<=hi[0] && min[1]<=hi[1] && max[0]>=lo[0] && max[1]>=lo[1]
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
    pub(super) fn overlaps(&self, lo: [i32; 2], hi: [i32; 2]) -> bool {
        self.bank.overlaps(lo,hi)
    }
    fn lookup(&self, key: u64) -> Option<usize> {
        let table = &self.bank.lookup;
        if key < table.first()?.0 || key > table.last()?.0 {
            return None;
        }
        table.binary_search_by_key(&key, |r| r.0).ok().map(|i| table[i].1)
    }
    fn row(&self,id:CityActorId)->Result<Option<&Row>,NetworkError>{
        let Some(row)=self.lookup(id.encoded())else{return Ok(None)};self.live_row(row,id)
    }
    fn live_row(&self,row:usize,id:CityActorId)->Result<Option<&Row>,NetworkError>{
        let retired=self.bank.retired[row].load(Ordering::Acquire);
        if !self.bank.ids.is_live(id){return if retired>0{Ok(None)}else{Err(NetworkError::Invalid("parked DTO live owner absent"))};}
        Ok((retired==0||retired>self.revision).then_some(&self.bank.rows[row]))
    }
    pub fn capsule(&self,id:CityActorId)->Result<Option<Capsule>,NetworkError>{Ok(self.row(id)?.map(|r|r.capsule))}
    pub fn car(&self,key:CarKey)->Option<ExternalCar>{let row=self.lookup(key.0)?;let id=self.bank.rows[row].id;self.live_row(row,id).ok().flatten().map(|r|r.car)}
    fn position(&self,key:CarKey)->Result<Option<[f64;2]>,NetworkError>{
        let Some(row)=self.lookup(key.0)else{return Ok(None)};
        let id=self.bank.rows[row].id;
        Ok(self.live_row(row,id)?.map(|r|r.capsule.position))
    }
    pub(super) fn start_column(&self, first: super::CellKey, last: super::CellKey) -> Option<usize> {
        let circles = &self.bank.snapshot.circles;
        let at = circles.partition_point(|c| c.cell < first);
        circles.get(at).filter(|c| c.cell <= last).map(|_| at)
    }

    /// The caller merges parked homes before the live resting circles in
    /// each cell. Resolve ownership here, never ahead of the actual visit.
    pub(super) fn visit_column_cell(
        &self, at: &mut usize, key: super::CellKey, last: super::CellKey,
        visit: &mut impl FnMut(&Circle, Option<&Capsule>) -> Result<(), NetworkError>,
    ) -> Result<bool, NetworkError> {
        let circles = &self.bank.snapshot.circles;
        while let Some(c) = circles.get(*at) {
            if c.cell != key { return Ok(c.cell <= last); }
            let (index, row) = self.bank.circle_row(c)?;
            if self.live_row(index, row.id)?.is_some() { visit(c, Some(&row.capsule))?; }
            *at += 1;
        }
        Ok(false)
    }

    pub(super) fn visit_cell(&self,key:[i32;2],visit:&mut impl FnMut(&Circle,Option<&Capsule>)->Result<(),NetworkError>)->Result<(),NetworkError>{
        let key = super::CellKey::new(true, key);
        let at=self.bank.snapshot.circles.partition_point(|c|c.cell<key);
        for c in &self.bank.snapshot.circles[at..] {
            if c.cell != key { break; }
            let (index, row) = self.bank.circle_row(c)?;
            if self.live_row(index, row.id)?.is_some() { visit(c,Some(&row.capsule))?; }
        }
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
        self.parking_frozen.publish(self.parking_sources.iter().map(|b|b.frame()));
        Ok(())
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn parked_handback_ready(&self)->Result<(),NetworkError>{
        if self.fault.is_some()||self.pending_population.is_some()||self.query.try_borrow_mut().is_err(){return Err(NetworkError::Invalid("parked handback Source query phase"));}Ok(())
    }
    pub(crate) fn forget_parked_active_snapshot(&mut self,id:CityActorId){
        self.snapshot.circles.retain(|c|c.body!=Some(BodyKey::City(id)));
        self.external.retain(|c|c.key!=CarKey(id.encoded()));self.external_bodies.retain(|b|b.key!=BodyKey::City(id));self.external_mask.remove(&id);
    }
    pub(crate) fn parked_capsule(&self,id:CityActorId)->Result<Option<Capsule>,NetworkError>{for frame in self.parking_frozen.frames(){if let Some(c)=frame.capsule(id)?{return Ok(Some(c));}}Ok(None)}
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

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::network::DriveGraph;

    #[test]
    fn frozen_cells_match_scalar_source_order_across_homes_and_retirement() {
        let map=Arc::new(MapIndex::decode(br#"{"format":2,"area":"parking-cells","built":"primitive","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let graph=DriveGraph::default();
        let ids=CityIds::new_with_parked_pool(graph.budget(),1,1,80).unwrap();
        let pool=ids.parked_pool().unwrap();
        let cache=Cache::<()>::new(sop_world::streaming::Budget{
            tiles:1,jobs:1,cpu_bytes:4*1024*1024,gpu_bytes:1
        }).unwrap();
        let mut leases=Vec::new();
        let mut frames=Vec::new();
        let mut s=Support::default();
        s.height=Some(0.);
        // Sorting by cell reverses source order. The compact lookup must
        // still point at the correct full lease, including source holes.
        {
            let cars = [Car::new(32., 0., 0.), Car::new(-35., 0., 1.)];
            let holders = [pool.allocate().unwrap(), pool.allocate().unwrap()];
            let mut builder = Builder::reserve(&cache, 2, cars.iter().map(|c| Builder::circle_count(c).unwrap()).sum()).unwrap();
            for (i, c) in cars.iter().enumerate() {
                builder.push_at(4 + 3*i, holders[i].id(), c, &s).unwrap();
            }
            let bank = builder.finish(&map, 1, &pool).unwrap();
            let first = bank.snapshot.circles[0];
            assert_eq!(bank.circle_row(&first).unwrap().1.source_row, 7);
            assert!(bank.circle_row(&Circle { parked_row: 0, ..first }).is_err());
            assert!(bank.circle_row(&Circle { parked_row: u32::MAX, ..first }).is_err());
            #[cfg(feature="rapier-physics")]
            {
                let mut rows = Vec::new();
                bank.visit_near([-35., 0.], 5., &mut |i| { rows.push(i); Ok(()) }).unwrap();
                assert_eq!(rows, vec![7; Builder::circle_count(&cars[1]).unwrap()]);
                bank.visit_near([990.,-230.],1.,&mut |_|panic!("distant cell")).unwrap();
                assert!(bank.visit_near([990.,-230.],f64::INFINITY,&mut |_|Ok(())).is_err());
            }
        }
        // Multiple rows in one home, gaps and equal cells. They must
        // interleave with other homes and live resting cars in every column.
        let cars = [-32., -0.5, 0., 0.1, 10., 28., 77.].map(|y| Car::new(0., y, 0.));
        let circles = cars.iter().map(|c| Builder::circle_count(c).unwrap()).sum();
        let mut builder = Builder::reserve(&cache, cars.len(), circles).unwrap();
        for c in &cars {
            let lease = pool.allocate().unwrap();
            builder.push(lease.id(), c, &s).unwrap();
            leases.push(lease);
        }
        frames.push(builder.finish(&map, 1, &pool).unwrap().frame());
        for i in 0..64 {
            let lease=pool.allocate().unwrap();
            let x=match i%5 {0=>9.99,1=>-10.01,2=>0.,_=>i as f64*12.};
            let c=Car::new(x,if i%3==0 {10.}else{-0.01},i as f64*0.7);
            let mut builder=Builder::reserve(&cache,1,Builder::circle_count(&c).unwrap()).unwrap();
            builder.push(lease.id(),&c,&s).unwrap();
            let bank=builder.finish(&map,1,&pool).unwrap();
            let frozen=bank.frame();
            if i%7==0 {
                bank.invalidate(lease.id()).unwrap();
                assert!(frozen.capsule(lease.id()).unwrap().is_some());
                assert!(bank.frame().capsule(lease.id()).unwrap().is_none());
            }
            frames.push(if i%2==0{frozen}else{bank.frame()});
            leases.push(lease);
        }
        let mut live=Snapshot::new(super::super::Limits::default(), &graph);
        let primary=ids.allocate().unwrap();
        live.car(&Car::new(0.,0.,0.),BodyKey::Foreground,Some(0.),true,false).unwrap();
        live.car(&Car::new(10.,10.,0.),BodyKey::City(primary.id()),Some(0.),false,true).unwrap();
        live.finish();
        let tag=|c:&Circle|(c.cell.resting(),c.cell.coords(),c.body,c.order);
        let mut frozen = Frozen::new().unwrap();
        for n in [0,1,2,49,64,65,49,1,0] {
            let banks=&frames[..n];
            frozen.publish(banks.iter().cloned());
            // Compare against a literal scan across empty, negative, exact
            // boundary, wrapped and full-domain cell intervals. Rebuild
            // from 65 back to 0 so no revoked bank can leave a stale bit.
            if n <= 64 {
                for x in [-60_000,-512,-257,-256,-1,0,1,7,8,79,255,256,59_999] {
                    for y in [-256,-1,0,1,256] {
                        for span in [0,1,8,15,254,256,60000,120000] {
                            let lo=[x,y];
                            let hi=[x+span,y+span];
                            let expected = banks.iter().enumerate().fold(0_u64, |bits,(i,b)| {
                                bits | (u64::from(b.overlaps(lo,hi)) << i)
                            });
                            assert_eq!(frozen.homes(lo, hi), expected, "{lo:?} {hi:?}");
                        }
                    }
                }
            }
            for (p,r) in [([-10.,-0.01],0.),([0.,0.],5.),([9.99,10.],10.),([350.,-4.],24.),([100.,30.],63.),([0.,0.],80.),([0., -15.],14.99)] {
                let mut actual=Vec::new();
                live.visit_combined(&frozen,p,r,&mut |c|{actual.push(tag(c));Ok(())}).unwrap();
                let mut direct=Vec::new();
                live.visit_indexed(&frozen,p,r,&mut |c,capsule|{
                    let expected=match c.body {
                        Some(BodyKey::City(id))=>banks.iter().find_map(|b|b.capsule(id).unwrap()),
                        _=>None,
                    };
                    assert_eq!(capsule.map(|c|c.position),expected.map(|c|c.position));
                    direct.push(tag(c)); Ok(())
                }).unwrap();
                assert_eq!(direct,actual);
                let mut expected=Vec::new();
                let lo=super::super::cell(p[0]-r,p[1]-r).unwrap();
                let hi=super::super::cell(p[0]+r,p[1]+r).unwrap();
                for resting in [false,true] {
                    for i in lo[0]..=hi[0] { for j in lo[1]..=hi[1] {
                        if resting {
                            for frame in banks {
                                frame.visit_cell([i,j],&mut |c,_|{expected.push(tag(c));Ok(())}).unwrap();
                            }
                        }
                        expected.extend(live.circles.iter().filter(|c|c.cell.resting()==resting&&c.cell.coords()==[i,j]).map(tag));
                    }}
                }
                assert_eq!(actual,expected);
                if !expected.is_empty() {
                    let stop = expected.len()/2 + 1;
                    let mut prefix = Vec::new();
                    let err = live.visit_combined(&frozen, p, r, &mut |c| {
                        prefix.push(tag(c));
                        if prefix.len() == stop { return Err(NetworkError::Invalid("halt query")); }
                        Ok(())
                    }).unwrap_err();
                    assert!(matches!(err, NetworkError::Invalid("halt query")));
                    assert_eq!(prefix, expected[..stop]);
                }
            }
        }
        assert!(live.visit_combined(&frozen,[0.;2],f64::NAN,&mut |_|Ok(())).is_err());
    }
}
