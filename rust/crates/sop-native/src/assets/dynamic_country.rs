//! Scoped Native transport for the actual country producer. Default reads cannot
//! start generation. A job keeps its existing worker/Graph owner across every await.
use super::*;
#[path = "elevation_pages.rs"]
mod elevation_pages;
#[path = "protomaps.rs"]
mod protomaps;
use sop_world::countryside::archive::Source as ArchiveSource;
use sop_world::{
    MapIndex,
    countryside::{
        self, Extent, archive,
        generator::{Generator, Inputs},
    },
    streaming::{TemporaryCpu, TileId},
};
use std::{
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
#[derive(Clone)]
pub struct Dynamic {
    pub(super) base: Assets,
    archive: Assets,
    name: String,
    elevation: Option<Assets>,
    pages: Option<Arc<elevation_pages::Pages>>,
    chunks: Option<Arc<archive::SharedChunks>>,
    daily_ranges: Option<Arc<protomaps::Ranges>>,
    fallback: Assets,
    pub(super) extent: Arc<Extent>,
    _transport: Option<Arc<TemporaryCpu>>,
}
pub(crate) enum Credit<'a> {
    Worker(&'a TemporaryCpu),
    Metadata(&'a sop_core::network::GraphMemory),
    Places(&'a sop_core::network::GraphMemory),
    Initial(sop_world::tile_job::physics_budget::WorkerBudget),
}
enum Scratch<'a> {
    Baseline,
    Worker(&'a TemporaryCpu),
    Graph(sop_core::network::GraphMemory),
}
impl Scratch<'_> {
    fn bytes(&self) -> usize {
        match self {
            Self::Baseline => 0,
            Self::Worker(p) => p.bytes(),
            Self::Graph(p) => p.bytes(),
        }
    }
}

fn reserve_scratch<T>(cache: &sop_world::streaming::Cache<T>) -> Option<TemporaryCpu> {
    let free = cache.cpu_limit().saturating_sub(cache.counts().cpu_bytes);
    let bytes = countryside::memory::EXTRA_BYTES.min(free / 4);
    if bytes == 0 { return None; }
    cache.reserve_temporary_cpu(bytes)
}
impl Credit<'_> {
    fn bytes(&self) -> usize {
        match self {
            Self::Worker(p) => p.bytes(),
            Self::Metadata(work) => work.bytes(),
            Self::Places(work) => work.bytes(),
            Self::Initial(b) => b.bytes(),
        }
    }
}
pub(crate) struct Scoped<'a> {
    assets: &'a Assets,
    index: Arc<MapIndex>,
    home: TileId,
    cancel: Arc<AtomicBool>,
    _credit: Credit<'a>,
    scratch: Scratch<'a>,
}
struct RangeSource {
    source: Assets,
    name: String,
    expected_bytes: u64,
    cancel: Arc<AtomicBool>,
}
impl archive::Source for RangeSource {
    async fn range(&self, offset: u64, length: usize) -> Result<Vec<u8>> {
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "country archive cancelled"
        );
        let r = self.source.read_range(&self.name, offset, length).await?;
        ensure!(
            r.total == self.expected_bytes,
            "actual country archive length changed"
        );
        Ok(r.bytes)
    }
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
}
struct Source {
    owner: Arc<Dynamic>,
    index: Arc<MapIndex>,
    cancel: Arc<AtomicBool>,
}
impl archive::Source for Source {
    fn daily(&self) -> Option<&Arc<archive::Daily>> {
        self.owner.extent.dynamic_source()?.daily.as_ref()
    }
    fn shared_chunks(&self) -> Option<&archive::SharedChunks> {
        self.owner.chunks.as_deref()
    }
    async fn range(&self, offset: u64, length: usize) -> Result<Vec<u8>> {
        if let Some(build) = self.daily() {
            ensure!(!self.cancelled() && build.key()==self.owner.name, "daily archive owner or cancellation");
            if let Some(hit)=self.owner.daily_ranges.as_ref().and_then(|c|c.get(offset,length)) {
                return Ok(hit);
            }
            let (read,_) = protomaps::range(&self.owner.archive, build.key(), offset, length, Some(build.etag())).await?;
            ensure!(!self.cancelled() && read.total == self.owner.extent.recipe().archive.bytes,
                "daily archive length changed or cancelled");
            if let Some(ranges)=&self.owner.daily_ranges {ranges.put(offset,&read.bytes);}
            return Ok(read.bytes);
        }
        RangeSource {
            source: self.owner.archive.clone(),
            name: self.owner.name.clone(),
            expected_bytes: self.owner.extent.recipe().archive.bytes,
            cancel: self.cancel.clone(),
        }
        .range(offset, length)
        .await
    }
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
}
impl Inputs for Source {
    async fn built(&self, i: i32, j: i32, available: usize) -> Result<Option<serde_json::Value>> {
        if self.index.is_source_anywhere() {
            return Ok(None);
        }
        let path = format!("tiles/{i}_{j}.json");
        optional(
            &self.owner.base,
            &path,
            (16 * 1024 * 1024).min(available / 2),
            false,
        )
        .await?
        .map(|b| {
            let raw = if b.starts_with(&[31, 139, 8]) {
                {
                    let raw = archive::gunzip_limited(&b, available.saturating_sub(b.capacity()))?;
                    drop(b);
                    raw
                }
            } else {
                b
            };
            ensure!(
                raw.capacity()
                    .checked_add(countryside::memory::json_decode_bytes(&raw)?)
                    .is_some_and(|n| n <= available),
                "country original JSON before allocation"
            );
            Ok(serde_json::from_slice(&raw)?)
        })
        .transpose()
    }
    async fn leaving(&self, available: usize) -> Result<Option<serde_json::Value>> {
        if self.index.is_source_anywhere() {
            return Ok(None);
        }
        let b = self
            .owner
            .base
            .read_bounded("leaving.json", (4 * 1024 * 1024).min(available / 2))
            .await?;
        ensure!(
            b.capacity()
                .checked_add(countryside::memory::json_decode_bytes(&b)?)
                .is_some_and(|n| n <= available),
            "country leaving JSON before allocation"
        );
        Ok(Some(serde_json::from_slice(&b)?))
    }
    async fn height(&self, i: i32, j: i32, available: usize) -> Result<Option<Vec<u16>>> {
        let suffix = if self.index.gzip { ".gz" } else { "" };
        let grid_bytes = 4 * self.index.terrain.n * self.index.terrain.n;
        ensure!(
            available >= grid_bytes + 256 * 1024,
            "country original height read phase before allocation"
        );
        let encoded_limit = (4 * 1024 * 1024).min(available.saturating_sub(grid_bytes) / 2);
        let b = self
            .owner
            .base
            .read_bounded(&format!("tiles/{i}_{j}.height.bin{suffix}"), encoded_limit)
            .await?;
        ensure!(
            available >= 4 * self.index.terrain.n * self.index.terrain.n,
            "country original height before allocation"
        );
        let raw = if self.index.gzip {
            let raw = archive::gunzip_limited(
                &b,
                available
                    .saturating_sub(b.capacity() + 2 * self.index.terrain.n * self.index.terrain.n),
            )?;
            drop(b);
            raw
        } else {
            b
        };
        let n = self.index.terrain.n;
        ensure!(
            raw.len() >= 2 * n * n,
            "country Source original height missing"
        );
        Ok(Some(
            raw[..2 * n * n]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect(),
        ))
    }
    async fn elevation(&self, z: u8, x: u32, y: u32, available: usize) -> Result<Option<Vec<f32>>> {
        ensure!(
            available >= 6 * 1024 * 1024,
            "country Terrarium phase before allocation"
        );
        ensure!(!self.cancelled(), "country elevation cancelled");
        let load = self.load_elevation(z,x,y);
        match &self.owner.pages {
            Some(pages) => pages.read((z,x,y), &self.cancel, load).await,
            None => load.await,
        }
    }
}
impl Source {
    async fn load_elevation(&self,z:u8,x:u32,y:u32)->Result<Option<Vec<f32>>> {
        let local = if let Some(source) = &self.owner.elevation {
            let path = match source {
                Assets::Local(_) => format!("{z}_{x}_{y}.png"),
                _ => format!("{z}/{x}/{y}.png"),
            };
            optional(source, &path, 1024 * 1024, true).await?
        } else {
            None
        };
        let bytes = if let Some(bytes) = local {
            Some(bytes)
        } else {
            optional(
                &self.owner.fallback,
                &format!("{z}/{x}/{y}.png"),
                1024 * 1024,
                true,
            )
            .await?
        };
        let Some(bytes) = bytes else {
            return Ok(None);
        };
        ensure!(
            !self.cancelled() && bytes.len() <= 1024 * 1024,
            "country elevation encoded/cancel bound"
        );
        Ok(Some(countryside::terrain::decode_dem(&bytes)?))
    }
}
fn location(path: &str) -> Result<(Assets, String)> {
    ensure!(path.len() <= 4096, "country archive path bound");
    if path.starts_with("https://") || path.starts_with("http://") {
        let u = reqwest::Url::parse(path)?;
        ensure!(
            u.query().is_none() && u.fragment().is_none(),
            "country archive URL identity"
        );
        let at = path.rfind('/').context("country archive URL path")?;
        Ok((Assets::new(&path[..at])?, path[at + 1..].to_owned()))
    } else {
        let p = std::path::Path::new(path);
        Ok((
            Assets::new(
                p.parent()
                    .context("country archive parent")?
                    .to_str()
                    .context("country archive parent UTF8")?,
            )?,
            p.file_name()
                .context("country archive name")?
                .to_str()
                .context("country archive name UTF8")?
                .to_owned(),
        ))
    }
}
fn anywhere_bytes(bbox: [f64; 4]) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(
        &serde_json::json!({"format":2,"area":"anywhere","bbox_wgs84":bbox,"size":[0,0],"origin":[0,0],"tile":250,"cols":0,"rows":0,"tiles":[],"rails":[],"graphs":true,"parkingInTiles":true,"iprRef":180,"terrain":{"n":63,"step":250./62.,"bare":[],"structures":[]}}),
    )?)
}
impl Assets {
    pub async fn with_dynamic_country(
        base: &str,
        archive_path: &str,
        elevation: Option<&str>,
        anywhere: Option<[f64; 2]>,
    ) -> Result<Self> {
        ensure!(
            base.len() <= 4096
                && archive_path.len() <= 4096
                && elevation.is_none_or(|p| p.len() <= 4096),
            "country transport metadata path bound"
        );
        let base = Assets::new(base)?;
        let raw = if let Some([lat, lon]) = anywhere {
            ensure!(
                lat.is_finite()
                    && lon.is_finite()
                    && (-89. ..89.).contains(&lat)
                    && (-179. ..179.).contains(&lon),
                "Source anywhere lat/lon"
            );
            anywhere_bytes([lon - 0.0005, lat - 0.0005, lon + 0.0005, lat + 0.0005])?
        } else {
            base.read_bounded("index.json", 8 * 1024 * 1024).await?
        };
        let index = MapIndex::decode(&raw)?;
        let (archive,name,opened) = if archive_path==protomaps::SELECTOR {
            protomaps::open().await?
        } else {
            let (archive,name) = location(archive_path)?;
            let reader = archive::Reader::open(RangeSource {
                source: archive.clone(), name: name.clone(),
                expected_bytes: archive::Identity::embedded()?.bytes,
                cancel: Arc::new(AtomicBool::new(false)),
            }).await?;
            (archive,name,reader.opened())
        };
        let extent = Arc::new(Extent::dynamic(&raw, &index, &opened)?);
        Ok(Self::Dynamic(Arc::new(Dynamic {
            base,
            archive,
            name,
            elevation: elevation.map(Assets::new).transpose()?,
            fallback: Assets::new("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/")?,
            extent,
            pages: None,
            chunks: None,
            daily_ranges: None,
            _transport: None,
        })))
    }
    pub fn from_dynamic_country(
        base: &str,
        archive_path: &str,
        elevation: Option<&str>,
        extent: Arc<Extent>,
        transport: Arc<TemporaryCpu>,
        cache: &sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
    ) -> Result<Self> {
        ensure!(
            base.len() <= 4096
                && archive_path.len() <= 4096
                && elevation.is_none_or(|p| p.len() <= 4096),
            "country transport metadata path bound"
        );
        ensure!(
            extent.dynamic_source().is_some(),
            "actual dynamic Source recipe absent"
        );
        ensure!(
            transport.bytes() >= Self::country_source_bytes_dynamic(),
            "country actual transport owner reservation"
        );
        let (archive,name)=match (archive_path, extent.dynamic_source().and_then(|d| d.daily.as_ref())) {
            (protomaps::SELECTOR, Some(build)) => protomaps::rebind(build.key())?,
            (protomaps::SELECTOR, None) | (_, Some(_)) => anyhow::bail!("daily country session identity changed"),
            (path,None) => location(path)?,
        };
        Ok(Self::Dynamic(Arc::new(Dynamic {
            base: Assets::new(base)?,
            archive,
            name,
            elevation: elevation.map(Assets::new).transpose()?,
            fallback: Assets::new("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/")?,
            extent,
            pages: elevation_pages::Pages::reserve(cache),
            daily_ranges: if archive_path==protomaps::SELECTOR {protomaps::Ranges::reserve(cache)} else {None},
            chunks: if archive_path==protomaps::SELECTOR {None} else {archive::SharedChunks::reserve(cache)},
            _transport: Some(transport),
        })))
    }
    pub fn dynamic_country(&self) -> Option<&Arc<Dynamic>> {
        match self {
            Self::Dynamic(d) => Some(d),
            _ => None,
        }
    }
    pub fn country_source_bytes_dynamic() -> usize {
        size_of::<Dynamic>() + 8 * 4096 + size_of::<TemporaryCpu>() + 4 * size_of::<usize>()
    }
    pub fn needs_country_worker(&self, id: TileId) -> bool {
        let Some(extent) = self.countryside() else {
            return false;
        };
        (-1..=1).any(|di| {
            (-1..=1).any(|dj| {
                id.0.checked_add(di)
                    .zip(id.1.checked_add(dj))
                    .is_some_and(|(i, j)| extent.tile_bounds(TileId(i, j)).is_some())
            })
        })
    }
    pub(crate) fn country_scratch<T>(&self, cache: &sop_world::streaming::Cache<T>, home: TileId) -> Option<TemporaryCpu> {
        if self.dynamic_country().is_some() && self.needs_country_worker(home) {
            reserve_scratch(cache)
        } else {
            None
        }
    }
    pub(crate) fn scoped_country<'a>(
        &'a self,
        index: Arc<MapIndex>,
        home: TileId,
        cancel: Arc<AtomicBool>,
        credit: Credit<'a>,
    ) -> Result<Scoped<'a>> {
        if let Some(d) = self.dynamic_country() {
            let setup = &d
                .extent
                .dynamic_source()
                .context("country setup absent")?
                .setup;
            ensure!(
                index.area == d.extent.recipe().base.area
                    && index.bbox_wgs84 == Some(setup.bbox)
                    && index.tile == setup.tile
                    && index.origin == setup.origin
                    && index.cols == setup.cols
                    && index.rows == setup.rows
                    && index.size == setup.size
                    && index.terrain.n as f64 == setup.grid[0]
                    && index.terrain.step == setup.grid[1],
                "dynamic country Source index fields changed"
            );
            ensure!(
                credit.bytes() >= countryside::memory::WORKING_BYTES
                    && index
                        .countryside
                        .as_ref()
                        .is_some_and(|e| Arc::ptr_eq(e, &d.extent)),
                "dynamic country actual worker/Graph/map scope"
            );
        }
        let scratch = match &credit {
            Credit::Places(p) | Credit::Metadata(p)
                if self.dynamic_country().is_some() && self.needs_country_worker(home) =>
                p.borrow_scratch(countryside::memory::EXTRA_BYTES)
                    .map_or(Scratch::Baseline, Scratch::Graph),
            _ => Scratch::Baseline,
        };
        Ok(Scoped {
            scratch,
            assets: self,
            index,
            home,
            cancel,
            _credit: credit,
        })
    }
}
impl Dynamic {
    async fn index_bytes(&self) -> Result<Vec<u8>> {
        let d = self.extent.dynamic_source().unwrap();
        let raw = if self.extent.recipe().base.area == "anywhere" {
            anywhere_bytes(d.setup.bbox)?
        } else {
            self.base
                .read_bounded("index.json", 8 * 1024 * 1024)
                .await?
        };
        ensure!(
            raw.len() == self.extent.recipe().base.index_bytes
                && countryside::hex(sop_world::asset_hash::sha256(&raw))
                    == self.extent.recipe().base.index_sha256,
            "actual country source index changed"
        );
        Ok(raw)
    }
    pub(super) async fn read_bounded(&self, path: &str, limit: usize) -> Result<Vec<u8>> {
        if path == "index.json" {
            let b = self.index_bytes().await?;
            ensure!(b.len() <= limit, "country index caller bound");
            return Ok(b);
        }
        if let Some((id, json, height)) = tile_path(path) {
            ensure!(
                !(json && self.extent.tile_bounds(id).is_some())
                    && !(height && self.extent.contains_tile(id)),
                "dynamic country read requires real generation scope"
            );
        }
        if self.extent.recipe().base.area == "anywhere" {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Source anywhere has no authored city data",
            )
            .into());
        }
        self.base.read_bounded(path, limit).await
    }
}
fn tile_path(path: &str) -> Option<(TileId, bool, bool)> {
    let file = path.strip_prefix("tiles/")?;
    let (json, height, key) = if let Some(key) = file.strip_suffix(".json") {
        (true, false, key)
    } else {
        let key = file
            .strip_suffix(".height.bin.gz")
            .or_else(|| file.strip_suffix(".height.bin"))?;
        (false, true, key)
    };
    let (i, j) = key.split_once('_')?;
    let id = TileId(i.parse().ok()?, j.parse().ok()?);
    (format!("{}_{}", id.0, id.1) == key).then_some((id, json, height))
}
impl<'a> Scoped<'a> {
    pub(crate) fn with_scratch(mut self, extra: Option<&'a TemporaryCpu>) -> Result<Self> {
        if let Some(extra) = extra {
            ensure!(matches!(self._credit, Credit::Worker(worker)
                if worker.same_cache_as(extra) && !std::ptr::eq(worker, extra))
                && extra.bytes() <= countryside::memory::EXTRA_BYTES,
                "country generation needs an independent same-cache loan");
            self.scratch = Scratch::Worker(extra);
        }
        Ok(self)
    }
}
impl Scoped<'_> {
    pub(crate) async fn read_bounded(&self, path: &str, limit: usize) -> Result<Vec<u8>> {
        validate_path(path)?;
        self.read_scoped(path, limit).await
    }

    fn generation_limit(&self) -> Result<usize> {
        let pins = self
            .index
            .retained_bytes()?
            .checked_add(Assets::country_source_bytes_dynamic() + 8192)
            .context("country scope retained pins")?;
        // Cold single-home seed runs before Streaming. It owns the maximum
        // worker recipe and fetches sequentially before the geometry phase.
        // Leave the entire remainder for inputs and retained tile neighbors.
        let allowance = if matches!(self._credit, Credit::Initial(
            sop_world::tile_job::physics_budget::WorkerBudget::Maximum
        )) {
            countryside::memory::MAX_WORKING_BYTES.min(self._credit.bytes() / 3)
        } else {
            countryside::memory::WORKING_BYTES + self.scratch.bytes()
        };
        allowance
            .checked_sub(pins)
            .context("country actual Source scope pin allowance")
    }
    pub async fn places(&self, point: [f64; 2]) -> Result<Vec<countryside::places::Place>> {
        ensure!(
            matches!(self._credit, Credit::Places(_)),
            "country places requires its actual Graph worker"
        );
        let owner = self
            .assets
            .dynamic_country()
            .context("country places dynamic source absent")?;
        let _ = owner.index_bytes().await?;
        let source = Arc::new(Source {
            owner: owner.clone(),
            index: self.index.clone(),
            cancel: self.cancel.clone(),
        });
        let d = owner.extent.dynamic_source().unwrap();
        let mut generator = Generator::open_limited(
            source,
            d.setup.clone(),
            d.has_leaving,
            self.generation_limit()?,
        )
        .await?;
        let list = generator
            .places_limited(point, 3000., countryside::places::OUTPUT_BYTES)
            .await?;
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "country places cancelled"
        );
        Ok(list)
    }
    async fn read_scoped(&self, path: &str, limit: usize) -> Result<Vec<u8>> {
        ensure!(
            !matches!(self._credit, Credit::Places(_)),
            "country places scope cannot read World assets"
        );
        let Some(owner) = self.assets.dynamic_country() else {
            return self.assets.read_bounded(path, limit).await;
        };
        let Some((id, json, height)) = tile_path(path) else {
            return self.assets.read_bounded(path, limit).await;
        };
        if owner.extent.tile_bounds(id).is_none()
            || (!json && (!height || !owner.extent.contains_tile(id)))
        {
            return self.assets.read_bounded(path, limit).await;
        }
        ensure!(
            id.0.abs_diff(self.home.0) <= 1
                && id.1.abs_diff(self.home.1) <= 1
                && self._credit.bytes() >= countryside::memory::WORKING_BYTES,
            "country actual scoped local query"
        );
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "country Source job cancelled"
        );
        let _ = owner.index_bytes().await?;
        let source = Arc::new(Source {
            owner: owner.clone(),
            index: self.index.clone(),
            cancel: self.cancel.clone(),
        });
        let d = owner.extent.dynamic_source().unwrap();
        let mut generator = Generator::open_limited(
            source,
            d.setup.clone(),
            d.has_leaving,
            self.generation_limit()?,
        )
        .await?;
        let bytes = if json {
            if generator.partial(id.0, id.1) {
                let built = generator.source_built(id.0, id.1).await?;
                let whole = generator.whole(built).await?;
                let available = self.generation_limit()?.saturating_sub(
                    generator.retained_bytes() + countryside::memory::value(&whole),
                );
                if matches!(self._credit, Credit::Metadata(_)) {
                    let rows = |name: &str| whole[name].as_array()
                        .map(Vec::as_slice).with_context(|| format!("country join missing {name} rows"));
                    encode_bounded(&NavigationRows {
                        i: id.0, j: id.1, r#box: &whole["box"],
                        drive: rows("drive")?, walk: rows("walk")?, buildings: rows("buildings")?,
                    }, available, limit)?
                } else {
                    encode_bounded(&whole, available, limit)?
                }
            } else {
                let made = generator.tile(id.0, id.1).await?;
                let available = self
                    .generation_limit()?
                    .saturating_sub(generator.retained_bytes() + made.retained_bytes());
                if matches!(self._credit, Credit::Metadata(_)) {
                    encode_bounded(&NavigationRows {
                        i: id.0, j: id.1, r#box: made.bounds,
                        drive: &made.drive, walk: &made.walk, buildings: &made.buildings,
                    }, available, limit)?
                } else {
                    encode_bounded(&made, available, limit)?
                }
            }
        } else {
            ensure!(
                !matches!(self._credit, Credit::Metadata(_)),
                "navigation-only country scope cannot provide a World height"
            );
            let raw = generator
                .edge_height(id.0, id.1, self.index.reference())
                .await?;
            generator.check_extra(raw.capacity() * 2 + 1024 * 1024)?;
            countryside::terrain::encode_height(&raw, self.index.gzip)?
        };
        ensure!(
            !self.cancel.load(Ordering::Acquire) && bytes.len() <= limit,
            "country Source output/cancelled caller bound"
        );
        Ok(bytes)
    }
}
impl AssetSource for Scoped<'_> {
    fn countryside(&self) -> Option<Arc<Extent>> {
        self.assets.countryside()
    }
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        validate_path(path)?;
        self.read_scoped(path, MAX_ASSET_BYTES).await
    }
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        match self.read(path).await {
            Ok(b) => Ok(Some(b)),
            Err(e)
                if e.chain().any(|e| {
                    e.downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                        || e.downcast_ref::<reqwest::Error>().is_some_and(|e| {
                            matches!(e.status(), Some(reqwest::StatusCode::NOT_FOUND))
                        })
                }) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}

async fn optional(
    source: &Assets,
    path: &str,
    limit: usize,
    forbidden_is_absent: bool,
) -> Result<Option<Vec<u8>>> {
    match source.read_bounded(path, limit).await {
        Ok(b) => Ok(Some(b)),
        Err(e)
            if e.chain().any(|e| {
                e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                    || e.downcast_ref::<reqwest::Error>().is_some_and(|e| {
                        e.status() == Some(reqwest::StatusCode::NOT_FOUND)
                            || (forbidden_is_absent
                                && e.status() == Some(reqwest::StatusCode::FORBIDDEN))
                    })
            }) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

// A metadata worker also publishes TileWorld.builtUp. Borrow the complete
// ordered building rows for the same bounded decoder as the full World,
// including the original/generated ownership decisions at a partial edge.
#[derive(serde::Serialize)]
struct NavigationRows<'a, B> {
    i: i32,
    j: i32,
    r#box: B,
    drive: &'a [serde_json::Value],
    walk: &'a [serde_json::Value],
    buildings: &'a [serde_json::Value],
}

fn encode_bounded(
    value: &impl serde::Serialize,
    available: usize,
    limit: usize,
) -> Result<Vec<u8>> {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_add(b.len())
                .ok_or_else(|| std::io::Error::other("country encoded length overflow"))?;
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    serde_json::to_writer(&mut count, value)?;
    ensure!(
        count.0 <= limit && count.0 <= available,
        "country Source encoded output before allocation"
    );
    let mut out = Vec::with_capacity(count.0);
    serde_json::to_writer(&mut out, value)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_scratch_tracks_free_bytes_and_refunds_on_drop() -> Result<()> {
        use sop_core::network::{GraphBudget, GraphLimits};
        use sop_world::streaming::{Budget, Cache};
        let cache = Cache::<()>::new(Budget::default())?;
        let base = cache.reserve_temporary_cpu(countryside::memory::WORKING_BYTES).unwrap();
        let spare = cache.cpu_limit() - base.bytes();
        let loan = reserve_scratch(&cache).unwrap();
        assert_eq!(loan.bytes(), spare / 4);
        assert!(loan.same_cache_as(&base));
        assert_eq!(cache.counts().cpu_bytes, base.bytes() + loan.bytes());
        drop(loan);
        let full = cache.reserve_temporary_cpu(spare).unwrap();
        assert!(reserve_scratch(&cache).is_none());
        drop(full);
        assert_eq!(cache.counts().cpu_bytes, base.bytes());

        let graph = GraphBudget::new(GraphLimits::default());
        let owner = graph.reserve_memory(1024)?;
        let room = graph.limits().bytes - owner.bytes();
        let credit = owner.borrow_scratch(4096).unwrap();
        assert_eq!(credit.bytes(), (room / 4).min(4096));
        assert_eq!(graph.usage().bytes, owner.bytes() + credit.bytes());
        drop(credit);
        let _busy = graph.reserve_memory(room)?;
        assert!(owner.borrow_scratch(4096).is_none());
        Ok(())
    }
    struct Measured<'a> {
        source: &'a Source,
        reads: std::sync::atomic::AtomicUsize,
        damaged: bool,
    }
    impl ArchiveSource for Measured<'_> {
        fn shared_chunks(&self) -> Option<&archive::SharedChunks> { self.source.shared_chunks() }
        fn cancelled(&self) -> bool { self.source.cancelled() }
        async fn range(&self, offset: u64, length: usize) -> Result<Vec<u8>> {
            self.reads.fetch_add(1,Ordering::Relaxed);
            let mut bytes = self.source.range(offset,length).await?;
            if self.damaged { bytes[0] ^= 1; }
            Ok(bytes)
        }
    }

    async fn repeated_archive(source: &Source) -> Result<()> {
        let mut probe = Arc::new(Measured {source, reads: Default::default(), damaged:true});
        assert!(archive::Reader::open(probe.clone()).await.is_err());
        Arc::get_mut(&mut probe).unwrap().damaged = false;
        let mut prior = None;
        for cold in [true,false] {
            probe.reads.store(0,Ordering::Relaxed);
            let start = std::time::Instant::now();
            let mut reader = archive::Reader::open(probe.clone()).await?;
            let z = reader.header.zoom[1];
            let n = 2f64.powi(i32::from(z));
            let x = ((14.4 + 180.) * n / 360.).floor() as u32;
            let y = ((1. - 50.08_f64.to_radians().tan().asinh()/std::f64::consts::PI)*n/2.).floor() as u32;
            let vector = reader.vector(z,x,y).await?.context("actual central Prague vector")?;
            let elapsed = start.elapsed();
            let reads = probe.reads.load(Ordering::Relaxed);
            println!("Prague PMTiles open and vector cold={cold} reads={reads} elapsed={elapsed:?}");
            if cold {
                assert!(reads > 0);
                prior = Some(vector);
            } else {
                assert_eq!(vector,prior.take().unwrap());
                assert_eq!(reads,0);
            }
        }
        source.cancel.store(true,Ordering::Release);
        assert!(archive::Reader::open(probe).await.is_err());
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires SOP_COUNTRY_DATA/CACHE/ARCHIVE actual Source inputs"]
    async fn actual_dynamic_country_scoped_world_ground_navigation_and_cancellation() -> Result<()>
    {
        let data = std::env::var("SOP_COUNTRY_DATA")?;
        let cache_path = std::env::var("SOP_COUNTRY_CACHE")?;
        let archive = std::env::var("SOP_COUNTRY_ARCHIVE")?;
        let elevation = std::path::Path::new(&cache_path).join("elevation");
        let source = Assets::with_dynamic_country(
            &data,
            &archive,
            Some(elevation.to_str().context("country elevation path")?),
            None,
        )
        .await?;
        let index = Arc::new(MapIndex::fetch(&source).await?);
        let id = TileId(-1, 2);
        assert!(
            source
                .read_bounded("tiles/-1_2.json", 16 * 1024 * 1024)
                .await
                .is_err(),
            "unscoped generation must refuse"
        );
        let cache = sop_world::streaming::Cache::<sop_world::tile_job::PreparedTile>::new(
            sop_world::streaming::Budget {
                cpu_bytes: 512 * 1024 * 1024,
                ..Default::default()
            },
        )?;
        let before = cache.cpu_headroom();
        let transport = cache.reserve_temporary_cpu(Assets::country_source_bytes_dynamic()).unwrap();
        let source = Assets::from_dynamic_country(&data,&archive,elevation.to_str(),
            source.dynamic_country().unwrap().extent.clone(), Arc::new(transport), &cache)?;
        let owner = source.dynamic_country().unwrap();
        assert!(owner.pages.is_some());
        let probe = Source {owner:owner.clone(), index:index.clone(),cancel:Arc::new(AtomicBool::new(false))};
        let now = std::time::Instant::now();
        let cold = probe.elevation(12,2211,1387,6*1024*1024).await?.unwrap();
        let first = now.elapsed();
        let now = std::time::Instant::now();
        let warm = probe.elevation(12,2211,1387,6*1024*1024).await?.unwrap();
        let repeat = now.elapsed();
        assert_eq!(cold,warm);
        assert!(probe.elevation(12,2211,1387,0).await.is_err());
        println!("west elevation: first {first:?}, repeated {repeat:?}");
        assert!(owner.chunks.is_some());
        repeated_archive(&probe).await?;
        drop((probe,cold,warm));
        let recipe = sop_world::tile_job::physics_budget::WorkerBudget::Maximum;
        let permit = cache
            .reserve_temporary_cpu(recipe.bytes())
            .context("actual Source worker")?;
        let cancel = Arc::new(AtomicBool::new(false));
        let scope =
            source.scoped_country(index.clone(), id, cancel.clone(), Credit::Worker(&permit))?;
        let sources = Arc::new(sop_world::tile_sources::TileSources::fetch(&scope).await?);
        let mut bytes = sop_world::tile_job::TileBytes::fetch(&scope, &index, id)
            .await?
            .with_worker_budget(recipe)
            .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        bytes.fetch_ground_relief(&scope, &index).await;
        let prepared = bytes.build_r1(index.clone(), Some(sources), None, || false)?;
        assert!(
            prepared
                .physics
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .is_some()
        );
        assert!(prepared.world.source_ground);
        let relief = prepared.ground_relief.as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().context("country lattice relief")?;
        let expected = [TileId(-2,2), TileId(0,2), TileId(-1,1), TileId(-1,3)]
            .into_iter().filter(|t| index.contains_tile(*t)).count();
        let terrain = &index.terrain;
        if ((terrain.n - 1) as f64 * terrain.step - index.tile).abs() < 0.01 {
            assert_eq!(usize::from(relief.stats.neighbor_edges), expected);
        }
        assert!(
            !prepared
                .navigation
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .walk
                .is_empty()
        );
        for p in [[-815.3, 61.46], [-790.73, 51.5]] {
            assert!(prepared.world.ground(p[0], p[1]).is_finite());
        }
        let graph = sop_core::network::GraphBudget::new(Default::default());
        let credit = graph.reserve_memory(countryside::memory::WORKING_BYTES)?;
        let nav =
            source.scoped_country(index.clone(), id, cancel.clone(), Credit::Metadata(&credit))?;
        let header = nav.read_bounded("tiles/-1_2.json", 512 * 1024).await?;
        let decoded = sop_world::TileMetadata::decode(&header, &index, -1, 2)?;
        let scalar=sop_world::built_up::Receipt::decode_metadata(&index,id,&header,32*1024*1024)?;
        assert_eq!(scalar,prepared.world.built_up.iter().find(|r|r.tile()==id).copied());
        assert!(scalar.is_some());
        assert!(sop_world::built_up::Receipt::decode_metadata(&index,id,&header,0).is_err());
        assert_eq!(
            decoded.walk.len(),
            prepared
                .navigation
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .walk
                .len()
        );
        assert!(
            nav.read_bounded("tiles/-1_2.height.bin", 1024 * 1024)
                .await
                .is_err()
        );
        let mut foreign = index.as_ref().clone();
        foreign.origin[0] += 1.;
        assert!(
            source
                .scoped_country(
                    Arc::new(foreign),
                    id,
                    cancel.clone(),
                    Credit::Worker(&permit)
                )
                .is_err()
        );
        cancel.store(true, Ordering::Release);
        assert!(
            scope
                .read_bounded("tiles/-1_2.json", 16 * 1024 * 1024)
                .await
                .is_err()
        );
        drop(nav);
        drop(scope);
        drop(prepared);
        // A joined city-edge tile and its entirely generated neighbour.
        // Compare both metadata consumers with the full bounded tile path.
        for tile in [TileId(4,2), TileId(5,2)] {
            let path = format!("tiles/{}_{}.json",tile.0,tile.1);
            let stop = Arc::new(AtomicBool::new(false));
            let full = source.scoped_country(index.clone(), tile, stop.clone(), Credit::Worker(&permit))?;
            let generated = full.read_bounded(&path,16*1024*1024).await?;
            let world = sop_world::TileMetadata::decode(&generated,&index,tile.0,tile.1)?;
            let expected = sop_world::built_up::Receipt::prepare(&index,&world)?.unwrap();
            let counts = (world.drive.len(),world.walk.len());
            drop(world);
            drop(generated);
            drop(full);
            let metadata = source.scoped_country(index.clone(), tile, stop, Credit::Metadata(&credit))?;
            let header = metadata.read_bounded(&path,512*1024).await?;
            let routes = sop_world::navigation::Input::prepare_metadata_bounded(
                &index,tile,&header,&||false,32*1024*1024)?;
            assert_eq!(counts,(routes.drive.len(),routes.walk.len()));
            let remaining = 32*1024*1024 - header.capacity() - routes.retained_bytes();
            let got = sop_world::built_up::Receipt::decode_metadata(&index,tile,&header,remaining)?;
            assert_eq!(got,Some(expected));
            println!("{tile:?} routes {counts:?}, header {} B, built-up {}",header.len(),expected.fraction());
        }
        drop(permit);
        drop(source);
        assert_eq!(cache.cpu_headroom(), before);
        Ok(())
    }
}
