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
use anyhow::{Context, Result};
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
        })
    }
    /// main.ts `setCentre`: the Old Town Square in this map's projection.
    pub fn set_centre(&mut self, index: &sop_world::MapIndex) -> Result<()> {
        let [lon, lat] = env::OLD_TOWN_SQUARE;
        self.centre = index.projection()?.to_local(lon, lat)?;
        self.centred = true;
        Ok(())
    }
    /// Asks once for the area's districts.json (off the frame thread).
    pub fn load(&mut self, runtime: &tokio::runtime::Runtime, data: &str) {
        if self.present.is_some() || self.pending.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let data = data.to_owned();
        runtime.spawn(async move {
            let result = async {
                let assets = crate::assets::Assets::new(&data)?;
                match assets.read_bounded("districts.json", DISTRICT_BYTES).await {
                    Ok(raw) => decode(&raw).map(Some),
                    Err(error)
                        if error.chain().any(|cause| {
                            cause
                                .downcast_ref::<std::io::Error>()
                                .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                                || cause.downcast_ref::<reqwest::Error>().is_some_and(|e| {
                                    e.status() == Some(reqwest::StatusCode::NOT_FOUND)
                                })
                        }) =>
                    {
                        Ok(None)
                    }
                    Err(error) => Err(error),
                }
            }
            .await;
            let _ = send.send(result);
        });
        self.pending = Some(receive);
    }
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

/// Packs the kind of area into the foreground bodies' lamp flags: the
/// Original Hatch and the driven city four-wheel (Source: both are CarPool
/// cars).
pub fn pack_bodies(
    areas: &mut CarAreas,
    bodies: &mut crate::presentation::BodyFrame,
    ground: &impl Ground,
) -> Result<()> {
    let (at, lamps) = bodies.hatch.area_input();
    let packed = areas.pack(ORIGINAL_HATCH, at, lamps, ground)?;
    bodies.hatch = bodies.hatch.with_packed_lamps(packed)?;
    if let Some(b) = &mut bodies.city_four_wheel {
        b.lamps = areas
            .pack(b.id.encoded(), b.position, b.lamps, ground)
            .context("driven city body area")?;
    }
    Ok(())
}

impl crate::App {
    /// What the car materials hear this picture (live and photo alike). It
    /// never fails the picture: an error is kept for status.
    pub(crate) fn refresh_car_environment(&mut self) {
        let street_view = self.render_detail();
        let weather = self.progress.weather.conditions();
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        self.car_areas.stage_error = gpu
            .renderer
            .stage_car_environment(sop_render::car_environment::EnvironmentFrame {
                // graphics.ts wantStrips(look): the native Source profile is High.
                strips_wanted: true,
                // car.ts CAR_STREET: CarPool.render's streetView (not overhead).
                street_view,
                wet: weather.wet.clamp(0., 1.) as f32,
                snow: weather.cover.clamp(0., 1.) as f32,
            })
            .err()
            .map(|e| format!("{e:#}"));
    }
    pub(crate) fn car_environment_status(&self) -> serde_json::Value {
        serde_json::json!({
            "renderer": self.gpu.as_ref().and_then(|g| g.renderer.car_environment_status()),
            "areas": self.car_areas.status(),
        })
    }
}
