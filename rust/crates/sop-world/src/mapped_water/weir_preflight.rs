//! One actual-data resource probe before adopting the optional paired override.
use super::*;
use crate::{AssetSource, MapIndex, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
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
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate actual input"),
    }
}
#[test]
#[ignore = "actual water family packet/paired coverage and real profile bounds; no game/GPU"]
fn actual_weir_pair_credit() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let fine = std::env::var_os("SOP_R1_FACADE_CACHE").map(|p| Files(PathBuf::from(p)));
    let catalogue = Arc::new(crate::native_bins::Catalogue::decode(
        index.clone(),
        &ready(files.read("street-furniture.json"))?,
        &ready(files.read("lamps.bin.gz"))?,
    )?);
    let rows = std::fs::read_dir(files.0.join("tiles"))?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension()?.to_str()? != "json" {
                return None;
            }
            let s = p.file_stem()?.to_str()?;
            let (i, j) = s.split_once('_')?;
            Some(TileId(i.parse().ok()?, j.parse().ok()?))
        })
        .collect::<Vec<_>>();
    ensure!(rows.len() <= 49, "actual small map bound");
    let mut admitted = 0;
    for id in rows {
        let raw = ready(files.read(&format!("tiles/{}_{}.json", id.0, id.1)))?;
        let d: serde_json::Value = serde_json::from_slice(&raw)?;
        if d["areas"]["water"].as_array().is_none_or(Vec::is_empty) {
            continue;
        }
        for captured in [false, true] {
            if captured && id != TileId(2, 1) && id != TileId(2, 2) {
                continue;
            }
            let mut input = ready(TileBytes::fetch(&files, &index, id))?
                .with_standing_request(crate::standing_trees::Request::Requested)
                .with_land_use_request(crate::land_use::Request::Requested)
                .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                .with_static_tram_request(crate::static_tram::Request::Requested);
            if (id == TileId(2, 1) || id == TileId(2, 2))
                && let Some(f) = &fine
            {
                ready(input.fetch_facades(f, &files));
            }
            let p = if captured {
                input.build_r1(
                    index.clone(),
                    Some(sources.clone()),
                    Some(catalogue.clone()),
                    || false,
                )?
            } else {
                input.build_with_sources_and_coverage_and_bins(
                    index.clone(),
                    Some(sources.clone()),
                    &[],
                    Some(catalogue.clone()),
                    || false,
                )?
            };
            let world = Arc::downgrade(&p.world);
            let chunks = Arc::downgrade(&p.chunks);
            eprintln!(
                "WATER_PAIR_INPUT tile={id:?} captured={captured} fine={} ground_triangles={}",
                p.world.water_refinement(),
                p.chunks
                    .iter()
                    .filter(|c| c.role == crate::render_roles::Role::GroundBase)
                    .map(|c| c.indices.len() / 3)
                    .sum::<usize>()
            );
            let result = super::weir::prepare(
                &p.world,
                &p.chunks,
                p.source_digest,
                Budget {
                    preparation_bytes: PREPARATION_BYTES,
                    retained_bytes: OUTPUT_BYTES,
                },
                &|| false,
            );
            match result {
                Ok(bank) => {
                    let pair = bank.pair().context("complete pair")?;
                    ensure!(pair.matches(&chunks), "exact actual chunk owner");
                    bank.check(&p.world, p.source_digest)?;
                    if id == TileId(3, 3) {
                        assert_eq!(
                            (pair.stats.full_base_vertices, pair.stats.full_base_indices),
                            (5538, 27516)
                        );
                    }
                    eprintln!(
                        "WATER_ACTUAL_PAIR {}",
                        serde_json::json!({"tile":[id.0,id.1],"captured":captured,"base_packet":p.cpu_budget_bytes,"aux":bank.retained_bytes(),"gpu":bank.gpu_bytes(),"work":bank.stats.work,"peak":bank.stats.preparation_peak,"pair":pair.stats,"source_labels":p.world.tiles[0].grid.labels.is_some()})
                    );
                    assert!(
                        bank.retained_bytes() <= OUTPUT_BYTES
                            && bank.stats.work <= super::weir::WORK
                            && bank.stats.preparation_peak <= PREPARATION_BYTES
                    );
                    if id == TileId(2, 1) || id == TileId(2, 2) {
                        assert!(
                            super::weir::prepare(
                                &p.world,
                                &p.chunks,
                                p.source_digest,
                                Budget {
                                    preparation_bytes: 1,
                                    retained_bytes: 1
                                },
                                &|| false
                            )
                            .is_err()
                        );
                        assert!(
                            super::weir::prepare(
                                &p.world,
                                &p.chunks,
                                p.source_digest,
                                Budget {
                                    preparation_bytes: PREPARATION_BYTES,
                                    retained_bytes: OUTPUT_BYTES
                                },
                                &|| true
                            )
                            .is_err()
                        );
                    }
                    if id == TileId(4, 0) {
                        let w = &p.world;
                        let start = [515., -452.];
                        let mut pts = vec![start];
                        for d in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
                            pts.push([start[0] + d[0], start[1] + d[1]]);
                        }
                        // Conservative union of constructor origin and actual
                        // Source centre shift, plus original Hatch corners.
                        for x in [512.125, 513., 513.875] {
                            for y in [-448.95, -447., -445.62, -443.67] {
                                pts.push([x, y]);
                            }
                        }
                        for q in &pts {
                            ensure!(
                                w.ground(q[0], q[1]).is_finite()
                                    && !w.blocked(q[0], q[1])
                                    && w.cell_at(q[0], q[1], 0, 0.) == 0
                                    && w.water_at(q[0], q[1]) == Some(false),
                                "weir genuine cold Foot/Hatch unsupported: {q:?}"
                            );
                        }
                        eprintln!(
                            "WATER_WEIR_APPROACH start={start:?} actual_support_samples={} qualified=true",
                            pts.len()
                        );
                    }
                    if !captured {
                        admitted += 1;
                    }
                    drop(p);
                    assert!(world.upgrade().is_none() && chunks.upgrade().is_none());
                }
                Err(error) => {
                    eprintln!("WATER_PAIR_REFUSED tile={id:?} captured={captured} error={error:#}");
                    if id == TileId(2, 1)
                        || id == TileId(2, 2)
                        || id == TileId(3, 3)
                        || id == TileId(4, 0)
                        || id == TileId(4, 3)
                    {
                        return Err(error);
                    }
                }
            }
        }
    }
    assert_eq!(admitted, 21, "complete actual small-map water family");
    eprintln!("WATER_PAIR_ADMITTED actual_normal_tiles={admitted}");
    Ok(())
}
