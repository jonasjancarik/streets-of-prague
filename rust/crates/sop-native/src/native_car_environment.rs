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

pub struct CarAreas {
    cache: AreaCache,
    districts: Districts,
    centre: [f64; 2],
    centred: bool,
    pending: Option<mpsc::Receiver<Result<Option<Districts>>>>,
    /// None: not asked yet; Some(false): the area has no districts.json.
    present: Option<bool>,
    error: Option<String>,
    /// The last per-picture staging failure (the picture keeps the previous frame).
    stage_error: Option<String>,
    parking_memory:Option<sop_world::streaming::TemporaryCpu>,
}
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
    pub fn new() -> Result<Self> {
        Ok(Self {
            cache: AreaCache::new()?,
            districts: Districts::default(),
            centre: [0., 0.],
            centred: false,
            pending: None,
            present: None,
            error: None,
            stage_error: None,
            parking_memory:None,
        })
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
        if self.present.is_some() || self.pending.is_some() { return None; }
        let (send, receive)=mpsc::channel();
        self.pending=Some(receive);
        Some(send)
    }
    pub fn set_stage_error(&mut self, error:Option<String>) { self.stage_error=error; }
    fn poll(&mut self) {
        let Some(r) = &self.pending else { return };
        match r.try_recv() {
            Ok(Ok(Some(d))) => {
                self.districts = d;
                self.present = Some(true);
                self.pending = None;
            }
            Ok(Ok(None)) => {
                self.present = Some(false);
                self.pending = None;
            }
            Ok(Err(e)) => {
                // Source: a failed fetch leaves the list empty (no titles,
                // no districts); the cars mirror country/river.
                self.error = Some(format!("{e:#}"));
                self.present = Some(false);
                self.pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.error = Some("district reader stopped".into());
                self.present = Some(false);
                self.pending = None;
            }
        }
    }
    /// Start of one picture's lookups.
    pub fn prepare_parked<T>(&mut self,cache:&sop_world::streaming::Cache<T>,cars:usize)->Result<bool>{
        let count=cars.checked_add(env::AREA_CAPACITY).context("actual car area census overflow")?;
        if count<=self.cache.capacity(){return Ok(true);}
        let Some(memory)=cache.reserve_temporary_cpu(AreaCache::capacity_bytes(count)+64)else{return Ok(false);};
        self.cache.reserve_capacity(count)?;self.parking_memory=Some(memory);Ok(true)
    }
    pub fn reset_scene(&mut self){self.cache.reset_scene();self.stage_error=None;}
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
            + self.districts.retained_bytes()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({
            "centre": self.centred.then_some(self.centre),
            "districts": self.districts.len(),
            "districts_file": match self.present { None => "loading", Some(true) => "present", Some(false) => "absent" },
            "error": self.error,
            "stage_error": self.stage_error,
            "areas": self.cache.stats(),
            "original_hatch": self.cache.kind_of(ORIGINAL_HATCH).map(|k| env::KINDS[k as usize]),
            "cpu_bytes": self.retained_bytes(),
        })
    }
}

