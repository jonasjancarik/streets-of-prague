//! Source furniture placement on a prepared tile. Production uses the complete
//! zone pass with standing trees. Mapped-only fixtures retain their own scope.
use crate::{
    MapIndex,
    asset_hash::sha256,
    bounded::{Polygon, World},
    furniture_placement as furniture,
    streaming::TileId,
    tile_sources::TileSources,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{io::Read, mem::size_of, sync::Arc};
mod rigid;
mod inference;
pub mod fountains;
pub mod rubbish;
pub mod sites;
pub mod street_props;
pub use rigid::{MAX_RIGID_BINS, RigidPose, RigidSource};
const MAX_JSON: usize = 16 * 1024 * 1024;
const MAX_ROWS: usize = 131072;
// The source survey authenticates ALL lamp rows, independently of the furniture
// catalogue count. Praha has168136 lamps but only63946 furniture points.
const MAX_SURVEY_ROWS: usize = 262_144;
const MAX_SURVEY_ENCODED: usize = 2 * 1024 * 1024;
const MAX_SURVEY_DECODED: usize = 4 + MAX_SURVEY_ROWS * 9;
const MAX_BINS: usize = 1024;

/// Mapped furniture uses catalogue indices. Inferred furniture uses the
/// two 15-bit coordinates from inference::row. Bit 31 belongs to audio.
/// Callers still authenticate the actual row against its tile receipt.
pub const fn valid_row_id(row:u32)->bool {
    row < MAX_ROWS as u32 || row >> 30 == 1
}

#[test]
fn bin_identity_domains_are_disjoint_from_audio() {
    assert!(valid_row_id(54_266));
    assert!(valid_row_id(0x6026_40d9));
    assert!(valid_row_id(0x7fff_ffff));
    assert!(!valid_row_id(MAX_ROWS as u32));
    assert!(!valid_row_id(0xe026_40d9));
}
pub(crate) const MAX_PREP: usize = 64 * 1024 * 1024;
#[derive(Clone, Copy)]
struct Row {
    index: u32,
    kind: furniture::Kind,
    x: f32,
    y: f32,
    angle: f32,
    size:Option<[f64;2]>,
}
pub struct Catalogue {
    index: Arc<MapIndex>,
    rows: Vec<Row>,
    counts: [usize; furniture::KINDS],
    hash: [u8; 32],
    survey_hash: [u8; 32],
    survey_rows: usize,
    lamps: Vec<[f32;2]>,
}
#[derive(Deserialize)]
struct RawCatalogue {
    kinds: Vec<String>,
    points: Vec<SurveyRow>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum SurveyRow {
    Point([f64;4]),
    Sized([f64;6]),
}
pub(crate) fn json_preflight(bytes: &[u8], cap: usize) -> Result<()> {
    ensure!(bytes.len() <= cap, "bin JSON byte cap");
    let (mut string, mut escaped, mut depth, mut count) = (false, false, 0usize, 0usize);
    for &b in bytes {
        if string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                string = false;
            }
        } else if b == b'"' {
            string = true;
        } else if b == b'[' || b == b'{' {
            depth += 1;
            count += 1;
            ensure!(depth <= 32 && count <= 262144, "bin JSON structure cap");
        } else if b == b']' || b == b'}' {
            depth = depth.saturating_sub(1);
        }
    }
    Ok(())
}
// src/map/furniture.ts MAPPED. A wall-mounted post box is resolved later.
fn mapped_kind(name:&str)->Option<furniture::Kind>{
    use furniture::Kind::*;
    Some(match name {
        "bin"=>Bin, "bike stand"=>BikeStand, "parking machine"=>ParkingMachine,
        "bollard"=>Bollard, "post box"=>PostBox, "glass"=>Glass, "clear glass"=>ClearGlass,
        "paper"=>Paper, "plastic"=>Plastic, "cartons"=>Cartons, "metal"=>Metal,
        "stolperstein"=>Stolperstein, "bench"=>Bench, "cabinet"=>Cabinet,
        "advertising column"=>AdvertisingColumn, "poster case"=>PosterCase,
        "drinking fountain"=>DrinkingFountain,
        "billboard"=>Billboard,
        "double billboard"=>DoubleBillboard,
        "dog bags"=>DogBags,
        "book booth"=>BookBooth,
        "lit billboard"=>LitBillboard,
        "lit double billboard"=>LitDoubleBillboard,
        "two-faced clock"=>ClockTwo,
        "three-faced clock"=>ClockThree,
        "four-faced clock"=>ClockFour,
        "ticket machine"=>TicketMachine,
        "touch ticket machine"=>TouchTicketMachine,
        "newsstand"=>Newsstand,
        "Z-BOX"=>ZBox,
        "AlzaBox"=>AlzaBox,
        "textile container"=>TextileContainer,
        "swing"=>Swing,
        "spring rider"=>SpringRider,
        "slide"=>Slide,
        "sandpit"=>Sandpit,
        "boat spring rider"=>BoatRider,
        _=>return None,
    })
}
impl Catalogue {
    /// Source anywhere has no city furniture/survey files. This is a typed
    /// absence receipt for that authenticated zero-grid owner, never a fallback.
    pub fn source_anywhere_absent(index:Arc<MapIndex>)->Result<Self>{
        ensure!(index.is_source_anywhere()&&index.countryside.as_ref().is_some_and(|c|c.dynamic_source().is_some()),"furniture absence requires Source anywhere domain");
        Ok(Self{index,rows:Vec::new(),counts:[0; furniture::KINDS],hash:sha256(b"Source anywhere: no furniture file"),survey_hash:sha256(b"Source anywhere: no survey file"),survey_rows:0,lamps:Vec::new()})
    }

    /// Upgrade only the original Prague sidecar. Production keeps the file
    /// itself for the delivered player. The shell reads its identical plaques.
    pub fn from_map(index: Arc<MapIndex>, mut mapped: Vec<u8>, survey: &[u8]) -> Result<Self> {
        const OLD: [u8;32] = [0x61,0x44,0xEA,0x9D,0xCC,0xE0,0x82,0x1F,0x03,0x8C,0xD2,0x1A,0x58,0x66,0x3C,0x5A,0x3D,0x73,0x23,0x25,0x86,0x1B,0xB3,0xEE,0x6F,0x67,0xA4,0x92,0x43,0xEE,0x82,0x4F];
        const CURRENT: [u8;32] = [0x1c,0x6d,0x68,0xf4,0x01,0xe8,0xa6,0x3d,0x3e,0xa0,0xa6,0x43,0x0c,0xc5,0x1e,0xa7,0x0b,0x3e,0xb3,0x8b,0xe1,0xab,0x52,0xb1,0xd9,0x06,0x05,0x61,0xde,0xdf,0x39,0x5a];
        const SIZE: usize = 1_587_082;
        if index.area=="praha" && index.tile==250. && index.origin==[17313.84,13069.33]
            && index.bbox_wgs84==Some([14.2244,49.9419,14.7068,50.1774])
            && mapped.len()==1_498_566 && sha256(&mapped)==OLD {
            mapped.clear();
            mapped.try_reserve_exact(SIZE+1)?;
            let bytes=include_bytes!("../../../assets/street-furniture-e0af0444.json.gz");
            flate2::read::GzDecoder::new(bytes.as_slice()).take(SIZE as u64+1).read_to_end(&mut mapped)?;
            ensure!(mapped.len()==SIZE && sha256(&mapped)==CURRENT,"Prague furniture survey identity");
        }
        Self::decode(index,&mapped,survey)
    }

    /// Both actual map-wide files are required by source furnitureEnabled. The
    /// survey is authenticated/validated once, not used as invented lamp geometry.
    pub fn decode(index: Arc<MapIndex>, json: &[u8], survey: &[u8]) -> Result<Self> {
        json_preflight(json, 4 * 1024 * 1024)?;
        ensure!(survey.len() <= MAX_SURVEY_ENCODED, "bin lamp survey encoded cap");
        let mut decoded = Vec::new();
        decoded.try_reserve_exact(MAX_SURVEY_DECODED+1)?;
        if survey.starts_with(&[31, 139, 8]) {
            flate2::read::GzDecoder::new(survey)
                .take((MAX_SURVEY_DECODED + 1) as u64)
                .read_to_end(&mut decoded)?;
        } else {
            ensure!(survey.len() <= MAX_SURVEY_DECODED, "bin lamp survey cap");
            decoded.extend_from_slice(survey);
        }
        ensure!(decoded.len() >= 4, "bin source lamp survey absent");
        let count = u32::from_le_bytes(decoded[..4].try_into()?) as usize;
        ensure!(
            count <= MAX_SURVEY_ROWS
                && 4 + count * 9 <= decoded.len()
                && decoded.len() <= MAX_SURVEY_DECODED,
            "bin source lamp survey layout"
        );
        ensure!(
            decoded[4..4 + count * 8]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|b| f32::from_le_bytes(*b).is_finite()),
            "bin lamp survey nonfinite"
        );
        let mut lamps=Vec::new();
        lamps.try_reserve_exact(count)?;
        lamps.extend(decoded[4..4+count*8].as_chunks::<8>().0.iter().map(|b|[
            f32::from_le_bytes(b[..4].try_into().unwrap()),f32::from_le_bytes(b[4..].try_into().unwrap())
        ]));
        lamps.sort_unstable_by(|a,b| a[0].total_cmp(&b[0]));
        let raw: RawCatalogue = serde_json::from_slice(json)?;
        ensure!(
            raw.kinds.len() <= 256
                && raw.kinds.iter().all(|s| s.len() <= 128)
                && raw.points.len() <= MAX_ROWS,
            "bin catalogue count cap"
        );
        ensure!(
            raw.kinds.iter().any(|k| k == "bin"),
            "bin source kind missing"
        );
        let mut rows = Vec::new();
        rows.try_reserve_exact(raw.points.len())?;
        let mut counts=[0;furniture::KINDS];
        let kinds:Vec<_>=raw.kinds.iter().map(|name|mapped_kind(name)).collect();
        for (i, row) in raw.points.into_iter().enumerate() {
            let ([x,y,kind,degrees],dims)=match row{
                SurveyRow::Point(p)=>(p,None),
                SurveyRow::Sized([x,y,k,a,w,d])=>([x,y,k,a],Some([w,d])),
            };
            ensure!(
                [x, y, kind, degrees].into_iter().all(f64::is_finite)
                    && x.abs() <= 1e6
                    && y.abs() <= 1e6
                    && degrees.abs() <= 1e6
                    && kind >= 0.
                    && kind.fract() == 0.,
                "bin catalogue row invalid"
            );
            if let Some(&Some(kind))=kinds.get(kind as usize) {
                counts[kind as usize]+=1;
                rows.push(Row {
                    kind,
                    index: i as u32,
                    size:dims.filter(|p|kind==furniture::Kind::Sandpit && p.iter().all(|v|(0.9..=10.).contains(v))).map(|p|p.map(|v|v*0.5)),
                    x: x as f32,
                    y: y as f32,
                    angle: ((if degrees == 0. { 0. } else { degrees }) * std::f64::consts::PI
                        / 180.) as f32,
                });
            }
        }
        // One narrow easting range per tile, restored to file order before placement.
        rows.sort_unstable_by(|a,b|a.x.total_cmp(&b.x));
        Ok(Self {
            index,
            rows,
            counts,
            hash: sha256(json),
            survey_hash: sha256(survey),
            survey_rows: count,
            lamps,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.rows.capacity() * size_of::<Row>() + self.lamps.capacity()*size_of::<[f32;2]>()
    }
    pub fn mapped_bins(&self) -> usize {
        self.counts[furniture::Kind::Bin as usize]
    }
    pub fn mapped_benches(&self)->usize { self.counts[furniture::Kind::Bench as usize] }
    pub fn mapped_counts(&self)->&[usize]{&self.counts}
    pub fn source_hash(&self) -> [u8; 32] {
        self.hash
    }
    pub fn survey_hash(&self) -> [u8; 32] {
        self.survey_hash
    }
    pub fn survey_rows(&self) -> usize { self.survey_rows }
    pub fn uses_map(&self,index:&Arc<MapIndex>)->bool {Arc::ptr_eq(&self.index,index)}
}
#[derive(Deserialize)]
struct RawTile {
    i: i32,
    j: i32,
    r#box: [f64; 4],
    #[serde(default)]
    buildings: Vec<Building>,
    solid: Option<Vec<Polygon>>,
    roads: crate::standing_trees::OrderedRoads,
    #[serde(default)]
    walk: Vec<furniture::Walk>,
    #[serde(default)]
    passages: Vec<furniture::Passage>,
    #[serde(default)]
    trees: Vec<Vec<f64>>,
    #[serde(default)]
    plots: Vec<crate::villa_fences::Plot>,
}
#[derive(Deserialize)]
struct Building {
    rings: Polygon,
    #[serde(default)]
    minh: Option<f64>,
    #[serde(default, rename = "noIpr")]
    no_ipr: Option<bool>,
}
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub row: u32,
    pub matrix: [f32; 16],
}
#[derive(Clone,Copy,Debug)]
pub struct MappedInstance {
    pub row:u32,
    pub kind:furniture::Kind,
    pub size:[f64;2],
    pub matrix:[f32;16],
    pub spot:[f64;4],
}
impl MappedInstance {
    /// Tiles.atTicketMachine measures from the accepted face, in map axes.
    pub fn ticket_controls(&self,x:f64,y:f64)->bool {
        use furniture::Kind::{TicketMachine,TouchTicketMachine};
        if !matches!(self.kind,TicketMachine|TouchTicketMachine) { return false; }
        let [px,py,_,angle]=self.spot;
        let (dx,dy)=(x-px,y-py);
        if dx*dx+dy*dy>1.8*1.8 {return false;}
        let (s,c)=angle.sin_cos();
        dx*s-dy*c>0.15 && (dx*c+dy*s).abs()<1.05
    }
    /// Source furnitureModels street bounds above the placement origin.
    /// Permanent solids use the same horizontal support as tileWorker.
    pub(crate) fn fixed_span(&self) -> Option<[f64; 2]> {
        use furniture::Kind::*;
        match self.kind {
            WallPostBox => Some([0.8999999761581421, 1.39803147315979]),
            AdvertisingColumn => Some([0., 3.490000009536743]),
            StreetProp => Some([0., 2.7]),
            DrinkingFountain => Some([0., 1.065000057220459]),
            k if k as usize>=20 && !k.flat()=>Some(furniture::models::BOUNDS[k as usize-20].map(|p|p[1])),
            _ => None,
        }
    }
}
pub struct Receipt {
    world: Arc<World>,
    catalogue: Arc<Catalogue>,
    tile: TileId,
    source_digest: [u8; 32],
    metadata_hash: [u8; 32],
    instances: Vec<Instance>,
    inferred: Option<[usize;3]>,
    mapped: Vec<MappedInstance>,
    grates: Vec<[f32;16]>,
    drinking_bowls: Vec<[f32;16]>,
    rubbish: Vec<rubbish::Piece>,
    props: Vec<street_props::Prop>,
    sunk: Vec<[f32; 2]>,
    bare: Vec<street_props::Bare>,
    shop_lights: Vec<street_props::ShopLight>,
    shelter_glass: Vec<street_props::Glass>,
    work: u64,
    staging_bytes: usize,
}
impl Receipt {
    pub fn world(&self) -> &Arc<World> {
        &self.world
    }
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
    pub fn tile(&self) -> TileId {
        self.tile
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.source_digest
    }
    pub fn metadata_hash(&self) -> [u8; 32] {
        self.metadata_hash
    }
    /// Bins, benches and planters added before the surviving survey rows.
    /// None denotes an explicitly unrequested zone pass.
    pub fn inferred(&self)->Option<[usize;3]>{self.inferred}
    pub fn instances(&self) -> &[Instance] {
        &self.instances
    }
    /// Other mapped kinds share the same source, exclusion and matrix pass.
    /// This describes placement, independent of GPU or physics admission.
    pub fn mapped(&self)->&[MappedInstance]{&self.mapped}
    /// Use the same oriented rectangles and vertical spans as fixed_furniture.
    /// Include a small margin for the leaning bike and its handlebars.
    pub fn starter_clear(&self, car: &sop_core::driving::Car, ground: f64) -> bool {
        let dims = car.dimensions();
        let a = dims.length * 0.5 + 0.2;
        let b = dims.width * 0.5 + 0.2;
        let (s, c) = car.h.sin_cos();
        self.mapped().iter().all(|item| {
            let Some([bottom, top]) = item.fixed_span() else { return true };
            let [x, y, z, angle] = item.spot;
            if z - 0.04 + top < ground || z - 0.04 + bottom > ground + dims.height.max(1.6) { return true; }
            let (dx, dy) = (x - car.x, y - car.y);
            let [u, v] = item.size;
            if dx.abs().max(dy.abs()) > a + b + u + v { return true; }
            // A gap along any axis of either rectangle separates them.
            let (t, r) = angle.sin_cos();
            let cos = (c * r + s * t).abs();
            let sin = (s * r - c * t).abs();
            (dx * c + dy * s).abs() > a + u * cos + v * sin
                || (dy * c - dx * s).abs() > b + u * sin + v * cos
                || (dx * r + dy * t).abs() > u + a * cos + b * sin
                || (dy * r - dx * t).abs() > v + a * sin + b * cos
        })
    }
    pub fn grates(&self)->&[[f32;16]] {&self.grates}
    /// Whether a tree grate covers this point: nothing grows through the iron.
    pub fn grate_at(&self,x:f64,y:f64)->bool {
        self.grates.iter().any(|m|{
            let [dx,dz]=[x as f32-m[12],-y as f32-m[14]];
            // Along each side, in units of the side's length: the casting is 1.2 of them wide.
            let side=|a:f32,b:f32|(dx*a+dz*b).abs()/(a*a+b*b);
            side(m[0],m[2])<0.62&&side(m[8],m[10])<0.62
        })
    }
    /// Whether this is a planted bed, sand, a playground's soft ground or a grave, where the
    /// lawn's grass doesn't stand.
    pub fn bed_at(&self,x:f64,y:f64)->bool { street_props::bare_at(&self.bare,x,y) }
    pub fn drinking_bowls(&self) -> &[[f32; 16]] { &self.drinking_bowls }
    pub fn rubbish(&self) -> &[rubbish::Piece] { &self.rubbish }
    pub fn props(&self) -> &[street_props::Prop] { &self.props }
    /// The ground under each prop as props.wgsl reads it, in the same order.
    pub fn sunk(&self) -> &[[f32; 2]] { &self.sunk }
    /// Whether this is the back pane of a shelter that has been driven into.
    pub fn shattered(&self, p: &street_props::Prop) -> bool {
        use street_props::Model::*;
        matches!(p.model, ShelterGlass | ShelterGlassTagged | ShelterGlassMarked | ShelterGlassPapered)
            && self.shelter_glass.get(usize::from(p.design)).is_some_and(|g| g.as_ref().is_some_and(crate::stop_shelters::Glass::broken))
    }
    /// Lit shop windows, for the light they throw outside.
    pub fn shop_lights(&self) -> &[street_props::ShopLight] { &self.shop_lights }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn staging_bytes(&self) -> usize {
        self.staging_bytes
    }
    /// Owned bytes only; retained shared owners are reported separately.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.instances.capacity() * size_of::<Instance>() + self.mapped.capacity()*size_of::<MappedInstance>()+self.grates.capacity()*64
            + self.rubbish.capacity() * size_of::<rubbish::Piece>()
            + self.props.capacity() * size_of::<street_props::Prop>()
            + self.sunk.capacity() * size_of::<[f32; 2]>()
            + self.bare.capacity() * size_of::<street_props::Bare>()
            + self.shop_lights.capacity() * size_of::<street_props::ShopLight>()
            + self.shelter_glass.capacity() * size_of::<street_props::Glass>()
            + self.drinking_bowls.capacity() * size_of::<[f32; 16]>()
    }
    pub fn pinned_world_bytes(&self) -> Result<usize> {
        self.world.retained_bytes()
    }
    pub fn shared_catalogue_bytes(&self) -> usize {
        self.catalogue.retained_bytes()
    }
    pub fn owns(&self, world: &Arc<World>, catalogue: &Arc<Catalogue>) -> bool {
        Arc::ptr_eq(&self.world, world) && Arc::ptr_eq(&self.catalogue, catalogue)
    }
}
/// Same cold raw JSON and source context as TileJob/native_wires; no second
/// world construction and no current renderer/game mutation.
pub(crate) fn prepare(
    world: Arc<World>,
    json: &[u8],
    sources: Option<&TileSources>,
    catalogue: Arc<Catalogue>,
    source_digest: [u8; 32],
    gables: &[Option<crate::building_shell::Gable>],
    fronts: &[crate::building_close::Frontage],
    yards: &[crate::building_shell::yards::Front],
    cancelled: impl Fn() -> bool,
) -> Result<(Receipt,crate::native_benches::Receipt)> {
    ensure!(!cancelled(), "bin preparation cancelled");
    ensure!(
        Arc::ptr_eq(&world.index, &catalogue.index),
        "bin catalogue foreign map owner"
    );
    ensure!(
        world.tiles.len() == 1,
        "bin receipt requires one actual tile"
    );
    json_preflight(json, MAX_JSON)?;
    ensure!(
        json.len().checked_mul(16).is_some_and(|n| n <= MAX_PREP),
        "bin preparation JSON reservation cap"
    );
    let mut raw: RawTile = serde_json::from_slice(json)?;
    let meta = &world.tiles[0].metadata;
    let tile = TileId(raw.i, raw.j);
    ensure!(
        tile == TileId(meta.i, meta.j) && raw.r#box == meta.r#box,
        "bin raw tile/world identity"
    );
    let context = sources.context("bin effective landmark manifest unready")?;
    let solid_bytes = context.wire_solids(tile)?.try_fold(0usize, |bytes, p| {
        p.iter().try_fold(
            bytes + size_of::<Polygon>() + p.len() * size_of::<Vec<[f64; 2]>>(),
            |bytes, r| {
                bytes
                    .checked_add(r.len() * 16)
                    .context("bin landmark reservation overflow")
            },
        )
    })?;
    ensure!(
        json.len() * 16 + solid_bytes < MAX_PREP,
        "bin effective source reservation cap"
    );
    let solids = context.wire_solids(tile)?;
    let ipr = if meta.ipr.is_some() { raw.solid } else { None };
    let mut buildings: Vec<_> = raw
        .buildings
        .into_iter()
        .filter(|b| b.minh.unwrap_or(0.) < 3. && (ipr.is_none() || b.no_ipr == Some(true)))
        .map(|b| crate::tree_land::Building { rings: b.rings })
        .collect();
    buildings.extend(
        ipr.into_iter()
            .flatten()
            .map(|rings| crate::tree_land::Building { rings }),
    );
    buildings.extend(solids.map(|rings| crate::tree_land::Building {
        rings: rings.clone(),
    }));
    let [x0, y0, x1, y1] = raw.r#box;
    let west=catalogue.rows.partition_point(|r| f64::from(r.x)<x0);
    let east=catalogue.rows.partition_point(|r| f64::from(r.x)<x1);
    let candidates=||catalogue.rows[west..east].iter().filter(|r| r.kind!=furniture::Kind::Newsstand && f64::from(r.y)>=y0 && f64::from(r.y)<y1);
    let count=candidates().count();
    let plans=&world.planned_furniture;
    let plan_reserve=plans.len()*(size_of::<MappedInstance>()+size_of::<furniture::Spot>()+64)+crate::native_benches::standing_reservation(plans.len())+crate::native_benches::extra_bytes(plans.iter().map(|p|crate::native_benches::standing_extra(p.kind,p.size)).sum());
    let reserve=json.len()*16+solid_bytes+plan_reserve+rubbish::MAX_BYTES+fountains::MAX_BYTES+street_props::MAX_BYTES
        + count*(size_of::<Row>()+16+size_of::<MappedInstance>()+size_of::<crate::native_benches::Instance>())
        +crate::native_benches::standing_reservation(count)
        +crate::native_benches::extra_bytes(candidates().map(|r|crate::native_benches::standing_extra(r.kind,r.size)).sum());
    ensure!(reserve<MAX_PREP,"mapped furniture preparation overlap");
    let mut selected=Vec::new();
    selected.try_reserve_exact(count)?;
    selected.extend(candidates().copied());
    selected.sort_unstable_by_key(|r|r.index);
    let rows: Vec<_> = selected.iter().map(|r| [r.kind as u8 as f32,r.x,r.y,r.angle]).collect();
    let hides:Vec<_>=context.shelter_hides(tile)?.collect();
    let lamps=&catalogue.lamps;
    let lamps=&lamps[lamps.partition_point(|p|f64::from(p[0])<x0-4.)..lamps.partition_point(|p|f64::from(p[0])<x1+4.)];
    let blocked=|x:f64,y:f64,play:bool|{
        let hit=|p:&Polygon|crate::bounded::in_polygon(p,x,y);
        world.placement_raw(x,y,0)==255 ||
        meta.buildings.iter().any(|b|hit(&b.rings)) || hides.iter().any(|p|hit(p)) ||
        meta.roads.get("trambed").into_iter().flatten().any(hit) ||
        meta.areas.get("water").into_iter().flatten().any(hit) ||
        lamps.iter().any(|p|(f64::from(p[0])-x).hypot(f64::from(p[1])-y)<0.33) ||
        raw.trees.iter().any(|p|p.len()>=2 && (p[0]-x).hypot(p[1]-y)<0.43) ||
        (play && (["pool","parking"].into_iter().flat_map(|k|meta.areas.get(k).into_iter().flatten()).any(hit)
            || meta.structures.iter().flat_map(|s|&s.polys).any(hit)))
    };
    struct Survey<'a>{
        rows:&'a [Row],
        pavement: [&'a [Polygon]; 2],
        ground:&'a dyn Fn(f64,f64)->Result<f64,furniture::Error>,
        obstructed:&'a dyn Fn(f64,f64,bool)->bool,
    }
    impl furniture::Height for Survey<'_>{
        fn pavement(&self, x: f64, y: f64) -> bool {
            self.pavement.into_iter().flatten().any(|p| crate::bounded::in_polygon(p, x, y))
        }
        fn sample(&mut self,x:f64,y:f64)->Result<f64,furniture::Error>{(self.ground)(x,y)}
        fn size(&self,i:usize)->Option<[f64;2]>{self.rows[i].size}
        fn blocked(&self,x:f64,y:f64,play:bool)->bool{(self.obstructed)(x,y,play)}
    }
    let ground = |x, y| {
        if cancelled() {
            return Err(furniture::Error::Unready);
        }
        let z = world.ground(x, y);
        if z.is_finite() {
            Ok(z)
        } else {
            Err(furniture::Error::Unready)
        }
    };
    let pavement = ["pavement", "pavement_asphalt"].map(|key| meta.roads.get(key).map_or(&[][..], Vec::as_slice));
    let mut height=Survey{rows:&selected,ground:&ground,obstructed:&blocked,pavement};
    ensure!(raw.trees.len()<=crate::standing_trees::MAX_TREES,"tree grate survey bound");
    let complete=world.standing_request==crate::standing_trees::Request::Requested && !world.index.is_source_anywhere();
    let (mut out,ordinals,grates,staging_bytes)=if complete{
        let mut ordinals=Vec::new();
        let mut output=inference::Inputs{
            world:&world,json,context,catalogue:&catalogue,tile,rows:&rows,buildings:&buildings,
            roads:&raw.roads.0,walk:&raw.walk,passages:&raw.passages,trees:&raw.trees,reserve,
        }.place(&mut height,&mut ordinals)?;
        let grates=std::mem::take(&mut output.matrices[furniture::Kind::TreeGrate as usize]);
        output.spots.truncate(output.spots.len().checked_sub(grates.len()).context("tree grate suffix")?);
        (output,ordinals,grates,MAX_PREP)
    }else{
        let roads:Vec<_>=["road","sett","dirt"].into_iter().flat_map(|name|raw.roads.0.iter_mut().find(|(k,_)|k==name).map(|(_,v)|std::mem::take(v)).unwrap_or_default()).collect();
    let out = furniture::prepare_mapped_only(
        &rows,
        &buildings,
        &roads,
        &mut height,
        furniture::Limits {
            bytes: MAX_PREP - reserve,
            spots: count.max(1),
            ..Default::default()
        },
    )?;
    let pavement=raw.roads.0.iter().find(|(k,_)|k=="pavement").map_or(&[][..],|(_,v)|v);
    let (grates,grate_bytes,grate_work)=furniture::prepare_grates(
        &raw.trees,raw.r#box,&meta.areas,&roads,pavement,&mut height,furniture::Limits{
            bytes:MAX_PREP-reserve-out.preparation_bytes(),
            work:furniture::Limits::default().work-out.work(),
            spots:crate::standing_trees::MAX_TREES,
            ..Default::default()
        })?;
        let staging=reserve+out.preparation_bytes()+grate_bytes;
        let (mut output,ordinals)=out.into_indexed();
        output.work+=grate_work;
        (output,ordinals,grates,staging)
    };
    let unplanned=out.spots.len();
    if !plans.is_empty(){
        let matrices=furniture::furniture_matrices(plans,Default::default())?;
        out.spots.try_reserve_exact(plans.len())?;
        out.spots.extend_from_slice(plans);
        for (dst,src) in out.matrices.iter_mut().zip(matrices){
            if !src.is_empty(){
                ensure!(dst.is_empty(),"planned furniture kind overlap");
                *dst=src;
            }
        }
    }
    let mut trunks=world.standing.as_ref().map_or_else(Vec::new,|s|s.instances.matrices.iter().map(|m|[m[12],-m[14]]).collect::<Vec<_>>());
    trunks.sort_unstable_by(|a,b|a[0].total_cmp(&b[0]));
    let around=street_props::Around{world:&world,spots:&out.spots,trees:&raw.trees,trunks:&trunks,plots:&raw.plots,lamps,gables,fronts,yards};
    let shop_lights=street_props::shop_lights(&around)?;
    let (props,solids,shelter_glass)=street_props::prepare(&around,complete,&cancelled)?;
    if !solids.is_empty(){
        let matrices=furniture::furniture_matrices(&solids,Default::default())?;
        out.spots.try_reserve_exact(solids.len())?;
        out.spots.extend(solids);
        for (dst,src) in out.matrices.iter_mut().zip(matrices){
            if !src.is_empty(){dst.extend(src);}
        }
    }
    out.validate_native_data()?;
    use furniture::Kind;
    let bins=out.matrices[Kind::Bin as usize].len();
    use crate::models::furniture_solids::{ALL,Family};
    let seats:usize=ALL.into_iter().map(|f|out.matrices[f.kind() as usize].len()).sum();
    ensure!(bins<=MAX_BINS && seats<=crate::native_benches::MAX_INSTANCES,"mapped bin/bench tile count cap");
    let mut instances = Vec::new();
    instances.try_reserve_exact(bins)?;
    let mut benches=Vec::new();
    benches.try_reserve_exact(seats)?;
    let mut mapped=Vec::new();
    mapped.try_reserve_exact(out.spots.len()-bins-out.matrices[Kind::Bench as usize].len())?;
    let mut cursors=[0;furniture::KINDS];
    let inferred=unplanned.checked_sub(ordinals.len()).context("mapped furniture suffix")?;
    for (i,p) in out.spots.iter().enumerate() {
        let row=if i>=unplanned{(1<<29)|(i-unplanned) as u32}else if i<inferred{inference::row(p)?}else{selected[ordinals[i-inferred] as usize].index};
        let k=p.kind as usize;
        let matrix=out.matrices[k][cursors[k]];
        cursors[k]+=1;
        let spot=[p.x,p.y,p.z,p.angle];
        if let Some(family)=Family::from_kind(p.kind) {
            benches.push(crate::native_benches::Instance{family,row,matrix,spot});
        }
        match p.kind {
            Kind::Bin=>instances.push(Instance{row,matrix}),
            Kind::Bench|Kind::Planter=>{},
            kind=>mapped.push(MappedInstance{row,kind,matrix,spot,size:p.size.unwrap_or_else(||kind.size())}),
        }
    }
    ensure!(!cancelled(), "mapped furniture preparation cancelled");
    let inferred=complete.then(||{
        let mut counts=[0;3];
        for p in &out.spots[..inferred]{
            counts[match p.kind {Kind::Bin=>0,Kind::Bench=>1,_=>2}]+=1;
        }
        counts
    });
    let drinking_bowls = fountains::prepare(&world, &out.spots, &out.matrices[Kind::DrinkingFountain as usize], &cancelled)?;
    let sunk=street_props::sunk(&world,&props);
    let mut bins=Receipt {
        world,catalogue,inferred,tile,source_digest,metadata_hash:sha256(json),instances,mapped,
        grates,work:out.work,staging_bytes,rubbish:Vec::new(),bare:street_props::bare(&props),sunk,props,shop_lights,shelter_glass,drinking_bowls,
    };
    let seats=crate::native_benches::stamp(&bins,[x0,y0,x1,y1],benches,&out.spots)?;
    bins.rubbish=rubbish::prepare(&bins.world,&seats,&out.spots,&cancelled)?;
    ensure!(!cancelled(), "bench preparation cancelled");
    Ok((bins,seats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssetSource, tile_job::TileBytes};
    fn ready<F: std::future::Future>(f: F) -> F::Output {
        let w = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(w);
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(v) => v,
            _ => panic!("CPU file source must complete without async wait"),
        }
    }
    struct Files(std::path::PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
            match std::fs::read(self.0.join(p)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
    }
    #[test]
    #[ignore="requires original Prague survey and lamps"]
    fn prague_furniture_upgrade_preserves_machine_types(){
        use furniture::Kind::{TicketMachine,TouchTicketMachine};
        let files=Files(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let mapped=ready(files.read("street-furniture.json")).unwrap();
        let lamps=ready(files.read("lamps.bin.gz")).unwrap();
        let current=Catalogue::from_map(index,mapped,&lamps).unwrap();
        assert_eq!(current.rows.len(),67673);
        assert_eq!(current.mapped_counts()[TicketMachine as usize],99);
        assert_eq!(current.mapped_counts()[TouchTicketMachine as usize],102);
    }
    #[test]
    #[ignore="requires a complete Prague map and matching sign bank, optionally via SOP_ACTUAL_PRAHA"]
    fn prague_pavement_detail_is_grounded_and_clear_of_furniture() {
        let files = Files(std::env::var_os("SOP_ACTUAL_PRAHA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let catalogue = Arc::new(Catalogue::from_map(index.clone(), ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
        let source = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let mut counts = [0; rubbish::Item::COUNT];
        let mut fountains = 0;
        for id in [TileId(54,62),TileId(55,65),TileId(55,66),TileId(57,65),TileId(57,66)] {
            let tile = ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
                .with_standing_request(crate::standing_trees::Request::Requested)
                .build_with_sources_and_coverage_and_bins(index.clone(),Some(source.clone()),&[],Some(catalogue.clone()),||false).unwrap();
            let bins = tile.bins.as_ref().unwrap().as_ref().unwrap();
            let seats = tile.benches.as_ref().unwrap().as_ref().unwrap();
            for m in bins.drinking_bowls() {
                let post = bins.mapped().iter().find(|p| p.kind == furniture::Kind::DrinkingFountain && p.matrix == *m).unwrap();
                let x = f64::from(m[12] + fountains::BOWL_X * m[0]);
                let y = -f64::from(m[14] + fountains::BOWL_X * m[2]);
                assert_eq!(tile.world.road_at(x, y), Some(false));
                assert_eq!(tile.world.water_at(x, y), Some(false));
                assert!((tile.world.ground(x, y) - post.spot[2]).abs() < 0.06);
                eprintln!("{id:?} pítko {:?} angle {}°", post.spot, post.spot[3].to_degrees());
                fountains += 1;
            }
            assert!(std::mem::size_of_val(bins.rubbish()) <= rubbish::MAX_BYTES);
            for (i,p) in bins.rubbish().iter().enumerate() {
                let [x,h,z] = [p.matrix[12],p.matrix[13],p.matrix[14]].map(f64::from);
                let y = -z;
                let w = &tile.world;
                counts[p.item as usize] += 1;
                eprintln!("{id:?} {:?} [{x:.3}, {y:.3}, {h:.3}]", p.item);
                assert_eq!(w.road_at(x,y),Some(false));
                assert_eq!(w.water_at(x,y),Some(false));
                assert_eq!(seats.standing_cell(0,x,y,0,|_|false),0);
                assert!((w.ground(x,y)+0.004-h).abs()<0.002);
                for other in &bins.rubbish()[..i] {
                    let distance=(x-f64::from(other.matrix[12])).hypot(z-f64::from(other.matrix[14]));
                    assert!(distance+0.001>=p.item.radius()+other.item.radius());
                }
            }
        }
        assert!(counts.iter().all(|n| *n>0), "pavement details by type {counts:?}");
        assert!(fountains > 0);
    }
    #[test]
    #[ignore="requires the complete Prague map"]
    fn prague_grates_lie_on_the_paving() {
        let files=Files(std::env::var_os("SOP_ACTUAL_PRAHA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let c=Arc::new(Catalogue::from_map(index.clone(),ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
        let source=Arc::new(ready(TileSources::fetch(&files)).unwrap());
        for id in [TileId(51,57),TileId(60,57)] {
            let tile=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_ground_spacing(crate::ground_quality::Spacing{fine:2.,flat:8.}).unwrap()
                .with_standing_request(crate::standing_trees::Request::Requested)
                .build_with_sources_and_coverage_and_bins(index.clone(),Some(source.clone()),&[],Some(c.clone()),||false).unwrap();
            let bins=tile.bins.as_ref().unwrap().as_ref().unwrap();
            let drawn=|x:f32,z:f32|{
                let mut found=Vec::new();
                for c in tile.chunks.iter(){for t in c.indices.chunks_exact(3){
                    let [a,b,d]=[0,1,2].map(|k|c.vertices[t[k] as usize].position);
                    let area=(b[0]-a[0])*(d[2]-a[2])-(d[0]-a[0])*(b[2]-a[2]);
                    if area.abs()<1e-6{continue;}
                    let u=((x-a[0])*(d[2]-a[2])-(d[0]-a[0])*(z-a[2]))/area;let v=((b[0]-a[0])*(z-a[2])-(x-a[0])*(b[2]-a[2]))/area;
                    if u>=0.&&v>=0.&&u+v<=1.{found.push((a[1]+u*(b[1]-a[1])+v*(d[1]-a[1]),format!("{:?}/{:?}",c.role,c.material)));}
                }}
                found.sort_by(|a,b|a.0.total_cmp(&b.0));found.reverse();found.truncate(4);found
            };
            let near=if id.0==51{[-4362.,1275.]}else{[-2089.,1386.]};
            for m in bins.grates(){
                let (x,y)=(f64::from(m[12]),-f64::from(m[14]));
                if (x-near[0]).hypot(y-near[1])>14.{continue;}
                assert!(bins.grate_at(x,y));
                let own=|x:f64,y:f64|(x-f64::from(m[12])).hypot(y+f64::from(m[14]))<1.4;
                assert!(bins.grates().iter().filter(|o|own(f64::from(o[12]),-f64::from(o[14]))).count()>1||!bins.grate_at(x+1.3,y));
                let paving=drawn(m[12],m[14]);
                assert!(paving.iter().any(|(h,_)|(m[13]+0.04-h).abs()<0.04),"{x:.1},{y:.1} grate {:.3} paving {paving:?}",m[13]+0.04);
            }
            eprintln!("{id:?} {} grates",bins.grates().len());
        }
    }
    #[test]
    #[ignore="requires the complete Prague map; prints what stands where"]
    fn prague_street_props_stand_on_free_level_pavement() {
        use street_props::{MESHES, Model};
        let files=Files(std::env::var_os("SOP_ACTUAL_PRAHA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let c=Arc::new(Catalogue::from_map(index.clone(),ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
        let source=Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let mut counts=[0;MESHES.len()];
        for id in [TileId(51,57),TileId(51,58),TileId(52,57),TileId(57,62),TileId(57,63),TileId(54,66),TileId(60,61),TileId(61,61),TileId(62,64),TileId(61,64),TileId(53,60),TileId(59,58),TileId(51,69),TileId(52,69),TileId(69,65),TileId(66,56),TileId(60,71),TileId(31,87),TileId(68,61),TileId(100,70),TileId(49,72)]{
            let build=||{let mut bytes=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
                    // As the native game does: the browser's smaller limit refuses dense tiles.
                    .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49);
                ready(bytes.fetch_shell(&files,&index,crate::building_shell::Request::Requested));bytes
                .with_standing_request(crate::standing_trees::Request::Requested)
                .build_with_sources_and_coverage_and_bins(index.clone(),Some(source.clone()),&[],Some(c.clone()),||false).unwrap()};
            let tile=build();
            let bins=tile.bins.as_ref().map_err(|e|format!("{id:?} {e}")).unwrap().as_ref().unwrap();
            let again=build();
            assert_eq!(bins.props(),again.bins.as_ref().unwrap().as_ref().unwrap().props(),"placement must not change between visits");
            let w=&tile.world;
            for p in bins.props(){
                counts[p.model as usize]+=1;
                let (x,z,y)=(f64::from(p.matrix[12]),f64::from(p.matrix[13]),-f64::from(p.matrix[14]));
                assert!(p.matrix.iter().all(|v|v.is_finite()));
                if matches!(p.model,Model::Print|Model::Billboard|Model::DoubleBillboard|Model::LitBillboard|Model::LitDoubleBillboard|Model::Scaffold|Model::ScaffoldBraced|Model::ScaffoldNet){continue;}
                eprintln!("{:?} {:.6},{:.6} heading {:.0}",p.model,50.05965+y/111232.,14.4656+x/(111320.*50.05965f64.to_radians().cos()*1.0008),f64::from(p.matrix[2]).atan2(f64::from(-p.matrix[0])).to_degrees());
                if matches!(p.model,Model::ScaffoldBase|Model::Banner|Model::Hoarding|Model::WallPainting|Model::LampPanel|Model::GlazedColumn|Model::PastedColumn|Model::PastedColumnOld|Model::WallPostBox){continue;}
                // Shelters keep the survey's places, which stop_shelters checks; doors hang on walls and
                // courts lie on ground of their own.
                if ["Shelter","Shed","GreenhouseGlass","PoolWater","Garage","Yard","PowerDoor","Goal","Hoop","Tennis","Volley","Umpire","Court","Catch","Dugout","Grave","Tomb","WaterPoint","Play","Gym","Sandpit"].iter().any(|n|format!("{:?}",p.model).starts_with(n)){continue;}
                assert_eq!(w.road_at(x,y),Some(false));
                assert_eq!(w.placement_raw(x,y,0),0);
                assert!((w.ground(x,y)-0.03-z).abs()<0.01,"{:?} at {z:.2}, ground {:.2}",p.model,w.ground(x,y));
            }
            for p in bins.mapped().iter().filter(|p|p.kind==furniture::Kind::StreetProp){
                assert!(bins.props().iter().any(|q|(q.matrix[12]-p.matrix[12]).hypot(q.matrix[14]-p.matrix[14])<if format!("{:?}",q.model).starts_with("CourtFence"){2.}else{0.01}),"a solid needs its model");
            }
            for (i,s) in bins.shop_lights().iter().enumerate(){
                assert!(s.at.iter().chain(&s.colour).all(|v|v.is_finite())&&(s.out[0].hypot(s.out[1])-1.).abs()<1e-3);
                assert_eq!(w.placement_raw(s.at[0].into(),-f64::from(s.at[1]),0),0,"a shop's light starts outside its wall");
                assert!((18..=31).contains(&s.closes));
                assert!(bins.shop_lights()[..i].iter().all(|o|(o.at[0]-s.at[0]).hypot(o.at[1]-s.at[1])>=2.6));
            }
            eprintln!("{id:?}: {} props, {} shop windows",bins.props().len(),bins.shop_lights().len());
        }
        for (m,n) in Model::ALL.iter().zip(counts){eprintln!("{m:?} {n}");}
    }
    /// Where to stand to see each prop: its model, place and angle, then for 2, 3, 4.5, 7 and
    /// 11 m the sides with a clear view, a bit for each sixteenth of a turn from its front.
    fn views(bins:&Receipt)->String {
        use std::fmt::Write;
        let w=bins.world();
        let trunks=w.standing.as_ref().map_or_else(Vec::new,|s|s.instances.matrices.iter().map(|m|[f64::from(m[12]),-f64::from(m[14])]).collect::<Vec<_>>());
        let place=|p:&street_props::Prop|{let m=p.matrix.map(f64::from);([m[12],-m[14]],[m[0],-m[2]],[m[8],-m[10]])};
        let mut out=String::new();
        for (i,p) in bins.props().iter().enumerate() {
            let ([x,y],row,way)=place(p);
            write!(out,"{:?} {x:.2} {y:.2} {:.2} {:.3}",p.model,p.matrix[13],way[0].atan2(way[1]).to_degrees()).unwrap();
            let near=trunks.iter().filter(|t|(t[0]-x).hypot(t[1]-y)<13.).collect::<Vec<_>>();
            let others=bins.props().iter().enumerate().filter(|(j,_)|*j!=i).map(|(_,o)|(format!("{:?}",o.model).starts_with("Fence"),place(o))).filter(|(_,o)|(o.0[0]-x).hypot(o.0[1]-y)<14.).collect::<Vec<_>>();
            for reach in [2.,3.,4.5,7.,11.] {
                let mut mask=0u32;
                for k in 0..16 {
                    let (s,c)=(f64::from(k)*std::f64::consts::TAU/16.).sin_cos();
                    let to=[row[0]*s+way[0]*c,row[1]*s+way[1]*c];let n=to[0].hypot(to[1]);
                    let at=|d:f64|[x+to[0]/n*d,y+to[1]/n*d];
                    let clear=|q:[f64;2],r:f64|w.placement_raw(q[0],q[1],0)==0&&near.iter().all(|t|(t[0]-q[0]).hypot(t[1]-q[1])>r)
                        &&others.iter().all(|(fence,o)|{let u=if *fence{((q[0]-o.0[0])*o.1[0]+(q[1]-o.0[1])*o.1[1]).clamp(-1.4,1.4)}else{0.};(o.0[0]+o.1[0]*u-q[0]).hypot(o.0[1]+o.1[1]*u-q[1])>r});
                    if clear(at(reach),0.9)&&(1..).map(|j|1.+0.35*f64::from(j)).take_while(|d|*d<reach-0.3).all(|d|clear(at(d),0.45)){mask|=1<<k;}
                }
                write!(out," {mask:x}").unwrap();
            }
            out.push('\n');
        }
        out
    }
    /// With SOP_VIEWS=DIR it also writes where to stand to see the props of each tile.
    #[test]
    #[ignore="requires the complete Prague map; builds every SOP_STEP-th tile of it, 37 unless set, or SOP_TILES=\"49,19 66,64\""]
    fn no_tile_loses_its_furniture() {
        let files=Files(std::env::var_os("SOP_ACTUAL_PRAHA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let c=Arc::new(Catalogue::from_map(index.clone(),ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
        let source=Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let step=std::env::var("SOP_STEP").map_or(37,|v|v.parse().unwrap());
        let only=std::env::var("SOP_TILES").ok();
        let ids=index.tile_ids().enumerate().filter(|(i,id)|only.as_ref().map_or(i%step==0,|t|t.split(' ').any(|t|t==format!("{},{}",id.0,id.1)))).map(|(_,id)|id).collect::<Vec<_>>();
        let (next,bad)=(std::sync::atomic::AtomicUsize::new(0),std::sync::Mutex::new(Vec::new()));
        std::thread::scope(|s|for _ in 0..5{s.spawn(||while let Some(&id)=ids.get(next.fetch_add(1,std::sync::atomic::Ordering::Relaxed)){
            let begun=std::time::Instant::now();
            let mut bytes=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                .with_standing_request(crate::standing_trees::Request::Requested);
            ready(bytes.fetch_shell(&files,&index,crate::building_shell::Request::Requested));
            match bytes.build_with_sources_and_coverage_and_bins(index.clone(),Some(source.clone()),&[],Some(c.clone()),||false){
                Err(e)=>bad.lock().unwrap().push(format!("{id:?} {e:#}")),
                Ok(tile)=>match tile.bins.as_ref(){
                    Err(e)=>bad.lock().unwrap().push(format!("{id:?} furniture: {e}")),
                    Ok(bins)=>{
                        if let (Some(dir),Some(b))=(std::env::var_os("SOP_VIEWS"),bins) {
                            std::fs::write(std::path::Path::new(&dir).join(format!("{}_{}.txt",id.0,id.1)),views(b)).unwrap();
                            // How far each prop's foot is above the ground that is drawn, and above the one asked for.
                            let mut low=String::new();
                            for p in b.props() {
                                let [x,y,z]=[12,13,14].map(|k|f64::from(p.matrix[k]));
                                let mut top=f64::NEG_INFINITY;
                                for c in tile.chunks.iter().filter(|c|format!("{:?}",c.role).starts_with("Ground")&&f64::from(c.bounds[0][0])<=x&&f64::from(c.bounds[1][0])>=x&&f64::from(c.bounds[0][2])<=z&&f64::from(c.bounds[1][2])>=z) {
                                    for t in c.indices.chunks_exact(3) {
                                        let q=[0,1,2].map(|k|c.vertices[t[k] as usize].position.map(f64::from));
                                        let side=|a:[f64;3],b:[f64;3]|(b[0]-a[0])*(z-a[2])-(b[2]-a[2])*(x-a[0]);
                                        let s=[side(q[1],q[2]),side(q[2],q[0]),side(q[0],q[1])];
                                        if s.iter().all(|v|*v>=0.)||s.iter().all(|v|*v<=0.) {
                                            let n=s.iter().sum::<f64>();
                                            if n.abs()>1e-9 { top=top.max((0..3).map(|k|s[k]*q[k][1]).sum::<f64>()/n); }
                                        }
                                    }
                                }
                                use std::fmt::Write;
                                writeln!(low,"{:?} {x:.2} {:.2} {:.3} {:.3}",p.model,-z,y-top,y-b.world().ground(x,-z)).unwrap();
                            }
                            std::fs::write(std::path::Path::new(&dir).join(format!("{}_{}.low",id.0,id.1)),low).unwrap();
                        }
                        let mut n=[0;4];
                        for p in bins.iter().flat_map(|b|b.props()){
                            let name=format!("{:?}",p.model);
                            n[if name.starts_with("Play")||name.starts_with("Gym"){1}else if name.starts_with("Grave")||name.starts_with("Tomb"){2}else if name.starts_with("Court")||name.starts_with("Goal"){3}else{0}]+=1;
                        }
                        eprintln!("tile {} {} {:.0?} other {} play {} graves {} courts {}",id.0,id.1,begun.elapsed(),n[0],n[1],n[2],n[3]);
                    }
                }
            }
        });});
        let bad=bad.into_inner().unwrap();
        assert!(bad.is_empty(),"{} of {} tiles: {bad:#?}",bad.len(),ids.len());
    }
    #[test]
    #[ignore="requires the complete Prague map; prints what stands in the villa quarters"]
    fn prague_villa_quarters_have_street_fences_and_gardens() {
        use crate::villa_fences::Part;
        use street_props::Model;
        let files=Files(std::env::var_os("SOP_ACTUAL_PRAHA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let c=Arc::new(Catalogue::from_map(index.clone(),ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
        let source=Arc::new(ready(TileSources::fetch(&files)).unwrap());
        // Ořechovka, Hanspaulka and its neighbour, Baba, Spořilov, Bubeneč, Vinohrady, gardens
        // elsewhere, and the estates of Řepy, Petřiny, Prosek, Černý Most and Háje.
        std::thread::scope(|s|{for ids in [&[(43,67),(44,73)][..],&[(43,73),(47,77)],&[(73,46),(51,72),(69,58)],&[(131,71),(68,30)],&[(22,56),(34,64),(78,78)],&[(101,73),(86,39)]]{
            let (files,index,c,source)=(&files,&index,&c,&source);
            s.spawn(move||for id in ids.iter().map(|&(i,j)|TileId(i,j)){
                let begun=std::time::Instant::now();
                let bytes=ready(TileBytes::fetch(files,index,id)).unwrap().with_source_ground()
                    .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                    .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                    .with_standing_request(crate::standing_trees::Request::Requested);
                let tile=bytes.build_with_sources_and_coverage_and_bins(index.clone(),Some(source.clone()),&[],Some(c.clone()),||false).unwrap();
                let took=begun.elapsed();
                let bins=tile.bins.as_ref().map_err(|e|format!("{id:?} {e}")).unwrap().as_ref().unwrap();
                let w=&tile.world;
                assert!(w.tiles[0].metadata.plots.is_empty());
                let mut counts=std::collections::BTreeMap::<String,usize>::new();
                for p in bins.props(){
                    assert!(p.matrix.iter().all(|v|v.is_finite()));
                    *counts.entry(format!("{:?}",p.model)).or_default()+=1;
                }
                let [x0,y0,x1,y1]=w.tiles[0].metadata.r#box;
                let (mut outside,mut steep,mut across)=(0,0,0);
                for p in &w.villa_fences {
                    let m=[(p.a[0]+p.b[0])/2.,(p.a[1]+p.b[1])/2.];
                    if p.part!=Part::End&&(m[0]<x0-2.||m[0]>x1+2.||m[1]<y0-2.||m[1]>y1+2.){outside+=1;}
                    let z=[p.a,p.b].map(|q|w.ground(q[0],q[1]));
                    assert!(z.iter().all(|z|z.is_finite()),"{p:?}");
                    if (z[0]-z[1]).abs()>0.8{steep+=1;}
                    // Nothing stands in the road; the mask is coarse at a kerb that a plot touches.
                    let l=(p.b[0]-p.a[0]).hypot(p.b[1]-p.a[1]);
                    let garden=[m[0]-(p.b[1]-p.a[1])/l*0.4,m[1]+(p.b[0]-p.a[0])/l*0.4];
                    if p.part==Part::Bay&&w.road_at(garden[0],garden[1])==Some(true){across+=1;eprintln!("{id:?} in the road {:.1},{:.1} {:?}",m[0],m[1],p.style);}
                }
                // Where to stand for a picture: latitude, longitude and compass heading.
                let view=|name:String,x:f64,y:f64,to:[f64;2]|eprintln!("{id:?} look {name} {:.6},{:.6},{:.0}",50.05965+y/111232.,14.4656+x/(111320.*50.05965f64.to_radians().cos()*1.0008),(to[0]-x).atan2(to[1]-y).to_degrees().rem_euclid(360.));
                // Every gate lets people through, and the wall beside it does not.
                let (mut shut,mut open)=([0,0],[0,0]);
                for p in &w.villa_fences {
                    let (dx,dy)=(p.b[0]-p.a[0],p.b[1]-p.a[1]);
                    let l=dx.hypot(dy);
                    let m=[(p.a[0]+p.b[0])/2.,(p.a[1]+p.b[1])/2.];
                    let cell=|s:f64|{let (x,y)=(m[0]-dy/l*s,m[1]+dx/l*s);w.cell_at(x,y,0,w.ground(x,y))};
                    if !(x0+1.<m[0]&&m[0]<x1-1.&&y0+1.<m[1]&&m[1]<y1-1.){continue;}
                    match p.part {
                        Part::Gate|Part::Wicket=>{shut[1]+=1;shut[0]+=usize::from([-0.5,-0.25,0.,0.25,0.5].into_iter().any(|s|cell(s)!=0));}
                        Part::Bay=>{open[1]+=1;open[0]+=usize::from([-0.15,0.,0.15].into_iter().all(|s|cell(s)==0));}
                        Part::End=>{}
                    }
                }
                eprintln!("{id:?} gates shut {shut:?}, bays open {open:?}");
                let inner=|p:[f64;2]|p[0]>x0+40.&&p[0]<x1-40.&&p[1]>y0+40.&&p[1]<y1-40.;
                let mut seen=Vec::new();
                for p in w.villa_fences.iter().filter(|p|matches!(p.part,Part::Gate|Part::Wicket)&&inner(p.a)) {
                    if seen.contains(&p.style){continue;}
                    seen.push(p.style);
                    let l=(p.b[0]-p.a[0]).hypot(p.b[1]-p.a[1]);
                    let (u,v)=((p.b[0]-p.a[0])/l,(p.b[1]-p.a[1])/l);
                    view(format!("{:?} gate",p.style),p.a[0]-u*5.+v*4.5,p.a[1]-v*5.-u*4.5,p.b);
                }
                // Plants stand on the ground, in a garden, and leave every gate open.
                let planted=|p:&&street_props::Prop|p.model.soil().is_some();
                for p in bins.props().iter().filter(planted) {
                    let (x,y,z)=(f64::from(p.matrix[12]),-f64::from(p.matrix[14]),f64::from(p.matrix[13]));
                    assert_eq!(w.road_at(x,y),Some(false),"{:?}",p.model);
                    assert_eq!(w.placement_raw(x,y,0),0,"{:?}",p.model);
                    assert!(bins.bed_at(x,y),"{:?}",p.model);
                    assert!((w.ground(x,y)-z).abs()<0.25,"{:?} {}",p.model,w.ground(x,y)-z);
                    for g in w.villa_fences.iter().filter(|g|matches!(g.part,Part::Gate|Part::Wicket)) {
                        let m=[(g.a[0]+g.b[0])/2.,(g.a[1]+g.b[1])/2.];
                        assert!((m[0]-x).hypot(m[1]-y)>0.95,"{:?} in a gate",p.model);
                    }
                }
                let mut seen=Vec::new();
                for p in bins.props().iter().filter(|p|(Model::CarpetFrame as usize..=Model::GardenBeds as usize).contains(&(p.model as usize))||p.model as usize>=Model::LetterBox as usize) {
                    let (x,y)=(f64::from(p.matrix[12]),-f64::from(p.matrix[14]));
                    if seen.contains(&p.model)||!inner([x,y]){continue;}
                    seen.push(p.model);
                    let (u,v)=(f64::from(p.matrix[8]),-f64::from(p.matrix[10]));
                    let l=u.hypot(v);
                    view(format!("{:?}",p.model),x+u/l*5.,y+v/l*5.,[x,y]);
                }
                eprintln!("{id:?}: {took:.1?}, {} pieces, {outside} outside, {steep} steep, {across} in the road, {} props, fences {:?}, physics {:?}",w.villa_fences.len(),bins.props().len(),
                    tile.mapped_fences.as_ref().map(|f|f.as_ref().map(|f|f.stats.sections)),tile.physics.as_ref().map(|_|()).map_err(|e|e.to_string()));
                eprintln!("  {}",counts.iter().filter(|(n,_)|["Fence","Post","Gate","Wicket","Shed","Green","Tramp","Pool","Wood","Garden","Laundry","Washing","Carpet","Concrete","Sand","Climb","Letter","Bed","Rock","Thuja","Rhodo","Ivy"].iter().any(|k|n.starts_with(k))).map(|(n,c)|format!("{n} {c}")).collect::<Vec<_>>().join(", "));
                assert_eq!(outside,0);
                assert_eq!(across,0);
                if [(34,64),(78,78),(101,73)].contains(&(id.0,id.1)) {
                    let lawn=bins.props().iter().filter(|p|(Model::CarpetFrame as usize..=Model::ClimbingDome as usize).contains(&(p.model as usize))).count();
                    assert!(lawn>4,"{id:?}: {lawn} pieces between the blocks");
                }
            });
        }});
    }
    #[test]
    #[ignore="actual production sources and complete furniture worker"]
    fn prague_furniture_zones_preserve_survey_ordinals_and_unique_lattice_ownership(){
        use crate::models::furniture_solids::Family;
        let files=Files(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let c=Arc::new(Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
        let source=Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let mut keys=std::collections::BTreeSet::new();
        let mut totals=[0;3];
        for id in [TileId(52,60),TileId(53,64),TileId(54,62),TileId(51,62),TileId(55,65)]{
            let tile=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
                .with_standing_request(crate::standing_trees::Request::Requested)
                .build_with_sources_and_coverage_and_bins(index.clone(),Some(source.clone()),&[],Some(c.clone()),||false).unwrap();
            let bins=tile.bins.as_ref().map_err(|e|format!("{id:?} {e}")).unwrap().as_ref().unwrap();
            let seats=tile.benches.as_ref().unwrap().as_ref().unwrap();
            let before=totals;
            for (row,k,x,y) in bins.instances().iter().map(|b|(b.row,0,b.matrix[12],-b.matrix[14]))
                .chain(seats.instances().iter().map(|s|(s.row,if s.family==Family::Planter{2}else{1},s.matrix[12],-s.matrix[14]))){
                assert!(keys.insert(row));
                if row & 0x4000_0000 !=0{
                    totals[k]+=1;
                    assert_eq!((row & 32767) as i32-16384,(x/14.).floor() as i32);
                    assert_eq!(((row>>15)&32767) as i32-16384,(y/14.).floor() as i32);
                    if k!=2{
                        let close=|a:f32,b:f32|(a-x).hypot(b-y)<12.;
                        assert!(!bins.instances().iter().any(|b|k==0 && b.row<65536 && close(b.matrix[12],-b.matrix[14])));
                        assert!(!seats.instances().iter().any(|s|k==1 && s.row<65536 && s.family==Family::Bench && close(s.matrix[12],-s.matrix[14])));
                    }
                }else{
                    let original=c.rows.iter().find(|r|r.index==row).unwrap();
                    assert_eq!((original.x,original.y),(x,y));
                }
            }
            let delta=std::array::from_fn::<_,3,_>(|i|totals[i]-before[i]);
            assert_eq!(bins.inferred(),Some(delta));
            eprintln!("{id:?} inferred bins, benches, planters {:?}, grates {}, work {}",std::array::from_fn::<_,3,_>(|i|totals[i]-before[i]),bins.grates().len(),bins.work());
        }
        assert_eq!(totals,[2,2,1]);
    }
    #[test]
    #[ignore = "actual local Ujezd data; CPU worker only, not native/GPU acceptance"]
    fn actual_route_bins_keep_source_exclusion_height_owner_and_old_entry_unrequested() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let files = Files(std::env::var_os("SOP_TEST_UJEZD_DATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.join("public/data/ujezd_now")));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let json = ready(files.read("street-furniture.json")).unwrap();
        let survey = ready(files.read("lamps.bin.gz")).unwrap();
        let c = Arc::new(Catalogue::decode(Arc::clone(&index), &json, &survey).unwrap());
        assert!(Catalogue::decode(Arc::clone(&index), &json, &[]).is_err());
        assert!(Catalogue::decode(Arc::clone(&index), b"{}", &survey).is_err());
        let source = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let fetch = || ready(TileBytes::fetch(&files, &index, TileId(2, 1))).unwrap();
        let p = fetch()
            .build_with_sources_and_coverage_and_bins(
                Arc::clone(&index),
                Some(Arc::clone(&source)),
                &[],
                Some(Arc::clone(&c)),
                || false,
            )
            .unwrap();
        let r = p.bins.as_ref().unwrap().as_ref().unwrap();
        assert!(r.owns(&p.world, &c));
        assert_eq!(r.inferred(),None);
        // On 2_1, stands 860 and 861 fail the pavement clearance check.
        assert_eq!(r.mapped().iter().map(|m|(m.row,m.kind as u8)).collect::<Vec<_>>(),[
            (690,4),(708,4),(821,3),(822,3),(829,7),(830,8),(833,12),(848,4),
            (853,14),(859,4),(898,4),(901,10),(902,9),(903,7),
            (904,8),(908,4),(945,18)]);
        // Row 945 is a permanent drinking fountain in the Source oracle.
        let physical = fetch().with_source_ground()
            .build_r1(index.clone(), Some(source.clone()), Some(c.clone()), || false).unwrap();
        let data = physical.physics.as_ref().unwrap().as_ref().unwrap();
        let layer = data.layers().iter().find(|l|
            l.provenance() == crate::physics_source::Provenance::FixedFurniture).unwrap();
        assert_eq!(layer.triangles().len(),12);
        assert_eq!(layer.positions().len(),8);
        let receipt = physical.benches.as_ref().unwrap().as_ref().unwrap();
        let [x,y,z,_] = r.mapped().iter().find(|p|p.row==945).unwrap().spot;
        assert_eq!(receipt.standing_cell(0,x,y,0,|_|true),255);
        assert_eq!(receipt.standing_cell(0,x,y,1,|_|true),0);
        let bounds=layer.bounds();
        assert!((bounds[0][2]-(z-0.04)).abs()<1e-6);
        assert!((bounds[1][2]-bounds[0][2]-1.065).abs()<1e-6);
        // Tree grates follow the paving and can shift up to 30 cm to clear a kerb.
        // This fixture includes paved trees marked as conifers in the survey.
        let raw = ready(files.read("tiles/2_1.json")).unwrap();
        let tile: RawTile = serde_json::from_slice(&raw).unwrap();
        assert_eq!(r.grates().len(), 41);
        let first = r.grates()[0];
        assert_eq!([first[12], first[14], first[0]], [-8.028355, 104.607704, 1.2319005]);
        let mut covered = std::collections::BTreeSet::new();
        for m in r.grates() {
            let (x, y) = (f64::from(m[12]), -f64::from(m[14]));
            let (id, distance) = tile.trees.iter().enumerate()
                .map(|(i, tree)| (i, (x - tree[0]).hypot(y - tree[1])))
                .min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            assert!(distance <= 0.301, "grate at ({x}, {y}) misses tree {id}");
            assert!(covered.insert(id), "duplicate grate for tree {id}");
        }
        assert!(r.grates().iter().any(|m|m[1]!=0.||m[9]!=0.));
        assert_eq!(p.benches.as_ref().unwrap().as_ref().unwrap().instances().iter().map(|s|s.row).collect::<Vec<_>>(),[690,708,821,822,829,830,833,848,859,898,899,901,902,903,904,907,908]);
        assert_eq!(r.source_digest(), p.source_digest);
        assert_eq!(
            r.instances().iter().map(|i| i.row).collect::<Vec<_>>(),
            [905, 906]
        );
        assert!(
            !r.instances().iter().any(|i| i.row == 826),
            "source carriageway rejects spawn bin"
        );
        for i in r.instances() {
            let z = p
                .world
                .ground(f64::from(i.matrix[12]), -f64::from(i.matrix[14]));
            assert_eq!(i.matrix[13], (z - 0.04) as f32);
        }
        assert_eq!(r.metadata_hash(), sha256(&raw));
        assert!(
            prepare(
                Arc::clone(&p.world),
                &raw,
                Some(&source),
                Arc::clone(&c),
                p.source_digest,
                &[],
                &[],
                &[],
                || true
            )
            .is_err()
        );
        assert!(
            prepare(
                Arc::clone(&p.world),
                &raw,
                None,
                Arc::clone(&c),
                p.source_digest,
                &[],
                &[],
                &[],
                || false
            )
            .is_err()
        );
        let other = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let foreign = Arc::new(Catalogue::decode(other, &json, &survey).unwrap());
        assert!(
            prepare(
                Arc::clone(&p.world),
                &raw,
                Some(&source),
                foreign,
                p.source_digest,
                &[],
                &[],
                &[],
                || false
            )
            .is_err()
        );
        let old = fetch()
            .build_with_sources(Arc::clone(&index), Some(source))
            .unwrap();
        assert!(old.bin_catalogue().is_none());
        assert!(old.bins.unwrap().is_none());
        let failed = fetch()
            .build_with_sources_and_coverage_and_bins(
                Arc::clone(&index),
                None,
                &[],
                Some(Arc::clone(&c)),
                || false,
            )
            .unwrap();
        assert!(failed.bins.is_err());
        assert!(
            Arc::ptr_eq(failed.bin_catalogue().unwrap(), &c),
            "optional receipt failure must retain startup catalogue"
        );
        assert!(r.staging_bytes() <= MAX_PREP);
        println!(
            "bin catalogueCPU={} receiptCPU={} prepReservation={} count={} pinWorld={} (alreadyPreparedTile) work={}",
            c.retained_bytes(),
            r.retained_bytes(),
            r.staging_bytes(),
            r.instances().len(),
            r.pinned_world_bytes().unwrap(),
            r.work()
        );
    }
}

#[test]
fn ticket_machine_reach_is_on_the_control_side() {
    use furniture::Kind::*;
    let mut p=MappedInstance{row:0,kind:TicketMachine,size:[1.;2],matrix:[0.;16],spot:[0.;4]};
    assert!(p.ticket_controls(0.,-1.8));
    assert!(!p.ticket_controls(0.,-0.15));
    assert!(!p.ticket_controls(1.05,-1.));
    assert!(!p.ticket_controls(0.,1.));
    p.kind=TouchTicketMachine;
    p.spot[3]=std::f64::consts::FRAC_PI_2;
    assert!(p.ticket_controls(1.,0.));
    p.kind=Bench;
    assert!(!p.ticket_controls(1.,0.));
}
