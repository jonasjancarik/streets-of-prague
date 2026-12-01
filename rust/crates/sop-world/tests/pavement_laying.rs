use anyhow::{Context, Result};
use sop_core::play::Ground;
use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use std::{path::PathBuf, sync::Arc};
#[derive(Clone, Copy, Default)]
struct Stats {
    on: bool,
    live: usize,
    peak: usize,
    allocations: usize,
}
thread_local! {static STATS:Cell<Stats>=const{Cell::new(Stats{on:false,live:0,peak:0,allocations:0})};}
struct Alloc;
fn plus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live += n;
            s.peak = s.peak.max(s.live);
            s.allocations += 1;
            c.set(s);
        }
    });
}
fn minus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live -= n;
            c.set(s);
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        minus(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            minus(l.size());
            plus(n);
        }
        q
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
fn counted<T>(f: impl FnOnce() -> T) -> (T, Stats) {
    STATS.with(|c| {
        c.set(Stats {
            on: true,
            ..Stats::default()
        })
    });
    let out = f();
    let s = STATS.with(|c| {
        let s = c.get();
        c.set(Stats::default());
        s
    });
    (out, s)
}

struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(b) => Ok(Some(b)),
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
fn actual_complete_pavement_layers_fit_bounded_optional_preparation() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        files.0.join("index.json"),
    )?)?);
    let mut report = Vec::new();
    for id in [TileId(2, 1), TileId(2, 2)] {
        for captured in [false, true] {
            let mut bytes = immediate(TileBytes::fetch(&files, &index, id))?;
            if let Some(cache) = std::env::var_os("SOP_FACADE_CACHE") {
                immediate(bytes.fetch_facades(&Files(cache.into()), &files));
            }
            let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
                index.clone(),
                None,
                &[],
                None,
                captured,
                || false,
            )?;
            if id == TileId(2, 1) {
                for i in 0..=32 {
                    let t = f64::from(i) / 32.;
                    let x = 2.7 + (7. - 2.7) * t;
                    let y = -184. + 4. * t;
                    assert!(
                        p.world.ready(x, y)
                            && p.world.height(x, y).is_finite()
                            && !p.world.blocked(x, y),
                        "actual pavement approach support unavailable {x},{y}"
                    );
                }
            }
            let receipt = p.world.pavement.context("actual pavement receipt absent")?;
            println!("actual{id:?} captured={captured} {receipt:?}");
            assert!(
                receipt.error.is_none(),
                "optional actual layer refused: {receipt:?}"
            );
            let chunks = p
                .chunks
                .iter()
                .filter(|c| c.material == sop_world::MaterialFamily::Pavement)
                .count();
            assert!(chunks > 0);
            assert!(
                p.chunks
                    .iter()
                    .filter(|c| c.material == sop_world::MaterialFamily::Pavement)
                    .all(|c| c.role == sop_world::render_roles::Role::GroundOverlay
                        && c.vertices.iter().all(|v| v.uv[0].is_finite()))
            );
            assert!(
                receipt.planned_peak <= 384 * 1024 * 1024
                    && receipt
                        .observed_peak
                        .is_some_and(|p| p <= 384 * 1024 * 1024)
            );
            report.push(serde_json::json!({"tile":id,"captured":captured,"preparation":receipt,"chunks":chunks,"resident_cpu_bytes":p.cpu_budget_bytes,"physics_error":p.physics.as_ref().err()}));
            if !captured && id == TileId(2, 1) {
                // Probe-only re-expansion of the genuine retained indexed packet; production
                // uses its already-required raw component and never reconstructs this mesh.
                let mut input = sop_world::Mesh::default();
                for c in p
                    .chunks
                    .iter()
                    .filter(|c| c.material == sop_world::MaterialFamily::Pavement)
                {
                    for &i in &c.indices {
                        input.vertices.push(c.vertices[i as usize]);
                    }
                }
                let length = input.vertices.len();
                input.materials.push(sop_world::MaterialRange {
                    vertices: 0..length,
                    family: sop_world::MaterialFamily::Pavement,
                });
                let (again, alloc) = counted(|| {
                    sop_world::pavement_laying::apply(
                        &mut input,
                        p.world.bounds,
                        sop_world::pavement_laying::Limits::default(),
                        &|| false,
                    )
                });
                let again = again.map_err(|e| anyhow::anyhow!("actual reapply {e:?}"))?;
                assert_eq!(alloc.live, 0);
                assert!(
                    alloc.peak <= again.scratch_peak,
                    "actual allocation peak {} exceedslogical {}",
                    alloc.peak,
                    again.scratch_peak
                );
                println!(
                    "actual Source laying requestedalloc peak={} logical={} allocations={}",
                    alloc.peak, again.scratch_peak, alloc.allocations
                );
                let before = sop_world::asset_hash::sha256(bytemuck::cast_slice(&input.vertices));
                assert!(
                    sop_world::pavement_laying::apply(
                        &mut input,
                        p.world.bounds,
                        sop_world::pavement_laying::Limits {
                            bytes: 1,
                            ..Default::default()
                        },
                        &|| false
                    )
                    .is_err()
                );
                assert_eq!(
                    before,
                    sop_world::asset_hash::sha256(bytemuck::cast_slice(&input.vertices))
                );
                if let Some(path) = std::env::var_os("SOP_PAVEMENT_LAYER") {
                    use std::io::Write;
                    let mut f = std::fs::File::create(path)?;
                    f.write_all(b"SOPLAY01")?;
                    f.write_all(&(again.corners as u32).to_le_bytes())?;
                    for x in p.world.bounds {
                        f.write_all(&x.to_le_bytes())?;
                    }
                    for r in input
                        .materials
                        .iter()
                        .filter(|r| r.family == sop_world::MaterialFamily::Pavement)
                    {
                        for v in &input.vertices[r.vertices.clone()] {
                            for x in v.position.into_iter().chain([v.uv[0]]) {
                                f.write_all(&x.to_le_bytes())?;
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(path) = std::env::var_os("SOP_PAVEMENT_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report)?)?;
    }
    Ok(())
}
