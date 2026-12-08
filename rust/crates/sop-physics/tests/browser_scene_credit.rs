#[allow(dead_code,reason="Exercise the actual bounded weather FX phase alongside accepted host time")]
#[path="../../sop-app/src/precipitation_cover.rs"]
mod weather_fx;
#[allow(dead_code,reason="Exercise the actual bounded Source view spring with production host clock domains")]
#[path="../../sop-render/src/source_viewpoint.rs"]
mod source_viewpoint;
#[allow(dead_code,reason="Actual host frame receipt/input continuation is exercised without GPU/DOM consumers")]
#[path="../../sop-web/src/host/frame.rs"]
mod browser_host_frame;
// Run the real browser loan/drop code with production Cache and R2 shape bounds.
// Physics already depends on World; this preserves that dependency direction.
#[path = "../../sop-web/src/rapier/credit.rs"]
mod browser_scene_credit;
#[path = "../../sop-web/src/traffic/graph.rs"]
mod browser_city_graph;
#[allow(dead_code,unused_imports,reason="Exercise the actual production metadata replay without browser-only consumers")]
#[path = "../../sop-web/src/traffic/roads.rs"]
mod browser_roads;

#[test]
#[ignore="requires actual Praha Source data; SOP_NATIVE_DATA"]
fn actual_r194_population_support_keeps_pending_contacts_and_restores_before_world_escape()->anyhow::Result<()> {
    use sop_world::{AssetSource,MapIndex,streaming::{Budget,Cache,TemporaryCpu,TileId,Ticket},tile_job::{TileBytes,physics_budget::WorkerBudget}};
    use std::{sync::{Arc,Mutex},path::PathBuf,future::Future,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("actual immediate files")}}
    let files=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").unwrap()));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let input=|id|->anyhow::Result<TileBytes>{let mut b=ready(TileBytes::fetch(&files,&index,id))?;ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));Ok(b)};
    let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024,..Default::default()})?;
    struct Donor {world:Arc<sop_world::bounded::World>,_loan:TemporaryCpu}
    let mut donors=Vec::new();
    for (id,expected) in [(TileId(50,60),3_463_381),(TileId(50,61),5_217_853),(TileId(50,59),3_641_697),(TileId(52,60),2_762_519),(TileId(51,62),6_927_076),(TileId(51,59),2_333_529)] {
        let mut loan=cache.reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes()).unwrap();
        let support=input(id)?.build_source_support_world(index.clone(),sources.clone(),||false)?;
        let bytes=support.world.retained_bytes()?+2*std::mem::size_of::<usize>();
        // Record real target-sized ownership beside the immutable Wasm invoice.
        eprintln!("actual donor{id:?}: Native={bytes}, capturedWasm={expected}");loan.shrink_to(bytes)?;
        donors.push(Donor{world:support.world,_loan:loan});
    }
    let mut resident=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
    let page=input(TileId(51,60))?.with_source_ground().build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false)?;
    resident.shrink_to(page.cpu_budget_bytes)?;
    let ir=page.physics.as_ref().unwrap().as_ref().unwrap();
    let bins=Arc::new(sop_physics::bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=sop_physics::Scene::new_boxed(1,index.clone(),bins,sop_physics::Limits{shape_bytes:sop_physics::R2_SHAPE_BYTES,..Default::default()}).unwrap();
    scene.configure_r2_budget().unwrap();
    let ticket=Ticket{tile:TileId(51,60),generation:1};scene.expect(1,ticket).unwrap();
    scene.install(1,ticket,sop_physics::Cooked::prepare(ir,Default::default(),||false).unwrap()).unwrap();
    let inputs=sop_physics::actors::Inputs::default();scene.prepare_r2_original(1,None,&inputs).unwrap();
    assert!(scene.prepare_r2_contact_budget(1).unwrap());
    scene.run_r2_without_original(1,None,&inputs,Default::default(),&mut Vec::new()).unwrap();
    let stamp=scene.r2_contacts_stamp().unwrap();assert_eq!(stamp,(1,1));assert!(scene.r2_pending_contacts());
    assert!(!scene.external_stop_epoch_ready(1).unwrap());
    assert!(browser_scene_credit::population_contact_current(&scene,1,stamp));
    for (epoch,s) in [(2,stamp),(1,(1,2)),(1,(1,0))] {assert!(!browser_scene_credit::population_contact_current(&scene,epoch,s));}
    let full=152_124_960;let charge=cache.reserve_temporary_cpu(full).unwrap();
    let credit=Arc::new(Mutex::new(browser_scene_credit::SceneCredit{charge,full}));
    let mut scene=browser_scene_credit::SceneAccess{inner:scene,credit:credit.clone()};
    let baseline=cache.reserve_temporary_cpu(622_271_393-cache.counts().cpu_bytes).unwrap();
    assert_eq!(cache.cpu_headroom(),183_034_975);
    let cold=WorkerBudget::SourceSupport.bytes();assert_eq!(cold,184_549_376);
    assert!(cache.reserve_temporary_cpu(cold).is_none());
    let base=cache.cpu_headroom();let gap=cold-base;assert_eq!(gap,1_514_401);
    assert!(gap<=sop_physics::R2_SHAPE_BYTES-63_636_768);
    let mut permit=cache.reserve_temporary_cpu(base).unwrap();
    assert!(!scene.lend_stopped_worker_credit(1,&mut permit,gap)?,"pending contacts cannot enter the ordinary stopped path");
    let foreign=Cache::<()>::new(Default::default())?;let mut foreign_loan=foreign.reserve_temporary_cpu(1).unwrap();
    assert!(credit.lock().unwrap().charge.move_bytes_to(&mut foreign_loan,gap).is_err());
    credit.lock().unwrap().charge.move_bytes_to(&mut permit,gap)?;
    let mut worker=browser_scene_credit::WorkerCredit::new(permit,Some(credit.clone()));
    assert!(scene.checked_mut().is_err());assert!(scene.r2_pending_contacts());assert_eq!(scene.r2_contacts_stamp().unwrap(),stamp);
    let cancelled=input(TileId(52,62))?.build_source_support_world(index.clone(),sources.clone(),||true);assert!(cancelled.is_err());
    drop(worker);assert!(scene.checked_mut().is_ok());assert!(scene.r2_pending_contacts());assert_eq!(scene.steps(),1);
    let mut permit=cache.reserve_temporary_cpu(base).unwrap();credit.lock().unwrap().charge.move_bytes_to(&mut permit,gap)?;
    worker=browser_scene_credit::WorkerCredit::new(permit,Some(credit.clone()));
    let support=input(TileId(52,62))?.build_source_support_world(index.clone(),sources.clone(),||false)?;
    let live=support.world.retained_bytes()?+2*std::mem::size_of::<usize>();
    // Full production SourceResult uses sizeof(SourceResult); a64KiB envelope
    // here is stricter and includes every actual escaping header before restore.
    assert!(live+64*1024<base);assert!(!worker.restore(base+1)?);assert!(scene.checked_mut().is_err());
    assert!(worker.restore(live+64*1024)?);assert_eq!(credit.lock().unwrap().charge.bytes(),full);
    assert!(scene.checked_mut().is_ok());assert!(scene.r2_pending_contacts());assert_eq!(scene.r2_contacts_stamp().unwrap(),stamp);
    let mut loan=worker.into_inner();loan.shrink_to(live)?;
    let escaped=Donor{world:support.world,_loan:loan};assert!(escaped.world.source_roof_readiness().is_ready());
    assert!(donors.iter().all(|d|Arc::strong_count(&d.world)==1));
    // R195 passed52_62 and later needed genuine51_58. Replay ALL newly retained
    // current bills, without dropping any of the real Worlds above or borrowing
    // shapes already in use. The Scene still owns its unacknowledged step.
    let later=cache.reserve_temporary_cpu(644_217_904-cache.counts().cpu_bytes).unwrap();
    assert_eq!(cache.cpu_headroom(),161_088_464);
    let later_base=cache.cpu_headroom();let later_gap=cold-later_base;
    assert_eq!(later_gap,23_460_912);assert!(later_gap<=sop_physics::R2_SHAPE_BYTES-73_905_560);
    let mut permit=cache.reserve_temporary_cpu(later_base).unwrap();credit.lock().unwrap().charge.move_bytes_to(&mut permit,later_gap)?;
    let mut worker=browser_scene_credit::WorkerCredit::new(permit,Some(credit.clone()));
    assert!(scene.checked_mut().is_err()&&scene.r2_pending_contacts());
    let next=input(TileId(51,58))?.build_source_support_world(index.clone(),sources.clone(),||false)?;
    let next_live=next.world.retained_bytes()?+2*std::mem::size_of::<usize>();
    assert!(worker.restore(next_live+64*1024)?);assert_eq!(credit.lock().unwrap().charge.bytes(),full);
    assert_eq!(scene.r2_contacts_stamp().unwrap(),stamp);assert!(scene.r2_pending_contacts());
    let mut loan=worker.into_inner();loan.shrink_to(next_live)?;
    let next=Donor{world:next.world,_loan:loan};assert!(next.world.source_roof_readiness().is_ready());
    scene.checked_mut()?.take_r2_prop_impacts(1).unwrap();scene.checked_mut()?.acknowledge_r2(1).unwrap();
    assert!(!scene.r2_pending_contacts());assert_eq!(scene.steps(),1);
    assert!(!browser_scene_credit::population_contact_current(&scene,1,stamp));
    // R206 Police sight waits BEFORE the next sole solve. The identical
    // immutable support worker can use the EXISTING ordinary stop authority.
    drop(later);
    let r206_other=cache.reserve_temporary_cpu(632_804_589-cache.counts().cpu_bytes).unwrap();
    let r206_base=cache.cpu_headroom();assert_eq!(r206_base,172_501_779);
    let r206_gap=cold-r206_base;assert_eq!(r206_gap,12_047_597);
    assert!(r206_gap<=57_166_440&&r206_gap<=sop_physics::R2_SHAPE_BYTES-scene.status().shape_reservation_bytes);
    assert!(scene.external_stop_epoch_ready(1).unwrap());
    let mut permit=cache.reserve_temporary_cpu(r206_base).unwrap();
    assert!(scene.lend_stopped_worker_credit(2,&mut permit,r206_gap).is_err());
    assert!(!scene.lend_stopped_worker_credit(1,&mut permit,0)?);
    assert!(!scene.lend_stopped_worker_credit(1,&mut permit,sop_physics::R2_SHAPE_BYTES)?);
    assert!(scene.lend_stopped_worker_credit(1,&mut foreign_loan,r206_gap).is_err());
    assert_eq!(credit.lock().unwrap().charge.bytes(),full);
    assert!(scene.lend_stopped_worker_credit(1,&mut permit,r206_gap)?);
    let worker=browser_scene_credit::WorkerCredit::new(permit,Some(credit.clone()));
    assert!(scene.checked_mut().is_err());assert_eq!(scene.steps(),1);assert!(!scene.r2_pending_contacts());
    // Dropping a cancelled job restores the real Scene before refund.
    drop(worker);assert!(scene.checked_mut().is_ok());assert_eq!(credit.lock().unwrap().charge.bytes(),full);
    let mut permit=cache.reserve_temporary_cpu(r206_base).unwrap();
    assert!(scene.lend_stopped_worker_credit(1,&mut permit,r206_gap)?);
    let mut worker=browser_scene_credit::WorkerCredit::new(permit,Some(credit.clone()));
    let sight=input(TileId(51,61))?.build_source_support_world(index.clone(),sources.clone(),||false)?;
    let sight_live=sight.world.retained_bytes()?+2*std::mem::size_of::<usize>();
    assert!(!worker.restore(r206_base+1)?);assert!(scene.checked_mut().is_err());
    assert!(worker.restore(sight_live+64*1024)?);assert_eq!(credit.lock().unwrap().charge.bytes(),full);
    assert!(scene.checked_mut().is_ok());assert_eq!(scene.steps(),1);assert!(!scene.r2_pending_contacts());
    assert_eq!(scene.r2_contacts_stamp().unwrap(),stamp);
    let mut loan=worker.into_inner();loan.shrink_to(sight_live)?;
    let sight=Donor{world:sight.world,_loan:loan};assert!(sight.world.source_roof_readiness().is_ready());
    eprintln!("actual R206 stopped Police sight: head={r206_base},gap={r206_gap},support51_61={sight_live},headerEnvelope=65536,fullScene={full}; pending/foreign/refusal/cancel/restore, no tick/ACK/mutation");
    eprintln!("actual R194 six donors={},base={base},gap={gap},support52_62={live},headerEnvelope=65536,fullScene={full},pending contacts preserved through cancel/restore and ACK exactly once",donors.iter().map(|d|d._loan.bytes()).sum::<usize>());
    eprintln!("actual R195 current644217904/head{later_base}/unused57166440: gap{later_gap},full176MiB51_58support={next_live},fullScene restored before World escape; physical stamp unchanged");
    drop((sight,r206_other,next,escaped,donors,scene,credit,baseline,page,resident));assert_eq!(cache.counts().cpu_bytes,0);Ok(())
}

#[test]
#[ignore="requires actual Source Ujezd data; SOP_NATIVE_PUBLIC"]
fn actual_r183_reload_joint_cache_cooks_2_3_before_scene_publication(){
    use sop_world::{AssetSource,MapIndex,streaming::{Budget,Cache,Coverage,TileId},tile_job::{TileBytes,physics_budget::WorkerBudget}};
    use std::{sync::{Arc,Mutex},path::PathBuf,future::Future,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files{
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("immediate real Source files")}}
    let files=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").unwrap()).join("data/ujezd_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let coverage=Coverage::new(&index);let at=[-93.4241221908405,311.23596751360753];
    let mut tiles=Vec::new();for p in [at,[at[0]+4.940668002508647,at[1]-0.5098875363148313]]{for dx in [-8.,0.,8.]{for dy in [-8.,0.,8.]{if let Some(tile)=coverage.at([p[0]+dx,p[1]+dy])&&!tiles.contains(&tile){tiles.push(tile);}}}}
    assert_eq!(tiles,[TileId(2,3)]);
    let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
    let mut resident=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
    let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut input=ready(TileBytes::fetch(&files,&index,tiles[0])).unwrap();
    ready(input.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
    input=input.with_ground_relief_request(sop_world::ground_relief::Request::Requested);ready(input.fetch_ground_relief(&files,&index));
    let tile=input.with_source_ground().build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources),&[],None,true,||false).unwrap();
    resident.shrink_to(tile.cpu_budget_bytes).unwrap();
    let ir=tile.physics.as_ref().unwrap().as_ref().unwrap();ir.check_world(&index,&tile.world,tiles[0],tile.source_digest).unwrap();
    // Recorded R183 current owners include the resident Source page above.
    // Replayed ledger values do not claim new actors or allocations.
    let old=cache.reserve_temporary_cpu(573_776_276+tile.cpu_budget_bytes.saturating_sub(16_352_439)-resident.bytes()).unwrap();
    let(graph,graph_credit)=browser_city_graph::reserve(&cache).unwrap();
    // Above the observed complete current city+view+body+input/table headers.
    let candidate_other=cache.reserve_temporary_cpu(12*1024*1024).unwrap();
    // Genuine176MiB support work precedes the second Scene, and releases only
    // after its synchronous phase. This headroom requires no future refund.
    let ground=cache.reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes()).unwrap();drop(ground);
    let charge=cache.reserve_temporary_cpu(152_124_960).unwrap();
    let scene_credit=Arc::new(Mutex::new(browser_scene_credit::SceneCredit{full:charge.bytes(),charge}));
    let bins=Arc::new(sop_physics::bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
    let mut scene=sop_physics::Scene::new_boxed(2,index.clone(),bins,sop_physics::Limits{shape_bytes:sop_physics::R2_SHAPE_BYTES,..Default::default()}).unwrap();scene.configure_r2_budget().unwrap();
    assert!(scene.external_stop_epoch_ready(2).unwrap());
    let conversion=sop_physics::Cooked::conversion_bytes(ir).unwrap();let limits=sop_physics::CookLimits::default();
    let bytes=conversion+limits.reservation_bytes;let base=bytes.min(cache.cpu_headroom());
    let mut permit=cache.reserve_temporary_cpu(base).unwrap();let borrowed=bytes-base;
    assert!(borrowed>0&&borrowed<=sop_physics::R2_SHAPE_BYTES-scene.status().shape_reservation_bytes);
    scene_credit.lock().unwrap().charge.move_bytes_to(&mut permit,borrowed).unwrap();
    let mut worker=browser_scene_credit::WorkerCredit::new(permit,Some(scene_credit.clone()));
    let cooked=sop_physics::Cooked::prepare_with_conversion(ir,limits,conversion,||false).unwrap();
    let live=tile.cpu_budget_bytes+cooked.owned_bytes_without_world().unwrap();
    assert!(worker.restore(live).unwrap(),"complete candidate funding restored before expect/install");
    let cold=worker.into_inner();assert!(scene_credit.lock().unwrap().charge.bytes()==152_124_960);
    let ticket=sop_world::streaming::Ticket{tile:tiles[0],generation:17};
    scene.expect(2,ticket).unwrap();scene.install(2,ticket,cooked).unwrap();drop(cold);
    assert_eq!(scene.status().steps,0);assert_eq!(scene.tickets().collect::<Vec<_>>(),[ticket]);
    eprintln!("actual R183 support={tiles:?} page={} conversion={conversion} base={base} borrowed={borrowed} live={live} final_head={} (12MiB candidate nonGraph envelope)",tile.cpu_budget_bytes,cache.cpu_headroom());
    drop((scene,scene_credit,candidate_other,graph,graph_credit,old,tile,resident));assert_eq!(cache.counts().cpu_bytes,0);
}

#[test]
#[ignore="requires actual Praha Source data; SOP_NATIVE_DATA"]
fn actual_r182_birth_52_61_remaining_recipe_keeps_whole_source_and_cook(){
    actual_remaining_source_and_cook(sop_world::streaming::TileId(52,61),238_694_460,sop_physics::R2_SHAPE_BYTES-17_248_016,false);
}
#[test]
#[ignore="requires actual Praha Source data; SOP_NATIVE_DATA"]
fn actual_r188_support_50_60_remaining_recipe_restores_before_scene_install(){
    actual_remaining_source_and_cook(sop_world::streaming::TileId(50,60),172_152_681,58_856_464,true);
}
fn actual_remaining_source_and_cook(id:sop_world::streaming::TileId,head:usize,unused:usize,scene_case:bool){
    use sop_world::{AssetSource,MapIndex,streaming::{Budget,Cache},tile_job::{TileBytes,PreparedTile,physics_budget::WorkerBudget}};
    use std::{sync::Arc,path::PathBuf,future::Future,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files{
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("actual immediate files")}}
    // Same compact ordered fingerprints as the existing required-page case;
    // raw geometry never escapes into the later captured-ledger phase.
    let witness=|p:&PreparedTile|{
        let ir=p.physics.as_ref().unwrap().as_ref().unwrap();
        let layers=ir.layers().iter().map(|l|{
            let mut raw=Vec::new();for p in l.positions(){for n in p{raw.extend(n.to_bits().to_le_bytes());}}for t in l.triangles(){for n in t{raw.extend(n.to_le_bytes());}}
            serde_json::json!({"kind":format!("{:?}",l.kind()),"provenance":format!("{:?}",l.provenance()),"level":l.level(),"role":format!("{:?}",l.role()),"origin":l.origin().map(f64::to_bits),"bounds":l.bounds().map(|b|b.map(f64::to_bits)),"geometry":sop_world::asset_hash::sha256(&raw),"degenerate":l.degenerate_triangles()})
        }).collect::<Vec<_>>();
        let chunks=p.chunks.iter().map(|c|{
            let mut raw=Vec::new();for v in &c.vertices{for n in v.position.into_iter().chain(v.normal).chain(v.color).chain(v.uv){raw.extend(n.to_bits().to_le_bytes());}}for n in &c.indices{raw.extend(n.to_le_bytes());}
            serde_json::json!({"geometry":sop_world::asset_hash::sha256(&raw),"bounds":c.bounds.map(|b|b.map(f32::to_bits)),"double":c.double_sided,"visibility":format!("{:?}",c.visibility),"material":format!("{:?}",c.material),"role":format!("{:?}",c.role)})
        }).collect::<Vec<_>>();
        serde_json::json!({"digest":p.source_digest,"layers":layers,"chunks":chunks,"coverage":sop_world::physics_source::Kind::ALL.map(|k|format!("{:?}",ir.coverage(k)))})
    };
    let files=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").expect("actual Praha Source root")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    assert_eq!(index.area,"praha");
    let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let build=|recipe,cancel_after:usize|{
        let mut bytes=ready(TileBytes::fetch(&files,&index,id)).unwrap();
        ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
        bytes=bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        ready(bytes.fetch_ground_relief(&files,&index));
        let calls=std::cell::Cell::new(0usize);
        bytes.with_source_ground().with_worker_budget(recipe).build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||{calls.set(calls.get()+1);calls.get()>cancel_after})
    };
    let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
    let reference_loan=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
    let reference=build(WorkerBudget::Generated,usize::MAX).unwrap();let expected=witness(&reference);
    drop((reference,reference_loan));assert_eq!(cache.counts().cpu_bytes,0);
    let(recipe,borrowed)=browser_scene_credit::generated_shape_recipe(head,unused).unwrap();
    let floor=sop_world::tile_job::physics_budget::GENERATED_MIN_BYTES;
    assert_eq!(floor,208*1024*1024);assert!(WorkerBudget::generated_within(floor-1).is_err());
    assert_eq!(WorkerBudget::generated_within(floor).unwrap().bytes(),floor);
    assert!(WorkerBudget::generated_within(WorkerBudget::Generated.bytes()+1).is_err());
    assert_eq!(WorkerBudget::Maximum.bytes(),384*1024*1024);assert_eq!(WorkerBudget::Generated.bytes(),368*1024*1024);
    assert_eq!(WorkerBudget::SourceGround.bytes(),304*1024*1024);assert_eq!(WorkerBudget::SourceSupport.bytes(),176*1024*1024);
    let scene_bytes=152_124_960;
    let other=cache.reserve_temporary_cpu(768*1024*1024-head-scene_bytes).unwrap();
    let charge=cache.reserve_temporary_cpu(scene_bytes).unwrap();
    let scene_credit=Arc::new(std::sync::Mutex::new(browser_scene_credit::SceneCredit{full:scene_bytes,charge}));
    let mut scene=scene_case.then(||{
        let bins=Arc::new(sop_physics::bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
        let mut scene=sop_physics::Scene::new_boxed(1,index.clone(),bins,sop_physics::Limits{shape_bytes:sop_physics::R2_SHAPE_BYTES,..Default::default()}).unwrap();scene.configure_r2_budget().unwrap();
        assert!(scene.external_stop_epoch_ready(1).unwrap());assert!(scene.external_stop_epoch_ready(2).is_err());scene
    });
    assert_eq!(cache.cpu_headroom(),head);
    assert!(cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).is_none());
    let loan=cache.reserve_temporary_cpu(head).unwrap();
    let mut loan=loan;
    scene_credit.lock().unwrap().charge.move_bytes_to(&mut loan,borrowed).unwrap();
    let mut loan=browser_scene_credit::WorkerCredit::new(loan,Some(scene_credit.clone()));
    assert!(!loan.restore(head+1).unwrap());
    assert!(build(recipe,100).is_err(),"actual producer cancellation drops all partial output before the worker loan");
    // Cancellation owns no escaping output; the same production Drop restores
    // the full Scene charge before releasing the remaining worker reservation.
    drop(loan);assert!(scene_credit.lock().unwrap().funded());
    let mut permit=cache.reserve_temporary_cpu(head).unwrap();
    scene_credit.lock().unwrap().charge.move_bytes_to(&mut permit,borrowed).unwrap();
    let mut loan=browser_scene_credit::WorkerCredit::new(permit,Some(scene_credit.clone()));
    let tile=build(recipe,usize::MAX).unwrap();let ir=tile.physics.as_ref().unwrap().as_ref().unwrap();
    ir.check_world(&index,&tile.world,id,tile.source_digest).unwrap();
    assert_eq!(witness(&tile),expected);
    assert!(tile.shell.as_ref().is_ok_and(|s|s.is_some())&&tile.ground_relief.as_ref().is_ok_and(|g|g.is_some())&&tile.world.source_roof_readiness().is_ready());
    let conversion=sop_physics::Cooked::conversion_bytes(ir).unwrap();let limits=sop_physics::CookLimits::default();
    let peak=tile.cpu_budget_bytes+conversion+limits.reservation_bytes;
    assert!(peak<=loan.bytes());
    let cooked=sop_physics::Cooked::prepare_with_conversion(ir,limits,conversion,||false).unwrap();
    let live=tile.cpu_budget_bytes+cooked.owned_bytes_without_world().unwrap();
    assert!(live<=loan.bytes()-borrowed,"complete Scene credit must restore before publication");
    assert!(loan.restore(live).unwrap());assert!(scene_credit.lock().unwrap().funded());
    let loan=loan.into_inner();
    if let Some(mut scene)=scene.take() {
        let ticket=sop_world::streaming::Ticket{tile:id,generation:11};
        scene.expect(1,ticket).unwrap();scene.install(1,ticket,cooked).unwrap();
        assert_eq!(scene.tickets().collect::<Vec<_>>(),[ticket]);assert_eq!(scene.status().steps,0);
        assert!(scene.status().shape_reservation_bytes<=sop_physics::R2_SHAPE_BYTES);
        drop(scene);
    }else{drop(cooked);}
    eprintln!("actual{id:?} floor={} recipe={} head={head} borrowed={borrowed} packet={} cook_peak={peak} retained_live={live}; complete ordered Source/render parity; restore precedes install",sop_world::tile_job::physics_budget::GENERATED_MIN_BYTES,recipe.bytes(),tile.cpu_budget_bytes);
    drop((tile,loan,scene_credit,other));assert_eq!(cache.counts().cpu_bytes,0);
}

#[test]
fn actual_source_clock_domains_view_origin_nominal_time_scaled_world_and_holds()->anyhow::Result<()>{
    use browser_host_frame::{State,DT};use source_viewpoint::{Actor,ViewOrigin};
    let mut origin=ViewOrigin::default();let actor=Actor{point:[-4364.5907,2114.221],velocity:[0.;2],height:100.,lead:0.3};
    let initial=origin.update(2,actor,1.,None,true,55.,1.5,0.)?;
    for count in [6,8,80]{
        let mut frame=State::default();let mut world=0;let mut accumulator=DT*0.37;
        for _ in 0..count{
            frame.prepare(Default::default(),Default::default(),DT,world)?;accumulator+=DT*12.;frame.plan(12.,accumulator)?;
            for _ in 0..6{world+=1;accumulator=(accumulator-DT).max(0.);}
            frame.end_call(world,accumulator);let serial=frame.receipt().serial;
            for _ in 0..3{frame.begin_call(world,accumulator);assert_eq!(frame.receipt().serial,serial);assert!(!frame.receipt().complete);}
            while accumulator+1e-12>=DT{world+=1;accumulator=(accumulator-DT).max(0.);}
            frame.finish(world,accumulator)?;frame.defer_presentation(frame.receipt().world_accepted as f64*DT,frame.receipt().real_dt);
        }
        let elapsed=frame.take_presentation(Default::default());assert_eq!(world,count*12);assert!((elapsed.world-count as f64*12.*DT).abs()<1e-10);
        let mut wrong=origin;assert!(wrong.update(2,actor,1.,None,true,55.,1.5,elapsed.world).is_err(),"actual old world-dt consumer rejects whole batch");
        let mut accepted=0.;for dt in elapsed.view.steps(){assert!((0. ..=8.*DT).contains(&dt));accepted+=dt;let view=origin.update(2,actor,1.,None,true,55.,1.5,dt)?;assert_eq!(view.point,initial.point);assert!(view.radius.is_finite());}
        assert!((accepted-count as f64*DT).abs()<1e-12,"no real-frame time clamp/drop");
        frame.defer_presentation(DT*12.,DT);frame.reset();assert_eq!(frame.take_presentation(Default::default()).view.steps().sum::<f64>(),0.);
    }Ok(())
}

#[test]
fn actual_source_clock_domains_weather_fx_partial_frame_existing_boundaries()->anyhow::Result<()>{
    use browser_host_frame::{BodyOwner,State,DT,nominal_deltas};
    use sop_core::{clock::{Clock,PragueTime},season::Season,weather::{Weather,Kind}};
    let season=Season::at(180.).unwrap();let owner=BodyOwner{epoch:2,id:Some(45),role:1,original:true};
    for count in [6,8]{
        let mut frame=State::default();let mut clock=Clock::new(Default::default(),PragueTime{day:0,seconds:43200.});
        let initial=clock.t;let mut weather=Weather::new(Some(Kind::Storm),clock.t,season,17).unwrap();let mut fx=weather_fx::State::default();let mut draws=0;let mut world=0;let mut accumulator=0.;
        for _ in 0..count{
            frame.prepare(Default::default(),Default::default(),DT,world)?;accumulator+=DT*12.;frame.plan(12.,accumulator)?;
            for i in 0..12{clock.advance(DT);world+=1;accumulator=(accumulator-DT).max(0.);frame.accept_world(owner,DT);
                if i==5{frame.end_call(world,accumulator);let held=serde_json::to_value(weather.conditions())?;for _ in 0..4{frame.begin_call(world,accumulator);assert_eq!(serde_json::to_value(weather.conditions())?,held);}}
            }
            frame.end_call(world,accumulator);let completed=frame.receipt();
            weather.update(completed.world_accepted as f64*DT,clock.t,completed.real_dt,0.,season,||{draws+=1;if draws==1{0.}else{0.99}}).unwrap();
            for dt in nominal_deltas(completed.real_dt){fx.advance(dt)?;}
            frame.finish(world,accumulator)?;frame.defer_view(completed.real_dt);
        }
        assert_eq!(world,count*12);assert_eq!(draws,count);assert_eq!(weather.conditions().strikes,1);assert!((clock.t-initial-count as f64*12.*DT).abs()<1e-8);
        assert!((weather.flash_age().unwrap()-(count-1)as f64*DT).abs()<1e-12);assert!(weather.conditions().flash>0.);assert!((fx.time-count as f64*DT).abs()<1e-12);
        let shown=frame.take_presentation(owner);assert!((shown.world-world as f64*DT).abs()<1e-12);assert_eq!(shown.controlled,shown.world);
    }
    for boundary in ["pause","recovery","role_cancel","replacement"]{
        let mut frame=State::default();let mut world=0;let mut clock=Clock::new(Default::default(),PragueTime{day:0,seconds:43200.});let mut weather=Weather::new(Some(Kind::Storm),clock.t,season,17).unwrap();let mut fx=weather_fx::State::default();
        frame.prepare(Default::default(),Default::default(),DT,world)?;frame.plan(12.,DT*12.)?;
        for _ in 0..6{world+=1;clock.advance(DT);frame.accept_world(owner,DT);}
        let owed=frame.interrupted(world);assert_eq!(owed.world,6.*DT);assert_eq!(owed.view.seconds,DT/2.);
        let mut draws=0;weather.update(owed.world,clock.t,owed.view.seconds,0.,season,||{draws+=1;0.}).unwrap();for dt in nominal_deltas(owed.view.seconds){fx.advance(dt)?;}
        frame.end_call(world,6.*DT);frame.defer_view(owed.view.seconds);frame.discard();assert_eq!(frame.receipt().world_discarded,6);assert_eq!(frame.receipt().world_accepted,6);assert_eq!(frame.interrupted(world).world,0.);assert_eq!(world,6);assert_eq!(draws,1);assert_eq!(weather.conditions().strikes,1);assert_eq!(fx.time,DT/2.);
        // Same-player recovery/pause retains accepted animation; an actual
        // changed body retires controlled time, never lends it to the new role.
        let changed=BodyOwner{id:Some(46),..owner};
        if boundary=="replacement"{frame.reset();}
        let shown=frame.take_presentation(if boundary=="role_cancel"{changed}else{owner});
        assert!((shown.world-if boundary=="replacement"{0.}else{6.*DT}).abs()<1e-12);
        assert!((shown.controlled-if boundary=="replacement"||boundary=="role_cancel"{0.}else{6.*DT}).abs()<1e-12);
        let held=serde_json::to_value(weather.conditions())?;frame.idle("paused",0.,world,0.)?;assert_eq!(serde_json::to_value(weather.conditions())?,held);assert_eq!(world,6);
    }Ok(())
}
