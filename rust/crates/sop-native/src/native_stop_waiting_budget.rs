//! Native waiting's actual retained catalogue and simultaneous local payloads.
use anyhow::{Result,ensure};
use sop_core::network::{GraphBudget,GraphMemory};
#[derive(Clone,Copy)]
pub(crate) struct Layout {pub state:usize,pub stop:usize,pub queue:usize,pub spot:usize,pub waiter:usize,pub standing:usize,pub door:usize,pub event:usize,pub sign:usize}
impl Layout {
    // Standalone tests execute a conservative ABI envelope. The host checks
    // EVERY real production type against these sizes at compile time.
    pub const UPPER:Self=Self{state:1024,stop:192,queue:320,spot:48,waiter:80,standing:160,door:32,event:96,sign:224};
    pub const fn covered_by(self,b:Self)->bool{self.state<=b.state&&self.stop<=b.stop&&self.queue<=b.queue&&self.spot<=b.spot&&self.waiter<=b.waiter&&self.standing<=b.standing&&self.door<=b.door&&self.event<=b.event&&self.sign<=b.sign}
}
// Costs depend on the complete immutable network, never on a placed
// coordinate. Reapply mutable obligations and validate graph credit separately.
#[derive(Clone,Copy)]
pub(super) struct NetworkQuote {
    buses:Option<[u8;32]>,
    trams:bool,
    pub cost:Catalogue,
}
impl NetworkQuote {
    pub fn new(buses:Option<[u8;32]>,trams:bool,cost:Catalogue)->Self{Self{buses,trams,cost}}
    pub fn matches(&self,buses:Option<[u8;32]>,trams:bool,same_owner:bool)->bool {
        self.buses==buses && self.trams==trams && (!trams || same_owner)
    }
}
#[derive(Clone,Copy,Default)]
pub(crate) struct Catalogue {platforms:usize,queues:usize,stop_heap:usize,reference:usize,doors:usize,standing_rows:usize,spots:usize,pub halts:usize,catalogue_strings:usize}
fn add(a:usize,b:usize)->Result<usize>{a.checked_add(b).ok_or_else(||anyhow::anyhow!("waiting actual catalogue addition"))}
fn mul(a:usize,b:usize)->Result<usize>{a.checked_mul(b).ok_or_else(||anyhow::anyhow!("waiting actual catalogue multiplication"))}
impl Catalogue {
    pub fn stop(&mut self,name:usize,platform:usize,refs:usize,reference_bytes:usize)->Result<()>{
        let strings=add(add(name,platform)?,reference_bytes)?;
        // Discovery preallocates each bus's contributor count. Tram and queue
        // copies clone only initialized entries. Catalogue growth is paid
        // separately in catalogue_bytes.
        let vectors=mul(refs,std::mem::size_of::<String>())?;
        self.stop_heap=self.stop_heap.max(add(strings,vectors)?);Ok(())
    }
    pub fn standing(&mut self,reference:usize,doors:usize){self.reference=self.reference.max(reference);self.doors=self.doors.max(doors);}
    // Source opens the entering platforms before closing the ones that
    // left the view. Their waiting people, spots and stop copies coexist.
    pub fn platforms(&mut self, visible:usize, queues:usize) {
        self.platforms=self.platforms.max(visible);
        self.queues=self.queues.max(queues);
        self.standing_rows(visible);
    }
    pub fn standing_rows(&mut self,rows:usize){self.standing_rows=self.standing_rows.max(rows);}
    pub fn spots(&mut self,along:f64,out:f64,both:bool)->Result<()>{
        ensure!(along.is_finite()&&out.is_finite()&&along>=0.&&out>=0.,"waiting actual spot bounds");
        let count=(along/1.05).ceil()+1.;let across=(out/0.9).ceil()+1.;
        ensure!(count*across*(if both{2.}else{1.})<=usize::MAX as f64/4.,"waiting spot arithmetic");
        self.spots=self.spots.max((count*across*(if both{2.}else{1.})) as usize);Ok(())
    }
    pub fn tram_halt(&mut self,name:usize,platform:usize,reference:usize)->Result<()>{self.halts=add(self.halts,1)?;self.catalogue_strings=add(self.catalogue_strings,add(add(name,platform)?,reference)?)?;Ok(())}
    pub fn runtime_bytes(&self,l:Layout)->Result<usize>{
        // Current discovery and Queue copies plus one refused temporary;
        // Each stored observation is first at one or more distinct stops.
        // Pay Vec growth plus one transient child before matching.
        let scratch=self.spots.max(512).checked_next_power_of_two().ok_or_else(||anyhow::anyhow!("waiting spot capacity"))?;
        let standing=self.standing_rows.max(64).checked_next_power_of_two().ok_or_else(||anyhow::anyhow!("waiting standing capacity"))?;
        let standing_headers=mul(add(standing,standing/2)?,l.standing)?;
        let standing_payload=mul(add(self.standing_rows,1)?,add(mul(self.doors,l.door)?,self.reference)?)?;
        let queues=self.queues.max(super::MAX_QUEUES);
        let stops=add(add(self.platforms.max(super::MAX_QUEUES),queues)?,1)?;
        [l.state,mul(stops,add(l.stop,self.stop_heap)?)?,mul(queues,add(add(l.queue,mul(24,l.spot)?)?,mul(10,l.waiter)?)?)?,add(standing_headers,standing_payload)?,mul(64,l.event)?,mul(add(mul(2,scratch)?,24)?,l.spot)?,3*std::mem::size_of::<f64>()].into_iter().try_fold(0,add)
    }
    pub fn catalogue_bytes(&self,l:Layout)->Result<usize>{
        // At most one row per halt. Merged refs retain <2N String headers;
        // the one growing ref Vec can coexist with its old allocation (<N).
        add(add(mul(self.halts,l.sign)?,self.catalogue_strings)?,mul(mul(3,self.halts)?,std::mem::size_of::<String>())?)
    }
}
/// Refusal retains the old live invoice. A larger funded invoice covers all
/// still-live rows before the old credit goes; contraction waits for reset/drop.
pub(crate) fn fund(current:&mut Option<GraphMemory>,owner:&mut Option<GraphBudget>,budget:&GraphBudget,bytes:usize)->Result<()> {
    ensure!(owner.as_ref().is_none_or(|old|old.same_owner(budget)),"waiting foreign graph credit");
    if let Some(credit)=current {
        credit.grow_to(bytes)?;
        return Ok(());
    }
    let credit=budget.reserve_memory(bytes)?;
    *owner=Some(budget.clone());let old=current.replace(credit);drop(old);Ok(())
}
#[cfg(test)]
#[path="navigation_memory.rs"]
mod navigation_memory;
#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn cached_network_requires_both_real_identities_and_fresh_obligations(){
    let hash=Some([5;32]);
    let q=NetworkQuote::new(hash,true,Catalogue::default());
    assert!(q.matches(hash,true,true));
    assert!(!q.matches(hash,true,false));
    assert!(!q.matches(hash,false,true));
    assert!(!q.matches(None,true,true));
    assert!(!q.matches(Some([6;32]),true,true));
    assert!(NetworkQuote::new(None,false,q.cost).matches(None,false,false));
    let mut expanded=q.cost;
    expanded.standing_rows(257);
    assert!(expanded.runtime_bytes(Layout::UPPER).unwrap()>q.cost.runtime_bytes(Layout::UPPER).unwrap());
 }
 #[test]
 fn moving_view_pays_for_both_queue_populations_without_doubling_standing_rows() {
    let n=super::super::MAX_QUEUES;
    let mut c=Catalogue::default();
    c.platforms(n,n);
    let l=Layout::UPPER;
    let base=c.runtime_bytes(l).unwrap();
    c.platforms(n,2*n);
    assert_eq!(c.runtime_bytes(l).unwrap()-base,n*(l.stop+l.queue+24*l.spot+10*l.waiter));
    c.platforms(usize::MAX,usize::MAX);
    assert!(c.runtime_bytes(l).is_err());
 }
 #[test]
 fn actual_full_catalogues_fit_captured_startup_head_and_preserve_credit_on_refusal(){
  let root=std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").expect("actual public root"));
  let raw=std::fs::read(root.join("data/praha_now/buses.json")).unwrap();let routes=sop_world::timetables::buses::Routes::decode(&raw).unwrap();let stops=sop_world::timetables::buses::Stops::prepare(&routes);
  assert_eq!((routes.lines.len(),stops.stops.len()),(602,3102));let mut c=Catalogue::default();
  for s in &stops.stops{let refs=s.lines.iter().map(|l|routes.lines[l.line].reference.len()).sum();c.stop(s.name.len(),s.platform.as_ref().map_or(0,String::len),s.lines.len(),refs).unwrap();}
  for l in &routes.lines{c.standing(l.reference.len(),3);}c.spots(13.5,2.7,false).unwrap();
  let raw=std::fs::read(root.join("data/praha_now/lines.json")).unwrap();let trams=sop_world::timetables::parse_trams(&raw,Default::default()).unwrap();assert_eq!(trams.lines().len(),37);
  let index=std::sync::Arc::new(sop_world::MapIndex::decode(&std::fs::read(root.join("data/praha_now/index.json")).unwrap()).unwrap());
  let lines=sop_world::tram_service::PreparedService::prepare_all(index,&trams,&raw,&GraphBudget::new(Default::default()),&||false).unwrap();
  let refs:usize=lines.lines.iter().map(|l|l.reference.len()).sum();let mut name=0;let mut platform=0;
  for l in &lines.lines{let reference=l.reference.len();c.standing(reference,3);for h in &l.halts{let n=h.name.len();let p=h.platform.as_ref().map_or(0,String::len);name=name.max(n);platform=platform.max(p);c.tram_halt(n,p,reference).unwrap();}}
  assert_eq!(c.halts,2552);c.stop(name,platform,trams.lines().len(),refs).unwrap();c.spots(25.,2.2,false).unwrap();
  let fun=std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_FUN_BANK").expect("actual funicular bank"));let bank=std::fs::read(fun).unwrap();assert_eq!(&bank[..8],b"SOPFUNI1");let n=u32::from_le_bytes(bank[8..12].try_into().unwrap())as usize;let m:sop_world::models::funicular::Metadata=serde_json::from_slice(&bank[12..12+n]).unwrap();assert_eq!(m.cars.len(),3);
  for l in &m.lines{for h in &l.stops{c.stop(h.name.len(),0,1,l.spec.name.len()).unwrap();}c.standing(l.spec.name.len(),2*(l.spec.length/3.5).round().max(1.)as usize);c.spots((l.spec.length-1.).max(0.),2.,true).unwrap();}
  c.standing_rows(super::super::MAX_QUEUES);
  let distinct=c.runtime_bytes(Layout::UPPER).unwrap();
  // Retain the former full observation envelope as a separate stress case.
  c.standing_rows(65+sop_core::trams::MAX_TRAMS+sop_core::funicular::CARS);
  assert!(distinct<=c.runtime_bytes(Layout::UPPER).unwrap());
  eprintln!("first observation per platform: runtime upper={distinct}");
  let runtime=c.runtime_bytes(Layout::UPPER).unwrap();let catalogue=c.catalogue_bytes(Layout::UPPER).unwrap();let total=runtime+catalogue;const LIVE:usize=132_291_112;const LIMIT:usize=134_217_728;
  eprintln!("actual full waiting: runtime upper={runtime}, catalogue upper={catalogue}, joint={total}, captured head={}; legacy first request>={}B",LIMIT-LIVE,2*1024*1024);
  assert!(total<LIMIT-LIVE);assert!(Layout::UPPER.covered_by(Layout::UPPER));
  let budget=GraphBudget::new(sop_core::network::GraphLimits{bytes:LIMIT,..Default::default()});let observed=budget.reserve_memory(LIVE).unwrap();let mut credit=None;let mut owner=None;
  assert!(fund(&mut credit,&mut owner,&budget,2*1024*1024).is_err());assert!(credit.is_none()&&owner.is_none());assert_eq!(budget.usage().bytes,LIVE);
  fund(&mut credit,&mut owner,&budget,runtime).unwrap();let old=budget.usage().bytes;let foreign=GraphBudget::new(Default::default());assert!(fund(&mut credit,&mut owner,&foreign,runtime).is_err());assert_eq!(budget.usage().bytes,old);
  let current=budget.reserve_memory(catalogue).unwrap();let before=budget.usage().bytes;
  assert!(fund(&mut credit,&mut owner,&budget,LIMIT).is_err());assert_eq!(budget.usage().bytes,before);
  // A full replacement owns real additional credit while current stays live;
  // if the captured head cannot pay that peak it truthfully refuses unchanged.
  let peak=budget.reserve_memory(catalogue);if let Ok(candidate)=peak{drop(candidate);}assert_eq!(budget.usage().bytes,before);
  assert!(budget.reserve_memory(navigation_memory::WORKER_BYTES).is_err(),"legacy category still cannot prepay a genuine worker while all current owners survive");
  drop(observed);let candidate=budget.reserve_memory(catalogue).unwrap();let replacement_peak=budget.usage().bytes;drop(candidate);assert_eq!(budget.usage().bytes,replacement_peak-catalogue);
  drop(current);drop(credit);drop(owner);assert_eq!(budget.usage().bytes,0);
  // The old128MiB category cannot fund the next real32MiB metadata worker.
  let map=std::sync::Arc::new(sop_world::MapIndex::decode(&std::fs::read(root.join("data/praha_now/index.json")).unwrap()).unwrap());
  let pin=map.retained_bytes().unwrap()+2*std::mem::size_of::<usize>();
  let limit=navigation_memory::full_city_bytes(pin).unwrap();
  let native=GraphBudget::new(sop_core::network::GraphLimits{bytes:limit,..Default::default()});
  let pairs=native.reserve_memory(sop_app::road_motion::trams::RIGID_PAIR_BYTES).unwrap();
  let retained=native.reserve_memory(LIVE+total).unwrap();
  assert!(budget.reserve_memory(navigation_memory::WORKER_BYTES+pin).is_ok(),"released legacy owners were really refunded");
  let worker=native.reserve_memory(navigation_memory::WORKER_BYTES+pin).unwrap();
  // World fingerprint+typed input may coexist with that same worker.
  let world=native.reserve_memory(navigation_memory::FINGERPRINT_BYTES+navigation_memory::INPUT_BYTES).unwrap();
  let raw=std::fs::read(root.join("data/praha_now/tiles/53_58.json")).unwrap();
  let input=sop_world::navigation::Input::prepare_metadata_bounded(&map,sop_world::streaming::TileId(53,58),&raw,&||false,navigation_memory::WORKER_BYTES).unwrap();
  assert!(input.retained_bytes()<=navigation_memory::INPUT_BYTES);
  let mut drive=sop_core::network::DriveGraph::with_budget(native.clone());let mut walk=sop_core::network::WalkGraph::with_budget(native.clone());
  let before=native.usage().bytes;let d=drive.add_batch(input.drive).unwrap();let w=walk.add_batch(input.walk).unwrap();let peak=native.usage().bytes;
  eprintln!("Native Graph real53_58 publication: map_pin={pin}, configured_limit={limit}, complete_waiting_upper={total}, simultaneous_peak={peak}, new_graph={}B; Cache+Graph_category_upper={}B",peak-before,2usize*1024*1024*1024+limit);
  assert!(peak<=limit);let remaining=native.reserve_memory(limit-peak).unwrap();assert!(native.reserve_memory(1).is_err());assert_eq!(native.usage().bytes,limit);drop(remaining);assert_eq!(native.usage().bytes,peak);drop(world);drop(worker);drop(pairs);assert_eq!(native.usage().bytes,LIVE+total+peak-before);
  let escaped=drive.edges()[0].clone();drive.release(d).unwrap();walk.release(w).unwrap();drop((drive,walk));drop(retained);assert!(native.usage().bytes>0,"escaped real edge keeps its old Graph invoice");drop(escaped);assert_eq!(native.usage().bytes,0);

 }
}
