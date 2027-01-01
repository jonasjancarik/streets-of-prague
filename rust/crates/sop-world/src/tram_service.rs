//! Cold Source route descriptors. No actors or timetable RNG are drawn.
use crate::{MapIndex, asset_hash::sha256, timetables::TramDocument};
use anyhow::{Context, Result, ensure};
use sop_core::{
    network::{GraphBudget, GraphMemory},
    trams::Line,
};
use std::{mem::size_of, sync::Arc};
pub const LINE_INDEX: usize = 14;
pub const REFERENCE: &str = "15";
/// Same opaque, Cache-authenticated exclusive preparation owner as the other
/// Source transit catalogue; no second account or mutable service state.
pub use crate::bus_service::Preparation;
// Curved track geometry shared with the rail ribbons takes ~3.4 MB for Praha.
pub const READ_LIMIT: usize = 4 * 1024 * 1024;
enum Storage{Graph(GraphMemory),Cache(crate::streaming::TemporaryCpu)}
pub struct PreparedService {
    pub index: Arc<MapIndex>,
    pub line: Arc<Line>,
    pub lines: Vec<Arc<Line>>,
    pub population_capacity: usize,
    pub source_sha256: [u8; 32],
    pub source_bytes: usize,
    storage: Storage,
}
impl PreparedService {
    /// Scale DOM storage with the input limit. Keep the existing 32 MiB
    /// construction allowance for typed routes (about 10 MiB for Praha).
    /// The actual joint invoice is checked before any route is cloned.
    pub fn source_worker_bound(index:&MapIndex)->Result<usize>{
        (READ_LIMIT*32+32*1024*1024+2*65536).checked_add(index.retained_bytes()?).and_then(|n|n.checked_add(64*(size_of::<Line>()+4*size_of::<usize>()))).context("tram catalogue bounded cold invoice")
    }
    pub fn preparation_bound(bytes:&[u8])->Result<usize>{
        ensure!(bytes.len()<=READ_LIMIT,"tram actual source byte bound");
        bytes.len().checked_mul(32).and_then(|n|n.checked_add(65536)).context("tram actual DOM/input invoice")
    }
    /// Decode the SAME complete document under already authenticated real
    /// Cache credit. Before any route clone, retain DOM+all construction quotes
    /// simultaneously; every escaping Line owns its own exclusive slice.
    pub fn prepare_all_source(index:Arc<MapIndex>,bytes:&[u8],expected_sha:[u8;32],staging:&mut Preparation,cancel:&impl Fn()->bool)->Result<Arc<Self>>{
        ensure!(!cancel()&&index.area=="praha"&&sha256(bytes)==expected_sha,"tram Source map/feed/cancellation");
        let dom=Self::preparation_bound(bytes)?;ensure!(staging.bytes()>=dom,"tram actual Cache DOM staging credit");
        let document=crate::timetables::parse_trams(bytes,Default::default())?;
        let count=document.lines().len();ensure!(count>0&&count<=64,"complete tram route count");
        let base=index.retained_bytes()?.checked_add(size_of::<Self>()).and_then(|n|n.checked_add(count*size_of::<Arc<Line>>()+4*size_of::<usize>())).context("tram Source catalogue header invoice")?;
        let mut whole=dom.checked_add(base).context("tram Source joint invoice")?;
        for route in 0..count{whole=whole.checked_add(route_bound(&document,route)?).context("tram Source joint route invoice")?;}
        ensure!(whole<=staging.bytes(),"tram actual DOM/current-candidate/immutable construction credit: {whole} B required, {} B paid",staging.bytes());
        let storage=Storage::Cache(staging.retain(base)?);let mut lines=Vec::with_capacity(count);let mut capacity=0usize;
        for route in 0..count{
            ensure!(!cancel(),"tram service cancelled");
            let line=prepare_route_with(&document,route,|reference,colour,from,to,points,stops,turns,limits,ends,timetable|{
                let bytes=Line::storage_bytes(&reference,&colour,&from,&to,&points,&stops,&turns,&limits)?.checked_add(2*size_of::<usize>()).context("tram Source Arc invoice")?;
                ensure!(bytes<=route_bound(&document,route)?,"tram actual route allocation exceeds preflight");
                Ok(Line::prepare_source(reference,colour,from,to,points,stops,turns,limits,ends,timetable,staging.retain(bytes)?.into_core(),expected_sha)?)
            })?;
            capacity=capacity.checked_add(line.maximum_population()?).context("tram population overflow")?;ensure!(capacity<=sop_core::trams::MAX_TRAMS,"complete tram population bound");lines.push(line);
        }
        ensure!(!cancel(),"tram service cancelled");let line=lines[0].clone();
        Ok(Arc::new(Self{index,line,lines,population_capacity:capacity,source_sha256:expected_sha,source_bytes:bytes.len(),storage}))
    }
    pub fn cache_owned_bytes(&self)->usize{match &self.storage{Storage::Cache(memory)=>memory.bytes()+self.lines.iter().map(|l|l.storage_charge()).sum::<usize>(),Storage::Graph(_)=>0}}
    pub fn cache_owned_by<T>(&self,cache:&crate::streaming::Cache<T>)->bool{match &self.storage{Storage::Cache(credit)=>cache.owns_temporary_cpu(credit)&&self.lines.iter().all(|l|l.source_credit_matches(credit.core_lease(),self.source_sha256)),Storage::Graph(memory)=>{let _=memory.bytes();false}}}
    pub fn retained_bytes(&self) -> Result<usize> {
        Ok(size_of::<Self>()
            + self.index.retained_bytes()?
            + self
                .lines
                .iter()
                .map(|l| l.retained_bytes() + 2 * size_of::<usize>())
                .sum::<usize>()
            + self.lines.capacity() * size_of::<Arc<Line>>()
            + 4 * size_of::<usize>())
    }
    pub fn owns_map(&self, index: &Arc<MapIndex>) -> bool {
        Arc::ptr_eq(&self.index, index)
    }
    /// Caller reserves bounded IO/DOM staging before decoding the document and
    /// retains actual input/map pins through worker completion/cancellation.
    pub fn prepare(
        index: Arc<MapIndex>,
        document: &TramDocument,
        bytes: &[u8],
        budget: &GraphBudget,
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        ensure!(
            document
                .lines()
                .get(LINE_INDEX)
                .is_some_and(|l| l["ref"] == REFERENCE),
            "real line15 absent"
        );
        Self::selected(index, document, bytes, budget, cancel, &[LINE_INDEX])
    }
    pub fn prepare_all(
        index: Arc<MapIndex>,
        document: &TramDocument,
        bytes: &[u8],
        budget: &GraphBudget,
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        let count = document.lines().len();
        ensure!(count > 0 && count <= 64, "complete tram route count");
        let order = std::array::from_fn::<_, 64, _>(|i| i);
        Self::selected(index, document, bytes, budget, cancel, &order[..count])
    }
    fn selected(
        index: Arc<MapIndex>,
        document: &TramDocument,
        bytes: &[u8],
        budget: &GraphBudget,
        cancel: &impl Fn() -> bool,
        order: &[usize],
    ) -> Result<Arc<Self>> {
        ensure!(!cancel(), "tram service cancelled");
        ensure!(bytes.len() <= READ_LIMIT, "tram actual source byte bound");
        let map = budget.reserve_memory(
            index.retained_bytes()?
                + size_of::<Self>()
                + order.len() * (size_of::<Arc<Line>>() + 2 * size_of::<usize>())
                + 2 * size_of::<usize>(),
        )?;
        let mut lines = Vec::with_capacity(order.len());
        let mut capacity = 0usize;
        for &route in order {
            ensure!(!cancel(), "tram service cancelled");
            let line = prepare_route(document, route, budget)?;
            capacity = capacity
                .checked_add(line.maximum_population()?)
                .context("tram population overflow")?;
            ensure!(
                capacity <= sop_core::trams::MAX_TRAMS,
                "complete tram population bound"
            );
            lines.push(line);
        }
        ensure!(!cancel(), "tram service cancelled");
        let line = lines[0].clone();
        Ok(Arc::new(Self {
            index,
            line,
            lines,
            population_capacity: capacity,
            source_sha256: sha256(bytes),
            source_bytes: bytes.len(),
            storage: Storage::Graph(map),
        }))
    }
}

/// Allocation-free bound over the validated DOM. Every input Vec is created
/// with its authored length below (never geometric collect growth). Two times
/// that requested capacity covers the checked actual capacity before escape;
/// the existing256B/halt construction bound includes input rows, sorting and
/// final Halt storage. Strings move into the Line rather than being cloned twice.
fn route_bound(document:&TramDocument,route:usize)->Result<usize>{
    let l=document.lines().get(route).context("actual tram route absent")?;
    let array=|key:&str|l[key].as_array().with_context(||format!("tram actual {key}"));
    let pts=array("pts")?;let stops=array("stops")?;let turns=array("turns")?;let limits=array("speed")?;
    ensure!(pts.len()<=16384&&stops.len()+turns.len()<=2048&&limits.len()<=16384,"tram actual route quote bounds");
    let mut bytes=size_of::<Line>()+pts.len()*48+(stops.len()+turns.len())*512+limits.len()*32+2*size_of::<usize>();
    let mut text=|v:&serde_json::Value|->Result<()>{let s=v.as_str().context("tram source text")?;ensure!(s.len()<=4096,"tram source text limit");bytes=bytes.checked_add(s.len()).context("tram Source string invoice")?;Ok(())};
    for k in ["ref","from","to"]{text(&l[k])?;}if let Some(c)=l.get("colour").filter(|c|!c.is_null()){text(c)?;}
    for s in stops{text(&s[1])?;if let Some(p)=s.get(2).filter(|p|!p.is_null()){text(p)?;}}
    for t in turns{text(&t["where"])?;}
    Ok(bytes)
}
fn prepare_route(document: &TramDocument, route: usize, budget: &GraphBudget) -> Result<Arc<Line>> {
    prepare_route_with(document,route,|reference,colour,from,to,points,stops,turns,limits,ends,timetable|Ok(Arc::new(Line::prepare(budget,reference,colour,from,to,points,stops,turns,limits,ends,timetable)?)))
}
#[allow(clippy::type_complexity,reason="One original extraction feeds either genuine immutable storage owner")]
fn prepare_route_with(document:&TramDocument,route:usize,prepare:impl FnOnce(String,Option<String>,String,String,Vec<sop_core::network::Point>,Vec<(f64,String,Option<String>)>,Vec<(f64,f64,String)>,Vec<(f64,f64)>,[f64;2],sop_core::timetables::TramTimetable)->Result<Arc<Line>>)->Result<Arc<Line>>{
    let l = document
        .lines()
        .get(route)
        .context("actual tram route absent")?;
    let text = |v: &serde_json::Value| -> Result<String> {
        let s = v.as_str().context("tram source text")?;
        ensure!(s.len() <= 4096, "tram source text limit");
        Ok(s.into())
    };
    let number = |v: &serde_json::Value| -> Result<f64> {
        v.as_f64()
            .filter(|v| v.is_finite())
            .context("tram source finite number")
    };
    let pts = l["pts"].as_array().context("tram actual path")?;
    ensure!(pts.len() <= 16384, "tram actual path budget");
    let mut points=Vec::with_capacity(pts.len());ensure!(points.capacity()<=pts.len()*2,"tram actual path allocation");
    for p in pts{points.push([number(&p[0])?,number(&p[1])?]);}
    let stops = l["stops"].as_array().context("tram actual stops")?;
    ensure!(stops.len() <= 2048, "tram actual stop budget");
    let mut owned_stops=Vec::with_capacity(stops.len());ensure!(owned_stops.capacity()<=stops.len()*2,"tram actual stops allocation");
    for h in stops{owned_stops.push((number(&h[0])?,text(&h[1])?,h.get(2).filter(|p|!p.is_null()).map(&text).transpose()?));}
    let stops=owned_stops;
    let turns = l["turns"].as_array().context("tram actual turns")?;
    ensure!(turns.len() <= 2048, "tram turn budget");
    let mut owned_turns=Vec::with_capacity(turns.len());ensure!(owned_turns.capacity()<=turns.len()*2,"tram actual turns allocation");
    for t in turns{owned_turns.push((number(&t["at"])?,number(&t["to"])?,text(&t["where"])?));}
    let turns=owned_turns;
    let speeds = l["speed"].as_array().context("tram actual speed limits")?;
    ensure!(speeds.len() <= 16384, "tram speed budget");
    let mut limits=Vec::with_capacity(speeds.len());ensure!(limits.capacity()<=speeds.len()*2,"tram actual speeds allocation");
    for p in speeds{limits.push((number(&p[0])?,number(&p[1])?));}
    let line = prepare(
        text(&l["ref"])?,
        l.get("colour")
            .filter(|p| !p.is_null())
            .map(&text)
            .transpose()?,
        text(&l["from"])?,
        text(&l["to"])?,
        points,
        stops,
        turns,
        limits,
        [number(&l["ends"][0])?, number(&l["ends"][1])?],
        document.timetable(route)?,
    )?;
    Ok(line)
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        clock::Clock,
        money::{PidRide, Wallet},
        network::NetworkError,
        traffic::{CarKey, Obstacle},
        trams::{Ride, Scene, Service, WorldSteps},
    };
    struct Empty;
    #[test]
    #[ignore="requires actual complete Praha lines; SOP_NATIVE_DATA"]
    fn actual_shared_tram_catalogue_cache_slices_preserve_all37_and442_and_last_drop()->Result<()>{
        use crate::streaming::{Budget,Cache};
        use sop_core::network::{GraphLimits,GraphBudget};
        let root=std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").context("actual Praha data")?);
        let index=Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json"))?)?);let bytes=std::fs::read(root.join("lines.json"))?;let sha=sha256(&bytes);
        assert_eq!(bytes.len(),986478);assert_eq!(sha,[0x7a,0x03,0xcd,0x48,0x2a,0x0f,0x20,0xf4,0x37,0x3d,0xb2,0x04,0xcb,0x29,0x71,0x4c,0xb0,0x92,0xd7,0x4a,0x4d,0x1f,0x1d,0x34,0xfa,0xb5,0x48,0xb4,0xe8,0x72,0x27,0xf4]);
        let document=crate::timetables::parse_trams(&bytes,Default::default())?;let legacy_graph=GraphBudget::new(Default::default());
        let legacy=PreparedService::prepare_all(index.clone(),&document,&bytes,&legacy_graph,&||false)?;
        let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024,..Default::default()})?;
        // Frozen R192 current Cache includes the complete live Bus/City/Scene,
        // donors, models and page owners. It is an invoice replay, not newly
        // constructed actors. Old owners remain paid through every phase.
        let old=cache.reserve_temporary_cpu(579_342_647).context("R192 current owner invoice")?;
        let cold=PreparedService::source_worker_bound(&index)?;
        let mut staging=Preparation::new(&cache,cache.reserve_temporary_cpu(cold).context("catalogue cold current overlap")?)?;
        let source=PreparedService::prepare_all_source(index.clone(),&bytes,sha,&mut staging,&||false)?;
        assert!(source.owns_map(&index)&&source.cache_owned_by(&cache));assert_eq!(source.lines.len(),37);assert_eq!(source.population_capacity,442);
        for(a,b)in legacy.lines.iter().zip(&source.lines){
            assert_eq!((&a.reference,&a.colour,&a.from,&a.to),(&b.reference,&b.colour,&b.from,&b.to));assert_eq!(a.points,b.points);assert_eq!(a.stations,b.stations);assert_eq!(a.angles,b.angles);assert_eq!(a.length.to_bits(),b.length.to_bits());assert_eq!(a.ends,b.ends);assert_eq!(a.limits,b.limits);assert_eq!(a.halts.len(),b.halts.len());
            for(a,b)in a.halts.iter().zip(&b.halts){assert_eq!((a.station.to_bits(),&a.name,&a.platform,a.dwell.to_bits(),a.to.map(f64::to_bits)),(b.station.to_bits(),&b.name,&b.platform,b.dwell.to_bits(),b.to.map(f64::to_bits)));}
            assert_eq!(a.maximum_population()?,b.maximum_population()?);
        }
        let retained=source.cache_owned_bytes();assert_eq!(retained,source.retained_bytes()?,"the outer and retained MapIndex Arc headers are both paid");drop(staging);
        assert_eq!(cache.counts().cpu_bytes,old.bytes()+retained);
        let graph_room=GraphLimits{bytes:32*1024*1024,..Default::default()};let current=GraphBudget::new(graph_room);let candidate=GraphBudget::new(graph_room);
        let candidate_credit=cache.reserve_temporary_cpu(33_554_448).context("second genuine City Graph")?;
        let clock=Clock{t:43200.,linked_time:false};let mut draws=[0;2];
        let one=Service::new_all(source.lines.clone(),&current,&clock,&mut||{draws[0]+=1;0.5})?;
        let two=Service::new_all(source.lines.clone(),&candidate,&clock,&mut||{draws[1]+=1;0.5})?;
        assert_eq!(draws[0],draws[1]);assert_eq!(one.actors().len(),271);assert_eq!(two.actors().len(),271);assert!(!current.same_owner(&candidate));
        // Same sole SourceJob phases: full176MiB ground finishes before a
        // candidate Scene/view is allocated. No future old-owner refund.
        let ground=cache.reserve_temporary_cpu(176*1024*1024).context("current+candidateGraph+catalogue+fullGround")?;drop(ground);
        let other=cache.reserve_temporary_cpu(12*1024*1024).context("existing candidate view/owned/header envelope")?;
        let scene=cache.reserve_temporary_cpu(152_124_960).context("second full Scene after ground")?;
        let joint_head=cache.cpu_headroom();drop((scene,other,candidate_credit,two,one));
        let escaped=source.lines[9].clone();let escaped_bytes=escaped.storage_charge();drop(source);assert_eq!(cache.counts().cpu_bytes,old.bytes()+escaped_bytes);
        drop(escaped);assert_eq!(cache.counts().cpu_bytes,old.bytes());
        let foreign=Cache::<()>::new(Budget::default())?;let wrong=foreign.reserve_temporary_cpu(cold).context("foreign fixture loan")?;assert!(Preparation::new(&cache,wrong).is_err());assert_eq!(foreign.counts().cpu_bytes,0);
        let mut stage=Preparation::new(&cache,cache.reserve_temporary_cpu(cold).context("cancellation loan")?)?;let before=cache.counts().cpu_bytes;
        assert!(PreparedService::prepare_all_source(index.clone(),&bytes,[0;32],&mut stage,&||false).is_err());assert_eq!(cache.counts().cpu_bytes,before);
        assert!(PreparedService::prepare_all_source(index.clone(),&bytes,sha,&mut stage,&||true).is_err());assert_eq!(cache.counts().cpu_bytes,before);
        drop(stage);let mut insufficient=Preparation::new(&cache,cache.reserve_temporary_cpu(PreparedService::preparation_bound(&bytes)?).context("DOM-only negative")?)?;
        assert!(PreparedService::prepare_all_source(index.clone(),&bytes,sha,&mut insufficient,&||false).is_err());drop(insufficient);
        let mut stage=Preparation::new(&cache,cache.reserve_temporary_cpu(cold).context("partial cancellation loan")?)?;let calls=std::cell::Cell::new(0);
        assert!(PreparedService::prepare_all_source(index,&bytes,sha,&mut stage,&||{let n=calls.get();calls.set(n+1);n>2}).is_err());drop(stage);assert_eq!(cache.counts().cpu_bytes,old.bytes());
        eprintln!("actual tram catalogue routes=37 capacity=442 cold={cold} dom={} retained={retained} Line={} PreparedService={} Preparation={} joint_current_candidate_scene_head={joint_head}",PreparedService::preparation_bound(&bytes)?,size_of::<Line>(),size_of::<PreparedService>(),size_of::<Preparation>());
        drop(old);assert_eq!(cache.counts().cpu_bytes,0);Ok(())
    }
    impl Scene for Empty {
        fn seen(&self, _: [f64; 2]) -> bool {
            false
        }
        fn near(
            &self,
            _: [f64; 2],
            _: f64,
            _: &mut dyn FnMut(Obstacle, [f64; 2]) -> Result<(), NetworkError>,
        ) -> Result<(), NetworkError> {
            Ok(())
        }
        fn car(&self, _: CarKey) -> Result<sop_core::trams::CarInfo, NetworkError> {
            Err(NetworkError::Invalid("no actual car in CPU source case"))
        }
    }
    #[test]
    fn actual_line15_source_population_far_steps_and_rider_readiness_are_preserved() {
        // Replay the same timetable as the catalogue test when a fixture
        // is supplied. Newer service dates can have a different fleet.
        let root = std::env::var_os("SOP_NATIVE_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")
            });
        let index =
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let bytes = std::fs::read(root.join("lines.json")).unwrap();
        let doc = crate::timetables::parse_trams(&bytes, Default::default()).unwrap();
        let budget = GraphBudget::new(Default::default());
        let ready =
            PreparedService::prepare(index.clone(), &doc, &bytes, &budget, &|| false).unwrap();
        assert!(ready.owns_map(&index));
        assert_eq!(ready.line.reference, "15");
        assert_eq!(ready.line.halts.len(), 56);
        let mut clock = Clock {
            t: 43200.,
            linked_time: false,
        };
        let mut draws = 0;
        let mut random = || {
            draws += 1;
            0.5
        };
        let mut service = Service::new(ready.line.clone(), &budget, &clock, &mut random).unwrap();
        assert_eq!(
            service.actors().len(), 9,
            "line 15 replay requires the 7a03cd48 timetable via SOP_NATIVE_DATA (loaded {})",
            root.display()
        );
        for _ in 0..600 {
            clock.advance(1. / 60.);
            service
                .update(
                    &clock,
                    1. / 60.,
                    [-4191.7086831193865, 2248.0276864637276],
                    650.,
                    &Empty,
                    false,
                    &mut random,
                )
                .unwrap();
        }
        assert_eq!(draws, 19);
        // One actual Source Trams execution, same selected line and 600 ordinary
        // steps. No browser oracle corpus or native placement is constructed.
        for (i, speed, station, halt) in [
            (0, 11.137499999999994, 1763.607902899872, 4),
            (2, 8.333333333333334, 8582.612097832658, 17),
            (8, 1.3017780082850654, 29033.791046642684, 52),
        ] {
            let v = &service.actors()[i];
            assert!((v.speed - speed).abs() < 1e-7);
            assert!((v.station - station).abs() < 1e-7);
            assert_eq!(v.halt, halt);
            assert_eq!(v.kind.name(), "T3");
            assert!(!v.rider);
        }
        let p = service.actors()[0].parts[1];
        assert_eq!(
            Ride::boardable(&service, [p.x, p.y]),
            None,
            "no actual published model may be replaced by a readiness bool"
        );
        assert!(
            Ride::default()
                .board(&mut service, sop_core::trams::TramId(0))
                .is_err()
        );
        let used = budget.usage().bytes;
        let mut board = sop_core::trams::board::Board::new(ready.line.clone(), &budget).unwrap();
        let halt = ready
            .line
            .halts
            .iter()
            .find(|h| h.name == "Újezd" && h.platform.as_deref() == Some("B"))
            .unwrap();
        let at = ready.line.at(halt.station);
        board.update(&service, 0.25, [at.x, at.y], true).unwrap();
        assert_eq!(board.selected().unwrap().1.name, "Újezd");
        assert!(board.rows().len() <= 12);
        assert!(board.rows().windows(2).all(|p| p[0].eta <= p[1].eta));
        board.update(&service, 0.25, [at.x, at.y], false).unwrap();
        assert!(board.selected().is_none());
        drop(board);
        assert_eq!(
            budget.usage().bytes,
            used,
            "real stop board releases its exact graph-owned capacity"
        );
        let steps = WorldSteps::new(1. / 60., 6., false).unwrap();
        assert_eq!(steps.count, 6);
        assert!(steps.dt <= 1. / 60.);
        assert_eq!(steps.real_dt, 1. / 60.);
        let mut wallet = Wallet::default();
        let mut pid = PidRide::default();
        pid.board(&mut wallet, clock.t);
        pid.update(steps.real_dt);
        assert!((pid.left - (10. - 1. / 60.)).abs() < 1e-12);
        assert_eq!(WorldSteps::new(1. / 60., 12., true).unwrap().count, 0);
        // Same actual document, one global Source owner: raw route order is not
        // public-ref deduplication (3 and22 each have two genuine route variants).
        let before_all = budget.usage().bytes;
        let all =
            PreparedService::prepare_all(index.clone(), &doc, &bytes, &budget, &|| false).unwrap();
        assert_eq!(all.lines.len(), 37);
        assert_eq!(all.population_capacity, 442);
        assert_eq!(all.lines.iter().filter(|l| l.reference == "3").count(), 2);
        assert_eq!(all.lines.iter().map(|l| l.halts.len()).sum::<usize>(), 2552);
        let mut count = 0;
        let fleet = Service::new_all(all.lines.clone(), &budget, &clock, &mut || {
            count += 1;
            0.5
        })
        .unwrap();
        assert_eq!(fleet.actors().len(), 271);
        assert_eq!(count, 579);
        // Same cold transaction used by native startup/load: a discarded
        // candidate never adopts its constructor stream into the live session.
        let live = sop_core::random::SessionRandom::default();
        let mut candidate = live;
        let candidate_fleet =
            Service::new_all(all.lines.clone(), &budget, &clock, &mut || candidate.draw()).unwrap();
        assert_eq!(candidate.draws(), 579);
        assert_eq!(live.draws(), 0);
        drop(candidate_fleet);
        let mut refused = live;
        let tiny = GraphBudget::new(sop_core::network::GraphLimits {
            bytes: 1,
            ..Default::default()
        });
        assert!(
            Service::new_all(all.lines.clone(), &tiny, &clock, &mut || refused.draw()).is_err()
        );
        assert_eq!(
            refused.draws(),
            0,
            "resource refusal precedes Source constructor draws"
        );
        let mut expected = live;
        for _ in 0..579 {
            expected.draw();
        }
        assert_eq!(
            candidate.draw(),
            expected.draw(),
            "next startup constructor receives the actual continued stream"
        );
        let mut platforms =
            sop_core::trams::board::Board::new_all(all.lines.clone(), &budget).unwrap();
        let halt = all.lines[14]
            .halts
            .iter()
            .find(|h| h.name == "Újezd" && h.platform.as_deref() == Some("B"))
            .unwrap();
        let at = all.lines[14].at(halt.station);
        platforms.update(&fleet, 0.25, [at.x, at.y], true).unwrap();
        assert_eq!(platforms.selected().unwrap().1.name, "Újezd");
        assert!(platforms.rows().iter().all(|r| r.route < 37));
        assert!(
            platforms.rows().iter().any(|r| r.route != 14),
            "the real platform board must include other genuine services"
        );
        drop(platforms);
        assert!(
            fleet
                .actors()
                .windows(2)
                .all(|a| a[0].line <= a[1].line && a[0].id.0 + 1 == a[1].id.0)
        );
        assert!(
            fleet.retained_bytes() < 2 * 1024 * 1024,
            "spatial pool must scale with real cells, not buckets squared"
        );
        drop(fleet);
        drop(all);
        assert_eq!(budget.usage().bytes, before_all);
        let cancel_calls = std::cell::Cell::new(0);
        assert!(
            PreparedService::prepare_all(index.clone(), &doc, &bytes, &budget, &|| {
                let n = cancel_calls.get();
                cancel_calls.set(n + 1);
                n > 1
            })
            .is_err()
        );
        assert_eq!(
            budget.usage().bytes,
            before_all,
            "canceled partial route preparation must retire its actual charges"
        );
        drop(service);
        drop(ready);
        assert_eq!(
            budget.usage().bytes,
            0,
            "line/map/actors retain their actual graph charges only while owned"
        );
    }
}
