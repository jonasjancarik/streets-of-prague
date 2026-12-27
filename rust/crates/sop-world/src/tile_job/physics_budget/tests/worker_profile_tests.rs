use super::*;
use crate::{
    AssetSource,
    streaming::{Budget, Cache, Demand, TileId},
    tile_sources::TileSources,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Disk(PathBuf);
impl AssetSource for Disk {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self,p:&str)->Result<Option<Vec<u8>>>{
        match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}
    }
}
fn ready<T>(f: impl Future<Output = T>) -> T {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate real file source"),
    }
}
fn bytes(files: &Disk, index: &Arc<MapIndex>, id: TileId) -> TileBytes {
    let mut b = ready(TileBytes::fetch(files, index, id))
        .unwrap()
        .with_standing_request(crate::standing_trees::Request::Requested)
        .with_land_use_request(crate::land_use::Request::Requested)
        .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
        .with_static_tram_request(crate::static_tram::Request::Requested);
    ready(b.fetch_shell(files, index, crate::building_shell::Request::Requested));
    b
}
#[test]
fn actual_bus_required_source_fits_plain_recipe_and_postpublication_credit() {
    const CAP: usize = 768 * 1024 * 1024;
    const ACTUAL_CACHE: usize = 417_493_446; // failed1796257764611-12976
    let files =
        Disk(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(
        crate::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let id = TileId(52, 60);
    let archive_ceiling = bytes(&files, &index, id)
        .build_r1(
            index.clone(),
            Some(sources.clone()),
            Some(catalogue.clone()),
            || false,
        )
        .unwrap();
    let expected = fingerprint(&archive_ceiling);
    drop(archive_ceiling);
    let old = bytes(&files, &index, id)
        .build_with_sources_and_coverage_and_bins(
            index.clone(),
            Some(sources.clone()),
            &[],
            Some(catalogue.clone()),
            || false,
        )
        .unwrap();
    let old_bytes = old.cpu_budget_bytes;
    let mut cache = Cache::new(Budget {
        tiles: 2,
        jobs: 2,
        cpu_bytes: CAP,
        gpu_bytes: 1,
    })
    .unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: id,
            required: true,
            priority: 100,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    assert!(cache.finish(ticket, Ok((old, old_bytes))));
    assert!(cache.coarse_ready(ticket, 0)); // CPU-only replacement bookkeeping.
    let _actual_other_owners = cache
        .reserve_temporary_cpu(ACTUAL_CACHE - old_bytes)
        .unwrap();
    assert_eq!(cache.cpu_headroom(), 387_812_922);
    assert!(
        cache
            .reserve_temporary_cpu(WorkerBudget::Maximum.bytes())
            .is_none()
    );
    let budget = WorkerBudget::for_facade_cache(false);
    let mut permit = cache.reserve_temporary_cpu(budget.bytes()).unwrap();
    let key = cache.begin_replacement(ticket, 0).unwrap();
    let plain = bytes(&files, &index, id)
        .with_worker_budget(budget)
        .build_r1(
            index.clone(),
            Some(sources.clone()),
            Some(catalogue.clone()),
            || false,
        )
        .unwrap();
    assert_eq!(
        fingerprint(&plain),
        expected,
        "same complete geometry under either admitted recipe"
    );
    assert!(
        plain.world.standing.is_some()
            && plain.land_use.as_ref().unwrap().is_some()
            && plain.mapped_fences.as_ref().unwrap().is_some()
            && plain.static_tram.as_ref().unwrap().is_some()
    );
    assert!(plain.shell.as_ref().unwrap().is_some());
    let next = plain.cpu_budget_bytes;
    println!(
        "actual bus52_60 old={old_bytes} new={next} cache={ACTUAL_CACHE} worker={} after={} cap={CAP}",
        budget.bytes(),
        ACTUAL_CACHE - old_bytes + next + budget.bytes()
    );
    assert!(
        !cache.replacement_leaves_temporary_room(&key, next, &permit, budget.bytes()),
        "preserve actual failed hypothetical-next-capture overlap"
    );
    // Frozen receipt's only unsealed required tile is52_60. The other actual
    // required52_61/51_61 sources are already installed; this candidate is cooked
    // before native publication. There is NO remaining capture/cook phase.
    assert!(cache.replacement_leaves_temporary_room(&key, next, &permit, 0));
    cache
        .prepare_reserved_replacement(&key, next, 0, &mut permit)
        .unwrap()
        .publish(plain);
    drop(permit);
    assert!(
        cache.reserve_temporary_cpu(budget.bytes()).is_none(),
        "future capture must still pass ordinary admission; no credit is fabricated"
    );
    assert_eq!(cache.counts().cpu_bytes, ACTUAL_CACHE - old_bytes + next);
    let mut bad = bytes(&files, &index, id);
    bad.facades = Ok(Some(vec![0; 4]));
    assert!(
        bad.with_worker_budget(budget)
            .build_r1(index, None, None, || false)
            .err()
            .unwrap()
            .to_string()
            .contains("plain worker")
    );
}

fn fingerprint(p: &PreparedTile) -> Vec<[u8; 32]> {
    let mut out = vec![p.source_digest];
    for c in p.chunks.iter() {
        out.push(crate::asset_hash::sha256(bytemuck::cast_slice(&c.vertices)));
        out.push(crate::asset_hash::sha256(bytemuck::cast_slice(&c.indices)));
        out.push(crate::asset_hash::sha256(
            format!("{:?}", (c.material, c.visibility, c.role)).as_bytes(),
        ));
    }
    for l in p.physics.as_ref().unwrap().as_ref().unwrap().layers() {
        out.push(crate::asset_hash::sha256(bytemuck::cast_slice(
            l.positions(),
        )));
        out.push(crate::asset_hash::sha256(bytemuck::cast_slice(
            l.triangles(),
        )));
    }
    out
}

#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore="same actual R248 full Native51_61 captured packet under full and exact surviving worker credit; CPU only"]
fn actual_native_51_61_surviving_worker_preserves_complete_packet(){
    let files=Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").expect("actual Prague input path")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let id=TileId(51,61);
    let build=|budget|{
        let mut input=bytes(&files,&index,id).with_source_ground().with_roof_clutter(true)
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        if sources.traffic_sign_source().is_some(){ready(input.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false)).unwrap();}
        ready(input.fetch_ground_relief(&files,&index));
        input.with_worker_budget(budget).build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).unwrap()
    };
    let full=build(WorkerBudget::Generated);
    assert_eq!(full.cpu_budget_bytes,25_736_976,"R248 exact complete Native constructor fidelity");
    let actual=WorkerBudget::generated_within(360_138_992).unwrap();
    let within=build(actual);
    assert!(full.physics.as_ref().unwrap().as_ref().unwrap().same_geometry(within.physics.as_ref().unwrap().as_ref().unwrap()));
    assert_eq!(fingerprint(&full),fingerprint(&within),"all indexed render vertices/indices/roles and exact f64 physical layers");
    assert_eq!(full.cpu_budget_bytes,within.cpu_budget_bytes);
    assert_eq!(full.facade_chunks.len(),within.facade_chunks.len());
    for (a,b) in full.facade_chunks.iter().zip(&within.facade_chunks){
        assert_eq!(a.family,b.family);assert_eq!(a.geometry.indices,b.geometry.indices);
        assert_eq!(bytemuck::cast_slice::<_,u8>(&a.geometry.vertices),bytemuck::cast_slice::<_,u8>(&b.geometry.vertices));
        assert_eq!(bytemuck::cast_slice::<_,u8>(&a.geometry.attributes),bytemuck::cast_slice::<_,u8>(&b.geometry.attributes));
    }
    for p in [&full,&within]{
        assert!(p.world.source_ground&&p.world.render_spacing.is_none()&&p.world.render_roof_clutter&&p.shell_requested);
        assert_eq!(p.world.standing_request,crate::standing_trees::Request::Requested);
        assert_eq!(p.world.land_use_request,crate::land_use::Request::Requested);
        assert_eq!(p.world.mapped_fences_request,crate::mapped_fences::Request::Requested);
        assert_eq!(p.world.static_tram_request,crate::static_tram::Request::Requested);
        assert!(p.world.render_ground_layers().is_some()&&p.world.road_markings.requested&&p.world.road_paint.requested);
        assert!(p.facade_error.is_none()&&p.ground_relief.as_ref().unwrap().is_some());
        assert!(p.world.landmarks.replacements.is_empty(),"exact51_61 normal upload needs no extra landmark reconstruction credit");
        assert!(p.static_tram.as_ref().unwrap().is_some()&&p.land_use.as_ref().unwrap().is_some()&&p.mapped_fences.as_ref().unwrap().is_some());
        assert!(p.world.paved.as_ref().is_none_or(|v|v.error.is_none()&&v.path_laying.is_none_or(|r|r.error.is_none())&&v.road_laying.is_none_or(|r|r.error.is_none())&&v.square_laying.is_none_or(|r|r.error.is_none())));
        assert!(p.world.pavement.is_none_or(|v|v.error.is_none()));
        eprintln!("R248_51_61_WORKER profile={:?} retained={} chunks={} facades={} source={:02x?} paved={:?}",if std::ptr::eq(p,&full){WorkerBudget::Generated}else{actual},p.cpu_budget_bytes,p.chunks.len(),p.facade_chunks.len(),p.source_digest,p.world.paved);
    }
}

#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore="actual R25052_59 through public R1 wrapper: full versus hardest legal early-phase budget; CPU only"]
fn actual_native_52_59_bounded_wrapper_preserves_complete_packet(){
    bounded_wrapper_packet(TileId(52,59),None);
}
#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore="actual R271 Refuse chosen53_59: complete full versus bounded4/8 render packet; CPU only"]
fn actual_native_53_59_refined_bounded_wrapper_preserves_complete_packet(){
    bounded_wrapper_packet(TileId(53,59),Some(crate::ground_quality::Spacing{fine:4.,flat:8.}));
}
fn bounded_wrapper_packet(id:TileId,spacing:Option<crate::ground_quality::Spacing>){
    let files=Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").expect("actual Prague input path")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());

    let input=||{
        let mut input=bytes(&files,&index,id).with_source_ground().with_roof_clutter(true)
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        if sources.traffic_sign_source().is_some(){ready(input.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false)).unwrap();}
        ready(input.fetch_ground_relief(&files,&index));
        if let Some(spacing)=spacing{input=input.with_ground_spacing(spacing).unwrap();}input
    };
    let build=|budget|input().with_worker_budget(budget).build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).unwrap();
    let full=build(WorkerBudget::Generated);
    let actual=WorkerBudget::generated_within(GENERATED_MIN_BYTES).unwrap();
    let bounded=build(actual);
    if id==TileId(53,59){assert_eq!(full.source_digest,[1,128,208,255,64,64,34,18,101,173,56,155,20,31,206,135,178,83,74,95,183,200,91,169,200,206,171,14,30,16,162,178]);assert!(full.world.passages.required_ground_neighbors().is_empty());}
    assert!(full.physics.as_ref().unwrap().as_ref().unwrap().same_geometry(bounded.physics.as_ref().unwrap().as_ref().unwrap()));
    assert_eq!(fingerprint(&full),fingerprint(&bounded),"complete indexed Source render and f64 physical layers");
    assert_eq!(full.cpu_budget_bytes,bounded.cpu_budget_bytes);
    assert_eq!(full.facade_chunks.len(),bounded.facade_chunks.len());
    for (a,b) in full.facade_chunks.iter().zip(&bounded.facade_chunks){
        assert_eq!(a.family,b.family);assert_eq!(a.geometry.indices,b.geometry.indices);
        assert_eq!(bytemuck::cast_slice::<_,u8>(&a.geometry.vertices),bytemuck::cast_slice::<_,u8>(&b.geometry.vertices));
        assert_eq!(bytemuck::cast_slice::<_,u8>(&a.geometry.attributes),bytemuck::cast_slice::<_,u8>(&b.geometry.attributes));
    }
    for p in [&full,&bounded]{
        assert!(p.world.source_ground&&p.world.render_spacing==spacing&&p.world.render_roof_clutter&&p.shell_requested);
        assert_eq!(p.world.standing_request,crate::standing_trees::Request::Requested);
        assert_eq!(p.world.land_use_request,crate::land_use::Request::Requested);
        assert_eq!(p.world.mapped_fences_request,crate::mapped_fences::Request::Requested);
        assert_eq!(p.world.static_tram_request,crate::static_tram::Request::Requested);
        assert!(p.world.render_ground_layers().is_some()&&p.world.road_markings.requested&&p.world.road_paint.requested);
        assert!(p.facade_error.is_none()&&p.ground_relief.as_ref().unwrap().is_some());
        assert!(p.static_tram.as_ref().unwrap().is_some()&&p.land_use.as_ref().unwrap().is_some()&&p.mapped_fences.as_ref().unwrap().is_some());
        assert!(p.world.paved.as_ref().is_none_or(|v|v.error.is_none()&&v.path_laying.is_none_or(|r|r.error.is_none())&&v.road_laying.is_none_or(|r|r.error.is_none())&&v.square_laying.is_none_or(|r|r.error.is_none())));
        assert!(p.world.pavement.is_none_or(|v|v.error.is_none()));
        eprintln!("ACTUAL_WRAPPER tile={id:?} spacing={spacing:?} profile={:?} retained={} chunks={} facades={} source={:02x?} roof={} paved={:?}",if std::ptr::eq(p,&full){WorkerBudget::Generated}else{actual},p.cpu_budget_bytes,p.chunks.len(),p.facade_chunks.len(),p.source_digest,serde_json::to_string(&p.shell.as_ref().unwrap().as_ref().unwrap().stats.roof_clutter).unwrap(),p.world.paved);
    }
    // Optional facade failure is explicit, never authenticated absence.
    let mut failed=input().with_worker_budget(actual);failed.facades=Err("actual optional fetch failed".into());
    assert!(failed.build_r1(index.clone(),None,None,||false).err().unwrap().to_string().contains("capture phase budget"));
    let mut refined=input().with_worker_budget(actual).with_ground_spacing(crate::ground_quality::Spacing::default()).unwrap();
    refined.facades=Err("actual optional refined fetch failed".into());
    assert!(refined.build_r1(index.clone(),None,None,||false).err().unwrap().to_string().contains("capture phase budget"));
    for bytes in [GENERATED_MIN_BYTES-1,WorkerBudget::Generated.bytes()+1]{
        assert!(input().with_worker_budget(WorkerBudget::GeneratedWithin{bytes}).build_r1(index.clone(),None,None,||false).err().unwrap().to_string().contains("bounded Generated worker allowance"));
    }
    let mut indexed=input().with_worker_budget(actual);indexed.facade_index=Some(vec![0]);
    assert!(indexed.build_r1(index.clone(),None,None,||false).err().unwrap().to_string().contains("plain worker"));
    // Forged budget range/cached facade owners must fail before any content is
    // admitted; ordinary generation never inherits the bounded classification.
    let mut invalid=input().with_worker_budget(actual);invalid.facades=Ok(Some(vec![0]));
    assert!(invalid.build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false).is_err());
    assert!(input().with_worker_budget(actual).build_r1(index,Some(sources),Some(catalogue),||true).is_err());
}

#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore="exact R27355_56 ground render failure, real full packet4/8/no-roof detail; CPU only"]
fn actual_native_55_56_render_source_packet(){
 let files=Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").expect("actual Prague input path")));
 let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
 let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
 let catalogue=Arc::new(crate::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json")).unwrap(),&ready(files.read("lamps.bin.gz")).unwrap()).unwrap());
 let id=TileId(55,56);
 let mut b=bytes(&files,&index,id).with_source_ground().with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
 .with_roof_clutter(false).with_ground_relief_request(crate::ground_relief::Request::Requested)
 .with_ground_spacing(crate::ground_quality::Spacing{fine:4.,flat:8.}).unwrap();
 ready(b.fetch_ground_relief(&files,&index));ready(b.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false)).unwrap();
 assert_eq!(b.source_digest(),[112,225,84,157,204,26,211,241,141,38,68,27,123,6,40,138,55,169,100,188,175,2,207,4,104,229,171,219,227,123,1,52]);
 let p=b.with_worker_budget(WorkerBudget::Generated).build_with_sources_and_coverage_and_bins(index,Some(sources),&[],Some(catalogue),||false).unwrap();
 assert!(p.world.source_ground);assert_eq!(p.world.render_spacing,Some(crate::ground_quality::Spacing{fine:4.,flat:8.}));
 assert!(!p.world.render_roof_clutter);assert!(p.physics.as_ref().unwrap().is_none());
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA pointing to the production survey"]
fn beta_tram_castle_ground_and_land_use() {
    let files = Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let id = TileId(52, 66);
    use crate::ground_quality::Spacing;
    let build = |spacing| {
        let mut input = bytes(&files, &index, id)
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested)
            .with_roof_clutter(false);
        if let Some(detail) = spacing {
            input = input.with_ground_spacing(detail).unwrap();
        }
        ready(input.fetch_ground_relief(&files, &index));
        let packet = input.build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        assert_eq!(packet.world.render_spacing, spacing);
        let laid = packet.world.pavement.as_ref().unwrap();
        assert!(laid.error.is_none(), "pavement {spacing:?}: {laid:?}");
        assert!(laid.stats.as_ref().unwrap().corners > 262_144);
        let paved = packet.world.paved.as_ref().unwrap();
        assert!(paved.error.is_none() && paved.source_absent, "{paved:?}");
        assert!(paved.stats.source_triangles > 262144 / 3);
        let land = packet.land_use.as_ref().unwrap().as_ref().unwrap();
        assert!(land.stats.prior_work >= paved.stats.parent_clip_work.unwrap());
        packet.physics.unwrap().unwrap()
    };
    // High uses the implicit spacing on the first load and may request
    // the same detail explicitly after a graphics change.
    let first = build(None);
    for spacing in [Spacing::default(), Spacing { fine: 4., flat: 8. }] {
        let other = build(Some(spacing));
        assert_eq!(first.geometry_difference(&other), None, "{spacing:?}");
    }
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA pointing to the production survey"]
fn beta_dense_pavements_are_laid() {
    let files = Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    for id in [TileId(50, 68), TileId(54, 67)] {
        let mut input = bytes(&files, &index, id)
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        ready(input.fetch_ground_relief(&files, &index));
        let packet = input.build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        let laid = packet.world.pavement.as_ref().unwrap();
        eprintln!("{id:?} {laid:?}");
        assert!(laid.error.is_none(), "{id:?} {laid:?}");
    }
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA pointing to the production survey"]
fn beta_centre_keeps_its_land_and_paving() {
    let files = Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let every: u32 = std::env::var("SOP_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let tiles: Vec<_> = (44..64).flat_map(|x| (44..76).map(move |y| TileId(x, y))).step_by(every as usize).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    let most = std::sync::Mutex::new((0, tiles[0]));
    std::thread::scope(|s| for _ in 0..4 {
        s.spawn(|| while let Some(&id) = tiles.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let mut input = bytes(&files, &index, id)
                .with_source_ground()
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_ground_relief_request(crate::ground_relief::Request::Requested);
            ready(input.fetch_ground_relief(&files, &index));
            let packet = match input.build_r1(index.clone(), Some(sources.clone()), None, || false) {
                Ok(p) => p,
                Err(e) => { wrong.lock().unwrap().push(format!("{id:?} tile: {e:#}")); continue; }
            };
            match packet.land_use.as_ref() {
                Err(e) => wrong.lock().unwrap().push(format!("{id:?} land: {e:?}")),
                Ok(Some(l)) => {
                    let work = l.stats.prior_work + l.stats.work;
                    let mut m = most.lock().unwrap();
                    if work > m.0 { *m = (work, id); }
                }
                Ok(None) => {}
            }
            if let Some(e) = packet.world.pavement.as_ref().and_then(|p| p.error.as_ref()) {
                wrong.lock().unwrap().push(format!("{id:?} pavement: {e:?}"));
            }
            let others = [
                ("tracks", packet.static_tram.as_ref().err().cloned()),
                ("fences", packet.mapped_fences.as_ref().err().cloned()),
                ("shell", packet.shell.as_ref().err().cloned()),
                ("relief", packet.ground_relief.as_ref().err().cloned()),
                ("sound", packet.sound.as_ref().err().cloned()),
                ("physics", packet.physics.as_ref().err().cloned()),
            ];
            for (what, e) in others {
                if let Some(e) = e { wrong.lock().unwrap().push(format!("{id:?} {what}: {e}")); }
            }
        });
    });
    eprintln!("{} tiles, most work {:?}", tiles.len(), most.lock().unwrap());
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA pointing to the production survey"]
fn beta_awkward_tiles_build() {
    let files = Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    for id in [
        // Over 8,192 triangles of paved surface.
        TileId(100, 73), TileId(101, 73), TileId(55, 42),
        // A sliver beside steps, whose outline does not close.
        TileId(108, 37),
        // Lane paint that starts before the floor of its tunnel.
        TileId(61, 67),
        // A long motorway bridge, and the passages of Chodov's shopping centre.
        TileId(49, 19), TileId(76, 39),
    ] {
        let mut input = bytes(&files, &index, id)
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        ready(input.fetch_ground_relief(&files, &index));
        let packet = input.build_r1(index.clone(), Some(sources.clone()), None, || false)
            .unwrap_or_else(|e| panic!("{id:?} {e:#}"));
        assert!(packet.physics.as_ref().unwrap().is_some(), "{id:?}");
    }
    // Large squares whose paving was left out.
    for id in [TileId(24, 65), TileId(47, 54), TileId(49, 70), TileId(49, 71), TileId(60, 76), TileId(76, 72), TileId(79, 55)] {
        let mut input = bytes(&files, &index, id)
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        ready(input.fetch_ground_relief(&files, &index));
        let packet = input.build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        let paved = packet.world.paved.as_ref().unwrap();
        assert!(paved.error.is_none(), "{id:?} {paved:?}");
    }
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA pointing to the production survey"]
fn beta_retaining_walls_keep_physical_stations_across_detail_changes() {
    let files = Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    for id in [TileId(59, 61), TileId(58, 60)] {
        let build = |spacing| {
            let mut input = bytes(&files, &index, id)
                .with_source_ground()
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_ground_relief_request(crate::ground_relief::Request::Requested);
            ready(input.fetch_ground_relief(&files, &index));
            if let Some(detail) = spacing {
                input = input.with_ground_spacing(detail).unwrap();
            }
            input.build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap()
        };
        let base = build(None);
        let source = base.physics.as_ref().unwrap().as_ref().unwrap();
        assert!(source.layers().iter().any(|l| l.kind() == crate::physics_source::Kind::StepWall));
        for fine in [4., 2., 1.] {
            let next = build(Some(crate::ground_quality::Spacing { fine, flat: 8. }));
            let other = next.physics.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(source.geometry_difference(other), None, "{id:?} spacing {fine}");
        }
    }
}

#[test]
#[cfg(all(not(target_arch = "wasm32"), feature = "landmark-assets"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA pointing to the production survey"]
fn beta_landmark_arriving_with_a_detail_change_is_new_content() {
    use crate::ground_quality::Spacing;
    let files = Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap()));
    let assets = Disk(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    // Letohradek Kinskych stands here.
    let id = TileId(50, 59);
    let build = |fine: Option<f64>, landmarks: bool| {
        let mut input = bytes(&files, &index, id).with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested)
            .with_roof_clutter(fine.is_none());
        ready(input.fetch_ground_relief(&files, &index));
        if landmarks { ready(input.fetch_landmarks(&assets, &index, &sources, &[])).unwrap(); }
        if let Some(fine) = fine { input = input.with_ground_spacing(Spacing { fine, flat: 8. }).unwrap(); }
        let tile = input.build_r1(index.clone(), Some(sources.clone()), None, || false).unwrap();
        assert_eq!(tile.world.landmarks.replacements.len(), usize::from(landmarks), "{:?}", tile.world.landmarks.errors);
        tile.physics.unwrap().unwrap()
    };
    let (first, low) = (build(None, false), build(Some(4.), false));
    assert!(first.same_content(&low));
    assert_eq!(first.geometry_difference(&low), None);
    let (whole, whole_low) = (build(None, true), build(Some(4.), true));
    assert!(whole.same_content(&whole_low));
    assert_eq!(whole.geometry_difference(&whole_low), None);
    // The first change of level can bring the building with it.
    assert!(!first.same_content(&whole_low));
    assert_eq!(first.geometry_difference(&whole_low),
        Some(("layer bounds or origin", Some(crate::physics_source::Kind::Building))));
}

/// Builds every square of the map in SOP_TEST_PRAHA_DATA as the game does and prints a line
/// for each that fails or is drawn without one of its layers. SOP_SQUARES_PART=2/8 takes a
/// share of them, SOP_SQUARES="52_66 56_64" only those; SOP_SQUARES_THREADS defaults to 3.
#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "builds a complete Prague map from SOP_TEST_PRAHA_DATA"]
fn every_square_builds() {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    let files = Disk(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").unwrap()));
    let raw = ready(files.read("index.json")).unwrap();
    let index = Arc::new(MapIndex::decode(&raw).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let json: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let mut squares: Vec<TileId> = json["tiles"].as_array().unwrap().iter()
        .map(|t| TileId(t[0].as_i64().unwrap().try_into().unwrap(), t[1].as_i64().unwrap().try_into().unwrap()))
        .collect();
    if let Ok(some) = std::env::var("SOP_SQUARES") {
        let some: Vec<_> = some.split_whitespace().map(str::to_owned).collect();
        squares.retain(|t| some.contains(&format!("{}_{}", t.0, t.1)));
        assert_eq!(squares.len(), some.len(), "squares that the map has");
    }
    if let Ok(part) = std::env::var("SOP_SQUARES_PART") {
        let (n, of) = part.split_once('/').expect("part/of");
        let (n, of): (usize, usize) = (n.parse().unwrap(), of.parse().unwrap());
        squares = squares.into_iter().skip(n - 1).step_by(of).collect();
    }
    let threads = std::env::var("SOP_SQUARES_THREADS").map_or(3, |n| n.parse().unwrap());
    let build = |id: TileId| -> std::result::Result<Vec<String>, String> {
        let mut input = bytes(&files, &index, id)
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        ready(input.fetch_ground_relief(&files, &index));
        let packet = input.build_r1(index.clone(), Some(sources.clone()), None, || false).map_err(|e| format!("{e:#}"))?;
        let mut left_out = Vec::new();
        match &packet.physics { Ok(Some(_)) => {} Ok(None) => left_out.push("physics".to_owned()), Err(e) => left_out.push(format!("physics {e}")) }
        if let Some(e) = packet.world.pavement.as_ref().and_then(|l| l.error.as_ref()) { left_out.push(format!("pavement {e:?}")); }
        if let Some(e) = packet.world.paved.as_ref().and_then(|l| l.error.as_ref()) { left_out.push(format!("paved {e:?}")); }
        if let Err(e) = packet.land_use.as_ref() { left_out.push(format!("land use {e:?}")); }
        if let Err(e) = packet.static_tram.as_ref() { left_out.push(format!("trams {e:?}")); }
        Ok(left_out)
    };
    let (next, failed) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| while let Some(&id) = squares.get(next.fetch_add(1, Relaxed)) {
                let text = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(id))) {
                    Ok(Ok(left_out)) if left_out.is_empty() => continue,
                    Ok(Ok(left_out)) => format!("without {}", left_out.join(", ")),
                    Ok(Err(e)) => { failed.fetch_add(1, Relaxed); format!("FAIL {e}") }
                    Err(_) => { failed.fetch_add(1, Relaxed); "FAIL panic".to_owned() }
                };
                println!("SQUARE {}_{} {}", id.0, id.1, text.replace('\n', " "));
            });
        }
    });
    println!("SQUARES {} built, {} failed", squares.len(), failed.load(Relaxed));
    assert_eq!(failed.into_inner(), 0, "squares that do not build");
}
