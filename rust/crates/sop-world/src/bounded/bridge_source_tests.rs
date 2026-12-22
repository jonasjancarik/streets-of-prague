use super::*;
use crate::{
    AssetSource,
    physics_source::{Collector, Error, Kind, Limits, Provenance, Role},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
pub(super) struct Files(pub(super) PathBuf);
impl AssetSource for Files {
    async fn read_optional(&self,path:&str)->Result<Option<Vec<u8>>>{crate::validate_path(path)?;match std::fs::read(self.0.join(path)){Ok(b)=>Ok(Some(b)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}

    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        crate::validate_path(path)?;
        let file = self.0.join(path);
        ensure!(
            std::fs::metadata(&file)?.len() <= crate::MAX_ASSET_BYTES as u64,
            "bridge fixture input cap"
        );
        Ok(std::fs::read(file)?)
    }
}
pub(super) fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture file source is immediate"),
    }
}
#[test]
fn actual_2_2_bridge_source_preserves_default_and_never_seals_partial_world() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let tile = crate::streaming::TileId(2, 2);
    let plain = ready(TileBytes::fetch(&files, &index, tile))
        .unwrap()
        .build(index.clone())
        .unwrap();
    let world = plain.world.clone();
    assert!(matches!(plain.physics, Ok(None)));
    assert_eq!(world.tiles[0].metadata.structures.len(), 1);
    assert_eq!(world.tiles[0].metadata.structures[0].level, 1);
    let baseline = world.bridge_mesh(None).unwrap();
    let mut capture = Collector::new(
        index.clone(),
        tile,
        plain.source_digest,
        world.bounds,
        Limits {
            vertices: 262_144,
            triangles: 262_144,
            bytes: 32 * 1024 * 1024,
            ..Default::default()
        },
    )
    .unwrap();
    let mut counts = [0usize; 2];
    let mesh = world
        .bridge_mesh_with_source(&mut |level, part, tri| {
            assert_eq!(level, 1);
            let (kind, provenance, slot) = match part {
                crate::bridges::Part::Deck => (Kind::BridgeDeck, Provenance::BridgeDeck, 0),
                crate::bridges::Part::Wall => (Kind::BridgeWall, Provenance::BridgeWall, 1),
            };
            capture.triangle(kind, provenance, level, Role::Solid, tri)?;
            counts[slot] += 1;
            Ok(())
        })
        .unwrap();
    assert!(counts.into_iter().all(|n| n > 0));
    assert_eq!(
        bytemuck::cast_slice::<crate::Vertex, u8>(&mesh.vertices),
        bytemuck::cast_slice::<crate::Vertex, u8>(&baseline.vertices)
    );
    assert_eq!(mesh.double_sided, baseline.double_sided);
    assert!(mesh.render_roles.is_empty() && baseline.render_roles.is_empty());
    assert!(mesh.materials.is_empty() && mesh.visibility.is_empty());
    assert_eq!(mesh.vertices.len() / 3, world.structure_triangles);
    assert_eq!(counts.iter().sum::<usize>(), mesh.vertices.len() / 3);
    capture.complete(Kind::BridgeDeck).unwrap();
    capture.complete(Kind::BridgeWall).unwrap();
    let stats = capture.observed_stats();
    let shape = stats.vertices * 48 + stats.triangles * 256 + stats.layers * 4096;
    let converted = stats.vertices * 24 + stats.triangles * 12;
    eprintln!(
        "actual2_2 bridge ONLY counts={counts:?} stats={stats:?} prospectiveShape={shape} converted={converted} HomePlusBridgeShape={} (other2_2 producers still missing)",
        33_213_472 + shape
    );
    assert!(matches!(
        capture.finish(world),
        Err(Error::Missing(Kind::Terrain))
    ));
}
/// Source surface.ts admits exactly the deckSlab layers (slab + steel) to
/// RIVER_MODEL_LAYER. The render role covers the actual bridges::slab output in
/// both the default and the captured R1 builds, and nothing else.
#[test]
fn actual_2_2_bridge_slab_role_is_exactly_the_slab_output() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let tile = crate::streaming::TileId(2, 2);
    let slabs = |chunks: &[crate::chunks::Chunk]| {
        let mut triangles = 0;
        let mut n = 0;
        for c in chunks.iter().filter(|c| c.role == crate::render_roles::Role::BridgeSlab) {
            assert!(c.double_sided, "slab material is DoubleSide");
            assert_eq!(c.material, crate::MaterialFamily::default());
            assert!(c.visibility == crate::Visibility::default());
            triangles += c.indices.len() / 3;
            n += 1;
        }
        (triangles, n)
    };
    let plain = ready(TileBytes::fetch(&files, &index, tile))
        .unwrap()
        .build(index.clone())
        .unwrap();
    let baseline = plain.world.bridge_mesh(None).unwrap();
    assert!(baseline.render_roles.is_empty(), "the producer itself stays unmarked");
    let (triangles, n) = slabs(&plain.chunks);
    assert!(n > 0 && triangles > 0);
    assert_eq!(triangles, baseline.vertices.len() / 3);
    assert_eq!(triangles, plain.world.structure_triangles);
    let full = ready(TileBytes::fetch(&files, &index, tile))
        .unwrap()
        .build_r1(index, None, None, || false)
        .unwrap();
    let (captured, _) = slabs(&full.chunks);
    assert_eq!(captured, full.world.structure_triangles);
    assert_eq!(captured, triangles);
    // Collision keeps its own source faces: complete deck and wall layers.
    let source = full.physics.as_ref().unwrap().as_ref().unwrap();
    for kind in [Kind::BridgeDeck, Kind::BridgeWall] {
        assert_eq!(source.coverage(kind), crate::physics_source::Coverage::Complete);
    }
}
#[test]
fn actual_2_2_whole_capture_is_complete_with_exact_indexed_storage() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let full = ready(TileBytes::fetch(
        &files,
        &index,
        crate::streaming::TileId(2, 2),
    ))
    .unwrap()
    .build_r1(index.clone(), None, None, || false)
    .unwrap();
    let source = full.physics.as_ref().unwrap().as_ref().unwrap();
    let granite: Vec<_> = full.chunks.iter().filter(|c| c.material == crate::MaterialFamily::GraniteTread).collect();
    assert!(!granite.is_empty(), "actual captured surveyed stair material absent");
    assert!(granite.iter().all(|c| c.role == crate::render_roles::Role::GroundTread
        && c.vertices.iter().all(|v| v.uv[0].is_finite() && v.uv[1] == 0.)));
    assert!(source.layers().iter().any(|l| l.kind() == Kind::SurveyedStair), "real Source stair authority must survive render tagging");
    eprintln!(
        "actual2_2 whole {:?} tileCPU={} chunks={} GPU={}",
        source.stats(),
        full.cpu_budget_bytes,
        full.chunks.len(),
        full.chunks
            .iter()
            .map(crate::chunks::Chunk::bytes)
            .sum::<usize>()
    );
    // Existing actual whole-page case: quality is a render request only.
    assert!(!full.world.relief_has_tin(),"genuine Ujezd lattice fixture");
    let mut lattice_picture=None;
    for fine in [1.,2.,4.] {
    let next=ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(2,2))).unwrap()
        .with_ground_spacing(crate::ground_quality::Spacing{fine,flat:8.}).unwrap()
        .build_r1(index.clone(),None,None,||false).unwrap();
    assert_eq!(next.world.render_spacing,Some(crate::ground_quality::Spacing{fine,flat:8.}));
    assert_eq!(next.world.render_spacing.unwrap().fine_for_tin(next.world.relief_has_tin()),8.);
    let picture=next.chunks.iter().map(|c|(c.material,c.role,crate::asset_hash::sha256(bytemuck::cast_slice(&c.vertices)),crate::asset_hash::sha256(bytemuck::cast_slice(&c.indices)))).collect::<Vec<_>>();
    if let Some(old)=&lattice_picture{assert_eq!(old,&picture,"fine chip must not alter Source lattice topology");}else{lattice_picture=Some(picture);}

    assert!(source.same_geometry(next.physics.as_ref().unwrap().as_ref().unwrap()),"quality changed ordered authoritative f64 Source geometry");
    for page in [&full,&next]{let kerbs=page.chunks.iter().filter(|c|c.material==crate::MaterialFamily::KerbStone).collect::<Vec<_>>();assert!(!kerbs.is_empty(),"actual Source kerb material absent");assert!(kerbs.iter().flat_map(|c|c.vertices.iter()).all(|v|v.uv[0].is_finite()));assert!(kerbs.iter().flat_map(|c|c.vertices.iter()).any(|v|v.uv[0]!=0.));}
    for p in [[-0.5,34.],[-0.5,39.],[-0.5,42.5]] {
        assert_eq!(full.world.ground(p[0],p[1]).to_bits(),next.world.ground(p[0],p[1]).to_bits(),"quality changed genuine floor sampler");
        assert_eq!(full.world.cell_at(p[0],p[1],0,0.),next.world.cell_at(p[0],p[1],0,0.),"quality changed Source occupancy");
    }
    }
    assert!(source.stats().indexed_vertices);
    assert!(source.stats().vertices <= 262_144 && source.stats().triangles <= 262_144);
    assert_eq!(
        source.stats().processed_corners,
        source.stats().triangles * 3
    );
    for kind in crate::physics_source::Kind::ALL {
        assert_ne!(
            source.coverage(kind),
            crate::physics_source::Coverage::Missing
        );
    }
    for layer in source.layers() {
        eprintln!(
            "2_2 layer {:?} level={} v={} t={}",
            layer.kind(),
            layer.level(),
            layer.positions().len(),
            layer.triangles().len()
        );
        if matches!(layer.kind(), Kind::BridgeDeck | Kind::BridgeWall) {
            assert_eq!(layer.level(), 1);
        }
        if layer.kind() == Kind::BridgeDeck {
            let origin = layer.origin();
            for &[x, y, h] in layer.positions() {
                let expected = full
                    .world
                    .declared_level_sample(0, x + origin[0], y + origin[1])
                    .unwrap();
                assert!(
                    (h + origin[2] - expected).abs() < 1e-8,
                    "actual deck differs from declared-level support"
                );
            }
        }
    }
    assert_eq!(
        source.coverage(Kind::BridgeDeck),
        crate::physics_source::Coverage::Complete
    );
    assert_eq!(
        source.coverage(Kind::BridgeWall),
        crate::physics_source::Coverage::Complete
    );
    let ordinary = ready(TileBytes::fetch(
        &files,
        &index,
        crate::streaming::TileId(2, 2),
    ))
    .unwrap()
    .build(index.clone())
    .unwrap();
    let kerbs =
        crate::physics_source::kerbs::Prepared::prepare(&full.world.tiles[0].metadata, || false)
            .unwrap();
    for [x, y] in [
        [-1., -50.],
        [-1., 42.],
        [-62., 40.],
        [80., -25.],
        [0., 125.],
    ] {
        let drop = kerbs
            .raster
            .as_ref()
            .map_or(0., |r| r.drop_at(x, y).unwrap());
        assert!(((ordinary.world.ground(x, y) - full.world.ground(x, y)) - drop).abs() < 1e-12);
    }
    let packet=full.cpu_budget_bytes;let world=Arc::clone(&full.world);let weak=Arc::downgrade(&world);drop(full);
    super::weather_projection::check_actual_world(Arc::try_unwrap(world).ok().expect("actual weather World has no packet aliases"),packet);
    assert!(weak.upgrade().is_none(),"weather projection retained a heavy World");
    drop(ordinary);
    // The failed moving browser route needs a genuine0_1 support donor. Compare
    // its complete ordinary producer (and the existing2_2 fixture) with the
    // non-capturing recipe: only the absent IR reservation may differ.
    let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    for id in [crate::streaming::TileId(0,1),crate::streaming::TileId(2,2)] {
        let mut reference=None;
        for recipe in [crate::tile_job::physics_budget::WorkerBudget::Generated,
            crate::tile_job::physics_budget::WorkerBudget::SourceGround] {
            let mut input=ready(TileBytes::fetch(&files,&index,id)).unwrap();
            ready(input.fetch_shell(&files,&index,crate::building_shell::Request::Requested));
            let packet=input.with_source_ground().with_worker_budget(recipe)
                .build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,false,||false).unwrap();
            assert!(packet.physics.as_ref().unwrap().is_none(),"support donor allocated an IR Collector");
            assert!(packet.world.source_roof_readiness().is_ready(),"actual donor roofs incomplete");
            let b=packet.world.tiles[0].metadata.r#box;
            let mut probes=Vec::new();
            for row in 1..8 {for column in 1..8 {
                let x=b[0]+(b[2]-b[0])*column as f64/8.;
                let y=b[1]+(b[3]-b[1])*row as f64/8.;
                probes.push((packet.world.ground(x,y).to_bits(),packet.world.cell_at(x,y,0,0.)));
            }}
            let picture=packet.chunks.iter().map(|c|(c.material,c.role,
                crate::asset_hash::sha256(bytemuck::cast_slice(&c.vertices)),
                crate::asset_hash::sha256(bytemuck::cast_slice(&c.indices)))).collect::<Vec<_>>();
            let receipt=(probes,picture,packet.source_digest,
                crate::asset_hash::sha256(&packet.world.cells),packet.cpu_budget_bytes);
            if let Some(old)=&reference {assert_eq!(old,&receipt,"support recipe changed canonical data or omitted geometry");}
            else {reference=Some(receipt);}
            eprintln!("actual support donor {id:?}: recipe={recipe:?} cold={} retained={}",recipe.bytes(),packet.cpu_budget_bytes);
        }
        let refused=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
            .with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::SourceGround)
            .build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false);
        assert!(refused.err().unwrap().to_string().contains("without an IR Collector"));
    }
}

#[test]
#[ignore="requires genuine local Ujezd inputs; Root batches the actual World consumer"]
fn actual_2_1_surveyed_utility_covers_use_same_ground_and_render_only_role()->Result<()>{
 let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
 let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
 let p=ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(2,1)))?.build_r1(index,None,None,||false)?;
 let stats=p.world.utility;assert!(stats.requested);assert_eq!((stats.rows,stats.manholes,stats.drains,stats.hydrant_covers,stats.ignored),(79,33,40,6,0));assert_eq!(stats.triangles,1228);assert_eq!(stats.vertices,3684);assert!(stats.phase_bytes<=384*1024*1024);assert!(stats.work<=20_000_000);
 let chunks:Vec<_>=p.chunks.iter().filter(|c|c.role==crate::render_roles::Role::GroundUtility).collect();assert!(!chunks.is_empty());
 let mut triangles=0;for c in chunks{assert_eq!(c.material,crate::MaterialFamily::AreaFlatLit);triangles+=c.indices.len()/3;for v in &c.vertices{let h=p.world.capture_height(f64::from(v.position[0]),-f64::from(v.position[2]));assert!((f64::from(v.position[1])-h).abs()<0.0001);assert_eq!(v.normal,[0.,1.,0.]);}}
 let utility_gpu=p.chunks.iter().filter(|c|c.role==crate::render_roles::Role::GroundUtility).map(crate::chunks::Chunk::bytes).sum::<usize>();let largest_upload=p.chunks.iter().filter(|c|c.role==crate::render_roles::Role::GroundUtility).map(crate::chunks::Chunk::bytes).max().unwrap_or(0);
 eprintln!("actual utility Source2_1 stats={stats:?} indexed_gpu={utility_gpu} current_plus_candidate_plus_largest_upload={} unchanged physical producer",2*utility_gpu+largest_upload);
 assert_eq!(triangles,1228);assert!(p.world.source_ground);assert!(p.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.is_some());
 // The genuine drain stays on the existing walkable street, not a standing
 // hydrant/box or extra collision obstacle.
 assert_eq!(p.world.cell_at(7.1,-206.8,0,p.world.capture_height(7.1,-206.8)),0);Ok(())
}

#[test]
#[ignore="requires genuine Home sports ground; Root batches actual TileBytes+land packet"]
fn actual_home_sports_ground_has_real_palette_marks_and_physical_support()->Result<()>{
 let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
 let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
 let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
 let p=ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(2,1)))?.with_land_use_request(crate::land_use::Request::Requested).build_r1(index,Some(sources),None,||false)?;
 let stats=p.world.sports;assert!(stats.requested);assert_eq!((stats.lines,stats.source_points,stats.segments),(5,13,8));assert!(stats.triangles>=16&&stats.bytes<=crate::sports_ground::OUTPUT_BYTES&&stats.work<=20_000_000&&stats.phase_bytes<=384*1024*1024);
 let chunks=p.chunks.iter().filter(|c|c.role==crate::render_roles::Role::GroundCourtPaint).collect::<Vec<_>>();assert!(!chunks.is_empty());assert_eq!(chunks.iter().map(|c|c.indices.len()/3).sum::<usize>(),stats.triangles);
 for c in &chunks{assert_eq!(c.material,crate::MaterialFamily::CourtPaint);assert!(c.double_sided);for v in &c.vertices{assert_eq!(v.normal,[0.,1.,0.]);assert!(v.position.iter().chain(v.uv.iter()).all(|v|v.is_finite()));}}
 let land=p.land_use.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("required real sports surfaces")?;
 for name in ["pitch_sand","pitch_red","pitch_turf"]{let layer=crate::land_use::SPECS.iter().position(|s|s.name==name).unwrap();assert!(land.parts.iter().any(|p|usize::from(p.layer)==layer),"missing actual {name}");}
 assert!(p.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.is_some());let point=[132.34799201616207,-294.52591202504846];assert_eq!(p.world.cell_at(point[0],point[1],0,p.world.capture_height(point[0],point[1])),0);
 let gpu=chunks.iter().map(|c|c.bytes()).sum::<usize>();let largest=chunks.iter().map(|c|c.bytes()).max().unwrap();eprintln!("actual sports2_1 stats={stats:?}, paint_gpu={gpu}, current_candidate_queue={}, land_cpu={}, land_gpu={}",2*gpu+largest,land.heap_bytes(),land.gpu_bytes());Ok(())
}

#[test]
#[ignore="requires authentic Home crossing data and Source worker; integration batches this case"]
fn actual_home_zebras_tactile_same_ground_and_unchanged_physical_authority()->Result<()>{
 let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
 let p=ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(2,1)))?.with_land_use_request(crate::land_use::Request::Requested).build_r1(index,Some(sources),None,||false)?;
 let stats=p.world.road_markings;assert!(stats.requested);assert_eq!((stats.crossings,stats.bars,stats.ends,stats.classed_ends,stats.studs,stats.ribs),(8,42,16,16,16,16));assert!(stats.bytes<=4*1024*1024&&stats.phase_bytes<=384*1024*1024&&stats.work<=20_000_000);
 for family in [crate::MaterialFamily::ZebraPaint,crate::MaterialFamily::TactileStuds,crate::MaterialFamily::TactileRibs]{let chunks=p.chunks.iter().filter(|c|c.material==family).collect::<Vec<_>>();assert!(!chunks.is_empty(),"missing actual {family:?}");for c in chunks{assert!(c.double_sided);assert_eq!(c.role,if family==crate::MaterialFamily::ZebraPaint{crate::render_roles::Role::GroundRoadPaint}else{crate::render_roles::Role::GroundTactile});assert!(c.vertices.iter().all(|v|v.normal==[0.,1.,0.]&&v.position.iter().chain(v.uv.iter()).all(|v|v.is_finite())));}}
 let point=[-5.3446149220071355,-209.88796128547264];assert_eq!(p.world.cell_at(point[0],point[1],0,p.world.capture_height(point[0],point[1])),0);assert!(p.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.is_some());
 let chunks=p.chunks.iter().filter(|c|matches!(c.role,crate::render_roles::Role::GroundRoadPaint|crate::render_roles::Role::GroundTactile)).collect::<Vec<_>>();let gpu=chunks.iter().map(|c|c.bytes()).sum::<usize>();let largest=chunks.iter().map(|c|c.bytes()).max().unwrap();eprintln!("actual Home crossing stats={stats:?}, indexed_gpu={gpu}, current_candidate_queue={}",2*gpu+largest);Ok(())
}
#[test]
#[ignore="requires authentic Home road/zone and turn assets; Root batches actual TileBytes"]
fn actual_home_lanes_arrows_parking_same_floor_and_physical_receipt()->Result<()>{
 let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
 for(tile,counts)in [(crate::streaming::TileId(1,1),(1,0,5,[8,14,0,0])),(crate::streaming::TileId(2,1),(0,0,0,[17,10,0,1]))]{let p=ready(TileBytes::fetch(&files,&index,tile))?.with_land_use_request(crate::land_use::Request::Requested).build_r1(index.clone(),Some(sources.clone()),None,||false)?;let s=p.world.road_paint;assert!(s.requested);assert_eq!((s.dashed,s.solid,s.arrows,s.parking),counts);assert!(s.bytes>0&&s.bytes<=4*1024*1024&&s.phase_bytes<=384*1024*1024&&s.work<=20_000_000);assert!(p.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.is_some());let chunks=p.chunks.iter().filter(|c|matches!(c.material,crate::MaterialFamily::LanePaint|crate::MaterialFamily::ParkingPaint|crate::MaterialFamily::ArrowPaint)).collect::<Vec<_>>();assert!(!chunks.is_empty());for c in &chunks{assert!(c.double_sided);assert!(c.vertices.iter().all(|v|v.normal==[0.,1.,0.]&&v.position.iter().chain(v.uv.iter()).all(|n|n.is_finite())));}let gpu=chunks.iter().map(|c|c.bytes()).sum::<usize>();let largest=chunks.iter().map(|c|c.bytes()).max().unwrap();eprintln!("actual road paint {tile:?} stats={s:?}, gpu={gpu}, current_candidate_queue={}",2*gpu+largest);}
 Ok(())
}
#[test]
#[ignore="requires authentic Praha48_57 source shed, lattice, IPR and map assets"]
fn actual_praha_shed_same_source_render_solid_and_base_footprint()->Result<()>{
 let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);let p=ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(48,57)))?.with_land_use_request(crate::land_use::Request::Requested).build_r1(index,Some(sources),None,||false)?;
 let stats=p.world.sheds;assert!(stats.requested&&stats.captured);assert_eq!((stats.rows,stats.triangles,stats.vertices),(1,14,42));let ir=p.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("required Shed solid receipt")?;assert_eq!(ir.coverage(crate::physics_source::Kind::Shed),crate::physics_source::Coverage::Complete);let layers=ir.layers().iter().filter(|l|l.kind()==crate::physics_source::Kind::Shed).collect::<Vec<_>>();assert_eq!(layers.iter().map(|l|l.triangles().len()).sum::<usize>(),14);let mut expected=Vec::new();crate::sheds::emit(&p.world.tiles[0].metadata.sheds,|x,y|Ok(p.world.capture_height(x,y)),&||false,|t,_,_|{expected.push(t);Ok(())})?;let actual=layers.iter().flat_map(|l|l.triangles().iter().map(move|t|t.map(|i|l.positions()[i as usize]))).collect::<Vec<_>>();let origin=layers[0].origin();let expected=expected.into_iter().map(|t|t.map(|p|[p[0]-origin[0],p[1]-origin[1],p[2]])).collect::<Vec<_>>();assert_eq!(expected,actual);
 for point in [[-5171.129599503495,1331.989299800059],[-5178.369012393866,1328.5847585677145]]{assert_eq!(p.world.cell_at(point[0],point[1],0,p.world.capture_height(point[0],point[1])),0,"actual public shed approach remains clear");}
 let row=&p.world.tiles[0].metadata.sheds[0];assert_ne!(p.world.cell_at(row[0],row[1],0,p.world.capture_height(row[0],row[1])),0,"Source shed footprint must stay solid");let chunks=p.chunks.iter().filter(|c|c.role==crate::render_roles::Role::GardenShed).collect::<Vec<_>>();assert_eq!(chunks.iter().map(|c|c.indices.len()/3).sum::<usize>(),14);for c in &chunks{assert!(c.double_sided);assert_eq!(c.material,crate::MaterialFamily::FlatLit);assert!(c.vertices.iter().all(|v|v.position.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|v|v.is_finite())));}let gpu=chunks.iter().map(|c|c.bytes()).sum::<usize>();let largest=chunks.iter().map(|c|c.bytes()).max().context("shed chunk absent")?;eprintln!("actual shed48_57 stats={stats:?}, indexed_gpu={gpu}, current_candidate_queue={}",2*gpu+largest);Ok(())
}

#[cfg(not(target_arch="wasm32"))]
#[test]
#[ignore="actual Prague mapped stairs, surveyed overlap and independent R1"]
fn actual_mapped_stairs_and_surveyed_coverage()->Result<()>{
 let files=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").unwrap()));
 let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
 let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
 let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
 let mut total=0;
 // TypeScript stairGeometry on the actual TINs, groundStairs/notSurveyed
 // and onPolygons. Include an empty tile and a surveyed-only tile.
 for (i,j,expected) in [(48,61,2166136261),(49,62,2166136261),(51,57,430712051),(50,62,3016151516),(57,57,3365937181),(54,62,3887037086)]{
 let id=crate::streaming::TileId(i,j);
 let tile=ready(TileBytes::fetch(&files,&index,id))?.with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
 .build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false)?;
 let phys=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e:?}"))?.as_ref().unwrap();
 let world=&tile.world;
 let m=&world.tiles[0].metadata;
 let surveyed=crate::surveyed_stairs::prepare(&m.flights,index.reference(),|x,y|Ok(world.capture_base_on(x,y,None)))?;
 let mapped=crate::surveyed_stairs::mapped::prepare(world,&surveyed,None)?;
 let drawn=tile.chunks.iter().filter(|c|c.material==crate::MaterialFamily::GraniteTread).map(|c|c.indices.len()).sum::<usize>();
 eprintln!("{id:?} mapped={} surveyed={} drawn={drawn}",mapped.body.index.len(),surveyed.body.index.len());
 assert_eq!(drawn,surveyed.body.index.len()+mapped.body.index.len());
 assert_eq!(crate::surveyed_stairs::mapped::tests::fingerprint(&mapped),expected,"{id:?}");
 assert_eq!(phys.layers().iter().any(|l|l.kind()==Kind::SurveyedStair),!surveyed.body.index.is_empty());
 assert_eq!(mapped.body.index.len(),mapped.edges.index.len()*4);
 total+=mapped.edges.index.len()/6;
 }
 assert_eq!(total,74);
 Ok(())
}

/// Heights of the overhead depth sheet, now and lowered at graded roads alone as it was before, at a point.
fn depth_sheet(tile:&crate::tile_job::PreparedTile,old:&[f32],x:f64,y:f64)->[f64;2]{
    let bank=tile.land_use.as_ref().unwrap().as_ref().unwrap();
    let grid=&tile.world.tiles[0].grid;
    let corner=tile.world.tiles[0].metadata.r#box;
    bank.parts.iter().filter(|p|p.layer==crate::land_use::TUNNEL_DEPTH).find_map(|part|{
        if x<f64::from(part.bounds[0][0])-0.01||x>f64::from(part.bounds[1][0])+0.01||-y<f64::from(part.bounds[0][2])-0.01||-y>f64::from(part.bounds[1][2])+0.01{return None;}
        part.indices.as_chunks::<3>().0.iter().find_map(|t|{
            let [a,b,c]=t.map(|i|part.vertices[i as usize].position.map(f64::from));
            let (u,v,w)=([b[0]-a[0],b[2]-a[2]],[c[0]-a[0],c[2]-a[2]],[x-a[0],-y-a[2]]);
            let d=u[0]*v[1]-u[1]*v[0];
            let (s,t)=((w[0]*v[1]-w[1]*v[0])/d,(u[0]*w[1]-u[1]*w[0])/d);
            let at=|h:[f64;3]|h[0]+s*(h[1]-h[0])+t*(h[2]-h[0]);
            (s>=-1e-6&&t>=-1e-6&&s+t<=1.000001).then(||[
                at([a[1],b[1],c[1]]),
                at([a,b,c].map(|p|{let [i,j]=[p[0]-corner[0],-p[2]-corner[1]].map(|v|(v/grid.step).round() as usize);f64::from(old[j*grid.n+i])-0.3})),
            ])
        })
    }).unwrap()
}

#[test]
#[ignore="actual ground and tunnels under the overhead depth sheet"]
fn the_overhead_depth_sheet_hides_tunnels_and_not_the_paving()->Result<()>{
    let data=std::env::var_os("SOP_NATIVE_DATA").map_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"),PathBuf::from);
    let files=Files(data);
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
    let build=|i,j|ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(i,j)))?
        .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
        .with_land_use_request(crate::land_use::Request::Requested)
        .build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false);
    // Andel. The first three were dark in the picture of 22 December, the other three were paved.
    let tile=build(51,57)?;
    let old=crate::land_use::depth::graded_only(&tile.world)?;
    for [x,y] in [[-4381.74,1336.11],[-4380.5,1331.15],[-4390.42,1331.15],[-4384.53,1337.35],[-4394.64,1340.45],[-4391.66,1330.53]] {
        let ([sheet,before],ground)=(depth_sheet(&tile,&old,x,y),tile.world.ground(x,y));
        eprintln!("{x} {y} ground {ground:.3}: sheet above it by {:.3}, before by {:.3}",sheet-ground,before-ground);
        assert!(sheet<ground,"the sheet hides the paving at {x} {y}");
    }
    // The north mouth of the Letna tunnel and the one through the Vysehrad rock.
    for (i,j) in [(56,69),(55,53)] {
        let tile=build(i,j)?;
        let world=&tile.world;
        let old=crate::land_use::depth::graded_only(world)?;
        let [x0,y0,x1,y1]=world.tiles[0].metadata.r#box;
        let (mut hidden,mut open,mut shown,mut worst)=(0,0,0,0_f64);
        for (l,s) in world.levels.iter().zip(&world.tiles[0].metadata.structures).filter(|(_,s)|s.level<0) {
            for k in 0..250*250 {
                let (x,y)=(x0+0.5+f64::from(k%250),y0+0.5+f64::from(k/250));
                if x>=x1||y>=y1||!l.mask.at(x,y){continue;}
                // The least height any bore has inside; a wider one is up to 1.65 m higher.
                let crown=world.level_floor(l,s,x,y)+3.3;
                let [sheet,before]=depth_sheet(&tile,&old,x,y);
                if before<=crown {open+=1;continue;}
                hidden+=1;
                if sheet<=crown {shown+=1;worst=worst.max(crown-sheet);}
            }
        }
        eprintln!("{i}_{j} tube hidden before at {hidden} m2, open at {open} m2, newly shown {shown} m2, by up to {worst:.2} m");
        assert!(hidden>0&&open>0,"no tunnel mouth in {i}_{j}");
        assert_eq!(shown,0,"the tube shows from above in {i}_{j}");
    }
    Ok(())
}

#[test]
#[ignore="actual Prague crossing geometry on captured tiles"]
fn actual_source_zebra_building_visibility()->Result<()>{
    use crate::streaming::TileId;
    let files=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").unwrap()));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
    for (i,j,expected) in [
      (51,64,[80,21,21,16]),(52,57,[170,41,41,41]),(54,59,[145,26,26,25]),
      (54,61,[139,40,39,38]),(54,62,[61,19,19,15]),(55,60,[52,18,18,18]),(56,64,[20,3,2,2])
    ]{
        let id=TileId(i,j);
        let tile=ready(TileBytes::fetch(&files,&index,id))?
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_land_use_request(crate::land_use::Request::Requested)
            .build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false)?;
        assert!(tile.physics.as_ref().is_ok_and(|p|p.is_some()));
        #[cfg(not(target_arch="wasm32"))]
        {
            let bank=tile.land_use.as_ref().map_err(|e|anyhow::anyhow!("{id:?} {e}"))?.as_ref().unwrap();
            let wear=bank.parts.iter().filter(|p|usize::from(p.layer)==crate::land_use::STREET_WEAR);
            let faces=wear.clone().map(|p|p.indices.len()/3).sum::<usize>();
            let bytes=wear.clone().map(|p|p.gpu_bytes()).sum::<usize>();
            eprintln!("{id:?} street wear faces={faces} bytes={bytes}");
            // Shade up to .95, a mend's or old line's tone and rim from 8, a kerb row's direction from 1024, a cellar light from 2048.
            let lays=||wear.clone().flat_map(|p|&p.vertices).map(|p|p.lay);
            assert!(faces>0&&lays().all(|l|(-1e-5..=0.95001).contains(&l)||(8. ..600.).contains(&l)||(1024.4..=1383.6).contains(&l)||(2048.4..=3431.6).contains(&l)));
            assert!(lays().any(|l|l<=0.95001));
            let shade=bank.parts.iter().filter(|p|usize::from(p.layer)==crate::land_use::WALL_SHADE);
            let faces=shade.clone().map(|p|p.indices.len()/3).sum::<usize>();
            let vertices=shade.clone().flat_map(|p|&p.vertices);
            eprintln!("{id:?} wall shade faces={faces} bytes={} work={} peak={}",shade.map(|p|p.gpu_bytes()).sum::<usize>(),bank.stats.work,bank.stats.preparation_peak);
            assert!(faces>0 && vertices.clone().any(|v|v.lay==0.) && vertices.clone().any(|v|v.lay==1.));
            assert!(vertices.clone().all(|v|v.lay.is_finite()&&(-1e-5..=1.00001).contains(&v.lay)));
            assert!(bank.parts.windows(2).all(|p|p[0].layer<=p[1].layer));
        }
        let s=tile.world.road_markings;
        let drawn=tile.chunks.iter().filter(|c|matches!(c.material,crate::MaterialFamily::TactileStuds|crate::MaterialFamily::TactileRibs)).map(|c|c.indices.len()/3).sum::<usize>();
        let counts=[s.bars,s.ends,s.studs,s.ribs];
        eprintln!("{id:?} markings {counts:?} triangles={drawn} work={} scratch={}",s.work,s.scratch_bound);
        assert!(s.requested && s.work<=20_000_000 && drawn>0);
        assert_eq!(counts,expected,"{id:?} Source ground.ts");
    }
    Ok(())
}
