use super::*;
#[test]
#[ignore = "actual mapped water source/geometry/phase preflight; no game/GPU"]
fn actual_water_packets() -> Result<()> {
    use crate::{AssetSource, MapIndex, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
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
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("immediate real file input"),
        }
    }

    let files = Files(std::env::var_os("SOP_TEST_WATER_DATA").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let catalogue = Arc::new(crate::native_bins::Catalogue::decode(
        index.clone(),
        &ready(files.read("street-furniture.json"))?,
        &ready(files.read("lamps.bin.gz"))?,
    )?);
    let fine = std::env::var_os("SOP_R1_FACADE_CACHE").map(|p| Files(PathBuf::from(p)));
    for id in [TileId(2, 1), TileId(2, 2), TileId(1, 1), TileId(3, 3)] {
        for captured in [false, true] {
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
            let bank = prepare(
                &p.world,
                p.source_digest,
                Budget {
                    preparation_bytes: PREPARATION_BYTES,
                    retained_bytes: OUTPUT_BYTES,
                },
                &|| false,
            )?;
            bank.check(&p.world, p.source_digest)?;
            if captured && id == TileId(2, 2) {
                let remaining = crate::tile_job::physics_budget::RETAINED_BYTES
                    .checked_sub(p.cpu_budget_bytes)
                    .unwrap();
                let refused = prepare(
                    &p.world,
                    p.source_digest,
                    Budget {
                        preparation_bytes: PREPARATION_BYTES,
                        retained_bytes: remaining,
                    },
                    &|| false,
                );
                assert!(refused.is_err());
                eprintln!("WATER preserved raw96 refusal: {}", refused.err().unwrap());
            }
            let mut range = [f64::INFINITY, f64::NEG_INFINITY];
            let mut matched = 0;
            for part in bank
                .parts
                .iter()
                .filter(|q| matches!(q.kind, Kind::Open | Kind::Quiet))
            {
                for tri in part.indices.triangles().take(16) {
                    let t = tri.map(|i| part.vertices[i as usize].position.map(f64::from));
                    let point =
                        std::array::from_fn::<_, 3, _>(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.);
                    let mut top = f64::NEG_INFINITY;
                    for c in p
                        .chunks
                        .iter()
                        .filter(|c| c.role == crate::render_roles::Role::GroundBase)
                    {
                        for tri in c.indices.as_chunks::<3>().0 {
                            let t = tri.map(|i| c.vertices[i as usize].position.map(f64::from));
                            if let Some(h) = height(point, t) {
                                top = top.max(h);
                            }
                        }
                    }
                    if top.is_finite() {
                        let d = top - point[1];
                        if id == TileId(3, 3) && !captured {
                            eprintln!(
                                "WATER_POINT {}",
                                serde_json::json!({"point":point,"native_ground_base":top,"native_sampler_water":p.world.tram_ground(point[0],-point[2],Some(1))})
                            );
                        }
                        range = [range[0].min(d), range[1].max(d)];
                        matched += 1;
                    }
                }
            }
            eprintln!(
                "WATER {id:?} captured={captured} base={} final_if_raw={} gpu={} stats={:?} visible_ground_minus_source={range:?} samples={matched}",
                p.cpu_budget_bytes,
                p.cpu_budget_bytes + bank.retained_bytes(),
                bank.gpu_bytes(),
                bank.stats
            );
            assert!(bank.stats.polygons > 0 && matched > 0);
            assert!(
                prepare(
                    &p.world,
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
                prepare(
                    &p.world,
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
    }
    Ok(())
}
fn height(p: [f64; 3], t: [[f64; 3]; 3]) -> Option<f64> {
    let [a, b, c] = t;
    let den = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if den.abs() < 1e-12 {
        return None;
    }
    let u = ((b[2] - c[2]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[2] - c[2])) / den;
    let v = ((c[2] - a[2]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[2] - c[2])) / den;
    if u >= -1e-8 && v >= -1e-8 && u + v <= 1. + 1e-8 {
        Some(a[1] * u + b[1] * v + c[1] * (1. - u - v))
    } else {
        None
    }
}
