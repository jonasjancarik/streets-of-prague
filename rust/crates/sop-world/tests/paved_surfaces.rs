use anyhow::Result;
use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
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
        _ => panic!("local file unexpectedly pending"),
    }
}
#[test]
fn actual_paved_bundle_representative_source_tiles() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        files.0.join("index.json"),
    )?)?);
    for id in [TileId(2, 1), TileId(2, 2), TileId(1, 1)] {
        for captured in [false, true] {
            let mut bytes = ready(TileBytes::fetch(&files, &index, id))?;
            if let Some(cache) = std::env::var_os("SOP_FACADE_CACHE") {
                ready(bytes.fetch_facades(&Files(cache.into()), &files));
            }
            let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
                index.clone(),
                None,
                &[],
                None,
                captured,
                || false,
            )?;
            let goals: &[[f64; 2]] = if id == TileId(2, 1) {
                &[
                    [-7.535023195343998, -184.06897984310143],
                    [85.87308793114937, -99.95803498725331],
                    [-66.86315641728089, -76.16609275830518],
                ]
            } else if id == TileId(1, 1) {
                &[[-175.2964472310723, -269.2249737885074]]
            } else {
                &[]
            };
            for &[x, y] in goals {
                use sop_core::play::Ground;
                assert!(
                    p.world.ready(x, y)
                        && p.world.height(x, y).is_finite()
                        && !p.world.blocked(x, y),
                    "actual ordinary review support unavailable {x},{y}"
                );
            }
            let r = p.world.paved.expect("actual optional producer receipt");
            println!(
                "paved {id:?} captured={captured} {r:?} tile_bytes={}",
                p.cpu_budget_bytes
            );
            assert!(r.error.is_none(), "actual paved bundle refused {r:?}");
            for lay in [r.path_laying, r.road_laying, r.square_laying].into_iter().flatten() {
                assert!(lay.error.is_none(), "actual Source laying refused {lay:?}");
            }
            assert!(r.stats.phase_peak <= 384 * 1024 * 1024);
            assert!(r.stats.work <= r.stats.work_cap && r.stats.work_cap <= 20_000_000);
            if let Some(combined) = r.stats.combined_clip_work {
                assert!(combined <= 100_000_000);
                assert_eq!(combined, r.stats.parent_clip_work.unwrap() + r.stats.work);
            }
            assert!(r.stats.bytes <= 4 * 1024 * 1024);
            if id == TileId(1, 1) {
                assert!(
                    p.chunks
                        .iter()
                        .any(|c| c.material == sop_world::MaterialFamily::AreaSetts)
                );
            }
            assert!(
                p.chunks
                    .iter()
                    .filter(|c| matches!(
                        c.material,
                        sop_world::MaterialFamily::AreaSetts
                            | sop_world::MaterialFamily::AreaAsphalt
                    ))
                    .all(|c| c.role == sop_world::render_roles::Role::GroundOverlay
                        && c.vertices.iter().all(|v| v
                            .position
                            .iter()
                            .chain(v.normal.iter())
                            .chain(v.uv.iter())
                            .all(|v| v.is_finite())))
            );
        }
    }
    Ok(())
}
