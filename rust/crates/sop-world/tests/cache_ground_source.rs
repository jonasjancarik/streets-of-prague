//! One coupled actual-data check for the browser Source streaming profile.
use anyhow::{Context as ErrorContext, Result, ensure};
use sop_core::{
    driving::Controls,
    play::{Game, Ground},
};
use sop_world::{
    AssetSource, MapIndex,
    cache_ground::CacheGround,
    streaming::{Budget, Cache, Coverage, Demand, TemporaryCpu, TileId},
    tile_sources::TileSources,
    tile_job::{PreparedTile, TileBytes, physics_budget::WorkerBudget},
};
use std::{
    future::Future,
    path::PathBuf,
    sync::{Arc,Weak},
    task::{Context, Poll, Waker},
};
// Execute the actual host-neutral production owners, not a second donor model.
#[path="../../sop-web/src/source/support.rs"]
mod support;
#[path="../../sop-web/src/source/grounds.rs"]
mod grounds;
#[path="../../sop-render/src/pages/prefix.rs"]
mod page_prefix;
#[path="../../sop-web/src/source/render_demand.rs"]
mod render_demand;
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate actual disk fixture"),
    }
}
#[test]
#[ignore = "requires SOP_SOURCE_DATA and SOP_NATIVE_PUBLIC from the December Prague release"]
fn private_placement_preserves_every_half_metre_cell_after_cancellation() -> Result<()> {
    let files = Files(PathBuf::from(std::env::var("SOP_SOURCE_DATA")?));
    let assets = Files(PathBuf::from(std::env::var("SOP_NATIVE_PUBLIC")?));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    let mut skipped = 0;
    for (i,j) in [(63,65),(64,65),(64,66),(65,65),(65,66),(52,61),(69,52)] {
        let id = TileId(i,j);
        let prepare = || -> Result<TileBytes> {
            let mut input = ready(TileBytes::fetch(&files, &index, id))?
                .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested);
            ready(input.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
            ready(input.fetch_traffic_signs(&files, &index, &sources, Default::default(), &|| false))?;
            ready(input.fetch_landmarks_with_neighbors(&assets, &files, &index, &sources, &[], &[]))?;
            Ok(input)
        };
        let polls = std::cell::Cell::new(0);
        let cancelled = prepare()?.build_placement_with_navigation(index.clone(), sources.clone(), None, || {
            polls.set(polls.get() + 1);
            polls.get() >= 4
        });
        assert!(polls.get() >= 4 && cancelled.is_err());
        let ordinary = prepare()?.build_source_support_world(index.clone(), sources.clone(), || false)?;
        let (private, navigation) = prepare()?.build_placement_with_navigation(
            index.clone(), sources.clone(), None, || false,
        )?;
        assert!(navigation.is_ok(), "missing navigation for {id:?}");
        assert_eq!(ordinary.source_digest, private.source_digest);
        let (a,b) = (&ordinary.world, &private.world);
        assert!(b.mesh.vertices.is_empty());
        assert_eq!(b.step_triangles, 0);
        skipped += a.step_triangles;
        assert_eq!(a.source_roof_readiness(), b.source_roof_readiness());
        assert_eq!(a.landmark_base_grid_digest(), b.landmark_base_grid_digest());
        let [left,bottom,right,top] = index.tile_bounds(id).context("tile bounds")?;
        for row in 0..((top-bottom)*2.).ceil() as usize {
            for col in 0..((right-left)*2.).ceil() as usize {
                let x = left + 0.5 * col as f64 + 0.25;
                let y = bottom + 0.5 * row as f64 + 0.25;
                assert_eq!(a.placement_raw(x,y,0), b.placement_raw(x,y,0), "{id:?} {x} {y}");
                assert_eq!(a.cell_at(x,y,0,0.), b.cell_at(x,y,0,0.), "{id:?} {x} {y}");
                assert_eq!(a.ground(x,y).to_bits(), b.ground(x,y).to_bits(), "{id:?} {x} {y}");
            }
        }
    }
    assert!(skipped > 0, "fixture did not exercise step walls");
    Ok(())
}

#[test]
#[ignore = "requires SOP_SOURCE_DATA pointing at genuine Ujezd data; Root batches this coupled support case"]
fn actual_source_support_world_omits_only_unused_render_publication() -> Result<()> {
    let files=Files(PathBuf::from(std::env::var("SOP_SOURCE_DATA")?));
    let assets=Files(PathBuf::from(std::env::var("SOP_NATIVE_PUBLIC")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);
    let selected=std::env::var("SOP_SOURCE_TILE").ok().map(|s|->Result<Vec<TileId>>{s.split(',').map(|s|{let(i,j)=s.split_once('_').context("actual support i_j")?;let id=TileId(i.parse()?,j.parse()?);ensure!(index.contains_tile(id),"actual support tile outside map");Ok(id)}).collect()}).transpose()?;
    assert_eq!(WorkerBudget::SourceSupport.bytes(),176*1024*1024);
    let cache=Cache::<PreparedTile>::new(Budget{cpu_bytes:768*1024*1024,..Budget::default()})?;
    // Frozen546.86m failure: all actual existing owners remain paid.
    let baseline=cache.reserve_temporary_cpu(cache.cpu_headroom()-305_060_484).context("actual retained owner census")?;
    assert!(cache.reserve_temporary_cpu(WorkerBudget::SourceGround.bytes()).is_none());
    let cold=cache.reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes()).context("support-only same Cache worker")?;
    let prepared=|id|->Result<TileBytes>{let mut b=ready(TileBytes::fetch(&files,&index,id))?;ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));ready(b.fetch_landmarks_with_neighbors(&assets,&files,&index,&sources,&[],&[]))?;Ok(b)};
    for id in index.tile_ids().filter(|id|selected.as_ref().is_none_or(|wanted|wanted.contains(id))){
        // The reference is sequential and does not borrow the tested worker;
        // it supplies exact original semantic results, not a second model.
        let support=prepared(id)?.build_source_support_world(index.clone(),sources.clone(),||false).with_context(||format!("actual support {id:?}"))?;
        if id==TileId(47,60){
            let error=prepared(id)?.with_source_ground().with_worker_budget(WorkerBudget::SourceGround)
                .build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,false,||false).err().context("Shared render mode must retain its original count refusal")?;
            assert!(format!("{error:#}").contains("R1 final raw corner bound"),"unexpected Shared render refusal: {error:#}");
        }
        // The selected full-Praha render reference uses its existing qualified
        // Native partition invoice. The browser SupportWorld above retains
        // Shared policy and the exact176MiB worker under test.
        let profile=if selected.is_some(){sop_world::ground_work::Profile::NativeFullCityCache49}else{sop_world::ground_work::Profile::Shared};
        let reference=prepared(id)?.with_source_ground().with_worker_budget(WorkerBudget::SourceGround).with_ground_work(profile)
            .build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,false,||false)?;
        assert_eq!(reference.source_digest,support.source_digest);
        let a=&reference.world;let b=&support.world;
        assert_eq!(a.source_roof_readiness(),b.source_roof_readiness());assert!(b.source_roof_readiness().is_ready());
        assert_eq!(a.landmark_base_grid_digest(),b.landmark_base_grid_digest());
        assert_eq!((a.terrain_triangles,a.building_triangles,a.surface_triangles,a.step_triangles,a.structure_triangles),(b.terrain_triangles,b.building_triangles,b.surface_triangles,b.step_triangles,b.structure_triangles));
        assert_eq!(a.retained_bytes()?,b.retained_bytes()?);
        let bounds=index.tile_bounds(id).context("actual support bounds")?;
        for row in 0..=16{for col in 0..=16{
            let x=bounds[0]+(bounds[2]-bounds[0])*col as f64/16.;let y=bounds[1]+(bounds[3]-bounds[1])*row as f64/16.;
            assert_eq!(a.ground(x,y).to_bits(),b.ground(x,y).to_bits());
            assert_eq!(a.rooftop_owned(x,y).to_bits(),b.rooftop_owned(x,y).to_bits());
            assert_eq!(a.water_at(x,y),b.water_at(x,y));
            for level in std::iter::once(0).chain(a.tiles[0].metadata.structures.iter().map(|s|s.level)){
                assert_eq!(a.level_height(x,y,level).to_bits(),b.level_height(x,y,level).to_bits());
                assert_eq!(a.cell_at(x,y,level,0.),b.cell_at(x,y,level,0.));
            }
        }}
        assert!(b.mesh.vertices.is_empty());
        println!("actual support {id:?}: world={}B, old drawChunks={}B, loan={}B, landmarkCPU={}B, landmarkChild={}B, rgb={}B",b.retained_bytes()?,reference.ground_chunks_pin_bytes(),cold.bytes(),b.landmarks.replacements.iter().map(|p|p.model.retained_bytes()).sum::<usize>(),b.landmarks.replacements.iter().map(|p|p.model.preparation_bytes).max().unwrap_or(0),b.landmarks.replacements.iter().flat_map(|p|p.model.textures.iter()).map(|t|t.rgb8.as_ref().map_or(0,Vec::capacity)).sum::<usize>());
    }
    let before=cache.counts().cpu_bytes;
    let home=selected.as_ref().map_or(TileId(0,0),|tiles|tiles[0]);
    assert!(prepared(home)?.build_source_support_world(index.clone(),sources.clone(),||true).is_err());
    assert_eq!(cache.counts().cpu_bytes,before);
    // Actual escaping donor World, not a page or Collision ticket.
    let support=prepared(home)?.build_source_support_world(index,sources,||false)?;
    let bytes=support.world.retained_bytes()?+2*std::mem::size_of::<usize>();
    let mut loan=cold;loan.shrink_to(bytes)?;
    assert_eq!(cache.counts().cpu_bytes,baseline.bytes()+bytes);
    let weak=Arc::downgrade(&support.world);drop(support);assert!(weak.upgrade().is_none());drop(weak);drop(loan);
    assert_eq!(cache.counts().cpu_bytes,baseline.bytes());drop(baseline);assert_eq!(cache.counts().cpu_bytes,0);
    Ok(())
}
#[test]
#[ignore = "requires SOP_SOURCE_DATA pointing at genuine public/data/ujezd_now"]
fn actual_source_three_tile_ground_ticket_retirement_and_gameplay() {
    let files = Files(PathBuf::from(
        std::env::var("SOP_SOURCE_DATA").expect("explicit actual Source data directory"),
    ));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let coverage = Coverage::new(&index);
    assert!(coverage.matches_index(&index));
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut cache = Cache::<PreparedTile>::new(Budget {
        tiles: 9,
        jobs: 1,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })
    .unwrap();
    let ids = [TileId(2, 1), TileId(2, 2), TileId(1, 1)];
    let demands = || {
        ids.map(|tile| Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        })
    };
    cache.reconcile(demands()).unwrap();
    let shared = cache
        .reserve_temporary_cpu(
            index.retained_bytes().unwrap()
                + coverage.retained_bytes_bound()
                + sources.retained_bytes(),
        )
        .unwrap();
    assert!(
        !CacheGround {
            cache: &cache,
            index: &index,
            coverage: &coverage
        }
        .ready(2.7, -184.)
    );
    let mut tickets = Vec::new();
    for _ in ids {
        let cold = cache
            .reserve_temporary_cpu(WorkerBudget::Maximum.bytes())
            .unwrap();
        let ticket = cache.requests()[0];
        let p = ready(TileBytes::fetch(&files, &index, ticket.tile))
            .unwrap()
            .with_source_ground()
            .with_worker_budget(WorkerBudget::Maximum)
            .build_with_sources(index.clone(), Some(sources.clone()))
            .unwrap();
        let bytes = p.cpu_budget_bytes;
        assert!(cache.finish_prepared(ticket, Ok((p, bytes)), cold));
        assert!(
            !cache.playable(ticket.tile),
            "collision-only is not a complete visible floor"
        );
        // CPU-only acknowledgement models the host's COMPLETE page commit;
        // this fixture neither allocates a GPU nor claims appearance evidence.
        let collision_before=cache.counts().collision_ready;
        let pending_before=cache.residents().filter(|r|r.readiness==sop_world::streaming::Readiness::Collision).count();
        assert!(cache.coarse_ready(ticket, 0));
        // Aggregate CPU collision readiness survives successful GPU commit.
        // An upload/recovery progress guard must use the exact pending stage.
        assert_eq!(cache.counts().collision_ready,collision_before);
        assert_eq!(cache.residents().filter(|r|r.readiness==sop_world::streaming::Readiness::Collision).count()+1,pending_before);
        tickets.push(ticket);
    }
    let g = CacheGround {
        cache: &cache,
        index: &index,
        coverage: &coverage,
    };
    assert!(g.ready_region([[-1., -60.], [3., -52.]]));
    for p in [
        [2.7, -184.],
        [0., -56.13],
        [0., -56.11],
        [-108.46, -180.],
        [-108.44, -180.],
    ] {
        let id = coverage.at(p).unwrap();
        let w = &cache.resident(id).unwrap().payload.as_ref().unwrap().world;
        assert_eq!(g.height(p[0], p[1]), w.height(p[0], p[1]));
        assert_eq!(g.cell_at(p[0], p[1], 0, 0.), w.cell_at(p[0], p[1], 0, 0.));
        assert!(g.revision(p[0], p[1]) > 0);
    }
    assert!(!g.ready(-609., -184.));
    assert!(g.solid(-609., -184.));
    assert_eq!(g.base_cell(-609., -184.), 255);
    assert!(g.height(-609., -184.).is_nan());
    let mut game = Game::default();
    game.refresh_support(&g);
    for _ in 0..84 {
        assert!(game.step_ready(&g, 1. / 60.));
        game.tick(
            &g,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(game.distance_walked > 1.);
    for _ in 0..20 {
        game.tick(&g, Controls::default(), 1. / 60.);
    }
    assert!(
        game.interact(&g),
        "actual ordinary walk reaches the genuine Hatch"
    );
    for _ in 0..180 {
        game.tick(&g, Controls::default(), 1. / 60.);
    }
    assert!(game.driving);
    for _ in 0..120 {
        assert!(game.step_ready(&g, 1. / 60.));
        game.tick(
            &g,
            Controls {
                throttle: 0.4,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    assert!(game.distance_driven > 1.);
    for _ in 0..2400 {
        if game.car.y > -45. {
            break;
        }
        assert!(game.step_ready(&g, 1. / 60.));
        game.tick(
            &g,
            Controls {
                throttle: 0.4,
                ..Default::default()
            },
            1. / 60.,
        );
    }
    println!(
        "ordinary north drive x={} y={} h={} distance={} collisions={}",
        game.car.x, game.car.y, game.car.h, game.distance_driven, game.collisions
    );
    assert!(
        game.car.y > -45.,
        "actual ordinary car crossed Source 2_1/2_2 boundary"
    );
    // Missing indexed owner never becomes a default clear/zero floor; exact
    // current tickets and map identity remain mandatory after retirement.
    let old = tickets
        .iter()
        .find(|t| t.tile == TileId(2, 1))
        .copied()
        .unwrap();
    let retired = cache
        .reconcile(demands().into_iter().filter(|d| d.tile != old.tile))
        .unwrap();
    assert_eq!(retired, [old]);
    let g = CacheGround {
        cache: &cache,
        index: &index,
        coverage: &coverage,
    };
    assert!(!g.ready(2.7, -184.));
    assert_eq!(g.cell_at(2.7, -184., 0, 0.), 255);
    assert!(g.height(2.7, -184.).is_nan());
    assert!(g.ready(0., -52.));
    let foreign = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    assert!(
        !CacheGround {
            cache: &cache,
            index: &foreign,
            coverage: &coverage
        }
        .ready(0., -52.)
    );
    cache.reconcile(demands()).unwrap();
    let cold = cache
        .reserve_temporary_cpu(WorkerBudget::Maximum.bytes())
        .unwrap();
    let pending = cache.requests()[0];
    assert_ne!(pending, old);
    cache.reconcile([]).unwrap();
    assert!(!cache.finish_prepared(
        pending,
        Err(anyhow::anyhow!("cancelled actual source")),
        cold
    ));
    assert_eq!(cache.counts().pending_jobs, 0);
    assert_eq!(cache.counts().cpu_bytes, shared.bytes());
}


#[test]
#[ignore = "requires SOP_SOURCE_DATA pointing at genuine public/data/ujezd_now"]
fn actual_source_resident_donor_reclaim_preserves_support_and_reacquires() -> Result<()> {
    if std::env::var_os("SOP_TEST_R202_PAGE").is_some(){return actual_r202_page_prefix_and_donors();}
    const COLD:usize=WorkerBudget::SourceGround.bytes();
    let files=Files(PathBuf::from(std::env::var("SOP_SOURCE_DATA")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);
    let coverage=Coverage::new(&index);
    let mut cache=Cache::<PreparedTile>::new(Budget{tiles:9,jobs:1,cpu_bytes:768*1024*1024,gpu_bytes:512*1024*1024})?;
    let _shared=cache.reserve_temporary_cpu(index.retained_bytes()?+coverage.retained_bytes_bound()+sources.retained_bytes()).context("actual shared inputs")?;
    let order=support::Order::prepare(&cache,&index)?;if let Some(o)=&order{let _=o.bytes();}
    let mut donors=grounds::State::new(&cache,&index,1,order.as_ref())?;
    let (duplicate,needed,aliased,missing)=(TileId(2,2),TileId(1,2),TileId(2,1),TileId(0,2));
    let centre=|tile|{let b=index.tile_bounds(tile).unwrap();[(b[0]+b[2])*0.5,(b[1]+b[3])*0.5]};
    donors.plan(&cache,&index,&coverage,[duplicate,needed,aliased,missing].map(|tile|{let c=centre(tile);Ok([c,c])}))?;
    let prepare=|tile,recipe,physics|->Result<PreparedTile>{
        let mut bytes=ready(TileBytes::fetch(&files,&index,tile))?;
        ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
        if physics{bytes=bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);ready(bytes.fetch_ground_relief(&files,&index));}
        bytes.with_source_ground().with_worker_budget(recipe)
            .build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,physics,||false)
    };
    for tile in [duplicate,needed,aliased]{
        let key=donors.next(&index,&sources,&cache)?.context("genuine donor request")?;assert_eq!(key.tile,tile);
        let loan=cache.reserve_temporary_cpu(COLD).context("real donor cold loan")?;
        let p=prepare(tile,WorkerBudget::SourceGround,false)?;let input=p.source_digest;let world=p.world.clone();drop(p);
        donors.publish(key,&index,&sources,world,input,loan,&cache)?;
    }
    let (duplicate_key,duplicate_world)=donors.world(&index,&sources,duplicate).unwrap();
    let mut weak=Arc::downgrade(duplicate_world);
    let alias=donors.world(&index,&sources,aliased).unwrap().1.clone();
    let demands=|include_duplicate|[duplicate,aliased].into_iter().filter(move|&t|include_duplicate||t!=duplicate).map(|tile|Demand{tile,priority:0,required:true,cpu_required:false,gpu_requested:true});
    cache.reconcile(demands(true))?;
    let mut duplicate_ticket=None;
    for _ in 0..2{
        let loan=cache.reserve_temporary_cpu(WorkerBudget::for_facade_cache(false).bytes()).context("resident actual capture recipe")?;
        let ticket=cache.requests()[0];let p=prepare(ticket.tile,WorkerBudget::for_facade_cache(false),true)?;assert!(matches!(&p.physics,Ok(Some(_))));assert!(matches!(&p.ground_relief,Ok(Some(_))));let bytes=p.cpu_budget_bytes;
        assert!(cache.finish_prepared(ticket,Ok((p,bytes)),loan));
        if ticket.tile==duplicate{duplicate_ticket=Some(ticket);}else{assert!(cache.coarse_ready(ticket,0));}
    }
    // CPU-only host acknowledgements model complete publication; no GPU claim.
    let request=donors.next(&index,&sources,&cache)?.unwrap();assert_eq!(request.tile,missing);
    let retained=donors.bytes();let before=cache.counts().cpu_bytes;
    let filler=cache.reserve_temporary_cpu(cache.cpu_headroom()-(COLD-1)).context("actual one-byte deficit")?;
    assert!(donors.release_resident_duplicates(&cache,&index,&sources,&coverage,request,COLD).is_none(),"Collision-only, needed and aliased owners cannot refund");
    assert_eq!(donors.bytes(),retained);assert_eq!(cache.counts().cpu_bytes,before+filler.bytes());
    drop(filler);
    let ticket=duplicate_ticket.unwrap();assert!(cache.coarse_ready(ticket,0));
    let filler=cache.reserve_temporary_cpu(cache.cpu_headroom()-(COLD-1)).context("escaped Weak allocation remains paid")?;
    assert!(donors.release_resident_duplicates(&cache,&index,&sources,&coverage,request,COLD).is_none());
    assert!(weak.upgrade().is_some());assert_eq!(donors.bytes(),retained);
    let mut needed_weak=Arc::downgrade(donors.world(&index,&sources,needed).unwrap().1);let needed_key=donors.world(&index,&sources,needed).unwrap().0;
    assert!(!donors.release_resident_weak(&cache,&index,&sources,&coverage,needed_key,&mut needed_weak));
    assert!(needed_weak.upgrade().is_some());
    assert!(donors.release_resident_weak(&cache,&index,&sources,&coverage,duplicate_key,&mut weak));
    assert!(weak.upgrade().is_none());assert_eq!(donors.world(&index,&sources,duplicate).unwrap().0,duplicate_key);
    assert_eq!(donors.bytes(),retained);drop(filler);drop(weak);
    let donor_bytes=donors.world(&index,&sources,duplicate).unwrap().1.retained_bytes()?+2*std::mem::size_of::<usize>();
    let filler=cache.reserve_temporary_cpu(cache.cpu_headroom()-(COLD-donor_bytes-1)).context("insufficient complete reclaim")?;
    let used=cache.counts().cpu_bytes;
    assert!(donors.release_resident_duplicates(&cache,&index,&sources,&coverage,request,COLD).is_none());
    assert_eq!(cache.counts().cpu_bytes,used);assert_eq!(donors.bytes(),retained);
    drop(filler);
    let b=index.tile_bounds(duplicate).unwrap();
    let points=[[b[0]+0.01,b[1]+0.01],[b[2]-0.01,b[1]+0.01],[b[0]+0.01,b[3]-0.01],[b[2]-0.01,b[3]-0.01],centre(duplicate)];
    let sample=|cache:&Cache<PreparedTile>|{let g=CacheGround{cache,index:&index,coverage:&coverage};points.map(|p|{assert!(g.ready(p[0],p[1]));(g.height(p[0],p[1]).to_bits(),g.revision(p[0],p[1]))})};
    let samples=sample(&cache);
    let filler=cache.reserve_temporary_cpu(cache.cpu_headroom()-(COLD-1)).context("same one-byte deficit")?;
    let foreign=Arc::new((*index).clone());
    let foreign_cache=Cache::<PreparedTile>::new(Budget{tiles:9,jobs:1,cpu_bytes:768*1024*1024,gpu_bytes:1})?;
    assert!(donors.release_resident_duplicates(&foreign_cache,&index,&sources,&coverage,request,COLD).is_none());
    assert_eq!(foreign_cache.counts().cpu_bytes,0);
    let used=cache.counts().cpu_bytes;
    assert!(donors.release_resident_duplicates(&cache,&foreign,&sources,&coverage,request,COLD).is_none());
    assert!(donors.release_resident_duplicates(&cache,&index,&sources,&coverage,grounds::Key{epoch:2,..request},COLD).is_none());
    assert_eq!(cache.counts().cpu_bytes,used);assert_eq!(donors.bytes(),retained);
    let loan=donors.release_resident_duplicates(&cache,&index,&sources,&coverage,request,COLD).context("actual duplicate covers cold request")?;
    assert_eq!(loan.bytes(),COLD);assert_eq!(donors.bytes(),retained-donor_bytes);
    assert_eq!(cache.counts().cpu_bytes,used-donor_bytes+COLD);
    assert_eq!(sample(&cache),samples,"all covered points keep resident ready/height/revision");
    assert!(donors.current(request)&&donors.wanted(duplicate));
    assert!(donors.world(&index,&sources,needed).is_some());assert!(donors.world(&index,&sources,aliased).is_some());
    assert_eq!(donors.next(&index,&sources,&cache)?.unwrap().tile,missing,"resident duplicate is skipped");
    let status=donors.status();assert_eq!(status["donors"].as_array().unwrap().len(),2);
    drop(loan);drop(alias);drop(filler);
    assert_eq!(cache.reconcile(demands(false))?,[ticket]);
    let c=centre(duplicate);assert!(!CacheGround{cache:&cache,index:&index,coverage:&coverage}.ready(c[0],c[1]));
    let next=donors.next(&index,&sources,&cache)?.unwrap();assert_eq!(next.tile,duplicate);assert_ne!(next,request);
    let loan=cache.reserve_temporary_cpu(COLD).context("reacquisition cold quote")?;
    let p=prepare(duplicate,WorkerBudget::SourceGround,false)?;let input=p.source_digest;let world=p.world.clone();drop(p);
    donors.publish(next,&index,&sources,world,input,loan,&cache)?;
    assert!(donors.world(&index,&sources,duplicate).is_some());
    // The failed receipt also names1_2: qualify that exact resident/donor pair
    // with its real capture recipe, including a formerly needed Weak proof.
    let alias=donors.world(&index,&sources,aliased).unwrap().1.clone();
    cache.reconcile([aliased,needed].map(|tile|Demand{tile,priority:0,required:true,cpu_required:false,gpu_requested:true}))?;
    let ticket=cache.requests()[0];assert_eq!(ticket.tile,needed);
    let loan=cache.reserve_temporary_cpu(WorkerBudget::for_facade_cache(false).bytes()).context("actual1_2 resident recipe")?;
    let p=prepare(needed,WorkerBudget::for_facade_cache(false),true)?;assert!(matches!(&p.physics,Ok(Some(_))));assert!(matches!(&p.ground_relief,Ok(Some(_))));let bytes=p.cpu_budget_bytes;
    assert!(cache.finish_prepared(ticket,Ok((p,bytes)),loan));assert!(cache.coarse_ready(ticket,0));
    let request=donors.next(&index,&sources,&cache)?.unwrap();assert_eq!(request.tile,missing);
    let c=centre(needed);let before_ground=CacheGround{cache:&cache,index:&index,coverage:&coverage};
    let before_sample=(before_ground.ready(c[0],c[1]),before_ground.height(c[0],c[1]).to_bits(),before_ground.revision(c[0],c[1]));
    let needed_bytes=donors.world(&index,&sources,needed).unwrap().1.retained_bytes()?+2*std::mem::size_of::<usize>();
    let filler=cache.reserve_temporary_cpu(cache.cpu_headroom()-(COLD-1)).context("actual1_2 cold deficit")?;
    assert!(donors.release_resident_duplicates(&cache,&index,&sources,&coverage,request,COLD).is_none());
    assert!(donors.release_resident_weak(&cache,&index,&sources,&coverage,needed_key,&mut needed_weak));
    let before=donors.bytes();let loan=donors.release_resident_duplicates(&cache,&index,&sources,&coverage,request,COLD).context("actual1_2 duplicate eligible")?;
    assert_eq!(before-donors.bytes(),needed_bytes);
    let after_ground=CacheGround{cache:&cache,index:&index,coverage:&coverage};
    assert_eq!((after_ground.ready(c[0],c[1]),after_ground.height(c[0],c[1]).to_bits(),after_ground.revision(c[0],c[1])),before_sample);
    drop(loan);drop(filler);drop(alias);
    println!("actual resident2_2 refunded={donor_bytes},resident1_2 refunded={needed_bytes},cold={COLD},ready/height/revision unchanged; needed/aliased retained, retirement reacquired");
    Ok(())
}

#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore = "requires SOP_NATIVE_DATA pointing at genuine full Prague data"]
fn actual_native_55_41_keeps_both_upper_contributors_in_same_paid_mask() -> Result<()> {
    use sop_world::ground_work::Profile;
    let files=Files(PathBuf::from(std::env::var("SOP_NATIVE_DATA")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);
    let id=TileId(55,41);
    let bytes=|profile|->Result<TileBytes>{let mut b=ready(TileBytes::fetch(&files,&index,id))?.with_ground_work(profile);ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));Ok(b)};
    let shared=bytes(Profile::Shared)?.build_r1(index.clone(),Some(sources.clone()),None,||false).err().context("Shared must retain historical upper4096 refusal")?;
    assert!(format!("{shared:#}").contains("R1 upper footprint limit"));
    println!("actual55_41 unchanged Shared refusal: {shared:#}");
    let cache=Cache::<PreparedTile>::new(Budget{cpu_bytes:768*1024*1024,..Budget::default()})?;
    let mut loan=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("same existing384MiB worker")?;
    let a=bytes(Profile::NativeFullCityCache49)?.build_r1(index.clone(),Some(sources.clone()),None,||false)?;
    loan.shrink_to(a.cpu_budget_bytes)?;
    let mut second=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("second independent full worker")?;
    let b=bytes(Profile::NativeFullCityCache49)?.build_r1(index.clone(),Some(sources.clone()),None,||false)?;
    second.shrink_to(b.cpu_budget_bytes)?;
    let pa=a.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual full physics")?;
    let pb=b.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual repeated physics")?;
    assert!(pa.same_geometry(pb),"all ordered f64 Source vertices/indices and physical families must match");
    assert_eq!(a.source_digest,b.source_digest);assert_eq!(a.cpu_budget_bytes,b.cpu_budget_bytes);
    assert_eq!(a.chunks.len(),b.chunks.len());
    for (a,b) in a.chunks.iter().zip(b.chunks.iter()){
        assert_eq!(bytemuck::cast_slice::<_,u8>(&a.vertices),bytemuck::cast_slice::<_,u8>(&b.vertices));assert_eq!(a.indices,b.indices);
        assert_eq!((a.bounds,a.double_sided,a.visibility,a.material,a.role),(b.bounds,b.double_sided,b.visibility,b.material,b.role));
    }
    drop(b);drop(second);
    let mut donor_loan=cache.reserve_temporary_cpu(WorkerBudget::SourceGround.bytes()).context("same full Source donor worker")?;
    let donor=bytes(Profile::NativeFullCityCache49)?.with_source_ground().with_worker_budget(WorkerBudget::SourceGround)
        .build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,false,||false)?;
    donor_loan.shrink_to(donor.cpu_budget_bytes)?;
    assert_eq!(a.source_digest,donor.source_digest);
    assert_eq!(a.world.landmark_base_grid_digest(),donor.world.landmark_base_grid_digest());
    assert_eq!((a.world.terrain_triangles,a.world.surface_triangles,a.world.step_triangles),(donor.world.terrain_triangles,donor.world.surface_triangles,donor.world.step_triangles));
    let bounds=index.tile_bounds(id).context("actual55_41 bounds")?;
    for row in 0..=16{for col in 0..=16{
        let x=bounds[0]+(bounds[2]-bounds[0])*col as f64/16.;let y=bounds[1]+(bounds[3]-bounds[1])*row as f64/16.;
        assert_eq!(a.world.ground(x,y).to_bits(),donor.world.ground(x,y).to_bits());
        assert_eq!(a.world.rooftop_owned(x,y).to_bits(),donor.world.rooftop_owned(x,y).to_bits());assert_eq!(a.world.water_at(x,y),donor.world.water_at(x,y));
        assert_eq!(a.world.cell_at(x,y,0,0.),donor.world.cell_at(x,y,0,0.));
    }}
    let cancelled_loan=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("same cancellable worker")?;
    let calls=std::cell::Cell::new(0usize);
    let cancel=||{calls.set(calls.get()+1);calls.get()>500};
    assert!(bytes(Profile::NativeFullCityCache49)?.build_r1(index,Some(sources),None,cancel).is_err());
    assert!(calls.get()>500);assert_eq!(cache.counts().cpu_bytes,loan.bytes()+donor_loan.bytes()+cancelled_loan.bytes());
    drop(cancelled_loan);
    let retained=a.cpu_budget_bytes;assert_eq!(cache.counts().cpu_bytes,retained+donor_loan.bytes());
    println!("actual55_41: Source physics={:?},chunks={},retained={}B,worker={}B,cancel_callbacks={}",pa.stats(),a.chunks.len(),retained,WorkerBudget::Maximum.bytes(),calls.get());
    drop(donor);drop(donor_loan);drop(a);drop(loan);assert_eq!(cache.counts().cpu_bytes,0);
    Ok(())
}

#[test]
#[ignore = "requires SOP_SOURCE_DATA genuine Ujezd; exact R178 required2_0 worker admission"]
fn actual_required_2_0_remaining_worker_preserves_complete_source_and_old_owner() -> Result<()> {
    use sop_world::tile_job::physics_budget::{GENERATED_MIN_BYTES,WorkerBudget};
    use sop_world::asset_hash::sha256;
    assert!(WorkerBudget::generated_within(GENERATED_MIN_BYTES-1).is_err());
    assert!(WorkerBudget::generated_within(WorkerBudget::Generated.bytes()+1).is_err());
    assert_eq!(WorkerBudget::generated_within(GENERATED_MIN_BYTES)?.bytes(),GENERATED_MIN_BYTES);
    let target=std::env::var("SOP_SOURCE_TILE").ok().map(|s|->Result<TileId>{let(i,j)=s.split_once('_').context("actual required i_j")?;Ok(TileId(i.parse()?,j.parse()?))}).transpose()?.unwrap_or(TileId(2,0));
    let worker=std::env::var("SOP_SOURCE_WORKER").ok().map(|s|s.parse::<usize>()).transpose()?.unwrap_or(300_542_265);
    let files=Files(PathBuf::from(std::env::var("SOP_SOURCE_DATA")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);
    let input=|id,recipe|->Result<TileBytes>{
        let mut b=ready(TileBytes::fetch(&files,&index,id))?.with_source_ground().with_worker_budget(recipe);
        ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
        b=b.with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        ready(b.fetch_ground_relief(&files,&index));Ok(b)
    };
    // Ordered fingerprints preserve all44B render attributes, indices and f64
    // Source IR; only tiny fingerprints survive the independent reference phase.
    let witness=|p:&PreparedTile|->Result<serde_json::Value>{
        let ir=p.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("same full Source IR")?;
        ir.check_world(&index,&p.world,target,p.source_digest)?;
        ensure!(p.shell.as_ref().is_ok_and(|s|s.is_some())&&p.ground_relief.as_ref().is_ok_and(|g|g.is_some())&&p.world.source_roof_readiness().is_ready(),"complete required Shell/relief/roof publication");
        let layers=ir.layers().iter().map(|l|serde_json::json!({"kind":l.kind(),"provenance":l.provenance(),"level":l.level(),"role":l.role(),"origin":l.origin().map(f64::to_bits),"bounds":l.bounds().map(|b|b.map(f64::to_bits)),"positions":sha256(bytemuck::cast_slice(l.positions())),"triangles":sha256(bytemuck::cast_slice(l.triangles())),"degenerate":l.degenerate_triangles()})).collect::<Vec<_>>();
        let chunks=p.chunks.iter().map(|c|serde_json::json!({"vertices":sha256(bytemuck::cast_slice(&c.vertices)),"indices":sha256(bytemuck::cast_slice(&c.indices)),"bounds":c.bounds.map(|b|b.map(f32::to_bits)),"double":c.double_sided,"visibility":format!("{:?}",c.visibility),"material":format!("{:?}",c.material),"role":format!("{:?}",c.role)})).collect::<Vec<_>>();
        let bounds=index.tile_bounds(target).context("exact2_0 bounds")?;let mut support=Vec::new();
        for row in 0..=16{for col in 0..=16{let x=bounds[0]+(bounds[2]-bounds[0])*col as f64/16.;let y=bounds[1]+(bounds[3]-bounds[1])*row as f64/16.;support.push((p.world.ground(x,y).to_bits(),p.world.rooftop_owned(x,y).to_bits(),p.world.water_at(x,y),p.world.cell_at(x,y,0,0.)));}}
        Ok(serde_json::json!({"digest":p.source_digest,"coverage":sop_world::physics_source::Kind::ALL.map(|k|format!("{:?}",ir.coverage(k))),"layers":layers,"chunks":chunks,"support":support,"relief":p.ground_relief.is_ok(),"shell":p.shell.is_ok()}))
    };
    let cache=Cache::<PreparedTile>::new(Budget{cpu_bytes:768*1024*1024,..Budget::default()})?;
    let full=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).context("full reference worker")?;
    let reference=input(target,WorkerBudget::Generated)?.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false)?;
    let expected=witness(&reference)?;let expected_cpu=reference.cpu_budget_bytes;drop(reference);drop(full);assert_eq!(cache.counts().cpu_bytes,0);
    // Retain a REAL current required owner while reproducing ALL captured
    // existing CPU usage after any separately authenticated shape transfer.
    // This case never donates a retained World/IR or in-use Scene shape.
    let mut old_credit=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
    let old=input(if index.area=="praha"{TileId(51,60)}else{TileId(1,1)},WorkerBudget::Generated)?.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false)?;
    old_credit.shrink_to(old.cpu_budget_bytes)?;let old_world=Arc::downgrade(&old.world);
    let current=768*1024*1024-worker;
    let baseline=cache.reserve_temporary_cpu(current-old_credit.bytes()).context("exact other current owners after authenticated shape transfer")?;
    assert_eq!(cache.cpu_headroom(),worker);assert!(cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).is_none());
    let recipe=WorkerBudget::generated_within(worker)?;
    let mut loan=cache.reserve_temporary_cpu(recipe.bytes()).context("same Cache paid remaining worker")?;
    let candidate=input(target,recipe)?.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false)?;
    assert_eq!(witness(&candidate)?,expected);assert_eq!(candidate.cpu_budget_bytes,expected_cpu);
    assert!(old_world.upgrade().is_some());assert_eq!(cache.counts().cpu_bytes,768*1024*1024);
    loan.shrink_to(candidate.cpu_budget_bytes)?;
    struct Escaping { payload:PreparedTile, _loan:TemporaryCpu }
    let escaped=Escaping{payload:candidate,_loan:loan};let weak=Arc::downgrade(&escaped.payload.world);
    drop(escaped);assert!(weak.upgrade().is_none());assert_eq!(cache.counts().cpu_bytes,current);
    // The real Wasm Flight callback in this capture is36B. Production keeps
    // one additional exact callback header fundable during asynchronous IO.
    let callback_recipe=WorkerBudget::generated_within(worker-36)?;
    let callback_loan=cache.reserve_temporary_cpu(callback_recipe.bytes()).unwrap();
    let callback_candidate=input(target,callback_recipe)?.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false)?;
    assert_eq!(cache.cpu_headroom(),36);assert_eq!(witness(&callback_candidate)?,expected);
    drop(callback_candidate);drop(callback_loan);assert_eq!(cache.counts().cpu_bytes,current);
    let cancelled_loan=cache.reserve_temporary_cpu(recipe.bytes()).unwrap();let calls=std::cell::Cell::new(0usize);
    assert!(input(target,recipe)?.build_with_sources_and_coverage_and_bins_and_physics(index,Some(sources),&[],None,true,||{calls.set(calls.get()+1);calls.get()>500}).is_err());
    assert!(calls.get()>500);assert!(old_world.upgrade().is_some());drop(cancelled_loan);assert_eq!(cache.counts().cpu_bytes,current);
    println!("actual required{target:?}: completeCPU={expected_cpu}, paidWorker={}, fullWorker={}, oldOwner={}, cancelCallbacks={}",recipe.bytes(),WorkerBudget::Generated.bytes(),old_credit.bytes(),calls.get());
    drop(old);drop(old_credit);drop(baseline);assert!(old_world.upgrade().is_none());assert_eq!(cache.counts().cpu_bytes,0);Ok(())
}

#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore = "requires SOP_NATIVE_DATA pointing at genuine full Prague data"]
fn actual_native_48_59_stages_complete_tunnel_families_under_same_worker() -> Result<()> {
    use sop_world::{ground_work::Profile,physics_source::Kind,MaterialFamily};
    let files=Files(PathBuf::from(std::env::var("SOP_NATIVE_DATA")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);let id=TileId(48,59);
    let bytes=|profile|->Result<TileBytes>{let mut b=ready(TileBytes::fetch(&files,&index,id))?.with_ground_work(profile);ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));Ok(b)};
    assert!(bytes(Profile::Shared)?.build_r1(index.clone(),Some(sources.clone()),None,||false).is_err(),"Shared admission is unchanged");
    let cache=Cache::<PreparedTile>::new(Budget{cpu_bytes:768*1024*1024,..Budget::default()})?;
    let mut loan=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("same384MiB worker")?;
    let calls=std::cell::Cell::new(0usize);
    let a=bytes(Profile::NativeFullCityCache49)?.build_r1(index.clone(),Some(sources.clone()),None,||{calls.set(calls.get()+1);false})?;
    let total_calls=calls.get();loan.shrink_to(a.cpu_budget_bytes)?;
    let mut second=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("paid second actual producer")?;
    let b=bytes(Profile::NativeFullCityCache49)?.build_r1(index.clone(),Some(sources.clone()),None,||false)?;second.shrink_to(b.cpu_budget_bytes)?;
    let pa=a.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual full Source physics")?;
    let pb=b.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual repeated Source physics")?;
    assert!(pa.same_geometry(pb),"same ordered f64 families, vertices, winding and indices");
    // The failed immutable tool had captured ALL two-level physical faces
    // before its redundant soffit append failed. Their source receipt stays exact.
    let stats=pa.stats();assert_eq!((stats.layers,stats.vertices,stats.triangles,stats.processed_corners),(15,223646,377033,1131099));
    assert_eq!(a.source_digest,b.source_digest);assert_eq!(a.chunks.len(),b.chunks.len());
    for(a,b)in a.chunks.iter().zip(b.chunks.iter()){assert_eq!(a.indices,b.indices);assert_eq!(bytemuck::cast_slice::<_,u8>(&a.vertices),bytemuck::cast_slice::<_,u8>(&b.vertices));assert_eq!((a.bounds,a.double_sided,a.visibility,a.material,a.role),(b.bounds,b.double_sided,b.visibility,b.material,b.role));}
    let source_count=|kind|pa.layers().iter().filter(|l|l.kind()==kind).map(|l|l.triangles().len()).sum::<usize>();
    let render_count=|family|a.chunks.iter().filter(|c|c.material==family).map(|c|c.indices.len()/3).sum::<usize>();
    assert_eq!(source_count(Kind::TunnelFloor),render_count(MaterialFamily::ShelteredAsphalt));
    assert_eq!(source_count(Kind::TunnelRoof),render_count(MaterialFamily::TunnelSoffit));
    assert!(render_count(MaterialFamily::TunnelWall)>0&&source_count(Kind::TunnelWall)>=render_count(MaterialFamily::TunnelWall));
    drop(b);drop(second);
    let support_loan=cache.reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes()).context("same176MiB CPU World worker")?;
    let support=bytes(Profile::NativeFullCityCache49)?.build_source_support_world(index.clone(),sources.clone(),||false)?;
    assert_eq!(a.source_digest,support.source_digest);assert_eq!(a.world.structure_triangles,support.world.structure_triangles);
    assert_eq!(a.world.landmark_base_grid_digest(),support.world.landmark_base_grid_digest());
    let bounds=index.tile_bounds(id).context("actual48_59 bounds")?;
    for row in 0..=16{for col in 0..=16{let x=bounds[0]+(bounds[2]-bounds[0])*col as f64/16.;let y=bounds[1]+(bounds[3]-bounds[1])*row as f64/16.;
        assert_eq!(a.world.ground(x,y).to_bits(),support.world.ground(x,y).to_bits());assert_eq!(a.world.rooftop_owned(x,y).to_bits(),support.world.rooftop_owned(x,y).to_bits());assert_eq!(a.world.water_at(x,y),support.world.water_at(x,y));
        for level in [0,-2,-1]{assert_eq!(a.world.level_height(x,y,level).to_bits(),support.world.level_height(x,y,level).to_bits());assert_eq!(a.world.cell_at(x,y,level,0.),support.world.cell_at(x,y,level,0.));}
    }}
    drop(support);drop(support_loan);
    assert!(total_calls>32);let cancelled_loan=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("paid late cancelled candidate")?;calls.set(0);
    assert!(bytes(Profile::NativeFullCityCache49)?.build_r1(index,Some(sources),None,||{calls.set(calls.get()+1);calls.get()>total_calls-16}).is_err());
    assert!(calls.get()>total_calls-16,"late cancel after the actual retained tunnel stages exist");assert_eq!(cache.counts().cpu_bytes,loan.bytes()+cancelled_loan.bytes());drop(cancelled_loan);
    println!("actual48_59: Source={stats:?},chunks={},retained={}B,worker={}B,cancel_calls={}/{}",a.chunks.len(),a.cpu_budget_bytes,WorkerBudget::Maximum.bytes(),calls.get(),total_calls);
    drop(a);drop(loan);assert_eq!(cache.counts().cpu_bytes,0);Ok(())
}

#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore = "requires SOP_NATIVE_DATA pointing at genuine full Prague data"]
fn actual_native_52_66_tin_phases_preserve_complete_world_and_credit() -> Result<()> {
    use sop_world::ground_work::Profile;
    let files=Files(PathBuf::from(std::env::var("SOP_NATIVE_DATA")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);let id=TileId(52,66);
    let bytes=|profile|->Result<TileBytes>{let mut b=ready(TileBytes::fetch(&files,&index,id))?.with_ground_work(profile);ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));Ok(b)};
    assert!(bytes(Profile::Shared)?.build_r1(index.clone(),Some(sources.clone()),None,||false).is_err(),"Shared admission is unchanged");
    let cache=Cache::<PreparedTile>::new(Budget{cpu_bytes:768*1024*1024,..Budget::default()})?;
    let mut loan=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("same384MiB worker")?;
    let calls=std::cell::Cell::new(0usize);
    let a=bytes(Profile::NativeFullCityCache49)?.build_r1(index.clone(),Some(sources.clone()),None,||{calls.set(calls.get()+1);false})?;
    let total_calls=calls.get();loan.shrink_to(a.cpu_budget_bytes)?;
    let mut second=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("paid second actual producer")?;
    let b=bytes(Profile::NativeFullCityCache49)?.build_r1(index.clone(),Some(sources.clone()),None,||false)?;second.shrink_to(b.cpu_budget_bytes)?;
    let pa=a.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual full Source physics")?;
    let pb=b.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual repeated Source physics")?;
    assert!(pa.same_geometry(pb),"same ordered f64 families, vertices, winding and indices");
    let stats=pa.stats();assert!(stats.layers>0&&stats.triangles>0);
    assert_eq!(a.source_digest,b.source_digest);assert_eq!(a.chunks.len(),b.chunks.len());
    for(a,b)in a.chunks.iter().zip(b.chunks.iter()){assert_eq!(a.indices,b.indices);assert_eq!(bytemuck::cast_slice::<_,u8>(&a.vertices),bytemuck::cast_slice::<_,u8>(&b.vertices));assert_eq!((a.bounds,a.double_sided,a.visibility,a.material,a.role),(b.bounds,b.double_sided,b.visibility,b.material,b.role));}
    // Independent Source topology reference over the COMPLETE laid family,
    // across its spatial chunks. All temporary diagnostic owners are prepaid.
    let audit=cache.reserve_temporary_cpu(64*1024*1024).context("paid whole-family reference")?;
    for family in [sop_world::MaterialFamily::Pavement,sop_world::MaterialFamily::Setts]{
        let mut reference=sop_world::Mesh::default();
        for chunk in a.chunks.iter().filter(|c|c.role==sop_world::render_roles::Role::GroundOverlay&&c.material==family){for &i in &chunk.indices{reference.vertices.push(chunk.vertices[i as usize]);}}
        assert!(!reference.vertices.is_empty(),"actual road family retained its visible Source material");
        assert!(reference.vertices.capacity()*std::mem::size_of::<sop_world::Vertex>()<=16*1024*1024);
        let expected=reference.vertices.iter().map(|v|v.uv[0].to_bits()).collect::<Vec<_>>();
        reference.materials.push(sop_world::MaterialRange{vertices:0..reference.vertices.len(),family:sop_world::MaterialFamily::Pavement});
        let stats=sop_world::pavement_laying::apply(&mut reference,index.tile_bounds(id).context("actual reference tile bounds")?,Default::default(),&||false).map_err(|e|anyhow::anyhow!("Source whole-family laying: {family:?}: {e:?}"))?;
        assert_eq!(expected,reference.vertices.iter().map(|v|v.uv[0].to_bits()).collect::<Vec<_>>(),"Source global family layingAngles UVs survived staging: {family:?}");
        println!("actual52_66 Source laying family={family:?},corners={},components={},scratch={}",stats.corners,stats.components,stats.scratch_peak);
    }
    drop(audit);
    drop(b);drop(second);
    let support_loan=cache.reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes()).context("same176MiB CPU World worker")?;
    let support=bytes(Profile::NativeFullCityCache49)?.build_source_support_world(index.clone(),sources.clone(),||false)?;
    assert_eq!(a.source_digest,support.source_digest);assert_eq!(a.world.structure_triangles,support.world.structure_triangles);
    assert_eq!(a.world.landmark_base_grid_digest(),support.world.landmark_base_grid_digest());
    let bounds=index.tile_bounds(id).context("actual52_66 bounds")?;
    for row in 0..=16{for col in 0..=16{let x=bounds[0]+(bounds[2]-bounds[0])*col as f64/16.;let y=bounds[1]+(bounds[3]-bounds[1])*row as f64/16.;
        assert_eq!(a.world.ground(x,y).to_bits(),support.world.ground(x,y).to_bits());assert_eq!(a.world.rooftop_owned(x,y).to_bits(),support.world.rooftop_owned(x,y).to_bits());assert_eq!(a.world.water_at(x,y),support.world.water_at(x,y));
        for level in [0,1,-1]{assert_eq!(a.world.level_height(x,y,level).to_bits(),support.world.level_height(x,y,level).to_bits());assert_eq!(a.world.cell_at(x,y,level,0.),support.world.cell_at(x,y,level,0.));}
    }}
    drop(support);drop(support_loan);
    assert!(total_calls>32);let cancelled_loan=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("paid late cancelled candidate")?;calls.set(0);
    assert!(bytes(Profile::NativeFullCityCache49)?.build_r1(index,Some(sources),None,||{calls.set(calls.get()+1);calls.get()>total_calls-16}).is_err());
    assert!(calls.get()>total_calls-16,"late cancellation after complete real TIN/World stages");assert_eq!(cache.counts().cpu_bytes,loan.bytes()+cancelled_loan.bytes());drop(cancelled_loan);
    println!("actual52_66: Source={stats:?},chunks={},retained={}B,worker={}B,cancel_calls={}/{}",a.chunks.len(),a.cpu_budget_bytes,WorkerBudget::Maximum.bytes(),calls.get(),total_calls);
    drop(a);drop(loan);assert_eq!(cache.counts().cpu_bytes,0);Ok(())
}

// Same real Cache/donor owners as the runtime; no GPU or Scene acknowledgements
// are fabricated. Coarse below is only a CPU publication fixture.
fn actual_r202_page_prefix_and_donors()->Result<()>{
 const HEAD:usize=153_824_476;const UNUSED:usize=57_166_440;
 const BASE:usize=218_103_808-UNUSED;const WINDOW:usize=1024*1024;
 let files=Files(PathBuf::from(std::env::var("SOP_SOURCE_DATA")?));
 let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
 let sources=Arc::new(ready(TileSources::fetch(&files))?);let coverage=Coverage::new(&index);
 let mut cache=Cache::<PreparedTile>::new(Budget{tiles:9,jobs:1,cpu_bytes:768*1024*1024,gpu_bytes:512*1024*1024})?;
 let _shared=cache.reserve_temporary_cpu(index.retained_bytes()?+sources.retained_bytes()+coverage.retained_bytes_bound()).context("R202 shared real inputs")?;
 let order=support::Order::prepare(&cache,&index)?;let mut donors=grounds::State::new(&cache,&index,1,order.as_ref())?;
 let tiles=[TileId(51,59),TileId(52,60),TileId(52,59),TileId(50,60)];
 let centre=|tile|{let b=index.tile_bounds(tile).unwrap();[(b[0]+b[2])*0.5,(b[1]+b[3])*0.5]};
 donors.plan(&cache,&index,&coverage,tiles.map(|t|{let c=centre(t);Ok([c,c])}))?;
 let bytes=|tile|->Result<TileBytes>{let mut b=ready(TileBytes::fetch(&files,&index,tile))?;ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));Ok(b)};
 for _ in 0..4{let key=donors.next(&index,&sources,&cache)?.context("R202 actual donor key")?;
  let loan=cache.reserve_temporary_cpu(WorkerBudget::SourceSupport.bytes()).context("R202 donor cold credit")?;
  let p=bytes(key.tile)?.build_source_support_world(index.clone(),sources.clone(),||false)?;
  donors.publish(key,&index,&sources,p.world,p.source_digest,loan,&cache)?;
 }
 cache.reconcile(tiles.into_iter().enumerate().map(|(i,tile)|Demand{tile,priority:i as u64,required:true,cpu_required:false,gpu_requested:true}))?;
 let mut streamed=None;let mut stream_bytes=0;let mut largest=0;
 let mut fnv=0xcbf29ce484222325u64;let mut reference=fnv;
 fn hash(h:&mut u64,s:&[u8]){for &b in s{*h=(*h^u64::from(b)).wrapping_mul(0x100000001b3);}}
 for _ in 0..3{let ticket=cache.requests()[0];let loan=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).context("R202 captured page cold loan")?;
  let mut b=bytes(ticket.tile)?.with_ground_relief_request(sop_world::ground_relief::Request::Requested);ready(b.fetch_ground_relief(&files,&index));
  let p=b.with_source_ground().with_worker_budget(WorkerBudget::Generated).build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false)?;
  assert!(matches!(&p.physics,Ok(Some(_))));assert!(matches!(&p.ground_relief,Ok(Some(_))));
  if ticket.tile==TileId(52,59){
   let mut check=|streams:&[&[u8]]|->Result<()>{let sizes=streams.iter().map(|s|s.len()).collect::<Vec<_>>();let total=page_prefix::total(&sizes)?;largest=largest.max(total);stream_bytes+=total;
    for s in streams{hash(&mut reference,s);}let mut written=0;
    while written<total{assert!(!page_prefix::complete(&sizes,written));let n=page_prefix::count(&sizes,written,WINDOW)?;assert!(n<=WINDOW&&n%4==0);
     // Production ranges are the exact slices passed to Queue.write_buffer.
     if streams.len()==2{for(i,(at,len))in page_prefix::ranges([sizes[0],sizes[1]],written,n)?.into_iter().enumerate(){hash(&mut fnv,&streams[i][at..at+len]);}}
     else{for(i,(at,len))in page_prefix::ranges([sizes[0],sizes[1],sizes[2]],written,n)?.into_iter().enumerate(){hash(&mut fnv,&streams[i][at..at+len]);}}
     written+=n;
    }assert!(page_prefix::complete(&sizes,written));Ok(())};
   for c in p.chunks.iter(){check(&[bytemuck::cast_slice(&c.vertices),bytemuck::cast_slice(&c.indices)])?;}
   for c in &p.facade_chunks{check(&[bytemuck::cast_slice(&c.geometry.vertices),bytemuck::cast_slice(&c.geometry.attributes),bytemuck::cast_slice(&c.geometry.indices)])?;}
   streamed=Some(ticket);
  }
  let retained=p.cpu_budget_bytes;assert!(cache.finish_prepared(ticket,Ok((p,retained)),loan));
  if ticket.tile!=TileId(52,59){assert!(cache.coarse_ready(ticket,0));}
 }
 assert_eq!(fnv,reference,"all actual attributes/indices/order preserved across stream boundaries");
 assert_eq!(largest,1_603_224);assert_eq!(stream_bytes,7_253_260);
 assert!(stream_bytes+largest>8_600_122);assert!(stream_bytes+WINDOW<=8_600_122);
 for (sizes,offset,limit) in [([4,8],1,4),([4,8],16,4),([4,8],0,3),([3,8],0,4)]{assert!(page_prefix::count(&sizes,offset,limit).is_err());}
 assert!(page_prefix::ranges([4,8],8,8).is_err());assert!(page_prefix::ranges([4,8],1,4).is_err());
 let page=cache.resident(TileId(50,60)).context("actual still-Queued page")?.ticket;assert_eq!(cache.resident(page.tile).unwrap().readiness,sop_world::streaming::Readiness::Queued);
 let filler=cache.reserve_temporary_cpu(cache.cpu_headroom().checked_sub(HEAD).context("R202 baseline fits real prepared owners")?).context("R202 all other captured owners remain paid")?;
 let retained=donors.bytes();let used=cache.counts().cpu_bytes;
 assert!(donors.release_resident_duplicates_for_page(&cache,&index,&sources,&coverage,page,1,BASE).is_none(),"only two complete providers cannot cover exact deficit");
 assert_eq!(donors.bytes(),retained);assert_eq!(cache.counts().cpu_bytes,used);
 let ticket=streamed.unwrap();assert!(cache.coarse_ready(ticket,0));
 let (key,world)=donors.world(&index,&sources,TileId(52,59)).unwrap();let mut weak=Arc::downgrade(world);let alias=world.clone();
 assert!(donors.release_resident_duplicates_for_page(&cache,&index,&sources,&coverage,page,1,BASE).is_none());
 assert!(donors.release_resident_weak(&cache,&index,&sources,&coverage,key,&mut weak));drop(alias);
 let sample=|cache:&Cache<PreparedTile>|{let g=CacheGround{cache,index:&index,coverage:&coverage};tiles[..3].iter().map(|&tile|{let c=centre(tile);assert!(g.ready(c[0],c[1]));(g.height(c[0],c[1]).to_bits(),g.revision(c[0],c[1]))}).collect::<Vec<_>>()};
 let before=sample(&cache);let foreign=Cache::<PreparedTile>::new(Budget::default())?;
 assert!(donors.release_resident_duplicates_for_page(&foreign,&index,&sources,&coverage,page,1,BASE).is_none());
 assert!(donors.release_resident_duplicates_for_page(&cache,&Arc::new((*index).clone()),&sources,&coverage,page,1,BASE).is_none());
 assert!(donors.release_resident_duplicates_for_page(&cache,&index,&sources,&coverage,page,2,BASE).is_none());
 assert_eq!(donors.bytes(),retained);assert_eq!(cache.counts().cpu_bytes,used);
 let loan=donors.release_resident_duplicates_for_page(&cache,&index,&sources,&coverage,page,1,BASE).context("R202 all three actual complete donors cover exact page base")?;
 let reclaimed=retained-donors.bytes();assert!(reclaimed>=BASE-HEAD);assert_eq!(loan.bytes(),BASE);assert_eq!(cache.counts().cpu_bytes,used-reclaimed+BASE);
 assert_eq!(sample(&cache),before);assert!(donors.world(&index,&sources,TileId(50,60)).is_some());assert!(donors.next(&index,&sources,&cache)?.is_none());
 drop(loan);assert_eq!(cache.counts().cpu_bytes,used-reclaimed);drop(filler);
 // Retiring a real complete provider makes the same next() reacquire it.
 cache.reconcile(tiles[1..].iter().enumerate().map(|(i,&tile)|Demand{tile,priority:i as u64,required:true,cpu_required:false,gpu_requested:true}))?;
 assert_eq!(donors.next(&index,&sources,&cache)?.unwrap().tile,TileId(51,59));
 println!("R202 actual52_59 all streams={stream_bytes},largest={largest},window={WINDOW},hash={fnv:x}; exact base={BASE},reclaimed={reclaimed},needed donor retained; no GPU/Scene ACK claim");Ok(())
}

#[test]
#[ignore = "requires genuine Praha data; captured R208 six Source owner CPU/admission case, no GPU acknowledgement claim"]
fn actual_r208_overhead_separates_six_physical_owners_from_page_images()->Result<()>{
    use sop_world::streaming::{Readiness,Ticket};
    let files=Files(PathBuf::from(std::env::var("SOP_SOURCE_DATA")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);let coverage=Coverage::new(&index);
    let mut cache=Cache::<PreparedTile>::new(Budget{tiles:9,jobs:1,cpu_bytes:768*1024*1024,gpu_bytes:512*1024*1024})?;
    // These are ALL six actual physical owners in the immutable failed frame.
    let tiles=[TileId(50,60),TileId(51,59),TileId(51,60),TileId(51,61),TileId(52,59),TileId(52,60)];
    let captured_gpu=[4_752_592,5_263_256,5_755_936,5_652_664,7_253_260,6_791_992];
    let row=|tile|Demand{tile,priority:0,required:true,cpu_required:false,gpu_requested:true};
    cache.reconcile(tiles.into_iter().map(row))?;
    let camera=sop_core::Camera{eye:[-4647.645433654215,128.62028155915044,-1969.6769157313524],target:[-4647.645433654215,28.620281559150445,-1969.6779157313524],up:[0.,0.,-1.],fov:55.,near:1.};
    let view=render_demand::View::overhead(camera,960./640.,1)?;
    assert!(view.matches(1)&&!view.matches(2));
    assert!(view.for_frame(1,true).is_none()&&view.for_frame(2,false).is_none());
    assert!(view.for_frame(1,false).is_some());
    let conservative=view.for_frame(1,true).map_or(row(tiles[0]),|v|v.physical(row(tiles[0])));
    assert!(conservative.required&&conservative.gpu_requested&&!conservative.cpu_required);
    let mut unknown=Vec::with_capacity(32);unknown.extend(tiles.into_iter().map(|t|view.physical(row(t))));
    view.require_visible(&cache,&index,&mut unknown)?;assert!(unknown.iter().all(|d|d.required&&d.gpu_requested),"missing payload/bounds cannot prove invisible");
    let mut bad=camera;bad.target[0]+=1.;assert!(render_demand::View::overhead(bad,1.5,1).is_err());
    assert!(render_demand::View::overhead(camera,1.5,0).is_err());
    let mut receipt=Vec::new();
    for _ in 0..tiles.len(){
        let ticket=cache.requests()[0];let loan=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).context("actual six-page construction paid before allocation")?;
        let mut b=ready(TileBytes::fetch(&files,&index,ticket.tile))?.with_source_ground().with_worker_budget(WorkerBudget::Generated).with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));ready(b.fetch_ground_relief(&files,&index));
        let p=b.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false)?;
        let bytes=p.chunks.iter().map(|c|c.bytes()).sum::<usize>()+p.facade_chunks.iter().map(|c|c.geometry.bytes()).sum::<usize>();
        let at=tiles.iter().position(|t|*t==ticket.tile).unwrap();
        if ticket.tile==TileId(52,59){assert_eq!(bytes,captured_gpu[at],"same complete requested Source page bytes");}
        // The Native CPU producer's byte lengths can differ slightly from the
        // frozen Wasm target. Keep the whole captured bill AND any real larger
        // target allocation paid; never call a smaller target quote a refund.
        let resident=bytes.max(captured_gpu[at]);
        let visible=view.visible(&p,&index);receipt.push((ticket.tile,visible,bytes,captured_gpu[at],p.chunks.len()));
        let cpu=p.cpu_budget_bytes;assert!(cache.finish_prepared(ticket,Ok((p,cpu)),loan));
        if ticket.tile!=TileId(52,59){assert!(cache.coarse_ready(ticket,resident));}
    }
    // The production host takes this PURE current Game camera, rather than
    // reusing the slightly older accepted picture above. No simulation tick.
    let g=CacheGround{cache:&cache,index:&index,coverage:&coverage};
    let mut game=Game::default();game.view=sop_core::play::View::Overhead;
    game.walker.x=-4647.741998269133;game.walker.y=1969.5791072237844;game.walker.h=-2.344679479920212;game.elapsed=117.31666666666129;
    game.walker_support.track(&g,game.walker.x,game.walker.y);
    let before=(game.elapsed,game.walker.x,game.walker.y,game.walker.h,game.collisions);
    let current=game.camera(&g,0.);
    assert_eq!((game.elapsed,game.walker.x,game.walker.y,game.walker.h,game.collisions),before);
    assert_eq!((current.eye[0],current.target[0]),(game.walker.x,game.walker.x));assert_eq!(current.eye[1]-current.target[1],100.);
    let current=render_demand::View::overhead(current,1.5,1)?;
    for r in cache.residents(){assert_eq!(current.visible(r.payload.as_ref().unwrap(),&index),view.visible(r.payload.as_ref().unwrap(),&index));}
    let view=current;
    // Keep ALL other frozen R208 CPU owners paid beside the actual target-sized
    // six prepared pages; do not turn a render-role change into a CPU refund.
    let other=cache.reserve_temporary_cpu(547_979_238).context("captured complete other CPU-owner bill")?;
    assert!(cache.cpu_headroom()+40_768_872>=WorkerBudget::SourceSupport.bytes()+64*1024,"same captured UNUSED shape allowance covers a complete support worker/result; no lending performed by this case");
    let external=cache.reserve_temporary_gpu(502_674_586).context("ALL actual material/actor/foreground owners stay funded")?;
    assert_eq!(cache.gpu_limit(),34_196_326);
    let head_before=cache.gpu_limit()-cache.counts().gpu_bytes;assert!(head_before<=5_979_886);
    let missing=cache.resident(TileId(52,59)).unwrap().ticket;
    assert!(!cache.reserve_upload(missing,7_253_260+1024*1024),"the actual full required-page invoice must still refuse");
    let cpu_before=cache.counts().cpu_bytes;
    let mut demand=Vec::with_capacity(32);demand.extend(tiles.into_iter().map(|t|view.physical(row(t))));
    demand.push(row(TileId(50,60))); // SAME actual occupied176/player foreground.
    view.require_visible(&cache,&index,&mut demand)?;cache.reconcile(demand)?;
    assert_eq!(cache.counts().cpu_bytes,cpu_before);assert_eq!(cache.residents().count(),6);
    let r=cache.resident(missing.tile).unwrap();assert!(r.cpu_required()&&!r.required()&&!r.gpu_requested()&&r.readiness==Readiness::Collision);
    assert!(!cache.playable(missing.tile));
    let world=grounds::resident_support(&cache,&index,&sources,missing).context("real complete resident CPU World independently of image")?;
    let at=[-4305.772029160207,1914.9483716423583];assert_eq!(coverage.at(at),Some(missing.tile));
    assert!(world.height(at[0],at[1]).is_finite());let ground_bits=world.height(at[0],at[1]).to_bits();
    assert!(!CacheGround{cache:&cache,index:&index,coverage:&coverage}.ready(at[0],at[1]),"generic Coarse/page readiness remains strict");
    assert!(grounds::resident_support(&cache,&index,&sources,Ticket{generation:missing.generation+1,..missing}).is_none());
    assert!(grounds::resident_support(&cache,&Arc::new((*index).clone()),&sources,missing).is_none());
    let foreign_sources=Arc::new(ready(TileSources::fetch(&files))?);assert!(grounds::resident_support(&cache,&index,&foreign_sources,missing).is_none());drop(foreign_sources);
    // Retire only rows with NO image demand. Tokens stand for actual retained
    // old Queue owners here; the runtime releases these only at real ACK.
    let retiring=cache.residents().filter(|r|!r.gpu_requested()&&r.gpu_bytes!=0).map(|r|r.ticket).collect::<Vec<_>>();
    let mut credits=Vec::new();for t in retiring{credits.push(cache.retire_render(t)?);}
    assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,head_before,"retired handles/Queue bytes cannot supply future refunds");
    let held=credits.iter().map(|c|c.bytes()).sum::<usize>();drop(credits);
    assert_eq!(cache.gpu_limit()-cache.counts().gpu_bytes,head_before+held);
    assert_eq!(cache.counts().required_missing,0);
    // A real change of view re-requests the SAME ticket/image. No collision,
    // actor, input or World is replaced to obtain GPU admission.
    let mut changed=camera;changed.eye[0]=at[0];changed.target[0]=at[0];changed.eye[2]=-at[1]+0.001;changed.target[2]=-at[1];
    let changed=render_demand::View::overhead(changed,1.5,1)?;
    let mut demand=Vec::with_capacity(32);demand.extend(tiles.into_iter().map(|t|changed.physical(row(t))));
    demand.push(row(missing.tile));changed.require_visible(&cache,&index,&mut demand)?;cache.reconcile(demand)?;
    assert_eq!(cache.resident(missing.tile).unwrap().ticket,missing);assert!(cache.resident(missing.tile).unwrap().required());
    let needed=cache.residents().filter(|r|r.required()&&r.readiness==Readiness::Collision).map(|r|{let i=tiles.iter().position(|t|*t==r.ticket.tile).unwrap();(r.ticket,captured_gpu[i])}).collect::<Vec<_>>();
    assert_eq!(cache.counts().required_missing,needed.len());assert!(needed.iter().any(|(t,_)|*t==missing));assert!(!cache.playable(missing.tile));
    let retiring=cache.residents().filter(|r|!r.gpu_requested()&&r.gpu_bytes!=0).map(|r|r.ticket).collect::<Vec<_>>();for t in retiring{drop(cache.retire_render(t)?);}
    let joint=needed.iter().map(|(_,b)|b).sum::<usize>()+1024*1024;
    assert!(joint<=cache.gpu_limit()-cache.counts().gpu_bytes,"ALL new visible owners plus the real one-page Queue window must fit");
    for (ticket,bytes) in &needed{
        assert!(cache.reserve_upload(*ticket,*bytes+1024*1024),"same whole resident+window must fit before first prefix");
        assert!(!cache.playable(ticket.tile));assert!(cache.coarse_ready(*ticket,*bytes)); // CPU-only publication fixture, not GPU ACK evidence.
    }
    assert_eq!(cache.counts().required_missing,0);
    let g=CacheGround{cache:&cache,index:&index,coverage:&coverage};assert!(g.ready(at[0],at[1]));assert_eq!(g.height(at[0],at[1]).to_bits(),ground_bits);
    assert_eq!(cache.counts().cpu_bytes,cpu_before);
    println!("R208 actual six pages={receipt:?}, cpu={cpu_before}, externalGPU={}, pageBudget={}, oldGPUShortfall=2321950, retiredPaid={held}, newVisible={needed:?}, joint={joint}; same-ticket camera upgrade; no GPU/Scene ACK claim",external.bytes(),cache.gpu_limit());
    cache.reconcile([])?;drop(external);assert_eq!(cache.counts().cpu_bytes,other.bytes());drop(other);assert_eq!(cache.counts().cpu_bytes,0);assert_eq!(cache.counts().gpu_bytes,0);Ok(())
}

#[cfg(not(target_arch="wasm32"))]
#[test]
#[ignore = "requires SOP_NATIVE_PUBLIC and SOP_NATIVE_FACADE_CACHE genuine Ujezd inputs"]
fn actual_native_dense_chimney_packet_seals_ir_before_retained_tail() -> Result<()> {
    let public=PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").context("actual public root")?);
    let files=Files(public.join("data/ujezd_now"));
    let facades=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_FACADE_CACHE").context("actual facade cache")?));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(TileSources::fetch(&files))?);
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
    let id=TileId(2,2);
    let prepare=|capture,cancel:bool|->Result<PreparedTile>{
        let mut b=ready(TileBytes::fetch(&files,&index,id))?.with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49).with_roof_clutter(true)
            .with_standing_request(sop_world::standing_trees::Request::Requested).with_land_use_request(sop_world::land_use::Request::Requested)
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested).with_static_tram_request(sop_world::static_tram::Request::Requested)
            .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        ready(b.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false))?;
        ready(b.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));ready(b.fetch_ground_relief(&files,&index));
        ready(b.fetch_landmarks(&Files(public.clone()),&index,&sources,&[]))?;ready(b.fetch_facades(&facades,&files));
        b.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],Some(catalogue.clone()),capture,||cancel)
    };
    let budget=Budget{cpu_bytes:2*1024*1024*1024,..Budget::default()};let mut cache=Cache::new(budget)?;
    // Exact R227 current non-target/worker remainder remains paid, not future credit.
    let other=cache.reserve_temporary_cpu(1_182_942_877-402_653_184-95_549_053).context("captured other current owners")?;
    cache.reconcile([Demand{tile:id,priority:0,required:false,cpu_required:true,gpu_requested:false}])?;
    let ticket=cache.requests()[0];let loan=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("old construction paid")?;
    let old=prepare(true,false)?;let old_cpu=old.cpu_budget_bytes;assert!(cache.finish_prepared(ticket,Ok((old,old_cpu)),loan));
    let before=cache.counts().cpu_bytes;let old_world=Arc::downgrade(&cache.resident(id).unwrap().payload.as_ref().unwrap().world);
    let worker=cache.reserve_temporary_cpu(WorkerBudget::Maximum.bytes()).context("candidate construction paid")?;
    let key=cache.begin_replacement(ticket,0).context("same live old ticket")?;
    let candidate=prepare(true,false)?;assert!(candidate.cpu_budget_bytes<=sop_world::tile_job::physics_budget::RETAINED_BYTES);
    let ir=candidate.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("complete sealed IR")?;
    ir.check_world(&index,&candidate.world,id,candidate.source_digest)?;
    let foreign=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    assert!(ir.check_world(&foreign,&candidate.world,id,candidate.source_digest).is_err());
    let mut stale=candidate.source_digest;stale[0]^=1;assert!(ir.check_world(&index,&candidate.world,id,stale).is_err());
    let old=cache.resident(id).unwrap().payload.as_ref().unwrap();assert_eq!(candidate.source_digest,old.source_digest);
    assert_eq!(candidate.chunks.len(),old.chunks.len());assert_eq!(candidate.facade_chunks.len(),old.facade_chunks.len());
    let vertices=|a:&[sop_world::Vertex],b:&[sop_world::Vertex]|a.iter().map(|v|(v.position,v.normal,v.color,v.uv)).eq(b.iter().map(|v|(v.position,v.normal,v.color,v.uv)));
    for(a,b)in candidate.chunks.iter().zip(old.chunks.iter()){assert!(a.indices==b.indices,"same ordered captured render indices");assert!(vertices(&a.vertices,&b.vertices));assert_eq!((a.bounds,a.visibility,a.double_sided),(b.bounds,b.visibility,b.double_sided));}
    for(a,b)in candidate.facade_chunks.iter().zip(old.facade_chunks.iter()){assert_eq!(a.family,b.family);assert!(a.geometry.indices==b.geometry.indices,"same ordered captured facade indices");assert!(vertices(&a.geometry.vertices,&b.geometry.vertices));assert!(a.geometry.attributes.iter().map(|a|(a.facade,a.detail,a.sky)).eq(b.geometry.attributes.iter().map(|a|(a.facade,a.detail,a.sky))));}
    cache.check_reserved_replacement(&key,candidate.cpu_budget_bytes,0,&worker)?;
    assert!(cache.reserve_temporary_cpu(cache.cpu_limit()).is_none());assert!(prepare(true,true).is_err());
    let candidate_cpu=candidate.cpu_budget_bytes;let stats=ir.stats();let held=ir.clone();let escaped=Arc::downgrade(&candidate.world);
    assert!(cache.cancel_replacement(&key));drop(candidate);assert!(escaped.upgrade().is_some());assert_eq!(cache.resident(id).unwrap().ticket,ticket);
    assert_eq!(cache.counts().cpu_bytes,before+worker.bytes());drop(held);assert!(escaped.upgrade().is_none());drop(worker);assert_eq!(cache.counts().cpu_bytes,before);assert!(old_world.upgrade().is_some());
    cache.reconcile([])?;assert!(old_world.upgrade().is_none());assert_eq!(cache.counts().cpu_bytes,other.bytes());drop(other);assert_eq!(cache.counts().cpu_bytes,0);
    println!("Native2_2 retained={candidate_cpu}/{} IR={stats:?}; old={old_cpu}, current/worker/cancel/last-drop paid",sop_world::tile_job::physics_budget::RETAINED_BYTES);Ok(())
}
