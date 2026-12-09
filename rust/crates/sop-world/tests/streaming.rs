use anyhow::{Result, bail};
use sop_world::{
    MapIndex,
    streaming::{Budget, Cache, Coverage, Demand, Readiness, TileId},
    tile_job::TileBytes,
};
use std::{path::PathBuf, sync::Arc};

fn demand(i: u32, required: bool) -> Demand {
    Demand { cpu_required: false, gpu_requested: true,
        tile: TileId(i32::try_from(i).unwrap(), 0),
        priority: i as u64,
        required,
    }
}
fn cache() -> Cache<&'static str> {
    Cache::new(Budget {
        tiles: 3,
        jobs: 2,
        cpu_bytes: 100,
        gpu_bytes: 100,
    })
    .unwrap()
}
#[test]
fn completed_phase_returns_only_unused_same_owner_cpu_credit(){
    let c=cache();let foreign=cache();let mut phase=c.reserve_temporary_cpu(80).unwrap();
    assert!(c.owns_temporary_cpu(&phase));assert!(!foreign.owns_temporary_cpu(&phase));assert_eq!(c.counts().cpu_bytes,80);
    assert!(phase.shrink_to(81).is_err());assert_eq!(phase.bytes(),80);assert_eq!(c.counts().cpu_bytes,80);
    phase.shrink_to(30).unwrap();assert_eq!(phase.bytes(),30);assert_eq!(c.counts().cpu_bytes,30);assert!(c.owns_temporary_cpu(&phase));
    let worker=c.reserve_temporary_cpu(70).unwrap();assert_eq!(c.counts().cpu_bytes,100);
    phase.shrink_to(30).unwrap();assert_eq!(c.counts().cpu_bytes,100);
    drop(phase);assert_eq!(c.counts().cpu_bytes,70);drop(worker);assert_eq!(c.counts().cpu_bytes,0);assert_eq!(foreign.counts().cpu_bytes,0);
}
#[test]
fn optional_retained_output_transfers_actual_worker_credit_without_double_payment(){
    use sop_world::streaming::{TemporaryCpu,Ticket};
    const LIMIT:usize=2*1024*1024*1024;
    const CURRENT:usize=2_077_260_342;
    const WORKER:usize=64*1024*1024;
    const OUTPUT:usize=4_943_268+2*std::mem::size_of::<usize>()+64;
    let mut c=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:LIMIT,gpu_bytes:100}).unwrap();
    c.reconcile([demand(0,true)]).unwrap();let ticket=c.requests()[0];
    assert!(c.finish(ticket,Ok(("actual retained base",CURRENT))));
    let phase=Arc::new(c.reserve_temporary_cpu(WORKER).unwrap());
    let slot=Arc::downgrade(&phase);let child=phase.clone();
    let phase=Arc::try_unwrap(phase).err().unwrap();
    assert_eq!(c.counts().cpu_bytes,CURRENT+WORKER,"live child/parent aliases retain the SAME charged loan");
    drop(child);
    let mut phase:TemporaryCpu=Arc::try_unwrap(phase).ok().unwrap();
    assert!(slot.upgrade().is_none(),"a Weak optional slot does not prevent exclusive joined handoff");
    assert!(!c.add_fine_cpu_bytes(ticket,OUTPUT),"the actual reconstructed footprint cannot pay retained output twice");
    let before=(c.counts().cpu_bytes,phase.bytes(),c.resident(ticket.tile).unwrap().cpu_bytes);
    let stale=Ticket{generation:ticket.generation+1,..ticket};
    assert!(!c.add_fine_cpu_from_permit(stale,OUTPUT,&mut phase));
    assert!(!c.add_fine_cpu_from_permit(ticket,WORKER+1,&mut phase));
    let foreign=cache();let mut wrong=foreign.reserve_temporary_cpu(OUTPUT.min(80)).unwrap();
    assert!(!c.add_fine_cpu_from_permit(ticket,1,&mut wrong));
    assert_eq!((c.counts().cpu_bytes,phase.bytes(),c.resident(ticket.tile).unwrap().cpu_bytes),before,"refused preparation leaves both real owners unchanged");
    assert_eq!(wrong.bytes(),80);
    assert!(c.add_fine_cpu_from_permit(ticket,OUTPUT,&mut phase));
    assert_eq!((c.counts().cpu_bytes,phase.bytes(),c.resident(ticket.tile).unwrap().cpu_bytes),(CURRENT+WORKER,WORKER-OUTPUT,CURRENT+OUTPUT));
    assert_eq!(c.resident(ticket.tile).unwrap().readiness,Readiness::Collision);
    assert_eq!(c.resident(ticket.tile).unwrap().payload,Some("actual retained base"));
    // The Native rollback destroys its rejected candidate bank first; release
    // only its newly resident invoice, while the unused worker stays charged.
    assert!(c.release_fine_cpu_bytes(ticket,OUTPUT));
    assert_eq!(c.counts().cpu_bytes,CURRENT+WORKER-OUTPUT);
    drop(phase);assert_eq!(c.counts().cpu_bytes,CURRENT);
    let mut queued=cache();queued.reconcile([demand(0,true)]).unwrap();let at=queued.resident(sop_world::streaming::TileId(0,0)).unwrap().ticket;
    let mut loan=queued.reserve_temporary_cpu(20).unwrap();
    assert!(!queued.add_fine_cpu_from_permit(at,10,&mut loan));assert_eq!(loan.bytes(),20);assert_eq!(queued.counts().cpu_bytes,20);
}
#[test]
fn subsystem_reservation_precedes_claim_without_blocking_ordinary_world_jobs() {
    let mut c = cache();
    c.reconcile([demand(0, true), demand(1, false), demand(2, false)])
        .unwrap();
    let block = c.reserve_temporary_cpu(100).unwrap();
    let work = c.requests_admitted(0, |cache, ticket| {
        ticket.tile != TileId(0, 0) || cache.reserve_temporary_cpu(1).is_some()
    });
    assert_eq!(
        work.iter().map(|t| t.tile).collect::<Vec<_>>(),
        [TileId(1, 0), TileId(2, 0)]
    );
    assert_eq!(
        c.resident(TileId(0, 0)).unwrap().readiness,
        Readiness::Queued
    );
    assert_eq!(c.counts().pending_jobs, 2);
    drop(block);
    for ticket in work {
        assert!(c.finish(ticket, Ok(("actual ordinary world", 1))));
    }
    let mut permit = None;
    let work = c.requests_admitted(0, |cache, _| {
        permit = cache.reserve_temporary_cpu(10);
        permit.is_some()
    });
    assert_eq!(work.len(), 1);
    assert_eq!(work[0].tile, TileId(0, 0));
    assert_eq!(
        c.resident(TileId(0, 0)).unwrap().readiness,
        Readiness::Loading
    );
    assert_eq!(
        c.counts().cpu_bytes,
        12,
        "subsystem permit must already be held when Loading is published"
    );
    drop(permit);
}
#[test]
fn fine_worker_pins_remain_charged_after_retirement_and_release_on_drop() {
    let mut c = cache();
    c.reconcile([demand(0, true)]).unwrap();
    let old = c.requests()[0];
    assert!(c.finish(old, Ok(("home", 40))));
    let pin = c.reserve_temporary_cpu(50).unwrap();
    assert_eq!(c.counts().cpu_bytes, 90);
    assert!(c.reserve_temporary_cpu(11).is_none());
    assert_eq!(c.reconcile([demand(1, true)]).unwrap(), [old]);
    assert_eq!(c.counts().cpu_bytes, 50);
    let fresh = c.requests()[0];
    assert!(c.finish(fresh, Ok(("too large while worker still owns pin", 60))));
    assert_eq!(c.resident(fresh.tile).unwrap().readiness, Readiness::Failed);
    std::thread::spawn(move || drop(pin)).join().unwrap();
    assert_eq!(c.counts().cpu_bytes, 0);
    assert!(c.retry(fresh.tile));
    let fresh = c.requests()[0];
    assert!(c.finish(fresh, Ok(("home", 60))));
    assert!(c.add_fine_cpu_bytes(fresh, 40));
    assert!(!c.add_fine_cpu_bytes(fresh, 1));
    assert!(!c.add_fine_cpu_bytes(old, 0));
    assert_eq!(c.counts().cpu_bytes, 100);
}
#[test]
fn fine_workers_share_the_original_tile_job_limit() {
    let mut c = cache();
    c.reconcile([demand(0, true), demand(1, false), demand(2, false)])
        .unwrap();
    assert_eq!(c.requests_with_external_jobs(1).len(), 1);
    assert!(c.requests_with_external_jobs(1).is_empty());
    assert_eq!(c.counts().pending_jobs, 1);
}
#[test]
fn pending_uploads_consume_budget_and_device_reset_keeps_collision() {
    let mut c = cache();
    c.reconcile([demand(0, true), demand(1, true)]).unwrap();
    let jobs = c.requests();
    for t in &jobs {
        assert!(c.finish(*t, Ok(("tile", 10))));
    }
    assert!(c.reserve_upload(jobs[0], 70));
    assert!(!c.reserve_upload(jobs[1], 40));
    assert!(!c.playable(jobs[0].tile));
    assert!(c.coarse_ready(jobs[0], 70));
    assert!(c.fine_ready(jobs[0], 10));
    assert_eq!(c.counts().gpu_bytes, 80);
    c.reset_render();
    assert_eq!(c.counts().gpu_bytes, 0);
    assert_eq!(c.counts().collision_ready, 2);
    assert!(!c.playable(jobs[0].tile));
    assert!(c.reserve_upload(jobs[1], 100));
    assert!(c.coarse_ready(jobs[1], 100));
}

#[test]
fn streamed_collision_has_no_artificial_tile_border() {
    let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[20,10],"origin":[10,0],"tile":10,"cols":2,"rows":1,"tiles":[[0,0,0],[1,0,0]],"terrain":{"n":2,"step":10}}"#).unwrap());
    let mut worlds = Vec::new();
    for i in 0..2 {
        let x = i as f64 * 10. - 10.;
        let m = sop_world::TileMetadata::decode(
            serde_json::json!({"i":i,"j":0,"box":[x,0.,x+10.,10.]})
                .to_string()
                .as_bytes(),
            &index,
            i,
            0,
        )
        .unwrap();
        let grid = sop_world::HeightGrid {
            n: 2,
            step: 10.,
            heights: vec![1.; 4],
            labels: None,
        };
        worlds.push(
            sop_world::bounded::World::streamed_tile(
                index.clone(),
                sop_world::bounded::Tile { metadata: m, grid },
                sop_world::Mesh::default(),
                0,
                0,
            )
            .unwrap(),
        );
    }
    assert!(!worlds[0].blocked(-0.01, 5.));
    assert!(!worlds[1].blocked(0., 5.));
    assert_eq!(worlds[0].ground(0., 5.), worlds[1].ground(0., 5.));
}

#[test]
fn teleport_rejects_stale_completion_and_preserves_job_backpressure() {
    let mut c = cache();
    c.reconcile([demand(0, true), demand(1, false)]).unwrap();
    let old = c.requests();
    assert_eq!(old.len(), 2);
    assert_eq!(c.reconcile([demand(10, true)]).unwrap().len(), 2);
    assert!(c.requests().is_empty()); // cancelled jobs still occupy worker slots
    assert!(!c.finish(old[0], Ok(("stale", 10))));
    let fresh = c.requests()[0];
    assert_eq!(fresh.tile, TileId(10, 0));
    assert!(c.finish(fresh, Ok(("current", 10))));
    assert!(!c.finish(old[1], Ok(("also stale", 10))));
    assert_eq!(c.counts().stale_results, 2);
    assert_eq!(c.resident(TileId(10, 0)).unwrap().payload, Some("current"));
    assert!(!c.playable(TileId(10, 0))); // collision alone never opens required ground
    assert!(c.coarse_ready(fresh, 20));
    assert!(c.playable(TileId(10, 0)));
    assert!(c.fine_ready(fresh, 5));
    assert_eq!(c.counts().gpu_bytes, 25);
    assert!(!c.coarse_ready(old[0], 1));
}

#[test]
fn revisiting_same_tile_never_accepts_previous_generation() {
    let mut c = cache();
    c.reconcile([demand(0, true)]).unwrap();
    let old = c.requests()[0];
    c.reconcile([demand(1, true)]).unwrap();
    c.reconcile([demand(0, true)]).unwrap();
    let new = c.requests()[0];
    assert_ne!(old, new);
    assert!(!c.finish(old, Ok(("old", 1))));
    assert!(c.finish(new, Ok(("new", 1))));
    assert!(!c.fine_ready(old, 1));
    assert!(c.coarse_ready(new, 10));
    assert_eq!(c.counts().required_missing, 0);
}

#[test]
fn readiness_budgets_failures_retry_and_retirement_are_separate() {
    let mut c = cache();
    c.reconcile([demand(0, true), demand(1, false)]).unwrap();
    let jobs = c.requests();
    assert!(c.finish(jobs[0], Ok(("tile", 60))));
    assert!(c.finish(jobs[1], Ok(("too large", 60))));
    assert_eq!(c.counts().failed, 1);
    assert_eq!(c.counts().cpu_bytes, 60);
    assert!(!c.coarse_ready(jobs[0], 101));
    assert_eq!(c.counts().required_missing, 1);
    assert!(c.coarse_ready(jobs[0], 90));
    assert!(!c.fine_ready(jobs[0], 11));
    assert_eq!(
        c.resident(TileId(0, 0)).unwrap().readiness,
        Readiness::Coarse
    );
    c.reconcile([demand(1, true)]).unwrap();
    assert_eq!(c.counts().gpu_bytes, 0);
    assert!(c.retry(TileId(1, 0)));
    let job = c.requests()[0];
    assert!(c.finish(job, Err(anyhow::anyhow!("404 missing tile"))));
    assert!(
        c.resident(job.tile)
            .unwrap()
            .error
            .as_ref()
            .unwrap()
            .contains("404")
    );
    assert!(c.retry(job.tile));
    let job = c.requests()[0];
    assert!(c.finish(job, Ok(("recovered", 60))));
    assert!(c.coarse_ready(job, 60));
    assert_eq!(c.counts().required_missing, 0);
}

#[test]
fn required_priority_duplicates_and_failed_reconcile_preserve_playable_set() {
    let mut c = cache();
    let mut far = demand(9, true);
    far.priority = 999;
    c.reconcile([
        demand(0, false),
        demand(0, true),
        far,
        demand(2, false),
        demand(3, false),
    ])
    .unwrap();
    assert_eq!(c.counts().wanted, 3);
    let jobs = c.requests();
    assert_eq!(jobs[0].tile, TileId(0, 0));
    assert_eq!(jobs[1].tile, TileId(9, 0));
    assert!(c.reconcile((0..4).map(|i| demand(i, true))).is_err());
    assert!(c.resident(TileId(9, 0)).is_some());
}

fn index() -> MapIndex {
    MapIndex::decode(br#"{"format":2,"area":"test","built":"fixture","size":[110,100],"origin":[50,50],"tile":100,"cols":2,"rows":1,"tiles":[[0,0,0],[1,0,0]],"terrain":{"n":2,"step":100}}"#).unwrap()
}
#[test]
fn camera_and_prediction_demand_respect_partial_bounds_and_missing_tiles() {
    let coverage = Coverage::new(&index());
    assert_eq!(coverage.at([-50., -50.]), Some(TileId(0, 0)));
    assert_eq!(coverage.at([59.99, 49.99]), Some(TileId(1, 0)));
    for point in [[60., 0.], [-50.01, 0.], [0., 50.], [f64::NAN, 0.]] {
        assert_eq!(coverage.at(point), None);
    }
    let d = coverage
        .demand([-40., 0.], [55., 0.], [20., 0.], 2)
        .unwrap();
    assert!(d.iter().any(|d| d.tile == TileId(1, 0)));
    assert!(coverage.demand([0., 0.], [0., 0.], [0., 0.], 9).is_err());
}

struct Files(PathBuf);
impl sop_world::AssetSource for Files {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(path))?)
    }
}
// Futures here contain only immediate fixture reads; production scheduling belongs
// to each host, not to sop-world or a mandatory native executor dependency.
fn immediate<F: std::future::Future>(future: F) -> F::Output {
    let mut f = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(x) => x,
        _ => panic!("fixture read unexpectedly pending"),
    }
}
#[test]
fn real_tile_build_is_owned_seam_safe_and_missing_payload_fails() -> Result<()> {
    let source =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        source.0.join("index.json"),
    )?)?);
    let bytes = immediate(TileBytes::fetch(&source, &index, TileId(2, 1)))?;
    let prepared = bytes.build(index.clone())?;
    assert!(
        prepared.sound.is_err(),
        "missing effective inputs became ready sound geometry"
    );
    let sources = Arc::new(sop_world::tile_sources::TileSources::decode(None)?);
    let ready = immediate(TileBytes::fetch(&source, &index, TileId(2, 1)))?
        .build_with_sources(index.clone(), Some(sources.clone()))?;
    let sound = ready.sound.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
    assert!(sound.retained_bytes() > 0);
    assert!(ready.cpu_budget_bytes > prepared.cpu_budget_bytes);
    assert!(Arc::ptr_eq(
        ready.source_context.as_ref().unwrap(),
        &sources
    ));
    let w = &prepared.world;
    let b = w.bounds;
    assert_eq!(w.tiles.len(), 1);
    assert!(
        prepared
            .chunks
            .iter()
            .map(|c| c.indices.len())
            .sum::<usize>()
            > 10_000
    );
    assert!(prepared.cpu_budget_bytes > w.retained_bytes()?);
    assert!(w.terrain_triangles > 0 && w.building_triangles > 0 && w.surface_triangles > 0);
    // There are no orange MVP perimeter panels in a streamed tile.
    assert!(
        !prepared
            .chunks
            .iter()
            .flat_map(|c| &c.vertices)
            .any(|v| v.color == [0.8, 0.40, 0.025])
    );
    assert!(w.ground(b[0] + 1., b[1] + 1.).is_finite());
    struct Missing;
    impl sop_world::AssetSource for Missing {
        async fn read(&self, _: &str) -> Result<Vec<u8>> {
            bail!("missing payload")
        }
    }
    assert!(immediate(TileBytes::fetch(&Missing, &index, TileId(2, 1))).is_err());
    Ok(())
}

#[test]
fn optional_bank_charges_preserve_readiness_and_bound_release() {
    let mut c = cache();
    c.reconcile([demand(0, true)]).unwrap();
    let t = c.requests()[0];
    assert!(c.finish(t, Ok(("actual retained base", 60))));
    assert!(c.add_fine_cpu_bytes(t, 20));
    assert!(!c.add_fine_gpu_bytes(t, 1));
    assert!(c.coarse_ready(t, 60));
    assert!(c.add_fine_gpu_bytes(t, 20));
    assert_eq!(c.resident(t.tile).unwrap().readiness, Readiness::Coarse);
    assert!(c.fine_ready(t, 10));
    assert!(c.add_fine_gpu_bytes(t, 10));
    assert!(!c.add_fine_gpu_bytes(t, 1));
    assert_eq!(c.resident(t.tile).unwrap().readiness, Readiness::Fine);
    assert!(!c.release_fine_gpu_bytes(t, 101));
    assert!(!c.release_fine_cpu_bytes(t, 81));
    assert_eq!(c.counts().gpu_bytes, 100);
    assert_eq!(c.counts().cpu_bytes, 80);
    assert!(c.release_fine_gpu_bytes(t, 30));
    assert!(c.release_fine_cpu_bytes(t, 20));
    assert_eq!(c.counts().gpu_bytes, 70);
    assert_eq!(c.counts().cpu_bytes, 60);
    assert_eq!(c.resident(t.tile).unwrap().readiness, Readiness::Fine);
    c.reset_render();
    assert!(!c.release_fine_gpu_bytes(t, 1));
    assert_eq!(c.counts().gpu_bytes, 0);
    assert_eq!(c.counts().cpu_bytes, 60);
    c.reconcile([]).unwrap();
    assert!(!c.release_fine_cpu_bytes(t, 0));
    assert!(!c.release_fine_gpu_bytes(t, 0));
}

#[test]
fn exclusive_cpu_transfer_keeps_aggregate_paid_and_rejects_foreign_or_excess(){
    let c=cache();let foreign=cache();let mut scene=c.reserve_temporary_cpu(70).unwrap();let mut worker=c.reserve_temporary_cpu(30).unwrap();
    let mut other=foreign.reserve_temporary_cpu(1).unwrap();
    assert!(scene.move_bytes_to(&mut other,1).is_err());
    assert!(scene.move_bytes_to(&mut worker,71).is_err());
    assert_eq!((scene.bytes(),worker.bytes(),other.bytes()),(70,30,1));
    scene.move_bytes_to(&mut worker,20).unwrap();assert_eq!((scene.bytes(),worker.bytes(),c.counts().cpu_bytes),(50,50,100));
    worker.move_bytes_to(&mut scene,20).unwrap();assert_eq!((scene.bytes(),worker.bytes(),c.counts().cpu_bytes),(70,30,100));
    drop(worker);assert_eq!(c.counts().cpu_bytes,70);drop(scene);assert_eq!(c.counts().cpu_bytes,0);
    assert_eq!(foreign.counts().cpu_bytes,1);
}
