#![allow(dead_code)] // Standalone production-child lifetime carrier; no GPU/device.
#[path = "../src/native_water_banks.rs"]
mod native_water_banks;
#[path = "../src/native_water_jobs.rs"]
mod native_water_jobs;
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
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("immediate real file input"),
    }
}
#[test]
#[ignore = "actual Source Home/weir ownership, cancel/ack and SourceAux accounting; no game/GPU"]
fn actual_water_cancel_ack_replace_and_complete_weir_pair() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let mut banks = native_water_banks::State::default();
    banks.frame(&index, [94., 20., 19.], false, 0.5, None)?;
    assert_eq!(banks.last_control, [0., banks.last_control[1], 0., 0.5]);
    banks.frame(&index, [94., 20., 19.], true, 0.5, None)?;
    assert_eq!(banks.last_control[2], 1.);
    assert!(
        banks
            .last_control
            .into_iter()
            .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
    );
    assert!(banks.retained_bytes() < 2048);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let mut cache = Cache::new(Budget {
        tiles: 49,
        jobs: 2,
        cpu_bytes: 768 * 1024 * 1024,
        gpu_bytes: 512 * 1024 * 1024,
    })?;
    let mut demands = Vec::new();
    let mut home = None;
    let mut weak = None;
    for id in [TileId(2, 1), TileId(3, 3)] {
        let p = ready(TileBytes::fetch(&files, &index, id))?
            .with_static_tram_request(sop_world::static_tram::Request::Requested)
            .build_with_sources_and_coverage_and_bins(
                index.clone(),
                Some(sources.clone()),
                &[],
                None,
                || false,
            )?;
        let bytes = p.cpu_budget_bytes;
        if id == TileId(2, 1) {
            weak = Some(Arc::downgrade(&p.world));
        }
        demands.push(Demand { cpu_required: false, gpu_requested: true,
            tile: id,
            priority: 0,
            required: true,
        });
        cache.reconcile(demands.iter().copied())?;
        let t = cache.requests()[0];
        assert_eq!(t.tile, id);
        assert!(cache.finish(t, Ok((p, bytes))));
        if id == TileId(2, 1) {
            home = Some(t);
        }
    }
    let t = home.unwrap();
    let base = cache.counts().cpu_bytes;
    let mut state = native_water_jobs::State::new()?;
    state.reconcile(&mut cache, None)?;
    let status = state.status();
    assert_eq!(status["source_tiles"], 2);
    assert!(
        status["tiles"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["error"].is_null() && !r["ready"].as_bool().unwrap())
    );
    let old = native_water_jobs::OwnerStamp::new(
        t,
        cache.resident(t.tile).unwrap().payload.as_ref().unwrap(),
    );
    let first = state.next_work(&cache, 0, Some(t))?.context("actual Home worker")?;
    let stale = first.key();
    assert!(cache.counts().cpu_bytes > base);
    state.cancel_all();
    assert_eq!(state.pending_jobs(), 1);
    assert!(state.next_work(&cache, 0, None)?.is_none());
    assert!(!state.complete(first.run(), &mut cache)?);
    assert_eq!(state.pending_jobs(), 0);
    assert_eq!(cache.counts().cpu_bytes, base);
    state.before_replace(&old, &mut cache, None)?;
    let second = state.next_work(&cache, 0, None)?.context("actual retry worker")?;
    assert!(
        state
            .worker_failed(&stale, "foreign old failure".into())
            .is_err()
    );
    assert_eq!(state.pending_jobs(), 1);
    assert!(state.complete(second.run(), &mut cache)?);
    let cpu = state.status()["cpu_bytes"].as_u64().unwrap() as usize;
    assert!(cpu > 0 && cpu <= sop_world::mapped_water::OUTPUT_BYTES);
    assert_eq!(cache.counts().cpu_bytes, base + cpu);
    let weir_work = state
        .next_work(&cache, 0, None)?
        .context("genuine whole weir pair worker")?;
    assert!(state.complete(weir_work.run(), &mut cache)?);
    let total = state.status()["cpu_bytes"].as_u64().unwrap() as usize;
    assert!(total > cpu);
    cache.reset_render();
    state.reset_render();
    assert_eq!(cache.counts().cpu_bytes, base + total);
    state.before_replace(&old, &mut cache, None)?;
    assert_eq!(cache.counts().cpu_bytes, base + total - cpu);
    cache.reconcile([])?;
    state.reconcile(&mut cache, None)?;
    assert_eq!(cache.counts().cpu_bytes, 0);
    assert!(weak.unwrap().upgrade().is_none());
    eprintln!(
        "WATER lifetime exact_aux={cpu} whole_pair_ready=true cancel_ack=true stale_rejected=true reset_cpu_retained=true retired_pin=false"
    );
    Ok(())
}
