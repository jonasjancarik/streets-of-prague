use super::*;
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
pub(super) struct Files(pub(super) PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        if self.0.join(p).exists() { self.read(p).await.map(Some) } else { Ok(None) }
    }
}
pub(super) fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture disk source is immediate"),
    }
}
pub(super) fn area(v: [Vertex; 3]) -> f64 {
    let p = v.map(|v| v.position.map(f64::from));
    let a = std::array::from_fn::<_, 3, _>(|i| p[1][i] - p[0][i]);
    let b = std::array::from_fn::<_, 3, _>(|i| p[2][i] - p[0][i]);
    (a[1] * b[2] - a[2] * b[1])
        .hypot(a[2] * b[0] - a[0] * b[2])
        .hypot(a[0] * b[1] - a[1] * b[0])
        * 0.5
}
#[test]
#[ignore = "requires full Prague data and Source shell inputs"]
fn actual_praha_wenceslas_equipment_stays_out_of_wall_masks() -> Result<()> {
    use crate::{facade_route::FacadeFamily, streaming::TileId,
        tile_job::{TileBytes, physics_budget::WorkerBudget}, tile_sources::TileSources};
    let files = Files(PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    let mut baseline = None;
    for enabled in [true, false] {
        let mut bytes = ready(TileBytes::fetch(&files, &index, TileId(58,61)))?;
        ready(bytes.fetch_shell(&files, &index, Request::Requested));
        let tile = bytes.with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_worker_budget(WorkerBudget::Generated).with_roof_clutter(enabled)
            .build_r1(index.clone(), Some(sources.clone()), None, || false)?;
        let shell = tile.shell.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.as_ref().unwrap();
        assert!(shell.owns(&index));
        let stats = &shell.stats.roof_clutter;
        assert!(stats.flat_parts > 0 && stats.flat_chunks > 0);
        let chunks = &tile.facade_chunks;
        let equipment = chunks.iter().filter(|c| c.family == FacadeFamily::FlatEquipment);
        assert_eq!(equipment.clone().count(), stats.flat_chunks);
        let mut vertices = Vec::new();
        for c in equipment {
            let g = &c.geometry;
            assert_eq!(g.visibility, crate::Visibility::default());
            for &i in &g.indices {
                vertices.push(g.vertices[i as usize].position.map(f32::to_bits));
            }
        }
        assert_eq!(vertices.len(), stats.flat_triangles * 3);
        assert_eq!(chunks.iter().any(|c| c.family == FacadeFamily::RoofClutter), enabled);
        let fitted = chunks.iter().filter(|c| matches!(c.family, FacadeFamily::RoofFitting(_)));
        assert_eq!(fitted.clone().count(), stats.fitting_chunks);
        assert_eq!(fitted.map(|c| c.geometry.vertices.len()).sum::<usize>(), stats.fittings);
        assert_eq!(stats.fittings > 0, enabled);
        let close = shell.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
        let masks = crate::building_close::masked_indices(close, chunks, &[])?;
        let walls = chunks.iter().filter(|c| matches!(c.family,FacadeFamily::Shell|FacadeFamily::OsmBuilding));
        assert_eq!(masks.len(), walls.clone().count());
        for (m, base) in masks.iter().zip(walls) {
            assert_eq!(m.indices, base.geometry.indices);
        }
        eprintln!("58_61 roof equipment {} parts {} triangles, {} mask bytes avoided",
            stats.flat_parts, stats.flat_triangles, vertices.len()*4);
        if let Some(first) = &baseline { assert!(*first == vertices); }
        baseline = Some(vertices);
    }
    Ok(())
}

#[test]
fn actual_praha_passage_roofs_publish_cut_geometry_with_both_quality_values(){
    use crate::{tile_job::{TileBytes,physics_budget::WorkerBudget},tile_sources::TileSources,streaming::{Budget,Cache,TileId}};
    let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let files=Files(public.join("data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());let id=TileId(51,62);
    let build=|clutter|{let mut bytes=ready(TileBytes::fetch(&files,&index,id)).unwrap();ready(bytes.fetch_shell(&files,&index,Request::Requested));bytes.with_ground_work(crate::ground_work::Profile::NativeFullCityCache49).with_worker_budget(WorkerBudget::Generated).with_roof_clutter(clutter).with_overhead_windows(clutter).build_r1(index.clone(),Some(sources.clone()),None,||false).unwrap()};
    let mut cache=Cache::<crate::tile_job::PreparedTile>::new(Budget{tiles:49,jobs:1,cpu_bytes:2*1024*1024*1024,gpu_bytes:1024*1024*1024}).unwrap();
    cache.reconcile([crate::streaming::Demand{tile:id,priority:0,required:false,cpu_required:true,gpu_requested:false}]).unwrap();let ticket=cache.requests().into_iter().next().unwrap();
    {let _permit=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();let on=build(true);let bytes=on.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((on,bytes))));}
    let before=cache.counts().cpu_bytes;let candidate_permit=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();let off=build(false);assert!(off.cpu_budget_bytes<=candidate_permit.bytes());
    let on=cache.resident(id).unwrap().payload.as_ref().unwrap();
    let receipt=off.shell.as_ref().unwrap().as_ref().unwrap();let passages=off.world.passages.prepared.as_ref().unwrap();
    let cuts=receipt.passage_owners(passages).unwrap();
    let owners=&cuts.roofs;
    assert_eq!(owners.len(),8);assert_eq!(receipt.stats.unprepared_roof_parents,0);assert_eq!(on.shell.as_ref().unwrap().as_ref().unwrap().stats.unprepared_roof_parents,0);
    assert!(on.physics.as_ref().unwrap().as_ref().unwrap().same_geometry(off.physics.as_ref().unwrap().as_ref().unwrap()));
    assert_eq!(on.world.passages.prepared.as_ref().unwrap().artifact(),passages.artifact());
    assert!(receipt.stats.worker_phase_bound<=WorkerBudget::Generated.bytes());
    let raw=crate::unpack(&ready(files.read("tiles/51_62.ipr.bin.gz")).unwrap()).unwrap();
    let inputs=ready(Inputs::fetch(&files,&index,id)).unwrap();
    let tile=&off.world.tiles[0].metadata;
    let mut baseline=Mesh::ipr(&raw,[tile.r#box[0],tile.r#box[1]],tile.ipr.as_ref().unwrap()).unwrap();
    let mut stats=Stats{preparation_bound:preparation_bound(&inputs,&raw).unwrap(),preparation_limit:crate::facade_route::MAX_PREPARATION_BYTES,..Default::default()};
    // Independent existing Source cut consumer receives actual IPR roof
    // attributes BEFORE cutting, matching tileWorker's ipr -> openPassages.
    let (faces,attrs,parents,_,_,_,_,_)=placement::place(&off.world,&inputs,&raw,baseline.vertices.clone(),&mut stats,None).unwrap();
    for &p in owners{let t=parents.partition_point(|v|*v<p);assert_eq!(parents[t],p);baseline.vertices[p as usize*3..p as usize*3+3].copy_from_slice(&faces[t*3..t*3+3]);}
    let first=baseline.vertices.len();passages.apply_render(&mut baseline,0,None).unwrap();
    let mut cursor=first;let mut expected=Vec::new();
    for edit in &passages.edits{if owners.binary_search(&edit.parent).is_ok(){expected.extend(baseline.vertices[cursor..cursor+edit.vertices.len()].chunks_exact(3).map(|t|<[Vertex;3]>::try_from(t).unwrap()));}cursor+=edit.vertices.len();}
    assert_eq!(expected.len(),receipt.stats.passage_roof_triangles);
    let key=|v:[Vertex;3]|v.map(|p|p.position.map(f32::to_bits));
    for triangle in &expected{
        let matches=off.facade_chunks.iter().filter(|c|matches!(c.family,crate::facade_route::FacadeFamily::RoofSurface)).flat_map(|c|c.geometry.indices.chunks_exact(3).map(|i|i.iter().map(|i|c.geometry.vertices[*i as usize]).collect::<Vec<_>>())).filter(|v|key(v.as_slice().try_into().unwrap())==key(*triangle)).collect::<Vec<_>>();
        assert_eq!(matches.len(),1,"exact passage roof must appear once in typed packet");
        for (actual,source) in matches[0].iter().zip(triangle){assert_eq!(bytemuck::bytes_of(actual),bytemuck::bytes_of(source),"Source cut position/normal/color/UV changed");}
        let coarse=off.chunks.iter().filter(|c|c.indices.chunks_exact(3).any(|t|key([c.vertices[t[0]as usize],c.vertices[t[1]as usize],c.vertices[t[2]as usize]])==key(*triangle))).collect::<Vec<_>>();
        assert!(!coarse.is_empty());assert!(coarse.iter().all(|c|c.visibility.above_only&&c.visibility.street_only),"completed typed roof must hide only its actual coarse cut");
    }
    // At Újezd the two original triangles span a whole street frontage.
    // The opening must stay open in every view. Check against the survey
    // coordinates and interpolated wall grid, independently of cut_vertex.
    assert!(!cuts.walls.is_empty());
    assert!(cuts.walls.iter().any(|id| {
        let i = parents.partition_point(|p| p < id) * 3;
        faces[i..i+3].iter().any(|v| {
            (v.position[0] + 4386.53).abs() < 0.1 && (v.position[2] + 2571.33).abs() < 0.1
        })
    }), "no surviving material on the wall across from the Újezd passage");
    let mut expected_walls = BTreeMap::new();
    for edit in &passages.edits {
        if cuts.walls.binary_search(&edit.parent).is_err() { continue; }
        let i = parents.partition_point(|p| *p < edit.parent) * 3;
        assert_eq!(parents[i/3], edit.parent);
        let source = &attrs[i..i+3];
        for v in edit.vertices.chunks_exact(3) {
            let at = [0,1,2].map(|j| [v[j][0] as f32, v[j][2] as f32, -v[j][1] as f32].map(f32::to_bits));
            let grid = [0,1,2].map(|j| [0,1,2,3].map(|k| {
                let w = [1. - v[j][3] - v[j][4], v[j][3], v[j][4]];
                (0..3).map(|p| w[p] * f64::from(source[p][k])).sum::<f64>() as f32
            }));
            assert!(expected_walls.insert(at, grid).is_none());
        }
    }
    assert!(expected_walls.len() > cuts.walls.len());
    for (tile, overhead) in [(&off, false), (on, true)] {
        let mut textured = 0;
        let mut plain = 0;
        for chunk in &tile.facade_chunks {
            if !matches!(chunk.family,crate::facade_route::FacadeFamily::Shell) { continue; }
            let g = &chunk.geometry;
            for tri in g.indices.chunks_exact(3) {
                let ids = [0,1,2].map(|i| tri[i] as usize);
                let Some(grid) = expected_walls.get(&key(ids.map(|i|g.vertices[i]))) else { continue };
                for (id, expected) in ids.into_iter().zip(grid) {
                    let actual = g.attributes[id].facade;
                    assert!(actual.into_iter().zip(expected).all(|(a,b)| (a - b).abs() < 0.001));
                }
                assert!(g.visibility.visible(true, false));
                assert_eq!(g.visibility.visible(false, false), overhead);
                textured += 1;
            }
        }
        for g in tile.chunks.iter() {
            for tri in g.indices.chunks_exact(3) {
                if !expected_walls.contains_key(&key([0,1,2].map(|i|g.vertices[tri[i] as usize]))) { continue; }
                assert!(!g.visibility.visible(true, false));
                assert_eq!(g.visibility.visible(false, false), !overhead);
                plain += 1;
            }
        }
        assert_eq!((textured, plain), (expected_walls.len(), expected_walls.len()));
    }
    eprintln!("IPR passage walls {} parents, {} surviving triangles", cuts.walls.len(), expected_walls.len());
    let foreign=crate::passages::Prepared::decode(&ready(files.read("tiles/49_62.passages.json.gz")).unwrap(),&index,TileId(49,62)).unwrap();
    assert!(receipt.passage_owners(&foreign).is_err());
    let mut denied=Stats{preparation_limit:0,..Default::default()};let excluded=passages.edits.iter().map(|e|e.parent).collect::<Vec<_>>();
    assert!(passage_roofs::Cuts::prepare(&off.world,&faces,&attrs,&parents,&excluded,&[],&mut denied).is_err());
    eprintln!("actual51_62 passage roofs parents={} triangles={} retained={} phase={} work={} physics={}",owners.len(),expected.len(),receipt.stats.bytes,receipt.stats.worker_phase_bound,receipt.stats.work,off.physics.as_ref().unwrap().as_ref().unwrap().retained_bytes());
    drop(off);drop(candidate_permit);assert_eq!(cache.counts().cpu_bytes,before,"candidate cancellation retains current and refunds complete overlap");
    {let _permit=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();assert!(ready(TileBytes::fetch(&files,&index,id)).unwrap().build_r1(index.clone(),Some(sources),None,||true).is_err());}
    assert_eq!(cache.counts().cpu_bytes,before,"cancelled candidate loan must refund");
}
#[test]
fn actual_source_shell_keeps_complete_parent_area_and_fine_exclusion_transaction() {
    let files = Files(std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let id = crate::streaming::TileId(2, 1);
    let inputs = ready(Inputs::fetch(&files, &index, id)).unwrap();
    let tile = ready(crate::tile_job::TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build(index.clone())
        .unwrap();
    let raw = crate::unpack(&ready(files.read("tiles/2_1.ipr.bin.gz")).unwrap()).unwrap();
    let source = || {
        Mesh::ipr(
            &raw,
            [
                tile.world.tiles[0].metadata.r#box[0],
                tile.world.tiles[0].metadata.r#box[1],
            ],
            tile.world.tiles[0].metadata.ipr.as_ref().unwrap(),
        )
        .unwrap()
    };
    let made = prepare(&tile.world, &inputs, &raw, &[]).unwrap();
    assert!(
        made.owns(&index)
            && made.stats.output_triangles > 0
            && made.stats.party_groups > 0
            && made.stats.mapped_groups > 0
    );
    assert!(made.stats.roof_clutter.aerials>0&&made.stats.roof_clutter.pots>0&&made.stats.roof_clutter.dormers>0&&made.stats.roof_clutter.slope_chimneys>0);
    assert_eq!(made.roof_chunks.iter().map(|c|c.indices.len()/3).sum::<usize>(),made.stats.roof_clutter.triangles+made.stats.roof_clutter.flat_triangles+made.stats.roof_clutter.fittings);
    let s=&made.stats.roof_clutter;assert!(s.windows>0&&s.walkways>0&&s.guards>0&&s.gutters>0&&s.dishes>0&&s.fittings<2500,"shared roof shapes {}",serde_json::to_string(s).unwrap());
    eprintln!("2_1 roof clutter {}",serde_json::to_string(s).unwrap());
    assert!(made.stats.preparation_bound<=crate::facade_route::MAX_PREPARATION_BYTES);
    let mesh = source();
    let expected = made
        .parents
        .iter()
        .map(|&p| {
            area(
                mesh.vertices[p as usize * 3..p as usize * 3 + 3]
                    .try_into()
                    .unwrap(),
            )
        })
        .sum::<f64>();
    let actual = made
        .chunks
        .iter()
        .flat_map(|c| {
            c.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| area(p.map(|i| c.vertices[i as usize])))
        })
        .sum::<f64>();
    assert!(
        // Walls that end over the pavement go on down to it.
        actual > expected * 0.9999 && actual < expected * 1.01,
        "bay split lost/duplicated source parent area: {actual}/{expected}"
    );
    let excluded = made.parents[0];
    let protected = prepare(&tile.world, &inputs, &raw, &[excluded]).unwrap();
    assert!(!protected.parents.contains(&excluded) && protected.stats.excluded_parents > 0);
    let mut mesh = source();
    mesh.visibility.push(crate::VisibilityRange {
        vertices: excluded as usize * 3..excluded as usize * 3 + 3,
        policy: crate::Visibility {
            above_only: true,
            ..Default::default()
        },
    });
    let bytes = crate::asset_hash::sha256(bytemuck::cast_slice(&mesh.vertices));
    let (receipt, chunks) = protected.install(&mut mesh, 0, false).unwrap();
    let walls = |c: &&crate::facade_route::FacadeChunk| c.family == crate::facade_route::FacadeFamily::Shell;
    assert!(chunks.iter().filter(walls).all(|c| c.geometry.visibility.street_only));
    assert!(receipt.owns(&index) && !chunks.is_empty());
    assert_eq!(
        bytes,
        crate::asset_hash::sha256(bytemuck::cast_slice(&mesh.vertices))
    );
    let overlap = prepare(&tile.world, &inputs, &raw, &[]).unwrap();
    let count = mesh.visibility.len();
    assert!(overlap.install(&mut mesh, 0, true).is_err());
    assert_eq!(mesh.visibility.len(), count);
    assert!(prepare_limited(&tile.world, &inputs, &raw, &[], 1).is_err());

    let mut above = source();
    let prepared = prepare(&tile.world, &inputs, &raw, &[excluded]).unwrap();
    let parents = prepared.parents.clone();
    let (_, shown) = prepared.install(&mut above, 0, true).unwrap();
    assert_eq!(chunks.len(), shown.len());
    assert!(shown.iter().any(|c| walls(&c)));
    for (old, new) in chunks.iter().zip(&shown) {
        assert_eq!(old.family, new.family);
        assert_eq!(old.bytes(), new.bytes());
        let g = &new.geometry;
        if walls(&new) {
            assert!(g.visibility.visible(false, false) && g.visibility.visible(true, false));
            // Drawing the original triangle list above bypasses street-only index masks.
            assert_eq!(g.indices.len(), g.vertices.len());
            assert!(g.indices.iter().copied().eq(0..g.vertices.len() as u32));
        } else {
            assert_eq!(old.geometry.visibility, g.visibility);
        }
    }
    let policy = |m: &Mesh, p: u32| m.visibility.iter()
        .find(|r| r.vertices.contains(&(p as usize * 3))).map(|r| r.policy);
    assert!(policy(&above, excluded).is_none());
    for parent in parents {
        assert!(policy(&mesh, parent).unwrap().visible(false, false));
        let hidden = policy(&above, parent).unwrap();
        assert!(!hidden.visible(false, false) && !hidden.visible(true, false));
    }
}

#[test]
#[ignore = "requires actual Ujezd 3_0 Source data; Root batches the existing World target"]
fn actual_ujezd_osm_no_ipr_shell_roofs_and_single_physical_authority() -> Result<()> {
    let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let raw_index=ready(files.read("index.json"))?;
    let index=Arc::new(MapIndex::decode(&raw_index)?);
    let sources=Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let id=crate::streaming::TileId(3,0);
    let baseline=ready(crate::tile_job::TileBytes::fetch(&files,&index,id))?.build_r1(index.clone(),Some(sources.clone()),None,||false)?;
    let mut bytes=ready(crate::tile_job::TileBytes::fetch(&files,&index,id))?;
    ready(bytes.fetch_shell(&files,&index,Request::Requested));
    let tile=bytes.build_r1(index.clone(),Some(sources),None,||false)?;
    assert!(tile.world.tiles[0].metadata.ipr.is_none());
    let osm=tile.world.osm_buildings.as_ref().expect("actual owned OSM cohort");
    assert!(osm.belongs(&tile.world));
    // Executed actual Source buildBuildings/planDetails, same 3 original rows.
    assert_eq!((osm.stats.built,osm.stats.skeleton,osm.stats.flat,osm.stats.fallback),(3,1,2,0));
    assert_eq!((osm.body_vertices,osm.stats.roof_detail_triangles,osm.stats.triangles),(339,72,185));
    assert!(osm.stats.retained_bytes>0&&osm.stats.retained_bytes<=osm.stats.phase_bytes);
    assert!(tile.world.source_roof_readiness().is_ready());
    // Source tiles.ts places the ENTIRE house at the lowest footprint corner,
    // not the terrain beneath each queried roof point. Here the actual corner
    // is ~7.28217m while the local ground is ~12.13888m: an 8m local clearance
    // assertion rejects the authentic ~18.25841m flat roof.
    let building=tile.world.tiles[0].metadata.buildings.iter().find(|b|b.id=="way/381228759").expect("actual flat building");
    let base=building.rings[0].iter().map(|p|tile.world.capture_height(p[0],p[1])).fold(f64::INFINITY,f64::min);
    let expected=f64::from((f64::from(building.h.expect("actual Source height") as f32)+base) as f32);
    let roof=tile.world.rooftop_owned(170.,-516.);
    let ground=tile.world.ground(170.,-516.);
    assert!(base.is_finite()&&ground.is_finite()&&roof.is_finite());
    assert!((roof-expected).abs()<0.0001,"Source min-footprint flat roof: base={base}, local_ground={ground}, roof={roof}, expected={expected}");
    assert_eq!(tile.world.rooftop_owned(350.,-350.),f64::NEG_INFINITY,"genuinely empty point remains empty");
    assert!(!tile.world.blocked(165.98,-492.37)&&!tile.world.blocked(167.54,-502.25),"ordinary authored island footway stays clear");
    assert!(tile.world.blocked(170.,-516.),"same canonical footprint blocks walking");
    let shell=tile.shell.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().expect("no-IPR Shell is required and real");
    assert!(shell.owns(&index)&&shell.stats.raw_triangles==185&&shell.stats.output_triangles>=185);
    let parts=tile.facade_chunks.iter().filter(|c|c.family==crate::facade_route::FacadeFamily::OsmBuilding).collect::<Vec<_>>();
    assert!(!parts.is_empty()&&parts.iter().all(|c|!c.geometry.vertices.is_empty()));
    let a=baseline.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().unwrap();
    let b=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().unwrap();
    assert!(a.same_geometry(b),"material/facade preparation must not replace physical authority");
    let original=b.layers().iter().filter(|l|l.provenance()==crate::physics_source::Provenance::OsmBuilding).collect::<Vec<_>>();
    assert!(!original.is_empty());
    assert_eq!(original.iter().map(|l|l.triangles().len()+l.degenerate_triangles()).sum::<usize>(),185);
    let coarse=ready(crate::tile_job::TileBytes::fetch(&files,&index,id))?.build(index)?;
    assert_eq!(coarse.world.source_roof_readiness(),crate::roof_surface::SourceRoofReadiness::MissingOsm);
    let other=Arc::new(MapIndex::decode(&raw_index)?);
    let other_world=ready(crate::tile_job::TileBytes::fetch(&files,&other,id))?.build(other)?;
    assert!(!osm.belongs(&other_world.world),"identical bytes do not grant foreign map ownership");
    let gpu=parts.iter().map(|c|c.bytes()).sum::<usize>();
    eprintln!("actual OSM3_0 {:?}; shell={:?}; indexed_gpu={gpu}, current_candidate_queue={}; tile_cpu={}",osm.stats,serde_json::to_string(&shell.stats)?,2*gpu+parts.iter().map(|c|c.bytes()).max().unwrap(),tile.cpu_budget_bytes);
    // The browser's roof-only donor consumes this SAME genuine prepared owner.
    // Compare canonical queries before releasing every heavy packet/model owner.
    let points=[[170.,-516.],[350.,-350.],[165.98,-492.37],[167.54,-502.25]];
    let tops=points.map(|[x,y]|tile.world.rooftop_owned(x,y));
    let map=tile.world.index.clone();let foreign=other_world.world.index.clone();
    drop(parts);drop(coarse);drop(other_world);drop(baseline);
    let weak=Arc::downgrade(&tile.world);let packet=tile.cpu_budget_bytes;
    let world=Arc::clone(&tile.world);drop(tile);
    let world=Arc::try_unwrap(world).map_err(|_|anyhow::anyhow!("unexpected fixture World alias"))?;
    let projection=world.into_roof_projection(crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false).bytes()-packet)?;
    assert!(weak.upgrade().is_none(),"roof donor must not retain the World");
    assert!(!projection.owns(&foreign,id),"foreign equal map is refused");
    assert!(projection.owns(&map,id));
    assert_eq!(projection.tile(),id);
    assert_eq!(points.map(|[x,y]|projection.at(x,y)),tops,"roof projection preserves real and known-empty roofs exactly");
    eprintln!("actual OSM3_0 roof-only retained={} packet={packet} worker={}",projection.retained_bytes()?,crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false).bytes());
    Ok(())
}

#[test]
#[ignore = "actual Praha 51_62 Source panel/loggia producer; Root batches the existing World target"]
fn actual_source_panel_loggias_keep_complete_materials_and_parent_transaction() -> Result<()> {
    use crate::{
        building_close,
        streaming::{Ticket, TileId},
    };
    struct Assets {
        data: PathBuf,
        public: PathBuf,
    }
    impl AssetSource for Assets {
        async fn read(&self, p: &str) -> Result<Vec<u8>> {
            let data = self.data.join(p);
            Ok(std::fs::read(if data.exists() {
                data
            } else {
                self.public.join(p)
            })?)
        }
        async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
            if self.data.join(p).exists() || self.public.join(p).exists() {
                self.read(p).await.map(Some)
            } else {
                Ok(None)
            }
        }
    }
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = Assets {
        data: public.join("data/praha_now"),
        public,
    };
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let id = TileId(51, 62);
    let tile = ready(crate::tile_job::TileBytes::fetch(&files, &index, id))?
        .with_source_ground()
        .build(index.clone())?;
    let input = ready(Inputs::fetch(&files, &index, id))?;
    let raw = crate::unpack(&ready(files.read("tiles/51_62.ipr.bin.gz"))?)?;
    let shell = prepare(&tile.world, &input, &raw, &[])?;
    let source = shell
        .close
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .clone();
    let eye = [
        -4394.850932846524,
        tile.world.ground(-4394.850932846524, 2616.7616324003893) + 1.75,
        -2616.7616324003893,
    ];
    let mut styles=std::collections::BTreeMap::<usize,usize>::new();
    for w in &source.walls { *styles.entry(w.input[0].facade[3].floor() as usize).or_default()+=1; }
    eprintln!("actual51_62 Source complete groups={} styles={styles:?} parent627_owners={:?}",source.walls.len(),source.walls.iter().filter(|w|w.parents.contains(&627)).map(|w|(w.id,w.input[0].facade[3],w.normal,w.bounds)).collect::<Vec<_>>());
    let source_wall=source.walls.iter().find(|w|w.parents.contains(&627)).context("actual retained Source parent627")?;
    assert_eq!(source_wall.input[0].facade[3].floor(),3.,"authored IPR code4 must select Source panel, never guessed OSM height");
    let wall=(source_wall.distance(eye).context("actual parent627 faces public foot edge")?,source_wall.id);
    assert!(wall.0 < 42.);
    let key = building_close::Key {
        ticket: Ticket {
            tile: id,
            generation: 1,
        },
        wall: wall.1,
        generation: 1,
        digest: source.digest,
    };
    let source_bits = crate::asset_hash::sha256(&raw);
    let complete = ready(building_close::prepare_complete(
        source,
        key,
        &tile.world,
        &files,
        &|| false,
    ))?;
    assert!(
        complete.peak_bytes <= building_close::PREPARATION_BYTES
            && complete.work <= building_close::WORK
    );
    let primary = &complete.primary;
    let counts = primary.facade.triangle_counts();
    assert!(
        counts[14] > 0 && counts[15] > 0 && counts[16] > 0,
        "actual precast/frame/balcony-glass materials"
    );
    let face = primary.facade.complete();
    let glass = face
        .positions()
        .iter()
        .zip(face.details())
        .filter(|(_, d)| d[2] == 16.)
        .count();
    assert!(glass > 0 && face.positions().iter().flatten().all(|v| v.is_finite()));
    assert_eq!(
        source_bits,
        crate::asset_hash::sha256(&raw),
        "Source IPR must remain unchanged"
    );
    assert_eq!(
        complete
            .chunks
            .iter()
            .map(|c| c.geometry.indices.len() / 3)
            .sum::<usize>(),
        counts.iter().sum::<usize>(),
        "all real materials must reach the existing complete partition"
    );
    let parents = &primary
        .source
        .walls
        .iter()
        .find(|w| w.id == wall.1)
        .unwrap()
        .parents;
    assert!(parents.iter().all(|p| shell.parents.contains(p)));
    eprintln!(
        "actual panel51_62 wall={} materials={counts:?} vertices={} peak={} retained={} work={}",
        wall.1,
        face.positions().len(),
        complete.peak_bytes,
        complete.retained_bytes,
        complete.work
    );
    Ok(())
}

#[test]
fn source_empty_join_funds_all_new_bytes_and_resets_source_identity() -> Result<()> {
    use crate::{
        building_close as c,
        streaming::{Ticket, TileId},
    };
    let index = Arc::new(MapIndex::decode(include_bytes!(
        "../../../../tests/fixtures/ujezd/index.json"
    ))?);
    let make = || -> Result<(Receipt, c::SourceNone, c::Key)> {
        let input = [[0., -3.], [6.8, -3.], [0., 0.2]]
            .map(|[x, y]| c::InputVertex {
                vertex: Vertex {
                    position: [x, y + 3., 0.],
                    normal: [0., 0., 1.],
                    color: [0.2; 3],
                    uv: [0.; 2],
                },
                facade: [x, y, 1030.85, 4.2638226],
                sky: 1.,
            })
            .to_vec();
        let wall = c::Wall {
            id: 0,
            parents: vec![0],
            input,
            links: Vec::new(),
            bounds: [[0., 0., 0.], [6.8, 3.2, 0.]],
            normal: [0., 0., 1.],
            shops: Vec::new(),
            plaques: Vec::new(),
            foot: Vec::new(),
        };
        let source = Arc::new(c::Source::new(&index, TileId(1, 1), [2; 32], vec![wall])?);
        let key = c::Key {
            ticket: Ticket {
                tile: source.tile,
                generation: 1,
            },
            wall: 0,
            generation: 1,
            digest: source.digest,
        };
        let proof = match c::prepare(source.clone(), key.clone()) {
            Ok(_) => panic!("fixture unexpectedly modeled"),
            Err(e) => e.downcast::<c::SourceNone>()?,
        };
        assert!(proof.publish_empty(&source, &key, &index)?);
        let stats = Stats {
            bytes: source.bytes,
            work: source.context_work as u64,
            ..Default::default()
        };
        Ok((
            Receipt {
                yards: Vec::new(),
                passage: Default::default(),
                source_digest: source.digest,
                close: Ok(source),
                stats,
                owner: Arc::downgrade(&index),
            },
            proof,
            key,
        ))
    };
    let needed =
        2 * size_of::<c::Wall>() + size_of::<c::Source>() + c::Source::inventory_bytes_for(2)?;
    let (a, _, _) = make()?;
    let (b, _, _) = make()?;
    assert!(a.join(b, &index, 100, 0, needed - 1).is_err());
    let (a, proof, key) = make()?;
    let (b, _, _) = make()?;
    let joined = a.join(b, &index, 100, 0, needed)?;
    let source = joined.close.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
    assert_eq!(
        source.walls.iter().map(|w| w.id).collect::<Vec<_>>(),
        [0, 100]
    );
    assert_eq!(source.empty_count(), 0);
    assert_eq!(source.inventory_bytes(), 1);
    assert_eq!(source.context_work, 3);
    assert_eq!(joined.stats.work, 3);
    assert_eq!(joined.stats.bytes, source.owned_bytes()?);
    assert!(proof.publish_empty(source, &key, &index).is_err());
    assert_eq!(
        joined.retained_context_bytes(),
        size_of::<Receipt>() + source.bytes + 2 * size_of::<usize>()
    );
    println!(
        "SOURCE_EMPTY_JOIN allocation={needed} final={} header={} bitmap={} context_work={} retained_context={}",
        source.bytes,
        size_of::<c::Source>(),
        source.inventory_bytes(),
        source.context_work,
        joined.retained_context_bytes()
    );
    Ok(())
}

#[test]
fn shell_reuse_is_bound_to_map_tile_and_exact_content() -> Result<()> {
    use crate::streaming::TileId;
    struct Data(&'static [u8], &'static [u8]);
    impl AssetSource for Data {
        async fn read(&self, path:&str)->Result<Vec<u8>> {
            assert_eq!(path,"tiles/0_0.json");
            Ok(self.0.to_vec())
        }
        async fn read_optional(&self,path:&str)->Result<Option<Vec<u8>>> {
            Ok((path=="shops.json").then(||self.1.to_vec()))
        }
    }
    let map=br#"{"format":2,"area":"fixture","built":"shell","size":[200,200],"origin":[100,100],"tile":200,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":200}}"#;
    let index=Arc::new(MapIndex::decode(map)?);
    let cache=Reuse::new(&index);
    assert!(!cache.owns(&Arc::new(MapIndex::decode(map)?)));
    let mut files=Data(br#"{"i":0,"j":0,"box":[-100,-100,100,100],"buildings":[]}"#,br#"{"shops":[[1,2,3,4,0]],"trades":["food"]}"#);
    let get=|f:&Data|ready(Inputs::fetch_reusing(f,&index,TileId(0,0),Some(&cache)));
    let initial=get(&files)?;
    assert_eq!(initial.digest,get(&files)?.digest);
    assert_eq!(initial.rays[0][0],1.);
    files.1=br#"{"shops":[[5,2,3,4,0]],"trades":["food"]}"#;
    let changed=get(&files)?;
    assert_ne!(initial.digest,changed.digest);
    assert_eq!(changed.rays[0][0],5.);
    files.1=br#"{"shops":[[1,2,3,4,3]],"trades":["food"]}"#;
    assert!(get(&files).is_err());
    files.1=br#"{"shops":[],"trades":[]}"#;
    files.0=br#"{"i":0,"j":0,"box":[-100,-100,100,100],"buildings":[],"walk":false}"#;
    for _ in 0..2 {assert!(get(&files).err().unwrap().to_string().contains("invalid tile JSON"));}
    Ok(())
}

#[test]
#[ignore="actual Lidická shell inputs and adjacent streets"]
fn actual_lidicka_shell_reuse_keeps_geometry_digest_and_charge() -> Result<()> {
    use crate::streaming::TileId;
    let files=Files(PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").unwrap()));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let cache=Reuse::new(&index);
    let mut times=[std::time::Duration::ZERO;2];
    let mut count=0;
    for (i,j) in [(52,57),(51,58),(52,59),(53,58),(51,59),(51,57),(53,59),(53,57),(52,56),(54,58),(53,56),(51,56),(54,57),(54,59),(54,56),(52,57)] {
        let mut fetch=|mode:usize|->Result<Inputs>{
            let start=std::time::Instant::now();
            let input=ready(Inputs::fetch_reusing(&files,&index,TileId(i,j),(mode==1).then_some(&cache)))?;
            times[mode]+=start.elapsed();
            Ok(input)
        };
        let (a,b)=if count%2==0{(fetch(0)?,fetch(1)?)}else{let b=fetch(1)?;(fetch(0)?,b)};
        assert_eq!((a.bytes,a.digest,a.shapes_digest),(b.bytes,b.digest,b.shapes_digest));
        assert_eq!(a.rays.len(),12442);
        assert!(a.rays==b.rays);
        assert_eq!(a.shapes.len(),b.shapes.len());
        for (x,y) in a.shapes.iter().zip(&b.shapes){
            assert_eq!((&x.rings,x.h,x.minh,x.part,x.stairwell,x.bounds),(&y.rings,y.h,y.minh,y.part,y.stairwell,y.bounds));
        }
        count+=1;
    }
    eprintln!("Matched {count} shell inputs, uncached {:?}, reuse {:?}",times[0],times[1]);
    Ok(())
}
