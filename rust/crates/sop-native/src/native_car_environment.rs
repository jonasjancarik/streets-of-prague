//! Native inputs of the Source car environment atlas.
//!
//! - main.ts: `setCentre(Old Town Square)`, `NEAR_WATER`, and
//!   `carPool.area = (x, y) => kindAt(x, y, districts.at(x, y)?.name ?? null,
//!   NEAR_WATER.some(world.waterAt))`.
//! - districts.ts: `data/<area>/districts.json` is fetched once; until it is
//!   in (or when the area has none) every place has no district.
//! - car.ts `CarPool.areaOf`: a body keeps its kind until it has moved 25 m.
//!
//! The kind rides in each body's lamp flags (`AREA_STEP` 256), exactly as
//! Source packs `paint.w`. Gameplay, saves and physics never read it.
use anyhow::{Context,Result};
use sop_core::play::Ground;
use sop_render::car_environment::frame::{self as env, AreaCache, District, Districts};
use std::sync::mpsc;

/// Key of the Original Hatch (not a city identity; city keys are
/// `CityActorId::encoded`, which never reaches this value).
pub const ORIGINAL_HATCH: u64 = u64::MAX;
/// Source reads at most this much of districts.json (the close-facade
/// caption reader uses the same cap).
pub const DISTRICT_BYTES: usize = 1024 * 1024;
pub const SOURCE_COLD_BYTES:usize=32*1024*1024;
const STAGE_ERROR_BYTES:usize=4096;
// Bounded raw current/growth +16x JSON +final districts/cache and the
// actual owner/channel/transport metadata allowance, before allocation.
pub const SOURCE_COLD_FIXED:usize=18*DISTRICT_BYTES+env::MAX_DISTRICT_BYTES
    +AreaCache::capacity_bytes(env::AREA_CAPACITY)+2*size_of::<CarAreas>()+64*1024;
const _:()=assert!(SOURCE_COLD_FIXED<SOURCE_COLD_BYTES);

pub struct CarAreas {
    cache: AreaCache,
    districts: Districts,
    titles: env::titles::Titles,
    place_query: Option<[f64;2]>,
    centre: [f64; 2],
    centred: bool,
    pending: Option<mpsc::Receiver<Result<Option<Districts>>>>,
    pending_result:Option<Result<Option<Districts>>>,
    /// None: not asked yet; Some(false): the area has no districts.json.
    present: Option<bool>,
    error: Option<String>,
    /// The last per-picture staging failure (the picture keeps the previous frame).
    stage_error: Option<String>,
    parking_memory:Option<sop_world::streaming::TemporaryCpu>,
    source_memory:Option<sop_world::streaming::TemporaryCpu>,funding_wait:bool,stage_error_refused:bool,
}
#[cfg(not(target_arch="wasm32"))]
pub(super) struct CacheHandoff{source:Option<sop_world::streaming::TemporaryCpu>,parking:Option<sop_world::streaming::TemporaryCpu>}
#[derive(serde::Deserialize)]
struct Row {
    #[serde(default)]
    name: String,
    #[serde(rename = "box")]
    bounds: [f64; 4],
    rings: Vec<Vec<f64>>,
}
#[derive(serde::Deserialize)]
struct File {
    #[serde(default)]
    districts: Vec<Row>,
}
pub fn decode(raw: &[u8]) -> Result<Districts> {
    anyhow::ensure!(raw.len() <= DISTRICT_BYTES, "Source district bytes");
    let file: File = serde_json::from_slice(raw)?;
    Districts::new(
        file.districts
            .into_iter()
            .map(|r| District {
                name: r.name,
                bounds: r.bounds,
                rings: r.rings,
            })
            .collect(),
    )
}
impl CarAreas {
    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn prepare_cache_handoff<T>(&self,cache:&sop_world::streaming::Cache<T>)->Result<CacheHandoff>{
        anyhow::ensure!(self.pending.is_none()&&self.pending_result.is_none(),"district worker acknowledgement pending; old Cache retained");
        let source=if let Some(old)=self.source_memory.as_ref().filter(|m|!cache.owns_temporary_cpu(m)){
            let cache_bytes=if self.parking_memory.is_some(){self.cache.retained_bytes()}else{0};
            // Prepaid-but-not-started still owes the genuine bounded decoder.
            // Only a completed/acknowledged result may use retained bytes.
            let bytes=if self.present.is_none(){SOURCE_COLD_BYTES}else{self.retained_bytes()-cache_bytes+2*STAGE_ERROR_BYTES-self.stage_error.as_ref().map_or(0,String::capacity)};
            anyhow::ensure!(bytes<=old.bytes(),"retained Source car areas ownership");
            Some(cache.reserve_temporary_cpu(bytes).context("incoming Cache retained Source car areas")?)
        }else{None};
        let parking=if self.parking_memory.as_ref().is_some_and(|m|!cache.owns_temporary_cpu(m)){
            Some(cache.reserve_temporary_cpu(self.cache.retained_bytes()+64).context("incoming Cache retained grown car-area vector")?)
        }else{None};
        Ok(CacheHandoff{source,parking})
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn publish_cache_handoff(&mut self,handoff:CacheHandoff){if let Some(memory)=handoff.source{self.source_memory=Some(memory);}
        if let Some(memory)=handoff.parking{self.parking_memory=Some(memory);}}
    pub fn deferred()->Self{
        Self {
            cache: AreaCache::deferred(),
            districts: Districts::default(),
            titles: Default::default(),
            place_query: None,
            centre: [0., 0.],
            centred: false,
            pending: None,pending_result:None,
            present: None,
            error: None,
            stage_error: None,
            parking_memory:None,source_memory:None,funding_wait:false,stage_error_refused:false,
        }
    }
    pub fn new()->Result<Self>{let mut state=Self::deferred();state.cache=AreaCache::new()?;state.titles.reserve()?;Ok(state)}
    /// Called only with this Source scene's actual Cache, before allocating
    /// its initial cache or cloning/reading the district request. Refusal leaves
    /// the deferred owner untouched and the caller retries the same load path.
    pub fn prepare_source<T>(&mut self,cache:&sop_world::streaming::Cache<T>,url_bytes:usize)->Result<bool>{
        if let Some(memory)=&self.source_memory{anyhow::ensure!(cache.owns_temporary_cpu(memory),"foreign Source car areas Cache");return Ok(true);}
        anyhow::ensure!(url_bytes.checked_mul(4).and_then(|n|n.checked_add(SOURCE_COLD_FIXED)).is_some_and(|n|n<=SOURCE_COLD_BYTES),"Source district cold input invoice");
        let Some(memory)=cache.reserve_temporary_cpu(SOURCE_COLD_BYTES)else{self.funding_wait=true;return Ok(false);};
        self.titles.reserve()?;
        self.cache.reserve_capacity(env::AREA_CAPACITY)?;self.source_memory=Some(memory);self.funding_wait=false;Ok(true)
    }
    fn settle_source_memory(&mut self){
        if self.pending.is_some()||self.present.is_none(){return;}
        let cache=if self.parking_memory.is_some(){self.cache.retained_bytes()}else{0};
        let bytes=self.retained_bytes()-cache+2*STAGE_ERROR_BYTES-self.stage_error.as_ref().map_or(0,String::capacity);
        if let Some(memory)=self.source_memory.as_mut()&&memory.shrink_to(bytes).is_err(){self.stage_error_refused=true;}
    }
    /// main.ts `setCentre`: the Old Town Square in this map's projection.
    pub fn set_centre(&mut self, index: &sop_world::MapIndex) -> Result<()> {
        let [lon, lat] = env::OLD_TOWN_SQUARE;
        self.centre = index.projection()?.to_local(lon, lat)?;
        self.centred = true;
        Ok(())
    }
    /// One actual loader request; the App supplies its existing async transport.
    /// A second request is refused while the same result is pending or installed.
    pub fn begin_load(&mut self) -> Option<mpsc::Sender<Result<Option<Districts>>>> {
        if self.present.is_some() || self.pending.is_some() || self.pending_result.is_some() { return None; }
        let (send, receive)=mpsc::channel();
        self.pending=Some(receive);
        Some(send)
    }
    pub fn record_stage(&mut self,result:Result<()>){
        let Err(error)=result else{self.stage_error=None;self.stage_error_refused=false;return;};
        if self.source_memory.is_none(){self.stage_error=Some(format!("{error:#}"));return;}
        // Both prior and new bounded buffers were prepaid before this format.
        let mut next=String::new();
        if next.try_reserve_exact(STAGE_ERROR_BYTES).is_err(){self.stage_error_refused=true;return;}
        let mut writer=StageWriter{value:&mut next};
        if std::fmt::write(&mut writer,format_args!("{error:#}")).is_err(){self.stage_error_refused=true;return;}
        self.stage_error=Some(next);self.stage_error_refused=false;
    }
    /// Same Source load result without a thread channel when an existing
    /// owned async constructor already awaits the transport itself.
    #[cfg(target_arch="wasm32")]
    pub fn install_loaded(&mut self,result:Result<Option<Districts>>)->Result<()>{
        anyhow::ensure!(self.present.is_none()&&self.pending.is_none()&&self.pending_result.is_none(),"one Source district publication");
        self.accept_loaded(result);Ok(())
    }
    fn accept_loaded(&mut self,result:Result<Option<Districts>>){
        match result{
            Ok(Some(d))=>{self.districts=d;self.present=Some(true);}
            Ok(None)=>self.present=Some(false),
            Err(e)=>{
                // Source failed fetch leaves no district titles; the exact
                // error stays visible and cars classify country/river.
                self.error=Some(format!("{e:#}"));self.present=Some(false);
            }
        }
        self.pending=None;self.settle_source_memory();
    }
    fn poll(&mut self) {
        let Some(r)=&self.pending else{return;};
        if self.pending_result.is_none(){
            match r.try_recv(){
                Ok(result)=>self.pending_result=Some(result),
                Err(mpsc::TryRecvError::Empty)=>return,
                Err(mpsc::TryRecvError::Disconnected)=>{self.accept_loaded(Err(anyhow::anyhow!("district reader stopped")));return;}
            }
        }
        // A result does not itself prove the worker dropped its String/channel
        // owners. Wait for sender disconnection, then retire the receiver before
        // shrinking the SAME cold loan to the installed table and metadata.
        match r.try_recv(){
            Err(mpsc::TryRecvError::Disconnected)=>{let result=self.pending_result.take().expect("district result checked");self.accept_loaded(result);}
            Err(mpsc::TryRecvError::Empty)=>{},
            Ok(_)=>self.pending_result=Some(Err(anyhow::anyhow!("district reader published more than once"))),
        }
    }
    /// Drain the owned load even while world/camera preparation is held.
    pub fn poll_loaded(&mut self){self.poll();}
    /// Start of one picture's lookups.
    pub fn prepare_parked<T>(&mut self,cache:&sop_world::streaming::Cache<T>,cars:usize)->Result<bool>{
        let count=cars.checked_add(env::AREA_CAPACITY).context("actual car area census overflow")?;
        if count<=self.cache.capacity(){return Ok(true);}
        let Some(memory)=cache.reserve_temporary_cpu(AreaCache::capacity_bytes(count)+64)else{return Ok(false);};
        self.cache.reserve_capacity(count)?;self.parking_memory=Some(memory);self.settle_source_memory();Ok(true)
    }
    pub fn reset_scene(&mut self){self.cache.reset_scene();self.titles.reset(&mut self.districts);self.place_query=None;self.stage_error=None;self.stage_error_refused=false;}
    pub fn update_title<'a>(&mut self,dt:f64,at:[f64;2],busy:bool,underway:bool,elsewhere:impl FnOnce()->Option<&'a str>) {
        // districts.ts asks for a nearby settlement only when outside
        // every district, using px/py (including the current aircraft).
        if underway { self.place_query = None; }
        self.titles.update(&mut self.districts,dt,at,busy,underway,|| {
            self.place_query = Some(at);
            elsewhere()
        });
    }
    pub fn take_place_query(&mut self) -> Option<[f64;2]> {
        self.place_query.take()
    }
    pub fn title(&self)->Option<env::titles::Title>{self.titles.picture()}
    pub fn begin(&mut self) {
        self.poll();
        self.cache.begin();
    }
    /// `CarPool.areaOf(c)` for the body `key` at (x, y).
    pub fn area(&mut self, key: u64, x: f64, y: f64, ground: &impl Ground) -> Result<u8> {
        // reflections.ts CENTRE is [0, 0] until main.ts sets it.
        let (districts, centre) = (&self.districts, self.centre);
        self.cache.area(key, x, y, |x, y| {
            let water = env::NEAR_WATER
                .iter()
                .any(|[dx, dy]| ground.water_at(x + dx, y + dy) == Some(true));
            env::kind_at(x, y, districts.at(x, y), water, centre)
        })
    }
    /// `lamps + AREA_STEP * areaOf(c)`.
    pub fn pack(&mut self, key: u64, at: [f64; 2], lamps: u32, ground: &impl Ground) -> Result<u32> {
        env::pack_area(lamps, self.area(key, at[0], at[1], ground)?)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<AreaCache>() - size_of::<Districts>()
            + self.cache.retained_bytes()
            + self.districts.retained_bytes() + self.titles.heap_bytes()
            +self.error.as_ref().map_or(0,String::capacity)+self.stage_error.as_ref().map_or(0,String::capacity)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({
            "centre": self.centred.then_some(self.centre),
            "districts": self.districts.len(),
            "title": self.title().map(|t|serde_json::json!({"name":t.text(),"alpha":t.alpha})) ,
            "districts_file": match self.present { None => "loading", Some(true) => "present", Some(false) => "absent" },
            "error": self.error,
            "stage_error": self.stage_error,
            "areas": self.cache.stats(),
            "original_hatch": self.cache.kind_of(ORIGINAL_HATCH).map(|k| env::KINDS[k as usize]),
            "cpu_bytes": self.retained_bytes(),"source_cpu_credit":self.source_memory.as_ref().map_or(0,sop_world::streaming::TemporaryCpu::bytes),"funding_wait":self.funding_wait,"stage_error_refused":self.stage_error_refused,
        })
    }
}


struct StageWriter<'a>{value:&'a mut String}
impl std::fmt::Write for StageWriter<'_>{fn write_str(&mut self,text:&str)->std::fmt::Result{if self.value.len().saturating_add(text.len())>STAGE_ERROR_BYTES{return Err(std::fmt::Error);}self.value.push_str(text);Ok(())}}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn only_district_fallback_requests_the_actual_player_point() {
        let mut areas=CarAreas::new().unwrap();
        areas.districts=Districts::new(vec![District {
            name:"Smíchov".into(), bounds:[0.,0.,100.,100.],
            rings:vec![vec![0.,0.,100.,0.,100.,100.,0.,100.]],
        }]).unwrap();
        areas.update_title(1.5,[40.,50.],false,false,||panic!("inside the district"));
        assert_eq!(areas.take_place_query(),None);
        let aircraft=[-15400.,125.];
        areas.update_title(0.5,aircraft,true,false,||None);
        assert_eq!(areas.take_place_query(),Some(aircraft));
        areas.update_title(0.25,aircraft,false,false,||panic!("between samples"));
        assert_eq!(areas.take_place_query(),None);
        areas.update_title(0.25,aircraft,false,false,||None);
        assert_eq!(areas.take_place_query(),Some(aircraft));
        areas.update_title(1.,aircraft,false,true,||panic!("underground"));
        assert_eq!(areas.take_place_query(),None);
    }
    #[test]
    fn source_car_areas_credit_retry_and_result_ownership(){
        use sop_world::streaming::{Budget,Cache};
        let cache=Cache::<()>::new(Budget{cpu_bytes:SOURCE_COLD_BYTES,..Default::default()}).unwrap();
        let blocker=cache.reserve_temporary_cpu(1).unwrap();
        let mut areas=CarAreas::deferred();
        assert!(!areas.prepare_source(&cache,32).unwrap());
        assert_eq!(areas.cache.capacity(),0);assert!(areas.pending.is_none()&&areas.present.is_none());
        drop(blocker);assert!(areas.prepare_source(&cache,32).unwrap());
        assert_eq!(areas.source_memory.as_ref().unwrap().bytes(),SOURCE_COLD_BYTES);
        let foreign=Cache::<()>::new(Default::default()).unwrap();assert!(areas.prepare_source(&foreign,32).is_err());
        let cold_handoff=areas.prepare_cache_handoff(&foreign).unwrap();assert_eq!(cold_handoff.source.as_ref().unwrap().bytes(),SOURCE_COLD_BYTES);drop(cold_handoff);assert_eq!(foreign.counts().cpu_bytes,0,"unused cold handoff releases only its new reservation");
        let send=areas.begin_load().unwrap();assert!(send.send(Err(anyhow::anyhow!("actual district read failed"))).is_ok());
        areas.begin();assert_eq!(areas.source_memory.as_ref().unwrap().bytes(),SOURCE_COLD_BYTES,"result alone cannot release a still-owned worker");assert!(areas.prepare_cache_handoff(&foreign).is_err());assert_eq!(foreign.counts().cpu_bytes,0);drop(send);
        areas.begin();assert!(areas.pending.is_none());assert_eq!(areas.present,Some(false));
        let paid=areas.source_memory.as_ref().unwrap().bytes();assert_eq!(paid,areas.retained_bytes()+2*STAGE_ERROR_BYTES);
        areas.record_stage(Err(anyhow::anyhow!("same renderer refused")));assert_eq!(areas.stage_error.as_deref(),Some("same renderer refused"));
        areas.record_stage(Err(anyhow::anyhow!("{}","x".repeat(STAGE_ERROR_BYTES+1))));
        assert!(areas.stage_error_refused);assert_eq!(areas.stage_error.as_deref(),Some("same renderer refused"));
        assert_eq!(areas.source_memory.as_ref().unwrap().bytes(),paid);areas.reset_scene();assert!(areas.source_memory.is_some());
        assert!(areas.prepare_parked(&cache,2048).unwrap());let capacity=areas.cache.capacity();assert_eq!(capacity,4096);
        let prepared=areas.prepare_cache_handoff(&foreign).unwrap();assert!(cache.counts().cpu_bytes>0&&foreign.counts().cpu_bytes>0);
        areas.publish_cache_handoff(prepared);assert!(foreign.owns_temporary_cpu(areas.source_memory.as_ref().unwrap()));assert!(foreign.owns_temporary_cpu(areas.parking_memory.as_ref().unwrap()));assert_eq!(cache.cpu_headroom(),SOURCE_COLD_BYTES);
        areas.cache.area(7,1.,2.,|_,_|0).unwrap();assert_eq!(areas.cache.stats().bodies,1);areas.reset_scene();assert_eq!(areas.cache.stats().bodies,0);assert_eq!(areas.cache.capacity(),capacity);
        drop(areas);assert_eq!(cache.cpu_headroom(),SOURCE_COLD_BYTES);assert_eq!(foreign.counts().cpu_bytes,0);
    }
}
