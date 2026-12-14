//! Shared mapped Source furniture on an actual prepared native tile. No inference,
//! collision/knockability, assets or GPU readiness is implied by this receipt.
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
pub use rigid::{MAX_RIGID_BINS, RigidPose, RigidSource};
const MAX_JSON: usize = 16 * 1024 * 1024;
const MAX_ROWS: usize = 65536;
// The source survey authenticates ALL lamp rows, independently of the furniture
// catalogue count. Praha has168136 lamps but only63946 furniture points.
const MAX_SURVEY_ROWS: usize = 262_144;
const MAX_SURVEY_ENCODED: usize = 2 * 1024 * 1024;
const MAX_SURVEY_DECODED: usize = 4 + MAX_SURVEY_ROWS * 9;
const MAX_BINS: usize = 1024;
pub(crate) const MAX_PREP: usize = 64 * 1024 * 1024;
#[derive(Clone, Copy)]
struct Row {
    index: u32,
    kind: furniture::Kind,
    x: f32,
    y: f32,
    angle: f32,
}
pub struct Catalogue {
    index: Arc<MapIndex>,
    rows: Vec<Row>,
    counts: [usize; furniture::KINDS],
    hash: [u8; 32],
    survey_hash: [u8; 32],
    survey_rows: usize,
}
#[derive(Deserialize)]
struct RawCatalogue {
    kinds: Vec<String>,
    points: Vec<[f64; 4]>,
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
        "drinking fountain"=>DrinkingFountain, _=>return None,
    })
}
impl Catalogue {
    /// Source anywhere has no city furniture/survey files. This is a typed
    /// absence receipt for that authenticated zero-grid owner, never a fallback.
    pub fn source_anywhere_absent(index:Arc<MapIndex>)->Result<Self>{
        ensure!(index.is_source_anywhere()&&index.countryside.as_ref().is_some_and(|c|c.dynamic_source().is_some()),"furniture absence requires Source anywhere domain");
        Ok(Self{index,rows:Vec::new(),counts:[0; furniture::KINDS],hash:sha256(b"Source anywhere: no furniture file"),survey_hash:sha256(b"Source anywhere: no survey file"),survey_rows:0})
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
        for (i, [x, y, kind, degrees]) in raw.points.into_iter().enumerate() {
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
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.rows.capacity() * size_of::<Row>()
    }
    pub fn mapped_bins(&self) -> usize {
        self.counts[furniture::Kind::Bin as usize]
    }
    pub fn mapped_benches(&self)->usize { self.counts[furniture::Kind::Bench as usize] }
    pub fn mapped_counts(&self)->&[usize;furniture::KINDS]{&self.counts}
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
    roads: Roads,
    #[serde(default)]
    trees: Vec<Vec<f64>>,
}
#[derive(Deserialize)]
struct Building {
    rings: Polygon,
    #[serde(default)]
    minh: Option<f64>,
    #[serde(default, rename = "noIpr")]
    no_ipr: Option<bool>,
}
#[derive(Deserialize)]
struct Roads {
    #[serde(default)]
    road: Vec<Polygon>,
    #[serde(default)]
    sett: Vec<Polygon>,
    #[serde(default)]
    dirt: Vec<Polygon>,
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
    pub matrix:[f32;16],
    pub spot:[f64;4],
}
impl MappedInstance {
    /// Source furnitureModels street bounds above the placement origin.
    /// Permanent solids use the same horizontal support as tileWorker.
    pub(crate) fn fixed_span(&self) -> Option<[f64; 2]> {
        use furniture::Kind::*;
        match self.kind {
            WallPostBox => Some([0.8999999761581421, 1.39803147315979]),
            AdvertisingColumn => Some([0., 3.559999942779541]),
            DrinkingFountain => Some([0., 1.065000057220459]),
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
    mapped: Vec<MappedInstance>,
    grates: Vec<[f32;16]>,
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
    pub fn instances(&self) -> &[Instance] {
        &self.instances
    }
    /// Other mapped kinds share the same source, exclusion and matrix pass.
    /// This describes placement, independent of GPU or physics admission.
    pub fn mapped(&self)->&[MappedInstance]{&self.mapped}
    pub fn grates(&self)->&[[f32;16]] {&self.grates}
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn staging_bytes(&self) -> usize {
        self.staging_bytes
    }
    /// Owned bytes only; retained shared owners are reported separately.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.instances.capacity() * size_of::<Instance>() + self.mapped.capacity()*size_of::<MappedInstance>()+self.grates.capacity()*64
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
    let raw: RawTile = serde_json::from_slice(json)?;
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
    let roads: Vec<_> = raw
        .roads
        .road
        .into_iter()
        .chain(raw.roads.sett)
        .chain(raw.roads.dirt)
        .collect();
    let [x0, y0, x1, y1] = raw.r#box;
    let west=catalogue.rows.partition_point(|r| f64::from(r.x)<x0);
    let east=catalogue.rows.partition_point(|r| f64::from(r.x)<x1);
    let candidates=||catalogue.rows[west..east].iter().filter(|r| f64::from(r.y)>=y0 && f64::from(r.y)<y1);
    let count=candidates().count();
    let reserve=json.len()*16+solid_bytes+count*(size_of::<Row>()+16+size_of::<MappedInstance>()+size_of::<crate::native_benches::Instance>())
        +crate::native_benches::standing_reservation(count);
    ensure!(reserve<MAX_PREP,"mapped furniture preparation overlap");
    let mut selected=Vec::new();
    selected.try_reserve_exact(count)?;
    selected.extend(candidates().copied());
    selected.sort_unstable_by_key(|r|r.index);
    let rows: Vec<_> = selected.iter().map(|r| [r.kind as u8 as f32,r.x,r.y,r.angle]).collect();
    let mut height = |x, y| {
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
    out.validate_native_data()?;
    use furniture::Kind;
    let bins=out.matrices()[Kind::Bin as usize].len();
    use crate::models::furniture_solids::{ALL,Family};
    let seats:usize=ALL.into_iter().map(|f|out.matrices()[f.kind() as usize].len()).sum();
    ensure!(bins<=MAX_BINS && seats<=crate::native_benches::MAX_INSTANCES,"mapped bin/bench tile count cap");
    let mut instances = Vec::new();
    instances.try_reserve_exact(bins)?;
    let mut benches=Vec::new();
    benches.try_reserve_exact(seats)?;
    let mut mapped=Vec::new();
    mapped.try_reserve_exact(out.spots().len()-bins-out.matrices()[Kind::Bench as usize].len())?;
    let mut cursors=[0;furniture::KINDS];
    for (p,&ordinal) in out.spots().iter().zip(out.source_indices()) {
        let row=selected[ordinal as usize].index;
        let k=p.kind as usize;
        let matrix=out.matrices()[k][cursors[k]];
        cursors[k]+=1;
        let spot=[p.x,p.y,p.z,p.angle];
        if let Some(family)=Family::from_kind(p.kind) {
            benches.push(crate::native_benches::Instance{family,row,matrix,spot});
        }
        match p.kind {
            Kind::Bin=>instances.push(Instance{row,matrix}),
            Kind::Bench=>{},
            kind=>mapped.push(MappedInstance{row,kind,matrix,spot}),
        }
    }
    ensure!(!cancelled(), "mapped furniture preparation cancelled");
    // The tile worker supplies the effective polygons (including applied
    // paving patches) and surveyed trees, independent of instance culling.
    ensure!(raw.trees.len()<=crate::standing_trees::MAX_TREES,"tree grate survey bound");
    let (grates,grate_bytes,grate_work)=furniture::prepare_grates(
        &raw.trees,raw.r#box,&meta.areas,&roads,&mut height,furniture::Limits{
            bytes:MAX_PREP-reserve-out.preparation_bytes(),
            work:furniture::Limits::default().work-out.work(),
            spots:crate::standing_trees::MAX_TREES,
            ..Default::default()
        })?;
    let bins=Receipt {
        world,catalogue,tile,source_digest,metadata_hash:sha256(json),instances,mapped,
        grates,work:out.work()+grate_work,staging_bytes: reserve+out.preparation_bytes()+grate_bytes,
    };
    let seats=crate::native_benches::stamp(&bins,[x0,y0,x1,y1],benches)?;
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
    #[ignore = "actual local Ujezd data; CPU worker only, not native/GPU acceptance"]
    fn actual_route_bins_keep_source_exclusion_height_owner_and_old_entry_unrequested() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let files = Files(root.join("public/data/ujezd_now"));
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
        // Source mappedSpots, treeGrates and furnitureMatrices on 2_1.
        assert_eq!(r.mapped().iter().map(|m|(m.row,m.kind as u8)).collect::<Vec<_>>(),[
            (690,4),(708,4),(821,3),(822,3),(829,7),(830,8),(833,12),(848,4),
            (853,14),(859,4),(860,3),(861,3),(898,4),(901,10),(902,9),(903,7),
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
        assert_eq!(r.grates().len(),28);
        let first=r.grates()[0];
        assert_eq!([first[12],first[14],first[0]],[80.2,174.9,-1.]);
        assert!(r.grates().iter().any(|m|m[1]!=0.||m[9]!=0.));
        assert_eq!(p.benches.as_ref().unwrap().as_ref().unwrap().instances().iter().map(|s|s.row).collect::<Vec<_>>(),[690,708,821,822,829,830,833,848,859,860,861,898,899,901,902,903,904,907,908]);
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
        let raw = ready(files.read("tiles/2_1.json")).unwrap();
        assert_eq!(r.metadata_hash(), sha256(&raw));
        assert!(
            prepare(
                Arc::clone(&p.world),
                &raw,
                Some(&source),
                Arc::clone(&c),
                p.source_digest,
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
