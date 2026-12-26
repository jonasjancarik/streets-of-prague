use super::*;

#[cfg(feature="rapier-physics")]
#[test]
fn retained_ir_allows_an_independent_cook_only_outside_the_scene() {
    assert_eq!(companion_span(false, false, false, false), Some("r1_cook_beside_visual"));
    assert_eq!(companion_span(false, true, false, false), Some("r1_cook_beside_retained_ir"));
    for capture in [false, true] {
        for flags in 1..8 {
            assert_eq!(companion_span(flags & 1 != 0, capture, flags & 2 != 0, flags & 4 != 0), None);
        }
    }
}
use sop_world::{
    AssetSource,
    streaming::{Budget, Demand, TileId},
    tile_sources::TileSources,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};

// Count only the two-centimetre strips added after the R282 receipt.
// Each triangle has one vertical side with identical endpoint attributes.
// Keep all geometry in the real capture, including the strip-only chunk.
fn joined_border_invoice(p: &sop_world::tile_job::PreparedTile) -> usize {
    let [x0, y0, x1, y1] = p.world.bounds.map(|x| x as f32);
    let mut triangles = 0;
    let mut extra_vertices = 0;
    let mut vertex_bytes = 0;
    let mut standalones = 0;
    for c in p.chunks.iter() {
        let mut existing = vec![false; c.vertices.len()];
        let mut border = 0;
        for tri in c.indices.chunks_exact(3) {
            let at = |j: usize| c.vertices[tri[j] as usize];
            if (0..3).any(|j| {
                let a = at(j);
                let b = at((j + 1) % 3);
                let [x, y, z] = a.position;
                let [u, h, v] = b.position;
                let [cx, _, cz] = at((j + 2) % 3).position;
                let edge = (x == cx && (x == x0 || x == x1)) || (z == cz && (z == -y0 || z == -y1));
                x == u && z == v && edge && (y - 0.02 == h || h - 0.02 == y)
                    && a.normal == b.normal && a.color == b.color && a.uv == b.uv
            }) {
                border += 1;
            } else {
                for &i in tri { existing[i as usize] = true; }
            }
        }
        if border == 0 { continue; }
        // Replay chunks::partition's first-use Vec growth for just the
        // indices already referenced by the pre-border triangles.
        let mut plain = Vec::<sop_world::Vertex>::new();
        for (used, v) in existing.into_iter().zip(&c.vertices) {
            if used { plain.push(*v); }
        }
        assert_eq!(c.indices.len(), c.indices.capacity());
        if plain.is_empty() { standalones += 1; }
        extra_vertices += c.vertices.len() - plain.len();
        vertex_bytes += (c.vertices.capacity() - plain.capacity()) * std::mem::size_of::<sop_world::Vertex>();
        triangles += border;
    }
    assert_eq!((triangles, extra_vertices, standalones), (1504, 820, 1));
    let index_bytes = triangles * std::mem::size_of::<[u32; 3]>();
    let headers = standalones * std::mem::size_of::<sop_world::chunks::Chunk>();
    assert_eq!((vertex_bytes, index_bytes, headers), (23_056, 18_048, 80));
    vertex_bytes + index_bytes + headers
}

fn joined_tile(
    files: &Files,
    index: &Arc<MapIndex>,
    sources: &Arc<TileSources>,
    catalogue: &Arc<sop_world::native_bins::Catalogue>,
    id: TileId,
    available: usize,
    capture: bool,
) -> sop_world::tile_job::PreparedTile {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let mut bytes=ready(TileBytes::fetch(files,index,id)).unwrap().with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_worker_budget(if capture{WorkerBudget::generated_within(available).unwrap()}else{WorkerBudget::Generated}).with_roof_clutter(false)
        .with_standing_request(sop_world::standing_trees::Request::Requested).with_static_tram_request(sop_world::static_tram::Request::Requested)
        .with_land_use_request(sop_world::land_use::Request::Requested).with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
        .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
    if capture{bytes=bytes.with_ground_spacing(sop_world::ground_quality::Spacing{fine:4.,flat:8.}).unwrap();}
    ready(bytes.fetch_shell(files,index,sop_world::building_shell::Request::Requested));ready(bytes.fetch_ground_relief(files,index));
    ready(bytes.fetch_traffic_signs(files,index,sources,Default::default(),&||false)).unwrap();
    if capture{bytes.build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).unwrap()}
    else{bytes.build_with_sources_and_coverage_and_bins(index.clone(),Some(sources.clone()),&[],Some(catalogue.clone()),||false).unwrap()}
}

#[cfg(feature = "rapier-physics")]
#[test]
fn collision_cook_visual_replacement_requires_exact_old_and_new_sources() {
    use crate::native_physics::CachedCook;
    use sop_world::tile_job::physics_budget::{WorkerBudget, WORKER_BYTES};
    let files = Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),
        &ready(files.read("street-furniture.json")).unwrap(), &ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let build = |id| joined_tile(&files, &index, &sources, &catalogue, id, WorkerBudget::Generated.bytes(), true);
    let id = TileId(60, 63);
    let a = build(id);
    let b = build(id);
    let old = a.physics.as_ref().unwrap().as_ref().unwrap();
    let next = b.physics.as_ref().unwrap().as_ref().unwrap();
    assert!(!Arc::ptr_eq(old, next) && !Arc::ptr_eq(old.world(), next.world()));
    let other = build(TileId(53, 57));
    let foreign = other.physics.as_ref().unwrap().as_ref().unwrap();
    assert!(CachedCook::check_replacement(old, foreign).is_none());
    let cooked = physics::cook(&a, true, &AtomicBool::new(false), WORKER_BYTES, 0).unwrap().unwrap();
    let bytes = cooked.owned_bytes_without_world().unwrap();
    let mut recipe = cooked.into_cached(old).unwrap();
    assert!(!recipe.matches(next));
    assert!(!recipe.accept_replacement(CachedCook::check_replacement(next, old).unwrap(), old));
    assert!(!recipe.accept_replacement(CachedCook::check_replacement(old, next).unwrap(), old));
    assert!(recipe.matches(old));
    let checked = CachedCook::check_replacement(old, next).unwrap();
    let old_world = Arc::downgrade(&a.world);
    drop(a);
    assert!(old_world.upgrade().is_none());
    assert!(recipe.accept_replacement(checked, next));
    assert_eq!(recipe.restore(next).unwrap().owned_bytes_without_world().unwrap(), bytes);
}

#[test]
#[ignore = "full Prague landmark and survey files"]
fn first_landmark_waits_for_exact_visual_update_at_st_nicholas() -> Result<()> {
    use sop_world::ground_quality::Spacing;
    let files = Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let assets = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    let id = TileId(51, 64);
    let target = Some(Spacing { fine: 2., flat: 8. });
    let build = |spacing: Option<Spacing>, model: bool| -> Result<PreparedTile> {
        let mut bytes = ready(TileBytes::fetch(&files, &index, id))?
            .with_source_ground()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_roof_clutter(true);
        if let Some(s) = spacing {
            bytes = bytes.with_ground_spacing(s)?;
        }
        if model {
            ready(bytes.fetch_landmarks_with_neighbors(&assets, &files, &index, &sources, &[], &[]))?;
        }
        bytes.build_r1(index.clone(), Some(sources.clone()), None, || false)
    };
    let initial = build(None, false)?;
    assert!(defer_first_landmark(&initial, target, true));
    assert!(defer_first_landmark(&initial, None, false));
    let visual = build(target, false)?;
    assert!(!visual.world.landmarks.attempted);
    assert!(!defer_first_landmark(&visual, target, true));
    let updated = build(target, true)?;
    assert_eq!(updated.world.landmarks.replacements.len(), 1);
    assert!(!defer_first_landmark(&updated, None, false));
    let ir = |p: &PreparedTile| p.physics.as_ref().unwrap().as_ref().unwrap().clone();
    assert!(ir(&initial).same_geometry(&ir(&visual)));
    assert!(!ir(&visual).same_geometry(&ir(&updated)));
    Ok(())
}

// Keep the shared geometry receipts independent. The native worker also
// captures terrain topology, receives its own temporary loan and cooks with
// source-specific limits before handing retained shapes to the live scene.
#[test]
fn native_six_tile_tram_support_preserves_joined_capture_and_real_pressure() {
    use crate::native_physics as r2;
    use sop_world::models::furniture_bins::PreparedBins;
    let files=Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let assets = Arc::new(r2::bins::Assets::prepare(Arc::new(PreparedBins::prepare().unwrap())).unwrap());
    let limits = r2::Limits {
        props: r2::NATIVE_R2_PROP_CAPACITY,
        chunks: r2::NATIVE_R2_SOURCE_CHUNKS,
        shape_bytes: r2::NATIVE_R2_SHAPE_BYTES,
        ..Default::default()
    };
    let mut scene = r2::Scene::new_with_memory_profile(
        3, index.clone(), assets, limits, r2::SceneMemoryProfile::NativeFullCityCache49,
    ).unwrap();
    scene.configure_r2_budget().unwrap();
    let mut home_shapes = 0;
    let mut shapes = 0;
    let mut layers = 0;
    let mut furniture = 0;
    let mut fences = 0;
    for tile in [TileId(52,61), TileId(51,61), TileId(51,60), TileId(52,62), TileId(52,60), TileId(51,62)] {
        let captured = joined_tile(&files, &index, &sources, &catalogue, tile, 256_826_749, true);
        let source = captured.physics.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(source.tile(), tile);
        assert_eq!(source.capture_profile(), sop_world::ground_work::Profile::NativeFullCityCache49);
        let cooked = r2::Cooked::prepare(source, r2::CookLimits::for_source(source), || false).unwrap();
        let stats = cooked.stats();
        match tile {
            TileId(52,61) => home_shapes = stats.shape_reservation_bytes,
            TileId(51,61) | TileId(52,62) => {
                assert!(home_shapes + stats.construction_live_peak_bytes > 63 * 1024 * 1024);
            }
            _ => {}
        }
        shapes += stats.shape_reservation_bytes;
        layers += stats.layers;
        use sop_world::physics_source::Provenance;
        for layer in source.layers() {
            match layer.provenance() {
                Provenance::FixedFurniture => furniture += 1,
                Provenance::MappedFence => fences += 1,
                _ => {}
            }
        }
        let ticket = sop_world::streaming::Ticket { tile, generation: 1 };
        scene.expect(3, ticket).unwrap();
        scene.install(3, ticket, cooked).unwrap();
        assert!(scene.status().shape_reservation_bytes >= shapes);
    }
    // Sectioned fences now have a separate layer from ordinary barriers.
    // Count the actual furniture and fence sources as well as the total.
    assert_eq!((layers, furniture, fences), (68, 4, 6));
    assert!(shapes > r2::R2_SHAPE_BYTES);
    assert_eq!(scene.status().chunks, 6);
    assert_eq!(scene.status().shape_limit_bytes, r2::NATIVE_R2_SHAPE_BYTES);
    assert!(scene.status().shape_reservation_bytes <= scene.status().shape_limit_bytes);
    assert_eq!(scene.steps(), 0);
}

#[test]
fn wilsonova_joined_shapes_keep_the_old_image_while_a_peer_is_queued() {
    // At step 2845 the joined 62/64 worker blocked the camera's 62/66
    // request. No spare image or Scene credit can be assumed here.
    let files = Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),
        &ready(files.read("street-furniture.json")).unwrap(), &ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let id = TileId(62,64);
    let available = 225_309_434;
    let build = |capture| joined_tile(&files, &index, &sources, &catalogue, id, available, capture);
    let prior = build(false);
    let candidate = build(true);
    let source = candidate.physics.as_ref().unwrap().as_ref().unwrap();
    let cooked = crate::native_physics::Cooked::prepare(source,
        crate::native_physics::CookLimits::for_source(source), || false).unwrap();
    let prior_bytes = prior.cpu_budget_bytes;
    let mut cache = Cache::new(Budget {tiles: 2, jobs: 1, cpu_bytes: prior_bytes + available + 1360,
        gpu_bytes: 64}).unwrap();
    let row = |tile| Demand {tile, priority: 0, required: true, cpu_required: true, gpu_requested: true};
    cache.reconcile([row(id)]).unwrap();
    let old = cache.requests()[0];
    assert!(cache.finish(old, Ok((prior,prior_bytes))));
    assert!(cache.coarse_ready(old, 12));
    let key = cache.begin_replacement(old, 0).unwrap();
    let mut permit = cache.reserve_temporary_cpu(available).unwrap();
    cache.reconcile([row(id),row(TileId(62,66))]).unwrap();
    assert!(cache.requests().is_empty());
    let charge = cache.counts().cpu_bytes;
    let mut spare = {
        let mut token = cache.prepare_reserved_replacement(&key,candidate.cpu_budget_bytes,0,&mut permit).unwrap();
        let (_, backing) = token.staging();
        physics::staging_spare(Some(&cooked), &backing).unwrap()
    };
    let bytes = cooked.stats().shape_reservation_bytes;
    assert!(bytes > cache.cpu_headroom());
    let credit = joined_credit(&cache, &mut permit, bytes, &mut spare).unwrap().unwrap();
    assert_eq!(credit.bytes(), bytes);
    assert_eq!(cache.counts().cpu_bytes, charge);
    let mut token = cache.prepare_reserved_replacement(&key,candidate.cpu_budget_bytes,0,&mut permit).unwrap();
    let (_, backing) = token.staging();
    assert_eq!(physics::staging_spare(Some(&cooked), &backing).unwrap(), spare);
    drop(cooked);
    let (picture, cpu, gpu) = token.publish_collision_retaining_render(candidate);
    assert_eq!((cpu.bytes(), gpu.bytes()), (prior_bytes, 12));
    assert_eq!(picture.cpu_budget_bytes, prior_bytes);
    drop(permit);
    assert_eq!(cache.requests()[0].tile, TileId(62,66));
    assert!(!cache.playable(id));
}

#[test]
fn actual_joined_capture_funds_shapes_and_queue_from_its_own_paid_spare(){
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let files=Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let id=TileId(54,58);let available=256_826_749usize;
    let build=|capture|joined_tile(&files,&index,&sources,&catalogue,id,available,capture);
    let old=build(false);let old_world=Arc::downgrade(&old.world);
    let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:2*1024*1024*1024,gpu_bytes:1280*1024*1024}).unwrap();
    cache.reconcile([Demand{tile:id,priority:0,required:true,cpu_required:false,gpu_requested:true}]).unwrap();
    let ticket=cache.requests()[0];let old_bytes=old.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((old,old_bytes))));
    assert!(cache.coarse_ready(ticket,1));
    let scene_owner=cache.reserve_temporary_cpu(221_249_536).unwrap();
    let mut worker=cache.reserve_temporary_cpu(available).unwrap();
    let candidate=build(true);let billed=candidate.cpu_budget_bytes;
    let border = joined_border_invoice(&candidate);
    let candidate_indices = candidate.chunks.iter().map(|c| c.indices.len()).sum::<usize>();
    let candidate_world=Arc::downgrade(&candidate.world);
    let world_bytes = candidate.world.retained_bytes().unwrap();
    let chunk_bytes = candidate.chunks.iter().map(|c| c.retained_bytes()).sum::<usize>();
    let land = candidate.land_use.as_ref().unwrap().as_ref().unwrap();
    let layer_bytes = |layer: usize| land.parts.iter()
        .filter(|p| usize::from(p.layer) == layer)
        .map(|p| p.retained_bytes()).sum::<usize>();
    let wear = layer_bytes(sop_world::land_use::STREET_WEAR);
    let shade = layer_bytes(sop_world::land_use::WALL_SHADE);
    assert_eq!((wear, shade, land.heap_bytes()), (183_860, 144_368, 696_508));
    let source=candidate.physics.as_ref().unwrap().as_ref().unwrap();
    let cooked=crate::native_physics::Cooked::prepare(source,crate::native_physics::CookLimits::for_source(source),||false).unwrap();
    let source_ir = source.retained_bytes();
    // Exact R282 failure-current baseline: selected54_58 was not installed.
    let shape=(200_547_772usize+cooked.stats().shape_reservation_bytes).saturating_sub(201_326_592);
    assert!(shape>0);
    let pressure=cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();assert_eq!(cache.cpu_headroom(),0);
    let key=cache.begin_replacement(ticket,0).unwrap();
    let mut spare={let mut token=cache.prepare_reserved_replacement(&key,candidate.cpu_budget_bytes,0,&mut worker).unwrap();let(_,backing)=token.staging();physics::staging_spare(Some(&cooked),&backing).unwrap()};
    let before=cache.counts().cpu_bytes;let loan=worker.bytes();
    assert!(cache.reserve_temporary_cpu(shape).is_none(),"old fresh-only path stalls at actual zero headroom");
    let mut too_short=shape-1;
    assert!(joined_credit(&cache,&mut worker,shape,&mut too_short).unwrap().is_none());
    assert_eq!(worker.bytes(),loan);assert_eq!(cache.counts().cpu_bytes,before);
    let foreign=Cache::<()>::new(Budget{cpu_bytes:available,..Default::default()}).unwrap();let mut foreign_worker=foreign.reserve_temporary_cpu(available).unwrap();
    assert!(joined_credit(&cache,&mut foreign_worker,shape,&mut spare).is_err());
    assert_eq!(foreign_worker.bytes(),available);assert_eq!(worker.bytes(),loan);
    let credit=joined_credit(&cache,&mut worker,shape,&mut spare).unwrap().unwrap();
    let queue=joined_credit(&cache,&mut worker,RETIRE_CPU,&mut spare).unwrap().unwrap();
    assert_eq!(worker.bytes()+credit.bytes()+queue.bytes(),loan);
    assert!(credit.same_cache_as(&worker)&&queue.same_cache_as(&worker));
    assert_eq!(cache.counts().cpu_bytes,before);assert_eq!(cache.cpu_headroom(),0);
    assert_eq!(scene_owner.bytes(),221_249_536);assert!(old_world.upgrade().is_some());
    let mut token=cache.prepare_reserved_replacement(&key,candidate.cpu_budget_bytes,0,&mut worker).unwrap();let(_,backing)=token.staging();
    assert_eq!(physics::staging_spare(Some(&cooked),&backing).unwrap(),spare,"full original construction floor remains paid");drop(token);
    let remainder=worker.bytes()-candidate.cpu_budget_bytes;
    let next=worker_pool::required_worker_budget(WorkerBudget::Generated,remainder).unwrap();assert_eq!(next.bytes(),remainder);
    assert!(cache.replacement_leaves_temporary_room(&key,candidate.cpu_budget_bytes,&worker,next.bytes()));
    // Cancel PRIVATE owners, retaining both real accepted Scene and OLD World.
    drop(cooked);drop(candidate);assert!(candidate_world.upgrade().is_none());
    drop(credit);drop(queue);drop(worker);cache.cancel_replacement(&key);
    assert!(old_world.upgrade().is_some());assert_eq!(scene_owner.bytes(),221_249_536);
    assert_eq!(cache.counts().cpu_bytes,before-loan);drop(pressure);drop(scene_owner);
    assert_eq!(cache.counts().cpu_bytes,old_bytes);
    eprintln!("ACTUAL_JOINED_CAPTURE loan={loan} shape={shape} queue={RETIRE_CPU} next={remainder} exact_staging_spare={spare} no_live_refund=true billed={billed}");
    // The render-only road junction pass splits 90 triangles on 54_58.
    // These cuts reuse existing vertices. The border invoice above is unchanged.
    // Same 54_58 capture with only the R636 drape seam pass reverted
    // has 257286 indices, 5259480 chunk bytes and a 21518096 B bill.
    // The shared cuts add 1806 triangles, with unchanged vertex capacity.
    let seam_indices = 1806 * 3;
    // R763 full production 54_58 vs R648. Nine more indices, unchanged
    // vertex capacity. Price the two new ground layers independently.
    let added_indices = 3 * 3;
    assert_eq!(candidate_indices, 257_286 + seam_indices + added_indices);
    assert_eq!(chunk_bytes, 5_259_480 + (seam_indices + added_indices) * size_of::<u32>());
    assert_eq!(world_bytes, 5_867_663 + 18_384 + 50);
    assert_eq!(source_ir, 4_686_256 + 16_128);
    let junction = 90 * std::mem::size_of::<[u32; 3]>();
    let seam_delta = 53_700;
    let current_delta = wear + shade + added_indices * size_of::<u32>() + 50 + 16_128 + 2_680;
    assert_eq!(billed, 21_518_096 + seam_delta + current_delta);
    assert_eq!(billed.checked_sub(border + junction + seam_delta + current_delta), Some(21_475_832),
        "current base without the 2 cm border, junction and drape cuts");
}
#[test]
fn selected_old_render_descriptor_does_not_block_its_actual_paid_capture_recipe(){
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let files=Files(std::env::var_os("SOP_PRAGUE_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let spacing=sop_world::ground_quality::Spacing{fine:4.,flat:8.};
    let build=|id,spacing:Option<sop_world::ground_quality::Spacing>,capture,budget|{
        let mut bytes=ready(TileBytes::fetch(&files,&index,id)).unwrap().with_source_ground()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49).with_worker_budget(budget).with_roof_clutter(false)
            .with_standing_request(sop_world::standing_trees::Request::Requested).with_static_tram_request(sop_world::static_tram::Request::Requested)
            .with_land_use_request(sop_world::land_use::Request::Requested).with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
            .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        if let Some(spacing)=spacing{bytes=bytes.with_ground_spacing(spacing).unwrap();}
        ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));ready(bytes.fetch_ground_relief(&files,&index));
        ready(bytes.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false)).unwrap();
        if capture{bytes.build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).unwrap()}
        else{bytes.build_with_sources_and_coverage_and_bins(index.clone(),Some(sources.clone()),&[],Some(catalogue.clone()),||false).unwrap()}
    };
    let selected=TileId(53,57);let other=TileId(52,59);
    let old=build(selected,None,false,WorkerBudget::Generated);
    let current=build(other,Some(spacing),true,WorkerBudget::Generated);
    assert_eq!(old.world.render_spacing,None);assert!(matches!(old.physics,Ok(None)));
    let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:2*1024*1024*1024,gpu_bytes:1}).unwrap();
    cache.reconcile([selected,other].map(|tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
    for ticket in cache.requests(){let tile=if ticket.tile==selected{&old}else{&current};let bytes=tile.cpu_budget_bytes;assert!(cache.finish(ticket,Ok((if ticket.tile==selected{build(selected,None,false,WorkerBudget::Generated)}else{build(other,Some(spacing),true,WorkerBudget::Generated)},bytes))));}
    assert!(!required_within_sources(&cache,[selected,other],None,Some(spacing),false,false).unwrap());
    assert!(required_within_sources(&cache,[selected,other],Some(selected),Some(spacing),false,false).unwrap());
    assert!(!required_within_sources(&cache,[selected,other],Some(other),Some(spacing),false,false).unwrap());
    assert!(!required_within_sources(&cache,[selected,other,TileId(58,50)],Some(selected),Some(spacing),false,false).unwrap());
    let available=308_844_749usize;
    let pressure=cache.reserve_temporary_cpu(cache.cpu_headroom()-available).unwrap();
    assert!(cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).is_none());
    let mut idle=None;let(worker,budget)=worker_pool::reserve_available_worker(&cache,WorkerBudget::Generated,&mut idle).unwrap();
    assert_eq!(worker.bytes(),available);assert!(matches!(budget,WorkerBudget::GeneratedWithin{bytes}if bytes==available));
    let full=build(selected,Some(spacing),true,WorkerBudget::Generated);
    let bounded=build(selected,Some(spacing),true,budget);
    assert_eq!(full.source_digest,old.source_digest);assert_eq!(bounded.source_digest,full.source_digest);
    assert_eq!(full.cpu_budget_bytes,bounded.cpu_budget_bytes);
    assert!(full.physics.as_ref().unwrap().as_ref().unwrap().same_geometry(bounded.physics.as_ref().unwrap().as_ref().unwrap()));
    assert_eq!(bounded.world.render_spacing,Some(spacing));assert!(!bounded.world.render_roof_clutter);
    eprintln!("ACTUAL_SELECTED_SOURCE worker={} retained={} old_render=None requested=4/8",worker.bytes(),bounded.cpu_budget_bytes);
    drop(bounded);drop(full);drop(worker);drop(pressure);
}
pub(super) struct Files(pub(super) PathBuf);
impl AssetSource for Files {
    async fn read(&self, key: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(key))?)
    }
    async fn read_optional(&self, key: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(key)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}
pub(super) fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate actual file fixture"),
    }
}
#[test]
fn actual_neighbor_worker_keeps_old_owner_and_permit_through_candidate_and_stale_drop() {
    for &capture in if cfg!(feature="rapier-physics"){&[false,true][..]}else{&[false][..]} {
    let files =
        Files(std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from).unwrap_or_else(||
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let id = TileId(2, 2);
    let old = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build_with_sources(index.clone(), Some(sources.clone()))
        .unwrap();
    assert!(matches!(old.physics, Ok(None)));
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })
    .unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: id,
            priority: 0,
            required: true,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    let old_world = Arc::downgrade(&old.world);
    let old_chunks = Arc::downgrade(&old.chunks);
    let digest = old.source_digest;
    let old_bytes = old.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((old, old_bytes))));
    // Fixture bookkeeping only; no GPU construction or readiness qualification.
    assert!(cache.coarse_ready(ticket, 0));
    let mut credit_wait=State::default();credit_wait.required_credit_wait=Some(ticket);
    assert!(credit_wait.requires_cpu_room(&cache));
    credit_wait.required_credit_wait=Some(Ticket{generation:ticket.generation+1,..ticket});
    assert!(!credit_wait.requires_cpu_room(&cache),"stale full ticket cannot retain priority");
    credit_wait.required_credit_wait=Some(ticket);
    cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:id,priority:100,required:false}]).unwrap();
    assert!(!credit_wait.requires_cpu_room(&cache),"distant optional content cannot evict current support");
    cache.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:id,priority:0,required:true}]).unwrap();
    assert!(credit_wait.requires_cpu_room(&cache));
    // Real missing coarse packet priority is independent of Scene capture.
    // Exercise all three actual ownership flags and both queued/loading states.
    let next=TileId(2,3);
    for (required,cpu_required,render_only,expected) in [
        (true,false,false,true),(false,true,false,true),
        (false,false,true,true),(false,false,false,false),
    ]{
        let old_demand=Demand{tile:id,priority:0,required:true,cpu_required:false,gpu_requested:true};
        let missing=Demand{tile:next,priority:1,required,cpu_required,gpu_requested:!cpu_required};
        cache.reconcile([old_demand,missing]).unwrap();
        let protected=|ticket:Ticket|render_only&&ticket.tile==next;
        assert_eq!(required_cpu_packet(&cache,protected),expected,"only genuine required/actor/protected render CPU demand gets priority");
        let request=cache.requests()[0];assert_eq!(request.tile,next);
        assert_eq!(required_cpu_packet(&cache,protected),expected,"escaped required work keeps its actual Loading priority");
        assert!(cache.finish(request,Err(anyhow::anyhow!("fixture completed refusal"))));
        assert!(!required_cpu_packet(&cache,protected),"a failed packet is an explicit refusal, not an imaginary queued worker");
        cache.reconcile([old_demand]).unwrap();
        assert_eq!(cache.resident(id).unwrap().ticket,ticket);assert!(old_world.upgrade().is_some());
    }
    let permit = cache
        .reserve_temporary_cpu(sop_world::tile_job::physics_budget::WORKER_BYTES)
        .unwrap();
    let key = Key {
        spacing:None,roof_clutter:true,physical:None,
        capture,scene:capture,world_only:false,passage_admitted:false,neighbors:Vec::new(),
        fences_admitted:false,land_admitted:false,tram_admitted:false,shell_admitted:false, // this actual old fixture requests no optional family
        epoch: 7,
        replacement: cache.begin_replacement(ticket, 0).unwrap(),
        digest,
        world: old_world.clone(),
        chunks: old_chunks.clone(),
        index: Arc::downgrade(&index),
    };
    assert!(!key.current(8, &cache));
    assert!(!Key{world_only:true,..key.clone()}.current(7,&cache),
        "a late draw cannot inherit a ground-only replacement");
    let cancel=Arc::new(AtomicBool::new(false));
    let pending=Pending{wire_source:None,key:key.clone(),cancel:cancel.clone(),candidate:None,gpu_owner:None,uploaded:0,gpu_bytes:0,charged:false,scene_expected:false,retirement_cpu:None,budget:sop_world::tile_job::physics_budget::WorkerBudget::Maximum};
    assert!(pending.current(7,&cache,None,true,true));
    assert!(!pending.current(7,&cache,Some(sop_world::ground_quality::Spacing{fine:4.,flat:8.}),true,true),"a different render request cannot publish an old same-ticket acknowledgement");
    assert!(!pending.current(7,&cache,None,false,true),"a different roof-clutter target cannot publish an old same-ticket acknowledgement");
    assert!(pending.current(7,&cache,None,true,true),"refused target comparison does not consume the current candidate");
    assert!(!pending.current(7,&cache,None,true,false)); // genuine Source demand leaves
    cancel.store(true,Ordering::Release); // update seals worker cancellation
    assert!(key.current(7,&cache)); // SAME old World/ticket still exists
    assert!(!pending.current(7,&cache,None,true,true),"returning demand cannot turn the cancelled worker acknowledgement into permanent data failure");
    assert_eq!(cache.resident(id).unwrap().ticket,ticket);
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let scope=capture.then(||crate::native_physics_main::MapScope::prepare(index.clone(),Arc::new(Coverage::new(&index)),Some(sources.clone()),catalogue,&cache).unwrap());
    // MapScope owns both its map-data loan and the separate real Scene credit.
    let shared_bytes=scope.as_ref().map_or(0,|s|s.bytes()+crate::native_physics_main::SCENE_RESERVATION);
    let work = Work {
            #[cfg(feature = "rapier-physics")]
            check_recipe: false,
            water: None,
        ground_work:Default::default(),
        neighbors:Vec::new(),
        budget:sop_world::tile_job::physics_budget::WorkerBudget::Maximum,
        key: key.clone(),
        cancel: Arc::new(AtomicBool::new(false)),
        permit,
        map_scope:scope,
    };
    let finished = work.prepare(
        ready(TileBytes::fetch(&files, &index, id)).unwrap(),
        index,
        Some(sources),
        None,
    );
    let (candidate, cooked, _, checked) = finished.result.unwrap();
    assert_eq!(candidate.physics.as_ref().unwrap().is_some(),capture);
    assert_eq!(cooked.is_some(),capture);
    assert!(candidate.world.source_ground);
    assert_eq!(candidate.source_digest, digest);
    assert!(key.current(7, &cache));
    assert!(Arc::ptr_eq(
        &cache.resident(id).unwrap().payload.as_ref().unwrap().world,
        &old_world.upgrade().unwrap()
    ));
    assert_eq!(cache.resident(id).unwrap().ticket, ticket);
    assert_eq!(
        cache.counts().cpu_bytes,
        old_bytes + sop_world::tile_job::physics_budget::WORKER_BYTES + shared_bytes
    );
    let replacement_chunks = Arc::new(Vec::new());
    let foreign_chunks = Key {
        chunks: Arc::downgrade(&replacement_chunks),
        ..key.clone()
    };
    assert!(!foreign_chunks.current(7, &cache));
    // The blocking prepare has returned its actual Source tile/cook. Keeping
    // this candidate for GPU publication must retain every byte and replacement
    // exclusion, without pretending that its joined CPU task is still running.
    let mut retained=State::default();
    retained.pending=Some(Pending{wire_source:None,key:key.clone(),cancel:Arc::new(AtomicBool::new(false)),candidate:None,
        gpu_owner:None,uploaded:0,gpu_bytes:0,charged:false,scene_expected:false,retirement_cpu:None,
        budget:sop_world::tile_job::physics_budget::WorkerBudget::Maximum});
    assert!(retained.active()&&retained.worker_running());
    let signal=retained.pending.as_ref().unwrap().cancel.clone();
    let before=cache.counts();
    retained.interrupt_optional_decode(false);
    assert!(!signal.load(Ordering::Acquire));
    retained.interrupt_optional_decode(true);
    assert_eq!(signal.load(Ordering::Acquire),!capture);
    assert!(retained.worker_running() && key.current(7,&cache));
    assert_eq!(cache.counts().cpu_bytes,before.cpu_bytes);
    assert_eq!(cache.counts().pending_jobs,before.pending_jobs);
    // Exercise a separate uncancelled completion with the same old owner.
    retained.pending.as_mut().unwrap().cancel=Arc::new(AtomicBool::new(false));
    retained.pending.as_mut().unwrap().candidate=Some(Candidate{tile:candidate,cooked,water:None,checked,
        _permit:finished.permit.unwrap(),gpu_bytes:0,_map_scope:finished.map_scope,shape_credit:None});
    assert!(retained.active()&&!retained.worker_running());
    retained.interrupt_optional_decode(true);
    assert!(!retained.pending.as_ref().unwrap().cancel.load(Ordering::Acquire));
    retained.wait=Some("primary_gpu_admission");
    assert!(!retained.preempt_for_required_cpu(false),"a renderer hold is not actual required CPU/cook work");
    assert_eq!(retained.preempt_for_required_cpu(true),!capture,"only an already-joined optional candidate can release the Source lane");
    retained.wait=Some("required_render_union");
    if capture {
        // Fresh paving restore 54_60 g22. The old image was protected and
        // current. A non-Scene refresh held the only job waiting on itself.
        let p = retained.pending.as_mut().unwrap();
        p.key.scene = false;
        let old = cache.resident(p.key.replacement.old().tile).unwrap().payload.as_ref().unwrap();
        let spacing = old.world.render_spacing;
        let roof = old.world.render_roof_clutter;
        let claim = p.needs_render_claim(&cache, true, spacing, roof);
        assert!(!claim);
        // R1171A tick 7762. The Scene had no CPU wait. Tile 86_37
        // still needed its initial render packet while 83_41 held the slot.
        {
            use sop_world::streaming::{Budget, Cache, Demand, TileId};
            let mut pages = Cache::<()>::new(Budget { tiles: 2, jobs: 1, cpu_bytes: 131072, gpu_bytes: 8192 }).unwrap();
            let tile = TileId(86, 37);
            pages.reconcile([Demand { tile, priority: 0, required: true,
                gpu_requested: true, cpu_required: false }]).unwrap();
            let yields = |pages: &Cache<()>| source_priority::defer_capture_refresh(
                required_cpu_packet(pages, |t| t.tile == tile), p.key.scene, p.key.capture, claim);
            assert!(yields(&pages));
            let ticket = pages.requests()[0];
            assert!(yields(&pages));
            assert!(pages.finish(ticket, Ok(((), 128))));
            assert!(!yields(&pages));
        }
        assert!(source_priority::defer_capture_refresh(true, p.key.scene, p.key.capture, claim));
        assert!(!source_priority::defer_capture_refresh(true, false, true,
            p.needs_render_claim(&cache, true, spacing, !roof)));
        p.key.scene = true;
    }
    assert_eq!(retained.preempt_for_required_cpu(true),!capture,"a private joined candidate yields before a GPU attempt, not only after primary admission fails");
    retained.wait=Some("primary_gpu_admission");
    {
        let pending=retained.pending.as_mut().unwrap();let candidate=pending.candidate.take();
        assert!(!retained.preempt_for_required_cpu(true),"an escaped worker retains its real loan until completion");
        retained.pending.as_mut().unwrap().candidate=candidate;
    }
    for flag in 0..3{let pending=retained.pending.as_mut().unwrap();match flag{0=>pending.scene_expected=true,1=>pending.charged=true,_=>pending.key.scene=true};assert!(!retained.preempt_for_required_cpu(true),"Scene/charged ownership cannot be preempted");let pending=retained.pending.as_mut().unwrap();pending.scene_expected=false;pending.charged=false;pending.key.scene=capture;}

    // R167: a real joined replacement still counts as a Cache job. Wire
    // admission excludes that lane even with enough bytes for its work.
    assert_eq!(cache.counts().pending_jobs,1);
    let ample=cache.cpu_headroom();let wire_bytes=64*1024*1024;
    assert!(ample>=wire_bytes);
    assert_eq!(retained.preempt_for_parking(Some((wire_bytes,cache.counts().pending_jobs!=0)),ample),!capture,"actual mandatory wire lane wins without a fabricated byte deficit");
    assert!(!retained.preempt_for_parking(None,0));
    assert!(!retained.preempt_for_parking(Some((256*1024*1024,false)),256*1024*1024));
    assert_eq!(retained.preempt_for_parking(Some((256*1024*1024,false)),168_539_454),!capture,"only real non-Scene non-capture joined candidates may yield wire credit");
    assert_eq!(retained.preempt_for_parking(Some((1,true)),usize::MAX),!capture,"the real Source lane exclusion also requires yielding to a mandatory World donor");
    {let pending=retained.pending.as_mut().unwrap();pending.uploaded=1;}
    assert!(!retained.preempt_for_parking(Some((1,true)),0),"partial uploads keep their actual Queue ownership");
    assert!(!retained.preempt_for_required_cpu(true),"partial uploads keep their actual Queue ownership for physics too");
    retained.pending.as_mut().unwrap().uploaded=0;
    let paid = cache.counts().cpu_bytes;
    let cancelled = |state: &State| state.pending.as_ref().unwrap().cancel.load(Ordering::Acquire);
    retained.yield_for_parking_recipe(64 * 1024 * 1024, 64 * 1024 * 1024);
    retained.yield_for_parking_recipe(sop_world::tile_job::physics_budget::WORKER_BYTES + 1, 0);
    assert!(!cancelled(&retained));
    retained.yield_for_parking_recipe(64 * 1024 * 1024, 54_473_341);
    assert_eq!(cancelled(&retained), !capture);
    assert_eq!(cache.counts().cpu_bytes, paid, "a cancellation request refunds nothing");
    let before=cache.counts().cpu_bytes;
    let mut pool=crate::streaming::worker_pool::SourceWorkerPool::default();
    pool.set_phase(false,false,retained.worker_running());
    let parking=pool.reserve_parking(&cache,64*1024*1024).unwrap();
    assert_eq!(cache.counts().cpu_bytes,before+64*1024*1024);
    assert!(retained.active(),"parking does not cancel the retained replacement");
    drop(parking);
    assert_eq!(cache.counts().cpu_bytes,before);
    assert!(cache.cancel_replacement(&key.replacement));
    assert!(!key.current(7, &cache));
    assert_eq!(
        cache.counts().cpu_bytes,
        old_bytes + sop_world::tile_job::physics_budget::WORKER_BYTES + shared_bytes
    );
    drop(retained);
    assert_eq!(cache.counts().cpu_bytes, old_bytes);
    // The exact accepted CPU payload/ticket survives; actual required cook
    // priority can reacquire its ordinary unchanged worker reservation.
    assert_eq!(cache.resident(id).unwrap().ticket,ticket);assert!(old_world.upgrade().is_some());
    pool.set_phase(true,false,false);pool.restore(&cache,false);assert_eq!(pool.idle_bytes(),sop_world::tile_job::physics_budget::WORKER_BYTES);
    }
}

#[test]
#[ignore = "requires SOP_SURVEY_DATA with the production V2 passage bank"]
fn retained_prague_pairs_publish_in_both_roles_without_a_draw_or_scene() -> Result<()> {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let files = Files(std::env::var_os("SOP_SURVEY_DATA").context("survey map")?.into());
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    let profile = sop_world::ground_work::Profile::NativeFullCityCache49;
    let fetch = |id| ready(TileBytes::fetch(&files, &index, id));
    // The reciprocal pair reached by the wet drive and the two donors of
    // the square reached from Kampa. Týn's independent image is not present.
    let tiles = [TileId(54,63), TileId(54,64), TileId(56,64), TileId(55,64), TileId(56,63)];
    let demand = |support| tiles.map(|tile| Demand {
        tile, priority: 1, required: false, cpu_required: support, gpu_requested: false,
    });
    let mut cache = Cache::new(Budget { tiles: 49, jobs: 2,
        cpu_bytes: 2*1024*1024*1024, gpu_bytes: 1280*1024*1024 })?;
    cache.reconcile(demand(true))?;
    for _ in 0..tiles.len() {
        for ticket in cache.requests() {
            let page = fetch(ticket.tile)?.with_source_ground().with_ground_work(profile)
                .with_worker_budget(WorkerBudget::SourceGround).with_roof_clutter(true)
                .build_with_sources(index.clone(), Some(sources.clone()))?;
            let bytes = page.cpu_budget_bytes;
            assert!(cache.finish(ticket, Ok((page, bytes))));
        }
    }
    for (id, needed) in [(tiles[0], &tiles[1..2]), (tiles[1], &tiles[..1]), (tiles[2], &tiles[3..])] {
        let old = cache.resident(id).unwrap().ticket;
        let replacement = cache.begin_replacement(old, 0).unwrap();
        let home = cache.resident(id).unwrap().payload.as_ref().unwrap();
        assert_eq!(home.world.passages.pending_ground_neighbors(), needed);
        assert!(ground_neighbors_ready(&cache, home, false, true)?);
        assert!(!ground_neighbors_ready(&cache, home, true, false)?);
        let (pins, neighbors) = ground_neighbors(&cache, home, false, true)?.unwrap();
        let key = Key {
            spacing: None, roof_clutter: true, physical: None, capture: false, scene: false,
            world_only: true, passage_admitted: true, neighbors, epoch: 2, replacement,
            digest: home.source_digest, land_admitted: false, fences_admitted: false,
            tram_admitted: false, shell_admitted: false, world: Arc::downgrade(&home.world),
            chunks: Arc::downgrade(&home.chunks), index: Arc::downgrade(&index),
        };
        let budget = WorkerBudget::for_ground_donors(&pins)?;
        let work = Work {
            #[cfg(feature = "rapier-physics")]
            check_recipe: false,
            water: None, ground_work: profile, neighbors: pins, budget, key: key.clone(),
            cancel: Arc::new(AtomicBool::new(false)), map_scope: None,
            permit: cache.reserve_temporary_cpu(budget.bytes()).unwrap() };
        cache.reconcile(demand(false))?;
        assert!(key.current(2, &cache));
        let done = work.prepare(fetch(id)?, index.clone(), Some(sources.clone()), None);
        let (tile, cooked, _, _) = done.result.map_err(anyhow::Error::msg)?;
        assert!(cooked.is_none() && matches!(tile.physics, Ok(None)));
        assert!(tile.world.passages.prepared.is_some() && !unfinished_opening(&tile));
        assert!(!tile.world.landmarks.attempted);
        assert!(key.current(2, &cache));
        let mut permit = done.permit.unwrap();
        cache.prepare_reserved_replacement(&key.replacement, tile.cpu_budget_bytes, 0, &mut permit)?
            .publish(tile);
        assert!(!key.current(2, &cache));
        assert!(cache.replacement_published(&key.replacement));
        assert!(passage_neighbors::unshown(cache.resident(id).unwrap()));
        cache.reconcile(demand(true))?;
    }
    cache.reconcile([])?;
    assert_eq!(cache.counts().cpu_bytes, 0);
    Ok(())
}

#[test]
fn measured_worker_retries_only_the_same_owner_under_the_normal_ceiling() {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let mut s = State::default();
    let old = Ticket { tile: TileId(60, 62), generation: 1 };
    let next = Ticket { generation: 2, ..old };
    let full = WorkerBudget::Generated.bytes();
    let paid = 187_112_409;
    let required = 213 * 1024 * 1024;
    assert!(!s.retry_worker(old, paid, paid));
    assert!(!s.retry_worker(old, paid, full + 1));
    assert!(s.worker_floors.is_empty());
    assert!(s.retry_worker(old, paid, required));
    assert!(s.failed.is_empty());
    assert_eq!(s.worker_floors.as_slice(), &[(old, required)]);
    assert!(!s.worker_floors.iter().any(|r| r.0 == next));
    assert!(!s.retry_worker(old, paid, required + 1));
    assert!(s.retry_worker(old, required, required + 1));
    assert_eq!(s.worker_floors.as_slice(), &[(old, full)]);
    assert!(!s.retry_worker(old, full, full + 1));
}

#[test]
fn upgrade_failure_diagnostic_is_bounded_and_utf8_safe() {
    let mut s = State::default();
    s.fail(
        1,
        Ticket {
            tile: TileId(2, 2),
            generation: 1,
        },
        None,
        true,
        "ž".repeat(4000),
    )
    .unwrap();
    assert!(s.error.as_ref().unwrap().len() <= 2048);
    assert_eq!(s.wait, Some("failed_source_or_preflight"));
    assert_eq!(s.failed.len(), 1);
    assert!(s.failed[0].3,"failure identity retains the actual roof-clutter target");
}
