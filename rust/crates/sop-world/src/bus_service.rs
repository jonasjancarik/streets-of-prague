//! Cold actual-feed bus metadata and same-map/graph owner. No vehicle, movement,
//! selection RNG or timetable is manufactured by preparation.
use crate::{MapIndex, asset_hash::sha256, timetables::buses::Routes};
use anyhow::{Result, ensure};
use sop_core::{
    buses::{Halt, Line},
    network::{DriveGraph, DriveGraphIdentity, GraphBudget, GraphMemory},
};
use std::{mem::size_of, sync::Arc};
pub const READ_LIMIT: usize = 2 * 1024 * 1024;
pub const DEC19_SHA: &str = "7f464d4e4e5759b05939b164c61cbe36de03661f4d64032a21629e5924e6392d";
/// The map rebuilt on December 23: the December 19 timetable on resurveyed
/// streets, so only stop distances (by up to 0.2 m) and their shards differ.
pub const DEC23_SHA: &str = "4761cd59d48445aa7ad56e2d6401994809c7eb5f2f9ca1cfe0978732ad8b2886";
pub const PID_SHA: &str = "bbe39c8eb813340cff831931e6bec3de3b76f88f9f1d6408133640680f9ea8c4";
pub const SOURCE_SHA: &str = "9ee9e288a6cfdfa9f3c326fc1c8177a21c48646af1f34b23179684ed70f422a9";
/// Catalogue plus the SHA-256 of all 64 shard digests, in numeric order.
/// Checking only the route file could pair signs with a different service week.
pub fn verify_pilot_book(catalogue: [u8; 32], shards: &[[u8; 32]; 64]) -> Result<()> {
    let hex = |digest: [u8; 32]| digest.iter().map(|b| format!("{b:02x}")).collect::<String>();
    if hex(catalogue) == DEC19_SHA {
        ensure!(hex(sha256(shards.as_flattened())) == "2d0fa156698b960d6a6d58e5a35737ff295492b9e4b35d423e9899137220e1a0",
            "December 19 timetable shard edition mismatch");
        return Ok(());
    }
    if hex(catalogue) == DEC23_SHA {
        ensure!(hex(sha256(shards.as_flattened())) == "3d351e5e743f4141867a6bf3e4e7f5c30ce50fc688ccb0fe2d6efad7231adb42",
            "December 23 timetable shard edition mismatch");
        return Ok(());
    }
    ensure!(hex(catalogue) == PID_SHA
        && hex(sha256(shards.as_flattened())) == "2bf556e1cd8eb8e89cf207d0b30ee92cd534b74a9713a37af4ca33df2bba9c10",
        "line 227 timetable catalogue/shard edition mismatch");
    Ok(())
}
/// An owned temporary parse loan authenticated against its actual Cache before
/// asynchronous IO. It funds only its actual temporary phase and exclusive
/// immutable catalogue slices; city Run/Board allocations remain on GraphBudget.
pub struct Preparation{loan:crate::streaming::TemporaryCpu}
impl Preparation{
    pub fn new<T>(cache:&crate::streaming::Cache<T>,loan:crate::streaming::TemporaryCpu)->Result<Self>{
        ensure!(cache.owns_temporary_cpu(&loan),"bus foreign cold Cache loan");Ok(Self{loan})
    }
    pub fn bytes(&self)->usize{self.loan.bytes()}
    pub fn same_cache_as(&self,owner:&crate::streaming::TemporaryCpu)->bool{self.loan.same_cache_as(owner)}
    pub fn retain(&mut self,bytes:usize)->Result<crate::streaming::TemporaryCpu>{self.loan.split_owned(bytes)}
    /// Return only the still-owned remainder after genuine immutable slices
    /// have escaped. No bytes are refunded/reacquired by this move.
    pub fn into_remaining(self)->crate::streaming::TemporaryCpu{self.loan}
    /// Partition an already authenticated issuer, keeping both live portions
    /// on the same ledger. Used when a decoded model remains beside its feed.
    pub fn split(&mut self,bytes:usize)->Result<Self>{Ok(Self{loan:self.loan.split_owned(bytes)?})}
    pub fn absorb(&mut self,mut remainder:crate::streaming::TemporaryCpu)->Result<()>{let bytes=remainder.bytes();remainder.move_bytes_to(&mut self.loan,bytes)}
}
enum Storage{Graph(GraphMemory),Cache(crate::streaming::TemporaryCpu)}
pub struct Prepared {
    pub index: Arc<MapIndex>,
    pub routes: Arc<Routes>,
    pub lines: Vec<Arc<Line>>,
    pub source_sha256: [u8; 32],
    graph: DriveGraphIdentity,
    budget: GraphBudget,
    _source:Option<Arc<Self>>,
    memory: Storage,
}
impl Prepared {
    /// The two complete Praha feeds are pinned independently. The portable
    /// profile remains bound to its original embedded model bank.
    pub fn prepare(
        index: Arc<MapIndex>,
        graph: &DriveGraph,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        Self::prepare_with_owner(index, graph.identity(), graph.budget(), bytes, cancel)
    }
    pub fn prepare_with_owner(
        index: Arc<MapIndex>,
        graph: DriveGraphIdentity,
        budget: &GraphBudget,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        let hash=Self::validate(&index,bytes,cancel)?;
        let _staging=budget.reserve_memory(Self::preparation_bound(bytes)?)?;
        Self::decode(index,graph,budget,bytes,cancel,hash,None)
    }
    /// Existing DOM staging is temporary worker storage, distinct from every
    /// escaping route/Line which remains charged to the SAME GraphBudget.
    /// The caller retains its actual same-Cache loan for this entire decode.
    pub fn prepare_with_staging(
        index: Arc<MapIndex>, graph: DriveGraphIdentity, budget: &GraphBudget,
        bytes: &[u8], cancel: &impl Fn()->bool, staging: &Preparation,
    )->Result<Arc<Self>> {
        let hash=Self::validate(&index,bytes,cancel)?;
        ensure!(staging.bytes()>=Self::preparation_bound(bytes)?,"bus actual Cache DOM staging credit");
        Self::decode(index,graph,budget,bytes,cancel,hash,None)
    }
    pub fn preparation_bound(bytes:&[u8])->Result<usize>{
        ensure!(bytes.len()<=READ_LIMIT,"bus source input bound");
        bytes.len().checked_mul(32).and_then(|n|n.checked_add(65536)).ok_or_else(||anyhow::anyhow!("bus DOM work bound"))
    }
    fn validate(index:&MapIndex,bytes:&[u8],cancel:&impl Fn()->bool)->Result<[u8;32]>{
        ensure!(
            bytes.len() <= READ_LIMIT && !cancel(),
            "bus metadata preparation canceled/input bound"
        );
        let source_sha256 = sha256(bytes);
        let source = source_sha256
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        ensure!(
            matches!(source.as_str(), SOURCE_SHA | PID_SHA | DEC19_SHA | DEC23_SHA) && index.area == "praha",
            "The live bus profile requires its qualified actual Praha route feed"
        );
        Ok(source_sha256)
    }
    fn decode(index:Arc<MapIndex>,graph:DriveGraphIdentity,budget:&GraphBudget,bytes:&[u8],cancel:&impl Fn()->bool,source_sha256:[u8;32],mut staging:Option<&mut Preparation>)->Result<Arc<Self>>{
        let routes = Arc::new(Routes::decode(bytes)?);
        let count = if let Some(pilot) = &routes.pilot {
            ensure!(
                routes.lines.len() == (if [crate::asset_hash::digest(b"7f464d4e4e5759b05939b164c61cbe36de03661f4d64032a21629e5924e6392d"),crate::asset_hash::digest(b"4761cd59d48445aa7ad56e2d6401994809c7eb5f2f9ca1cfe0978732ad8b2886")].contains(&source_sha256){597}else{598}) && routes.shards.iter().all(|v| *v)
                    && pilot.trips().len() == 101,
                "PID bus route feed/declared timetable profile"
            );
            routes.lines.len() + pilot.trips().len()
        } else {
            ensure!(
                routes.lines.len() == 602 && routes.shards.iter().all(|v| !*v),
                "actual bus route feed/declared timetable profile"
            );
            routes.lines.len()
        };
        let base = size_of::<Self>() + index.retained_bytes()? + routes.retained_bytes()
            + count * size_of::<Arc<Line>>() + 4 * size_of::<usize>();
        let memory = match staging.as_deref_mut() {
            Some(loan) => Storage::Cache(loan.retain(base)?),
            None => Storage::Graph(budget.reserve_memory(base)?),
        };
        // Same authenticated routes and timed pilot trips on both hosts.
        // Each escaping line keeps its own charge on the original ledger.
        let mut make_line = |reference, destination, path, stops, calls| -> Result<Arc<Line>> {
            if let Some(loan) = staging.as_deref_mut() {
                let bytes = Line::timed_storage_bytes(&reference,&destination,&path,&stops,&calls)?;
                let credit = loan.retain(bytes)?.into_core();
                Ok(Line::prepare_source_timed(reference,destination,path,stops,calls,budget,credit,source_sha256)?)
            } else {
                Ok(Line::prepare_timed(reference,destination,path,stops,calls,budget)?)
            }
        };
        let mut lines = Vec::with_capacity(count);
        for line in &routes.lines {
            ensure!(!cancel(), "bus metadata preparation canceled");
            let stops = line
                .stops
                .iter()
                .map(|h| Halt {
                    along: h.along,
                    name: h.name.clone(),
                    platform: h.platform.clone(),
                })
                .collect();
            lines.push(make_line(
                line.reference.clone(),
                line.destination.clone(),
                line.path.clone(),
                stops, Vec::new(),
            )?);
        }
        // Source BusPilot creates a separate line per trip. Keep stop-board
        // indices in the base catalogue stable and append in timetable order.
        if let Some(pilot) = &routes.pilot {
            for (i, trip) in pilot.trips().iter().enumerate() {
                ensure!(!cancel(), "bus pilot metadata preparation canceled");
                let path = pilot.path(i).ok_or_else(|| anyhow::anyhow!("bus pilot path"))?;
                let stops = trip.calls.iter().map(|h| Halt {
                    along: h.along,
                    name: h.name.clone(),
                    platform: Some(h.platform.clone()),
                }).collect();
                let calls = trip.calls.iter().map(|h| [h.arrival, h.departure]).collect();
                lines.push(make_line("227".into(), trip.destination.clone(), path.clone(), stops, calls)?);
            }
        }
        Ok(Arc::new(Self {
            index,
            routes,
            lines,
            source_sha256,
            graph,
            budget: budget.clone(),
            _source:None,
            memory,
        }))
    }
    /// Full immutable map catalogue. The private Preparation was authenticated
    /// against its real Cache before IO. Split its actual already-paid bytes
    /// after DOM decoding; every escaping Line owns its exclusive paid slice.
    #[allow(clippy::too_many_arguments,reason="Actual map/feed/Graph identities and one authenticated cold Cache owner")]
    pub fn prepare_source(index:Arc<MapIndex>,graph:DriveGraphIdentity,budget:&GraphBudget,bytes:&[u8],cancel:&impl Fn()->bool,staging:&mut Preparation)->Result<Arc<Self>>{
        let source_sha256=Self::validate(&index,bytes,cancel)?;
        ensure!(staging.bytes()>=Self::preparation_bound(bytes)?,"bus actual Cache DOM staging credit");
        Self::decode(index,graph,budget,bytes,cancel,source_sha256,Some(staging))
    }
    pub fn cache_owned_bytes(&self)->usize{
        match &self.memory{Storage::Cache(memory)=>memory.bytes()+self.lines.iter().map(|l|l.storage_charge()).sum::<usize>(),Storage::Graph(memory)=>{let _=memory.bytes();0}}
    }
    pub fn cache_owned_by<T>(&self,cache:&crate::streaming::Cache<T>)->bool{
        let origin=self._source.as_deref().unwrap_or(self);
        match &origin.memory{Storage::Cache(credit)=>cache.owns_temporary_cpu(credit)&&origin.lines.iter().all(|l|l.source_credit_matches(credit.core_lease(),origin.source_sha256)),Storage::Graph(_)=>false}
    }
    /// Same immutable complete feed and actual GraphBudget; only its binding
    /// to the candidate DriveGraph is new. No mutable clock or route plan is
    /// shared. The original owner keeps every aliased escaping byte paid.
    pub fn candidate(self:&Arc<Self>,graph:&DriveGraph)->Result<Arc<Self>>{
        self.candidate_with_owner(graph.identity(),graph.budget())
    }
    pub fn candidate_with_owner(self:&Arc<Self>,graph:DriveGraphIdentity,budget:&GraphBudget)->Result<Arc<Self>>{
        ensure!(self.budget.same_owner(budget),"bus candidate Graph owner");
        let origin=self._source.as_ref().unwrap_or(self);
        let memory=budget.reserve_memory(size_of::<Self>()+origin.lines.len()*size_of::<Arc<Line>>()+2*size_of::<usize>())?;
        Ok(Arc::new(Self{index:origin.index.clone(),routes:origin.routes.clone(),lines:origin.lines.clone(),source_sha256:origin.source_sha256,graph,budget:budget.clone(),_source:Some(origin.clone()),memory:Storage::Graph(memory)}))
    }
    pub fn owns(&self, index: &Arc<MapIndex>, graph: &DriveGraph) -> bool {
        Arc::ptr_eq(&self.index, index)
            && graph.owns_identity(&self.graph)
            && self.budget.same_owner(graph.budget())
    }
    pub fn retained_bytes(&self) -> Result<usize> {
        Ok(size_of::<Self>()
            + self.index.retained_bytes()?
            + self.routes.retained_bytes()
            + self.lines.capacity() * size_of::<Arc<Line>>()
            + self.lines.iter().map(|l| l.retained_bytes()).sum::<usize>()
            + 4 * size_of::<usize>())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::network::{DriveGraph, GraphBudget, GraphLimits};

    #[test]
    #[ignore = "requires SOP_SURVEY_DATA December 19 Praha"]
    fn december_source_timed_lines_share_credit() -> Result<()> {
        let root = std::path::PathBuf::from(std::env::var("SOP_SURVEY_DATA")?);
        let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json"))?)?);
        let raw = std::fs::read(root.join("buses.json"))?;
        let graph = DriveGraph::default();
        let cache = crate::streaming::Cache::<()>::new(Default::default())?;
        let bytes = READ_LIMIT * 34 + 65536;
        let mut staging = Preparation::new(&cache,cache.reserve_temporary_cpu(bytes).unwrap())?;
        let service = Prepared::prepare_source(index,graph.identity(),graph.budget(),&raw,&||false,&mut staging)?;
        assert_eq!(service.lines.len(),597+101);
        assert!(service.cache_owned_by(&cache));
        let trip = service.lines.last().unwrap().clone();
        drop((service,staging));
        assert_eq!(cache.counts().cpu_bytes,trip.storage_charge());
        drop(trip);
        assert_eq!(cache.counts().cpu_bytes,0);
        Ok(())
    }
    #[test]
    #[ignore = "requires PID edition with the matching CPU-exported bus and stop banks"]
    fn complete_pid_edition_matches_each_trip_and_platform() {
        use crate::models::{bus_service::PreparedBuses, stop_bank::Bank, stop_signs::Expected};
        use crate::timetables::buses::Stops;
        let root = std::path::PathBuf::from(std::env::var_os("SOP_TEST_PID").unwrap());
        let banks = root.parent().unwrap();
        let public = std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").unwrap());
        let index = Arc::new(MapIndex::decode(&std::fs::read(public.join("data/praha_now/index.json")).unwrap()).unwrap());
        let raw = std::fs::read(root.join("buses.json")).unwrap();
        let graph = DriveGraph::with_budget(GraphBudget::new(GraphLimits::default()));
        let service = Prepared::prepare(index, &graph, &raw, &|| false).unwrap();
        let drivers = std::fs::read(public.join("car-drivers.glb")).unwrap();
        let models = PreparedBuses::decode(std::fs::read(banks.join("bus-service-v1.bin")).unwrap().into(), &drivers).unwrap();
        let mut shards = std::array::from_fn(|i| sha256(&std::fs::read(root.join(format!("bus-timetable-{i}.json"))).unwrap()));
        verify_pilot_book(service.source_sha256, &shards).unwrap();
        shards.swap(0, 1);
        assert!(verify_pilot_book(service.source_sha256, &shards).is_err());
        assert_eq!(service.lines.len(), 699);
        assert_eq!(models.metadata.captions.lines_sha256, PID_SHA);
        for (i, line) in service.lines.iter().enumerate() {
            let route = &models.metadata.captions.routes[i];
            assert_eq!(line.reference, route.reference);
            assert_eq!(line.destination, route.to);
            assert_eq!(line.retained_bytes(), line.storage_charge());
            if i >= service.routes.lines.len() {
                let set = models.decode_caption_set(i, &|| false).unwrap();
                assert!(models.owns_set(&set));
                assert!(line.stops.iter().all(|s|s.platform.is_some()));
            }
        }
        let stops = Stops::prepare(&service.routes);
        let manifest = std::fs::read(banks.join("stop-bank-v2/stop-bank-v2.json")).unwrap();
        let expected = |catalog_sha256| Expected {catalog_sha256, routes: &service.routes, stops: &stops};
        let bank = Bank::decode(&manifest, expected(service.source_sha256)).unwrap();
        assert_eq!(bank.signs.len(), 3099);
        let legacy = std::fs::read(public.join("data/praha_now/buses.json")).unwrap();
        assert!(Bank::decode(&manifest, expected(sha256(&legacy))).is_err());
        let mut changed = raw;
        changed.push(b' ');
        assert!(Prepared::prepare(service.index.clone(), &graph, &changed, &|| false).is_err());
    }
    #[test]
    fn complete_actual_praha_feed_is_bounded_owned_and_cancellable() {
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from)
            .unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let root=public.join("data/praha_now");
        let index =
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let bytes = std::fs::read(root.join("buses.json")).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let graph = DriveGraph::with_budget(budget.clone());
        let baseline = budget.usage().bytes;
        let prepared = Prepared::prepare(index.clone(), &graph, &bytes, &|| false).unwrap();
        assert_eq!(prepared.lines.len(), 602);
        assert_eq!(
            prepared
                .routes
                .lines
                .iter()
                .map(|l| l.stops.len())
                .sum::<usize>(),
            7205
        );
        assert_eq!(
            prepared
                .routes
                .lines
                .iter()
                .map(|l| l.path.pts().len())
                .sum::<usize>(),
            78402
        );
        assert_eq!(prepared.lines[152].reference, "176");
        assert_eq!(prepared.lines[152].destination, "Stadion Strahov");
        assert!(prepared.owns(&index, &graph));
        let other = DriveGraph::with_budget(budget.clone());
        assert!(!prepared.owns(&index, &other));
        let copied =
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        assert!(!prepared.owns(&copied, &graph));
        assert!(prepared.retained_bytes().unwrap() < 16 * 1024 * 1024);
        drop(prepared);
        assert_eq!(budget.usage().bytes, baseline);
        let n = std::cell::Cell::new(0);
        assert!(
            Prepared::prepare(index.clone(), &graph, &bytes, &|| {
                let v = n.get();
                n.set(v + 1);
                v > 3
            })
            .is_err()
        );
        assert_eq!(budget.usage().bytes, baseline);
        let tiny = DriveGraph::with_budget(GraphBudget::new(GraphLimits {
            bytes: 1024,
            ..Default::default()
        }));
        assert!(Prepared::prepare(index.clone(), &tiny, &bytes, &|| false).is_err());
        assert_eq!(tiny.budget().usage().bytes, 0);
        // The historical Graph API still owns every escaping route. Its DOM
        // construction uses the SAME Cache, never a second Graph allowance.
        let cache=crate::streaming::Cache::<()>::new(crate::streaming::Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
        let stage_bytes=Prepared::preparation_bound(&bytes).unwrap()+bytes.capacity();
        let staging=Preparation::new(&cache,cache.reserve_temporary_cpu(stage_bytes).unwrap()).unwrap();
        let small=GraphBudget::new(GraphLimits{bytes:32*1024*1024,..Default::default()});
        let current=DriveGraph::with_budget(small.clone());let base=small.usage().bytes;
        let ready=Prepared::prepare_with_staging(index.clone(),current.identity(),&small,&bytes,&||false,&staging).unwrap();
        let retained=small.usage().bytes-base;
        let stops=crate::timetables::buses::Stops::prepare(&ready.routes);
        let stop_credit=small.reserve_memory(stops.retained_bytes()).unwrap();
        assert_eq!(stops.stops.len(),3102);
        let candidate_graph=DriveGraph::with_budget(small.clone());let before=small.usage().bytes;
        let candidate=ready.candidate(&candidate_graph).unwrap();let candidate_bytes=small.usage().bytes-before;
        assert!(Arc::ptr_eq(&ready.routes,&candidate.routes));
        assert!(ready.lines.iter().zip(&candidate.lines).all(|(a,b)|Arc::ptr_eq(a,b)));
        assert!(candidate.owns(&index,&candidate_graph)&&!candidate.owns(&index,&current));
        drop(ready);assert!(small.usage().bytes>=retained+candidate_bytes);
        eprintln!("actual Praha bus Graph retained={retained}, stops={}, candidate={candidate_bytes}, temporaryCache={stage_bytes}, Graph32usage={}",stops.retained_bytes(),small.usage().bytes);
        drop(candidate);drop(stops);drop(stop_credit);
        assert_eq!(small.usage().bytes,base);
        drop(staging);assert_eq!(cache.counts().cpu_bytes,0);
        // Production global catalogue uses the same Cache phase, while Runs
        // still reserve their actual city-Graph plans. A detached Arc<Line>
        // cannot outlive refunded credit, even after both Prepared owners drop.
        let mut staging=Preparation::new(&cache,cache.reserve_temporary_cpu(stage_bytes).unwrap()).unwrap();
        let foreign_cache=crate::streaming::Cache::<()>::new(crate::streaming::Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
        let foreign_credit=foreign_cache.reserve_temporary_cpu(1).unwrap();
        assert!(!staging.same_cache_as(&foreign_credit));
        assert!(Preparation::new(&cache,foreign_credit).is_err());
        let ready=Prepared::prepare_source(index.clone(),current.identity(),&small,&bytes,&||false,&mut staging).unwrap();
        assert!(ready.cache_owned_by(&cache));
        assert!(!ready.cache_owned_by(&foreign_cache));
        assert_eq!(small.usage().bytes,base);
        let catalogue=ready.cache_owned_bytes();
        assert_eq!(cache.counts().cpu_bytes,stage_bytes);
        let stops=crate::timetables::buses::Stops::prepare(&ready.routes);
        let stop_credit=staging.retain(stops.retained_bytes()).unwrap();
        let candidate=ready.candidate(&candidate_graph).unwrap();
        assert!(candidate.cache_owned_by(&cache)&&!candidate.cache_owned_by(&foreign_cache));
        assert!(Arc::ptr_eq(&candidate.routes,&ready.routes));
        assert!(ready.lines.iter().zip(&candidate.lines).all(|(a,b)|Arc::ptr_eq(a,b)&&a.source_sha()==Some(ready.source_sha256)));
        let line=ready.lines[152].clone();let retained_line=line.storage_charge();
        let run=sop_core::buses::Run::new(line.clone(),0.,&small).unwrap();
        let foreign=GraphBudget::new(GraphLimits::default());
        assert!(sop_core::buses::Run::new(line.clone(),0.,&foreign).is_err());
        drop(staging);assert_eq!(cache.counts().cpu_bytes,catalogue+stop_credit.bytes());
        eprintln!("actual Source catalogue Cache={catalogue}, stops={}, current/candidate Arc data shared, RunGraph={}, ColdGround304MiB={}, Cache768MiB={}",stop_credit.bytes(),small.usage().bytes,318767104usize,768*1024*1024usize);
        drop(ready);drop(candidate);drop(stops);drop(stop_credit);
        assert_eq!(cache.counts().cpu_bytes,retained_line);
        drop(line);assert_eq!(cache.counts().cpu_bytes,retained_line,"escaped Run retains its true Line credit");
        drop(run);assert_eq!(cache.counts().cpu_bytes,0);assert_eq!(small.usage().bytes,base);
        let mut staging=Preparation::new(&cache,cache.reserve_temporary_cpu(stage_bytes).unwrap()).unwrap();
        let calls=std::cell::Cell::new(0);
        assert!(Prepared::prepare_source(index,current.identity(),&small,&bytes,&||{let n=calls.get();calls.set(n+1);n>3},&mut staging).is_err());
        assert_eq!(cache.counts().cpu_bytes,staging.bytes());drop(staging);assert_eq!(cache.counts().cpu_bytes,0);
    }
}
