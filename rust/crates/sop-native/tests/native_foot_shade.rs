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
