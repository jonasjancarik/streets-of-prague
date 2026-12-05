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
