#![allow(dead_code)]
#[path = "../src/native_static_tram_jobs.rs"]
mod native_static_tram_jobs;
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
#[ignore = "actual Source rails/final ground/lifetime; explicit SOP_FACADE_CACHE"]
fn actual_tram_ground_cohort_projection_and_owner_release() -> Result<()> {
    let data =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let fine = Files(
        std::env::var_os("SOP_FACADE_CACHE")
            .context("actual existing route cache")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&ready(data.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&data))?);
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(
        index.clone(),
        &ready(data.read("street-furniture.json"))?,
        &ready(data.read("lamps.bin.gz"))?,
    )?);
    for captured in [false, true] {
        let mut cache = Cache::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 768 * 1024 * 1024,
            gpu_bytes: 512 * 1024 * 1024,
        })?;
        let mut demands = Vec::new();
        let mut ticket = None;
        for id in [TileId(1, 2), TileId(2, 2), TileId(3, 2)] {
            let mut input = ready(TileBytes::fetch(&data, &index, id))?
                .with_standing_request(sop_world::standing_trees::Request::Requested)
                .with_land_use_request(sop_world::land_use::Request::Requested)
                .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
                .with_static_tram_request(sop_world::static_tram::Request::Requested);
            if id == TileId(2, 2) {
                ready(input.fetch_facades(&fine, &data));
            }
            let p = if captured && id != TileId(3, 2) {
                input.build_r1(
                    index.clone(),
                    Some(sources.clone()),
                    Some(catalogue.clone()),
                    || false,
                )
            } else {
                input.build_with_sources_and_coverage_and_bins(
                    index.clone(),
                    Some(sources.clone()),
                    &[],
                    Some(catalogue.clone()),
                    || false,
                )
            }?;
            eprintln!(
                "TRAM COHORT tile={id:?} captured={captured} packet={} bank={:?}",
                p.cpu_budget_bytes,
                p.static_tram.as_ref().map(|b| b.as_ref().map(|p| p.stats))
            );
            let bytes = p.cpu_budget_bytes;
            demands.push(Demand { cpu_required: false, gpu_requested: true,
                tile: id,
                priority: 0,
                required: true,
            });
            cache.reconcile(demands.iter().copied())?;
            let t = cache.requests()[0];
            assert_eq!(t.tile, id);
            if id == TileId(2, 2) {
                ticket = Some(t);
            }
            assert!(cache.finish(t, Ok((p, bytes))));
        }
        let ticket = ticket.unwrap();
        let base = cache.counts().cpu_bytes;
        let home = cache
            .resident(ticket.tile)
            .unwrap()
            .payload
            .as_ref()
            .unwrap();
        let weak = Arc::downgrade(&home.world);
        let needed = sop_world::facade_shade::needed_tram_tiles(
            home,
            sop_world::static_tram::Kind::Rail,
            Default::default(),
        )?;
        eprintln!("TRAM NEEDED {needed:?}");
        assert!(needed.contains(&TileId(2, 2)) && needed.len() > 1);
        let mut state = native_static_tram_jobs::State::new(sop_world::static_tram::Kind::Rail)?;
        state.reconcile(&mut cache, None)?;
        let work = state
            .next_work(&cache, 0)?
            .context("genuine complete rail cohort")?;
        let key = work.key();
        assert!(state.next_work(&cache, 0)?.is_none());
        let done = work.run();
        assert_eq!(done.ticket(), ticket);
        let accepted = state.complete(done, &mut cache, 0)?;
        eprintln!(
            "TRAM PROJECTION captured={captured} accepted={accepted} status={}",
            state.status()
        );
        assert!(accepted);
        assert!(cache.counts().cpu_bytes > base);
        let retained = cache.counts().cpu_bytes;
        cache.reset_render();
        state.reset_render();
        assert_eq!(cache.counts().cpu_bytes, retained);
        assert_eq!(
            state.worker_failed(&key, "late completion".into()),
            Err(native_static_tram_jobs::Error::Stale)
        );
        let neighbor = cache.resident(TileId(3, 2)).unwrap();
        let old = native_static_tram_jobs::OwnerStamp::new(
            neighbor.ticket,
            neighbor.payload.as_ref().unwrap(),
        );
        state.before_replace(&old, &mut cache, None)?;
        assert_eq!(cache.counts().cpu_bytes, base);
        cache.reconcile([])?;
        state.reconcile(&mut cache, None)?;
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert!(weak.upgrade().is_none());
    }
    Ok(())
}
