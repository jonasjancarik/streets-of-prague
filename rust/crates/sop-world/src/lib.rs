//! Existing format-2 data, with bounded decoding before allocating geometry.
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{future::Future, io::Read};
mod tram_parts;
pub mod built_up;
pub mod utility_covers;
pub mod street_ironwork;
pub mod castle_horizon;
pub mod sports_ground;
pub mod sheds;
pub mod villa_fences;
pub mod traffic_signs;
pub mod road_markings;
pub mod ambience_spatial;
pub mod asset_hash;
pub mod bounded;
pub mod bridge_walk;
pub mod path_bridges;
pub mod bridges;
mod bridge_ends;
pub mod bridge_stone;
pub mod building_stone;
pub mod building_shell;
pub mod osm_buildings;
pub mod building_close;
pub mod bus_service;
pub mod canvas_lines;
pub mod carriageway;
pub mod cache_ground;
pub mod chunks;
pub mod chimney_smoke;
pub mod countryside;
#[cfg(feature = "compat")]
pub mod codecs;
pub mod drape;
pub mod edge_height;
pub mod facade_route;
pub mod facade_shade;
pub mod fuel_canopies;
pub mod furniture_placement;
pub mod geo;
pub mod ground_height;
pub mod ground_quality;
mod ground_footprints;
pub mod ground_work;
pub mod ground_relief;
pub mod ground_subdivision;
pub mod kerb_height;
pub mod kerb_raster;
mod landmark_sites;
pub mod landmark_roofs;
pub mod landmarks;
pub mod levels;
mod map_index_owner;
mod masonry;
pub mod models;
pub mod mission_places;
pub mod mapped_fences;
mod stations;
pub mod static_tram;
pub mod metro_markers;
pub mod metro_network;
pub mod native_bins;
pub mod native_benches;
pub mod stop_shelters;
pub mod native_wires;
mod christmas_lights;
pub mod native_wire_poles;
pub mod navigation;
pub mod parking_inputs;
pub mod passages;
pub mod pavement_laying;
pub mod physics_source;
pub mod placement;
pub mod raster;
pub mod render_roles;
pub mod rims;
pub mod road_height;
pub mod road_order;
pub mod road_surfaces;
pub mod street_paving;
pub mod bridge_preview;
pub mod roads;
mod rokytka;
mod bulhar;
pub mod roof_surface;
pub mod sign_placement;
pub mod signals;
pub mod sky_view;
pub mod street_lamps;
pub mod local_mist;
pub mod solid_stamp;
pub mod sound_surface;
mod source_data;
mod source_math;
pub mod stair_ground;
pub mod steps;
pub mod streaming;
pub mod surveyed_stairs;
pub mod terrain;
mod terrain_fit;
pub mod festive;
pub mod terraces;
pub mod terrain_cut;
pub mod tile_grid;
pub mod tile_job;
pub mod tile_sources;
pub mod timetables;
pub mod tin;
pub mod tram_wires;
pub mod tree_instances;
pub mod street_vegetation;
pub mod standing_trees;
pub mod land_use;
pub mod tree_land;
pub mod tree_trunks;
pub mod tunnel_earth;
pub mod tunnel_interior;
pub mod water_surface;
pub mod mapped_water;

pub const MAX_ASSET_BYTES: usize = 64 * 1024 * 1024;
pub trait AssetSource {
    fn read(&self, path: &str) -> impl Future<Output = Result<Vec<u8>>>;
    /// Only a host that authenticated the actual archive/join/elevation recipe
    /// supplies this immutable extension; ordinary map sources remain unchanged.
    fn countryside(&self)->Option<std::sync::Arc<countryside::Extent>>{None}
    /// Only an actual absent resource is None. Transport/decode/permission
    /// failures must remain errors; hosts override this when they can prove it.
    fn read_optional(&self, path: &str) -> impl Future<Output = Result<Option<Vec<u8>>>> {
        async move { self.read(path).await.map(Some) }
    }
}
pub fn validate_path(path: &str) -> Result<()> {
    ensure!(
        !path.is_empty()
            && path.split('/').all(|p| !p.is_empty()
                && p != "."
                && p != ".."
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))),
        "invalid relative asset path: {path}"
    );
    Ok(())
}
pub fn unpack(bytes: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        bytes.len() <= MAX_ASSET_BYTES,
        "asset exceeds encoded byte budget"
    );
    if !bytes.starts_with(&[0x1f, 0x8b, 8]) {
        return Ok(bytes.to_vec());
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take((MAX_ASSET_BYTES + 1) as u64)
        .read_to_end(&mut out)
        .context("invalid gzip payload")?;
    ensure!(
        out.len() <= MAX_ASSET_BYTES,
        "asset exceeds decoded byte budget"
    );
    Ok(out)
}
fn default_unit() -> f64 {
    0.1
}
fn default_ref() -> f64 {
    180.0
}
#[derive(Clone, Debug, Deserialize)]
pub struct TerrainMetadata {
    pub n: usize,
    pub step: f64,
    #[serde(default = "default_unit")]
    pub unit: f64,
    pub structures: Option<Vec<String>>,
    /// Pre-level maps stored the pre-bridge elevation for hill shading.
    pub bare: Option<Vec<String>>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct MapIndex {
    #[serde(default)]
    pub power: bool,
    #[serde(skip)]
    pub road_trial: Option<std::sync::Arc<road_surfaces::Survey>>,
    #[serde(skip)]
    pub(crate) transmission: Option<std::sync::Arc<transmission::Grid>>,
    #[serde(skip)]
    pub bridge_preview:Option<std::sync::Arc<bridge_preview::Preview>>,
    #[serde(skip)]
    pub countryside:Option<std::sync::Arc<countryside::Extent>>,
    pub format: u32,
    pub area: String,
    #[serde(default)]
    pub built: String,
    pub size: [f64; 2],
    pub origin: [f64; 2],
    #[serde(default)]
    pub bbox_wgs84: Option<[f64; 4]>,
    pub tile: f64,
    pub cols: u32,
    pub rows: u32,
    pub tiles: Vec<Vec<u32>>,
    pub terrain: TerrainMetadata,
    #[serde(default, rename = "iprRef")]
    pub ipr_ref: Option<f64>,
    #[serde(default)]
    pub gzip: bool,
    #[serde(default)]
    pub tin: Option<TinMetadata>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct TinMetadata {
    pub format: u32,
    pub tiles: Vec<String>,
}
mod transmission;
impl MapIndex {
    pub fn is_source_anywhere(&self)->bool{self.format==2&&self.area=="anywhere"&&self.built.is_empty()&&self.terrain.unit==0.1&&self.cols==0&&self.rows==0&&self.tiles.is_empty()&&self.size==[0.,0.]&&self.origin==[0.,0.]&&self.tile==250.&&self.terrain.n==63&&(self.terrain.step-250./62.).abs()<1e-12&&self.ipr_ref==Some(180.)&&self.bbox_wgs84.is_some_and(|b|(b[2]-b[0]-0.001).abs()<1e-9&&(b[3]-b[1]-0.001).abs()<1e-9)&&!self.gzip&&self.tin.is_none()&&self.terrain.structures.as_ref().is_none_or(Vec::is_empty)&&self.terrain.bare.as_ref().is_none_or(Vec::is_empty)}
    pub async fn fetch(source:&impl AssetSource)->Result<Self>{
        Self::fetch_survey(source, true).await
    }
    pub async fn fetch_survey(source: &impl AssetSource, power: bool) -> Result<Self> {
        let raw=source.read("index.json").await?;let mut index=Self::decode(&raw)?;
        if power && index.power {
            index.transmission = transmission::fetch(source, &index).await.map(std::sync::Arc::new);
        }
        if let Some(country)=source.countryside(){country.check_index(&raw,&index)?;index.countryside=Some(country);}
        Ok(index)
    }
    pub fn contains_tile(&self,id:streaming::TileId)->bool{self.tiles.iter().any(|t|i64::from(t[0])==i64::from(id.0)&&i64::from(t[1])==i64::from(id.1))||self.countryside.as_ref().is_some_and(|c|c.contains_tile(id))}
    pub fn tile_ids(&self)->impl Clone+Iterator<Item=streaming::TileId>+'_ {
        self.tiles.iter().map(|t|streaming::TileId(t[0] as i32,t[1] as i32)).chain(self.countryside.iter().flat_map(|c|c.recipe().records.iter()).filter(|t|!t.partial).map(|t|streaming::TileId(t.tile[0],t.tile[1])))
    }
    /// Local original/prepared order, plus only the actual nearby generated
    /// members. The full Source countryside is never enumerated eagerly.
    pub fn local_tile_ids(&self,id:streaming::TileId)->impl Iterator<Item=streaming::TileId>+'_ {
        self.tile_ids().filter(move|t|t.0.abs_diff(id.0)<=1&&t.1.abs_diff(id.1)<=1).chain((-1..=1).flat_map(move|di|(-1..=1).filter_map(move|dj|{
            let t=streaming::TileId(id.0.checked_add(di)?,id.1.checked_add(dj)?);
            self.countryside.as_ref().filter(|c|c.dynamic_source().is_some()).is_some_and(|c|c.contains_tile(t)).then_some(t)
        })))
    }
    pub fn effective_grid(&self)->[u32;2]{
        self.countryside.iter().flat_map(|c|c.recipe().records.iter()).fold([self.cols,self.rows],|[x,y],t|[x.max((i64::from(t.tile[0])+1).max(0) as u32),y.max((i64::from(t.tile[1])+1).max(0) as u32)])
    }
    pub fn grid_limits(&self)->[[i32;2];2]{
        let mut lo=[0,0];let mut hi=[self.cols.saturating_sub(1)as i32,self.rows.saturating_sub(1)as i32];
        for t in self.countryside.iter().flat_map(|c|c.recipe().records.iter()){for a in 0..2{lo[a]=lo[a].min(t.tile[a]);hi[a]=hi[a].max(t.tile[a]);}}
        if let Some(bounds)=self.countryside.as_ref().and_then(|c|c.grid_limits()){for a in 0..2{lo[a]=lo[a].min(bounds[0][a]);hi[a]=hi[a].max(bounds[1][a]);}}
        [lo,hi]
    }
    /// A position for requesting a known tile, including the last surveyed
    /// strip. This is geometry only. Coverage still owns membership and holes.
    pub fn tile_interior(&self, id: streaming::TileId) -> Option<[f64; 2]> {
        let [x, y, u, v] = self.tile_bounds(id)?;
        (x < u && y < v).then_some([(x + u) * 0.5, (y + v) * 0.5])
    }
    pub fn tile_bounds(&self,id:streaming::TileId)->Option<[f64;4]>{
        if let Some(b)=self.countryside.as_ref().and_then(|c|c.tile_bounds(id)){return Some(b);}
        if id.0<0||id.1<0||i64::from(id.0)>=i64::from(self.cols)||i64::from(id.1)>=i64::from(self.rows){return None;}
        let x=f64::from(id.0)*self.tile-self.origin[0];let y=f64::from(id.1)*self.tile-self.origin[1];
        Some([x,y,(x+self.tile).min(self.size[0]-self.origin[0]),(y+self.tile).min(self.size[1]-self.origin[1])])
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let this: Self =
            serde_json::from_slice(&unpack(bytes)?).context("invalid map index JSON")?;
        ensure!(
            this.format == 2,
            "unsupported map format {} (expected 2)",
            this.format
        );
        ensure!(
            (this.cols > 0 && this.rows > 0 && this.cols <= 10000 && this.rows <= 10000)||this.is_source_anywhere(),
            "invalid map dimensions"
        );
        ensure!(
            this.tile.is_finite() && this.tile > 0.0 && this.tile <= 10000.0,
            "invalid tile size"
        );
        ensure!(
            (this.size.iter().all(|v| v.is_finite() && *v > 0.0)||this.is_source_anywhere())
                && this.origin.iter().all(|v| v.is_finite()),
            "invalid map coordinates"
        );
        ensure!(
            (2..=1024).contains(&this.terrain.n),
            "terrain grid n must be 2..1024"
        );
        ensure!(
            this.terrain.step.is_finite()
                && this.terrain.step > 0.0
                && (this.terrain.step * (this.terrain.n - 1) as f64 - this.tile).abs() < 0.01,
            "terrain grid does not span nominal tile"
        );
        ensure!(
            this.terrain.unit.is_finite() && this.terrain.unit > 0.0 && this.terrain.unit <= 1.0,
            "invalid terrain height unit"
        );
        ensure!(this.reference().is_finite(), "invalid height reference");
        if this.built.is_empty()&&!this.is_source_anywhere(){
            #[derive(Deserialize)]struct BuiltPresence{built:Option<String>}
            let presence:BuiltPresence=serde_json::from_slice(&unpack(bytes)?)?;
            ensure!(presence.built.is_some(),"map built identity absent");
        }
        if let Some(bbox) = this.bbox_wgs84 {
            geo::LocalProjection::new(bbox)?;
        }
        let mut keys = std::collections::HashSet::new();
        for t in &this.tiles {
            ensure!(
                (3..=4).contains(&t.len()) && t[0] < this.cols && t[1] < this.rows,
                "invalid tile index entry"
            );
            ensure!(keys.insert((t[0], t[1])), "duplicate tile index entry");
        }
        if let Some(structures) = &this.terrain.structures {
            let mut seen = std::collections::BTreeSet::new();
            for key in structures {
                let (i, j) = key.split_once('_').context("invalid level tile key")?;
                let pair = (
                    i.parse::<u32>().context("invalid level east index")?,
                    j.parse::<u32>().context("invalid level north index")?,
                );
                ensure!(
                    pair.0 < this.cols && pair.1 < this.rows && seen.insert(pair),
                    "out-of-range or duplicate level tile key"
                );
            }
        }
        if let Some(bare) = &this.terrain.bare {
            let mut seen = std::collections::BTreeSet::new();
            for key in bare {
                let (i, j) = key.split_once('_').context("invalid bare terrain key")?;
                let pair = (i.parse::<u32>()?, j.parse::<u32>()?);
                ensure!(
                    keys.contains(&pair) && *key == format!("{}_{}", pair.0, pair.1)
                        && seen.insert(pair),
                    "absent or duplicate bare terrain tile"
                );
            }
        }
        if let Some(tin) = &this.tin {
            ensure!(tin.format == 1, "unsupported TIN index format");
            let mut seen = std::collections::BTreeSet::new();
            for key in &tin.tiles {
                let (i, j) = key.split_once('_').context("invalid TIN tile key")?;
                let pair = (
                    i.parse::<u32>().context("invalid TIN east index")?,
                    j.parse::<u32>().context("invalid TIN north index")?,
                );
                ensure!(
                    keys.contains(&pair) && seen.insert(pair),
                    "unknown or duplicate TIN tile key"
                );
            }
        }
        Ok(this)
    }
    pub fn reference(&self) -> f64 {
        self.ipr_ref.unwrap_or_else(default_ref)
    }
    pub fn projection(&self) -> Result<geo::LocalProjection> {
        geo::LocalProjection::new(self.bbox_wgs84.context("map has no geographic reference")?)
    }
}
#[derive(Debug, Deserialize)]
pub struct IprCounts {
    pub triangles: u32,
    pub buildings: u32,
}
#[derive(Debug, Deserialize)]
pub struct TileMetadata {
    #[serde(skip)]
    pub(crate) bulhar: bool,
    #[serde(default,rename="pathBridges")]
    pub path_bridges: Vec<path_bridges::Path>,
    #[serde(default,rename="nativePaint")]
    pub native_paint:Option<Box<road_markings::StreetPaint>>,
    #[serde(default)]
    pub rails: Option<Vec<static_tram::Rail>>,
    // Ten metres beyond the tile edge. A sign belongs to its source tile
    // even when moving it to the kerb takes it into the next tile.
    #[serde(default, rename = "nativeNearbyTrams")]
    pub(crate) nearby_trams: Vec<Vec<[f64; 2]>>,
    #[serde(default, rename="railReach")]
    pub rail_reach:Vec<static_tram::Reach>,
    #[serde(default, rename="deckRails")]
    pub deck_rails: Option<Vec<static_tram::DeckRail>>,
    #[serde(default,rename="bridgeTracks")]
    pub bridge_tracks:Option<Vec<static_tram::DeckRail>>,
    #[serde(default)]
    pub station:Option<static_tram::StationDeckTracks>,
    pub i: i32,
    pub j: i32,
    pub r#box: [f64; 4],
    pub ipr: Option<IprCounts>,
    #[serde(default)]
    pub roads: std::collections::BTreeMap<String, Vec<bounded::Polygon>>,
    #[serde(default, rename="streetPaving")]
    pub street_paving: Option<Box<street_paving::Paving>>,
    #[serde(default)]
    pub areas: std::collections::BTreeMap<String, Vec<bounded::Polygon>>,
    #[serde(default)]
    pub buildings: Vec<bounded::Building>,
    #[serde(default)]
    pub utility:Vec<utility_covers::Mark>,
    #[serde(default)]
    pub marks:Vec<Vec<[f64;2]>>,
    #[serde(default)]
    pub sections:Vec<crate::parking_inputs::Section>,
    #[serde(default)]
    pub sheds:Vec<Vec<f64>>,
    /// Taken out once the villa quarters' fences are planned.
    #[serde(default)]
    pub plots:Vec<villa_fences::Plot>,
    #[serde(default)]
    pub crossings:Vec<Vec<[f64;2]>>,
    #[serde(skip)]
    pub source_solid_present:bool,
    /// Petrol station roofs that stand in the air (fuel_canopies.rs).
    #[serde(skip)]
    pub canopies:Vec<fuel_canopies::Canopy>,
    #[serde(default)]
    pub solid: Vec<bounded::Polygon>,
    #[serde(default)]
    pub structures: Vec<bounded::Structure>,
    #[serde(default)]
    pub walls: Vec<bounded::Barrier>,
    #[serde(default)]
    pub fences: Vec<bounded::Barrier>,
    #[serde(default)]
    pub flights: Vec<surveyed_stairs::Flight>,
    #[serde(default)]
    pub terraces: Option<Vec<terrain::Terrace>>,
    #[serde(default, rename = "stepLines")]
    pub step_lines: Vec<terrain::StepLine>,
    #[serde(default)]
    pub drive: Vec<roads::Street>,
    #[serde(default)]
    pub walk: Vec<roads::Street>,
    #[serde(default)]
    pub magistrala: Vec<levels::Grade>,
    #[serde(default)]
    pub weirs: Vec<Vec<[f64; 2]>>,
}
impl TileMetadata {
    /// The overlay also draws weir strips crossing an adjacent dry tile.
    /// Both Page admission paths must retain the worker's exact chunk owner.
    pub fn has_water_overlay(&self) -> bool {
        !self.weirs.is_empty() || self.areas.get("water").is_some_and(|p| !p.is_empty())
    }

    pub fn decode(bytes: &[u8], index: &MapIndex, i: i32, j: i32) -> Result<Self> {
        let mut tile = Self::decode_original(bytes,index,i,j)?;
        if let Some(p) = &index.bridge_preview {
            p.apply(index,&mut tile,None,None,crate::tile_job::physics_budget::INPUT_BYTES)?;
        }
        Ok(tile)
    }
    pub(crate) fn decode_original(bytes: &[u8], index: &MapIndex, i: i32, j: i32) -> Result<Self> {
        let decoded=unpack(bytes)?;
        let mut t:Self=serde_json::from_slice(&decoded).context("invalid tile JSON")?;
        #[derive(Deserialize)]
        struct Extras {
            solid:Option<serde::de::IgnoredAny>,
            #[serde(rename="technicalLots")]
            technical_lots:Option<Vec<crate::parking_inputs::Lot>>,
        }
        let extras=serde_json::from_slice::<Extras>(&decoded)?;
        t.source_solid_present=extras.solid.is_some();
        // tiles.ts resolves one-way turn counts before lane measurement,
        // parking and the ground workers, not just during graph admission.
        for edge in &mut t.drive {
            if let Some(n) = edge.source_lanes {
                ensure!(edge.oneway && edge.lanes.is_none_or(|k| k == 0.)
                    && n.is_finite() && n >= 1. && n.fract() == 0., "invalid inferred one-way lane count");
                edge.lanes = Some(n);
            }
        }
        path_bridges::validate(&t.path_bridges)?;
        path_bridges::canopies(&mut t);
        fuel_canopies::mark(&mut t, index);
        if let Some(p)=&t.native_paint {
            ensure!(p.lowered.len()<=4096 && p.lowered.iter().all(kerb_height::Lowered::valid)
                && p.tactile.len()<=4096, "crossing end survey");
            ensure!(p.decks.len()<=t.structures.len(),"deck paint level count");
            for (i,d) in p.decks.iter().enumerate(){
                ensure!(!p.decks[..i].iter().any(|e|e.level==d.level)&&t.structures.iter().any(|s|s.level==d.level&&s.kind==levels::Kind::Bridge),"deck paint ownership");
                d.validate()?;
            }
            ensure!(p.stops.len()<=4096 && p.stops.iter().all(|l|
                [l.x,l.y,l.ang,l.near,l.far,l.from,l.to].into_iter().all(f64::is_finite)
                && l.near>=0.&&l.far>l.near&&l.far<64.&&l.from>=0.&&l.to>l.from&&l.to<128.),
                "invalid surveyed tram boarding lane");
        }
        if let Some(lots)=extras.technical_lots {
            ensure!(t.sections.iter().any(|s|s.bays.is_some()),"unexpected technical parking geometry");
            t.areas.insert("parking".into(),lots.into_iter().map(|l|l.rings).collect());
        }
        ensure!(
            t.i == i && t.j == j,
            "tile coordinates disagree with requested {i}_{j}"
        );
        for (actual, expected) in t.r#box.iter().zip(index.tile_bounds(streaming::TileId(i,j)).context("tile outside authenticated map/country domain")?) {
            ensure!(
                actual.is_finite() && (actual - expected).abs() < 0.02,
                "tile box disagrees with map origin/scale"
            );
        }
        street_paving::fit(&mut t)?;
        rokytka::fit(&mut t);
        bulhar::fit(&mut t,index);
        utility_covers::fit(&mut t)?;
        Ok(t)
    }
}
#[derive(Debug)]
pub struct HeightGrid {
    pub n: usize,
    pub step: f64,
    pub heights: Vec<f64>,
    pub labels: Option<Vec<u8>>,
}
impl HeightGrid {
    pub fn decode(bytes: &[u8], meta: &TerrainMetadata, reference: f64) -> Result<Self> {
        ensure!(
            (2..=1024).contains(&meta.n)
                && meta.step.is_finite()
                && meta.step > 0.0
                && meta.unit.is_finite()
                && meta.unit > 0.0
                && reference.is_finite(),
            "invalid terrain metadata"
        );
        let points = meta.n * meta.n;
        ensure!(
            bytes.len() == 2 * points || bytes.len() == 3 * points,
            "invalid terrain length: expected {} or {}, got {}",
            points * 2,
            points * 3,
            bytes.len()
        );
        let heights = bytes[..2 * points]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| {
                (u16::from_le_bytes([v[0], v[1]]) as f64 * meta.unit + 100.0 - reference) as f32
                    as f64
            })
            .collect();
        Ok(Self {
            n: meta.n,
            step: meta.step,
            heights,
            labels: (bytes.len() == 3 * points && bytes[2 * points..].iter().any(|&l| l > 0))
                .then(|| bytes[2 * points..].to_vec()),
        })
    }
    pub fn sample(&self, east: f64, north: f64) -> f64 {
        let x = (east / self.step).clamp(0.0, (self.n - 1) as f64);
        let y = (north / self.step).clamp(0.0, (self.n - 1) as f64);
        let i = (x.floor() as usize).min(self.n - 2);
        let j = (y.floor() as usize).min(self.n - 2);
        let (u, v) = (x - i as f64, y - j as f64);
        let h = |a, b| self.heights[b * self.n + a];
        (h(i, j) * (1.0 - u) + h(i + 1, j) * u) * (1.0 - v)
            + (h(i, j + 1) * (1.0 - u) + h(i + 1, j + 1) * u) * v
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
}
#[derive(Default, Debug)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    /// Sorted, non-overlapping triangle-aligned vertex ranges. All other faces
    /// use ordinary back-face culling. Spatial partitioning retains this state.
    pub double_sided: Vec<std::ops::Range<usize>>,
    /// Source aboveOnly/outsideTunnel policy, retained independently of material.
    pub visibility: Vec<VisibilityRange>,
    pub materials: Vec<MaterialRange>,
    pub render_roles: Vec<render_roles::Range>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum MaterialFamily {
    #[default]
    FlatLit,
    CharlesStone,
    TunnelWall,
    TunnelSoffit,
    Asphalt,
    Pavement,
    Setts,
    AreaAsphalt,
    AreaSetts,
    ShelteredAsphalt,
    AreaFlatLit,
    Dirt,
    PathMosaic,
    TramBallast,
    BedLawn,
    /// Flat bridge asphalt only where Source has no separate level slabs.
    LegacyBridge,
    /// Actual Source passage finish0..24;25 is the lit portal surround.
    Passage(u8),
    CourtPaint,
    ZebraPaint,
    TactileStuds,
    TactileRibs,
    LanePaint,
    HatchPaint,
    TaperPaint,
    CyclePaint,
    ParkingPaint,
    ArrowPaint,
    GraniteTread,
    KerbStone,
}
const _:()=assert!(std::mem::size_of::<MaterialFamily>()==2);
impl MaterialFamily{pub fn index(self)->usize{match self{Self::Dirt=>30,Self::PathMosaic=>31,Self::TramBallast=>32,Self::BedLawn=>53,Self::LegacyBridge=>33,Self::KerbStone=>29,Self::GraniteTread=>28,Self::HatchPaint=>50,Self::TaperPaint=>51,Self::CyclePaint=>52,Self::LanePaint=>25,Self::ParkingPaint=>26,Self::ArrowPaint=>27,Self::ZebraPaint=>22,Self::TactileStuds=>23,Self::TactileRibs=>24,Self::CourtPaint=>21,Self::CharlesStone=>20,Self::FlatLit=>0,Self::TunnelWall=>1,Self::TunnelSoffit=>2,Self::Asphalt=>3,Self::Pavement=>4,Self::Setts=>5,Self::AreaAsphalt=>6,Self::AreaSetts=>7,Self::ShelteredAsphalt=>8,Self::AreaFlatLit=>9,Self::Passage(25)=>19,Self::Passage(finish @ 0..=8)=>10+usize::from(finish),Self::Passage(finish)=>25+usize::from(finish)}}}

#[derive(Debug)]
pub struct MaterialRange {
    pub vertices: std::ops::Range<usize>,
    pub family: MaterialFamily,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Visibility {
    pub earth_bore: bool,
    pub above_only: bool,
    pub street_only: bool,
}
impl Visibility {
    pub fn visible(self, street: bool, underground: bool) -> bool {
        !((self.street_only && !street)
            || (street && (self.above_only || (underground && self.earth_bore))))
    }
}
#[derive(Debug)]
pub struct VisibilityRange {
    pub vertices: std::ops::Range<usize>,
    pub policy: Visibility,
}
fn linear(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}
impl Mesh {
    pub fn validate_materials(&self) -> Result<()> {
        let mut end = 0;
        for r in &self.materials {
            ensure!(
                r.vertices.start >= end
                    && r.vertices.start < r.vertices.end
                    && r.vertices.end <= self.vertices.len()
                    && r.vertices.start.is_multiple_of(3)
                    && r.vertices.end.is_multiple_of(3),
                "invalid mesh material ranges"
            );
            end = r.vertices.end;
        }
        Ok(())
    }
    pub fn append(&mut self, other: Self) {
        let offset = self.vertices.len();
        self.double_sided.extend(
            other
                .double_sided
                .into_iter()
                .map(|r| r.start + offset..r.end + offset),
        );
        self.visibility
            .extend(other.visibility.into_iter().map(|r| VisibilityRange {
                vertices: r.vertices.start + offset..r.vertices.end + offset,
                policy: r.policy,
            }));
        self.materials
            .extend(other.materials.into_iter().map(|r| MaterialRange {
                vertices: r.vertices.start + offset..r.vertices.end + offset,
                family: r.family,
            }));
        self.render_roles.extend(other.render_roles.into_iter().map(|r| {
            render_roles::Range {
                vertices: r.vertices.start + offset..r.vertices.end + offset,
                role: r.role,
            }
        }));
        self.vertices.extend(other.vertices);
    }
    pub fn terrain_clipped(grid: &HeightGrid, b: [f64; 4]) -> Self {
        let mut mesh = Self::default();
        let color = [linear(145), linear(158), linear(122)];
        let at = |x: f64, y: f64| sop_core::render_position(b[0] + x, b[1] + y, grid.sample(x, y));
        for j in 0..grid.n - 1 {
            for i in 0..grid.n - 1 {
                let (x, y) = (i as f64 * grid.step, j as f64 * grid.step);
                if x >= b[2] - b[0] || y >= b[3] - b[1] {
                    continue;
                }
                let (u, v) = (
                    (x + grid.step).min(b[2] - b[0]),
                    (y + grid.step).min(b[3] - b[1]),
                );
                mesh.triangle([at(x, y), at(u, y), at(x, v)], color);
                mesh.triangle([at(u, y), at(u, v), at(x, v)], color);
            }
        }
        mesh
    }
    pub fn triangle(&mut self, points: [[f32; 3]; 3], color: [f32; 3]) {
        let [a, b, c] = points.map(glam::Vec3::from);
        let normal = (b - a).cross(c - a).normalize_or_zero().to_array();
        self.vertices.extend(points.map(|position| Vertex {
            position,
            normal,
            color,
            uv: [0.; 2],
        }));
    }
    pub fn terrain(grid: &HeightGrid, corner: [f64; 2]) -> Self {
        let mut mesh = Self::default();
        let at = |x: usize, y: usize| {
            sop_core::render_position(
                corner[0] + x as f64 * grid.step,
                corner[1] + y as f64 * grid.step,
                grid.heights[y * grid.n + x],
            )
        };
        for y in 0..grid.n - 1 {
            for x in 0..grid.n - 1 {
                let color = [linear(145), linear(158), linear(122)];
                mesh.triangle([at(x, y), at(x + 1, y), at(x, y + 1)], color);
                mesh.triangle([at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)], color);
            }
        }
        mesh
    }
    pub fn ipr(bytes: &[u8], corner: [f64; 2], counts: &IprCounts) -> Result<Self> {
        ensure!(bytes.len() >= 8, "IPR needs an 8-byte header");
        let triangles = u32::from_le_bytes(bytes[..4].try_into()?) as usize;
        let buildings = u32::from_le_bytes(bytes[4..8].try_into()?);
        ensure!(
            triangles == counts.triangles as usize && buildings == counts.buildings,
            "IPR header counts disagree with tile JSON"
        );
        let color_at = (8_usize
            .checked_add(triangles.checked_mul(18).context("IPR count overflow")?)
            .context("IPR offset overflow")?
            + 3)
            & !3;
        let legacy = color_at
            .checked_add(triangles * 3)
            .context("IPR color overflow")?;
        ensure!(
            bytes.len() <= MAX_ASSET_BYTES
                && (bytes.len() == legacy || bytes.len() == legacy + triangles),
            "invalid IPR length: expected {} or {}, got {}",
            legacy,
            legacy + triangles,
            bytes.len()
        );
        if triangles == 0 && bytes.len() != 8 {
            bail!("empty IPR must be exactly 8 bytes");
        }
        let mut mesh = Self {
            vertices: Vec::with_capacity(triangles * 3),
            ..Default::default()
        };
        for t in 0..triangles {
            let mut points = [[0.0; 3]; 3];
            for (v, point) in points.iter_mut().enumerate() {
                let at = 8 + t * 18 + v * 6;
                let word =
                    |o| i16::from_le_bytes([bytes[at + o], bytes[at + o + 1]]) as f64 / 100.0;
                // IPR height already uses the map reference: do not subtract it again.
                *point =
                    sop_core::render_position(corner[0] + word(0), corner[1] + word(4), word(2));
            }
            mesh.triangle(
                points,
                [
                    linear(bytes[color_at + t * 3]),
                    linear(bytes[color_at + t * 3 + 1]),
                    linear(bytes[color_at + t * 3 + 2]),
                ],
            );
        }
        Ok(mesh)
    }
}

pub mod tram_service;
pub mod police_tracks;

pub mod spray;

pub mod lamp_post_source;
