#![allow(dead_code)]
#[path = "../src/native_foot_shade.rs"]
mod native_foot_shade;
use anyhow::{Context, Result};
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Demand, TileId},
    tile_job::TileBytes,
};
use std::{path::PathBuf, sync::Arc};
struct Files(PathBuf);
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
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("file fixture unexpectedly pending"),
    }
}
#[test]
fn actual_native_cold_shadow_uses_the_same_paid_precast_ground() -> Result<()> {
    use sop_world::{building_close as close, building_shell, facade_shade as shade,
        tile_job::PreparedTile, tile_sources::TileSources, streaming::Ticket};
    let data=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index=Arc::new(MapIndex::decode(&std::fs::read(data.0.join("index.json"))?)?);
    let sources=Arc::new(immediate(TileSources::fetch(&data))?);
    let packet=|id| -> Result<PreparedTile> {
        let mut bytes=immediate(TileBytes::fetch(&data,&index,id))?.with_source_ground()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49);
        immediate(bytes.fetch_shell(&data,&index,building_shell::Request::Requested));
        bytes.build_r1(index.clone(),Some(sources.clone()),None,||false)
    };
    let id=TileId(52,58);let ticket=Ticket{tile:id,generation:1};let mut p=packet(id)?;
    let source=p.shell.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual Source shell")?
        .close.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.clone();
    // All nine real completed clusters in the cold-failure receipt. The failed
    // worker's earlier six-key selection was not captured; do not invent it.
    let mut clusters=Vec::new();
    for wall in [1035,619,2495,1031,2414,3428,3407,1659,626] {
        let key=close::Key{ticket,wall,generation:1,digest:source.digest};
        clusters.push(Arc::new(immediate(close::prepare_complete(source.clone(),key,&p.world,&data,&||false))?));
    }
    p.close=Arc::new(clusters);
    let limits=shade::Limits::default();let needed=shade::needed_payload(&p,limits)?;
    let mut packets=Vec::new();for &tile in needed.iter().filter(|&&tile|tile!=id){packets.push((tile,packet(tile)?));}
    let mut old=Vec::new();let mut proven=Vec::new();
    for &tile in &needed {
        let page=if tile==id{&p}else{&packets.iter().find(|(t,_)|*t==tile).unwrap().1};
        let t=Ticket{tile,generation:1};
        let rounded=shade::Ground::from_tile(t,page)?;
        let actual=native_foot_shade::ground_for_shade(t,page)?;
        assert!(actual.matches(page));
        let extra=if page.world.render_ground_layers().is_some(){0}else{
            let ir=shade::Ground::fallback_source(page).context("actual default Source render/IR witness")?;
            ir.retained_bytes()+2*std::mem::size_of::<usize>()
        };
        assert_eq!(rounded.pin_bytes()+extra,actual.pin_bytes(),"pre-cast World or exact additional Source IR pin");
        assert_eq!(native_foot_shade::ground_pin_bytes(page),Some(actual.pin_bytes()),"complete payment before capture");
        old.push(rounded);proven.push(actual);
    }
    let input=shade::Source::from_tile(ticket,&p,limits,&||false)?;
    let baseline=shade::prepare(&input,&old,limits,&||false);
    let result=shade::prepare(&input,&proven,limits,&||false)?;
    let boundary=std::cell::Cell::new(0);
    let sliced=shade::prepare_shade_sliced(&input,&proven,&||false,&|n|{
        assert_eq!(n,boundary.get()+shade::SLICE_WORK);
        boundary.set(n);
    })?;
    assert_eq!(boundary.get()/shade::SLICE_WORK,sliced.work/shade::SLICE_WORK);
    assert_eq!(sliced.indices(),result.indices());
    assert_eq!(sliced.vertices().len(),result.vertices().len());
    for (a,b) in sliced.vertices().iter().zip(result.vertices()) {
        assert_eq!(a.position.map(f32::to_bits),b.position.map(f32::to_bits));
        assert_eq!(a.alpha.to_bits(),b.alpha.to_bits());
    }
    assert_eq!(result.retained_bytes(), std::mem::size_of_val(&result)
        + std::mem::size_of_val(result.vertices()) + std::mem::size_of_val(result.indices()));
    eprintln!("retained contact bytes={}", result.retained_bytes());
    assert!(result.source_triangles>0);assert!(result.covered_area>0.);
    assert!((result.source_area-result.covered_area-result.quantized_area-result.collapsed_area).abs()<1e-8);
    assert!(result.quantized_area<=result.source_area*1e-5);
    assert!(matches!(shade::prepare(&input,&proven,limits,&||true),Err(shade::Error::Cancelled)));
    native_foot_shade::check_actual_ir_stamp(ticket,&mut p);
    let mut keys = p.close.iter().map(|c| c.primary.key.clone()).collect::<Vec<_>>();
    let mut outside = keys[0].clone();
    outside.ticket.tile = TileId(51,58);
    let mut cache = Cache::new(Budget {
        tiles:49, jobs:2, cpu_bytes:768*1024*1024, gpu_bytes:512*1024*1024,
    })?;
    let count = p.close.len();
    let mut pages = vec![(id,p)];
    pages.extend(packets);
    cache.reconcile(pages.iter().map(|(tile,_)| Demand {
        tile:*tile, cpu_required:true, gpu_requested:true, priority:0, required:true,
    }))?;
    while let Some(request) = cache.requests().first().copied() {
        let i = pages.iter().position(|(t,_)| *t==request.tile).context("actual shade page")?;
        let (_,page) = pages.swap_remove(i);
        if request.tile==id { assert_eq!(request,ticket); }
        let bytes = page.cpu_budget_bytes;
        assert!(cache.finish(request,Ok((page,bytes))));
    }
    assert!(pages.is_empty());
    let base = cache.counts().cpu_bytes;
    let mut state = native_foot_shade::State::new()?;
    state.reconcile(&mut cache,None)?;
    state.apply_selection(&keys,&mut cache,None)?;
    assert!(state.work_for(&cache,1,Some(ticket))?.is_none());
    let stale = Ticket { generation:ticket.generation+1, ..ticket };
    assert!(state.work_for(&cache,0,Some(stale))?.is_none());
    assert_eq!(cache.counts().cpu_bytes,base);
    let first = state.work_for(&cache,0,Some(ticket))?.context("actual cold shade")?;
    keys.push(outside);
    state.apply_selection(&keys,&mut cache,None)?;
    let first=first.run();
    let other=cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
    assert_eq!(cache.cpu_headroom(),0);
    assert!(state.complete(first,&mut cache)?);
    drop(other);
    let paid = cache.counts().cpu_bytes;
    assert!(paid>base);
    keys.pop();
    state.apply_selection(&keys,&mut cache,None)?;
    assert_eq!(cache.counts().cpu_bytes,paid);
    assert_eq!(state.status()["source_faces"],result.source_triangles);
    assert!(state.next_work(&cache,0)?.is_none());
    let wall = keys.pop().unwrap();
    state.apply_selection(&keys,&mut cache,None)?;
    assert_eq!(cache.counts().cpu_bytes,base);
    let obsolete = state.next_work(&cache,0)?.context("changed walls")?;
    keys.push(wall);
    state.apply_selection(&keys,&mut cache,None)?;
    assert!(!state.complete(obsolete.run(),&mut cache)?);
    let cancelled = state.next_work(&cache,0)?.context("readmitted walls")?;
    state.cancel_all();
    assert!(!state.complete(cancelled.run(),&mut cache)?);
    assert_eq!(cache.counts().cpu_bytes,base);
    let current = state.next_work(&cache,0)?.context("retry after ground cancellation")?;
    assert!(state.complete(current.run(),&mut cache)?);
    assert_eq!(cache.counts().cpu_bytes,paid);
    assert_eq!(state.status()["source_faces"],result.source_triangles);
    eprintln!("actual cold shadow: clusters={} faces={} old={:?} covered={} quantized={} source_seams={}",count,result.source_triangles,baseline.as_ref().map(|p|p.quantized_area),result.covered_area,result.quantized_area,result.source_seam_cells);
    Ok(())
}
#[test]
#[ignore = "actual retained Source/ground/worker lifetime; requires SOP_FACADE_CACHE"]
fn actual_worker_publication_reset_and_pre_replace_release() -> Result<()> {
    let data =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let f = Files(
        std::env::var_os("SOP_FACADE_CACHE")
            .context("actual existing route cache")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        data.0.join("index.json"),
    )?)?);
    let mut bytes = immediate(TileBytes::fetch(&data, &index, TileId(2, 1)))?;
    immediate(bytes.fetch_facades(&f, &data));
    let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
        index,
        None,
        &[],
        None,
        true,
        || false,
    )?;
    let base = p.cpu_budget_bytes;
    let world = Arc::downgrade(&p.world);
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })?;
    cache.reconcile([Demand { cpu_required: false, gpu_requested: true,
        tile: TileId(2, 1),
        priority: 0,
        required: true,
    }])?;
    let ticket = cache.requests()[0];
    assert!(cache.finish(ticket, Ok((p, base))));
    let mut state = native_foot_shade::State::new()?;
    state.reconcile(&mut cache, None)?;
    let work = state
        .next_work(&cache, 0)?
        .context("actual admitted shade worker")?;
    let key = work.key();
    assert_eq!(state.pending_jobs(), 1);
    assert!(cache.counts().cpu_bytes > base);
    assert!(state.next_work(&cache, 0)?.is_none());
    let finished = work.run();
    assert!(state.complete(finished, &mut cache)?);
    assert_eq!(state.pending_jobs(), 0);
    assert_eq!(state.status()["ready_tiles"], 1);
    let retained = cache.counts().cpu_bytes;
    assert!(retained > base && retained < base + 8 * 1024 * 1024);
    assert_eq!(
        state.worker_failed(&key, "late previous job".into()),
        Err(native_foot_shade::Error::Stale)
    );
    assert_eq!(state.status()["ready_tiles"], 1);
    cache.reset_render();
    state.reset_render();
    assert_eq!(cache.counts().cpu_bytes, retained);
    assert_eq!(state.status()["ready_tiles"], 1);
    let old = native_foot_shade::OwnerStamp::new(
        ticket,
        cache
            .resident(ticket.tile)
            .unwrap()
            .payload
            .as_ref()
            .unwrap(),
    );
    state.before_replace(&old, &mut cache, None)?;
    assert_eq!(cache.counts().cpu_bytes, base);
    assert_eq!(state.status()["ready_tiles"], 0);
    cache.reconcile([])?;
    state.reconcile(&mut cache, None)?;
    assert_eq!(cache.counts().cpu_bytes, 0);
    assert!(world.upgrade().is_none());
    Ok(())
}
