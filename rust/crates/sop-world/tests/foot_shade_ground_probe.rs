use anyhow::{Context, Result};
use sop_core::play::Ground;
use sop_world::{AssetSource, MapIndex, chunks::Chunk, streaming::TileId, tile_job::TileBytes};
use std::{path::PathBuf, sync::Arc};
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
fn hits(chunks: &[Chunk], p: [f64; 3]) -> Vec<serde_json::Value> {
    let mut hits = Vec::new();
    for (ci, c) in chunks.iter().enumerate() {
        if !c.visibility.visible(true, false) {
            continue;
        }
        for (ti, t) in c.indices.as_chunks::<3>().0.iter().enumerate() {
            let vs = t.map(|i| c.vertices[i as usize]);
            if vs.iter().any(|v| v.normal[1] < 0.9) {
                continue;
            }
            let [a, b, d] = vs.map(|v| v.position.map(f64::from));
            let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
            let u = [b[0] - a[0], b[2] - a[2]];
            let v = [d[0] - a[0], d[2] - a[2]];
            let q = [p[0] - a[0], p[2] - a[2]];
            let den = cross(u, v);
            if den.abs() < 1e-10 {
                continue;
            }
            let x = cross(q, v) / den;
            let y = cross(u, q) / den;
            if x < -1e-6 || y < -1e-6 || x + y > 1. + 1e-6 {
                continue;
            }
            let h = a[1] + x * (b[1] - a[1]) + y * (d[1] - a[1]);
            if (h - p[1]).abs() > 2. {
                continue;
            }
            hits.push(serde_json::json!({"chunk":ci,"triangle":ti,"height":h,"shade_minus_render":p[1]-h,"colour":vs[0].color,"vertices":vs.map(|v|v.position)}));
        }
    }
    hits
}
#[test]
#[ignore = "actual authored shade versus native prepared ground preflight; needs SOP_FACADE_CACHE"]
fn authored_contact_and_actual_prepared_render_support() -> Result<()> {
    let data =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let cache = Files(
        std::env::var_os("SOP_FACADE_CACHE")
            .context("actual existing route cache")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        data.0.join("index.json"),
    )?)?);
    let mut reports = Vec::new();
    for captured in [false, true] {
        let mut bytes = immediate(TileBytes::fetch(&data, &index, TileId(2, 1)))?;
        immediate(bytes.fetch_facades(&cache, &data));
        let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            None,
            &[],
            None,
            captured,
            || false,
        )?;
        assert!(p.facade_error.is_none(), "{:?}", p.facade_error);
        if captured {
            assert!(
                matches!(&p.physics, Ok(Some(_))),
                "{:?}",
                p.physics.as_ref().err()
            );
        }
        let f = p.facades.as_ref().context("actual source facade owner")?;
        let mut nearest = None;
        for g in f.groups() {
            for &t in g.facade.complete().foot_shades() {
                let mid: [f64; 3] =
                    std::array::from_fn(|i| t.iter().map(|p| f64::from(p[i]) / 3.).sum());
                let d = (mid[0] - 2.7).hypot(mid[2] - 184.);
                if nearest.as_ref().is_none_or(|(old, _)| d < *old) {
                    nearest = Some((d, t));
                }
            }
        }
        let (_, t) = nearest.context("authored ground shade")?;
        let samples = t
            .map(|q| q[..3].try_into().unwrap())
            .into_iter()
            .chain([std::array::from_fn(|i| t.iter().map(|p| p[i] / 3.).sum())]);
        let mut rows = Vec::new();
        for p0 in samples {
            let p0: [f32; 3] = p0;
            let point = p0.map(f64::from);
            assert!(p.world.ready(point[0], -point[2]));
            let render = hits(&p.chunks, point);
            assert!(
                !render.is_empty(),
                "no actual rendered surface at shade {point:?}"
            );
            rows.push(serde_json::json!({"point":point,"render":render,"support":p.world.height(point[0],-point[2]),"terrain_support":p.world.terrain_height(point[0],-point[2]),"source_alpha":t.map(|v|v[3])}));
        }
        let chunk_bytes = p.chunks.iter().map(Chunk::retained_bytes).sum::<usize>()
            + p.chunks.capacity() * std::mem::size_of::<Chunk>()
            + std::mem::size_of::<Vec<Chunk>>()
            + 2 * std::mem::size_of::<usize>();
        assert_eq!(p.ground_chunks_pin_bytes(), chunk_bytes);
        assert!(p.ground_world_pin_bytes() > 0);
        assert!(p.ground_world_pin_bytes() + chunk_bytes < p.cpu_budget_bytes);
        reports.push(serde_json::json!({"r1_capture_requested":captured,"physics_error":p.physics.as_ref().err(),"source_digest":p.source_digest,"samples":rows,
            "world_pin_bytes":p.ground_world_pin_bytes(),"chunks_pin_bytes":chunk_bytes,"resident_bytes":p.cpu_budget_bytes}));
        // A worker keeps exactly the original arrays, independently of residency.
        let pinned = Arc::clone(&p.chunks);
        assert!(Arc::ptr_eq(&pinned, &p.chunks));
        let chunk_weak = Arc::downgrade(&p.chunks);
        let world_weak = Arc::downgrade(&p.world);
        let original_vertices = p.chunks[0].vertices.as_ptr();
        drop(p);
        assert!(world_weak.upgrade().is_none());
        assert_eq!(pinned[0].vertices.as_ptr(), original_vertices);
        assert!(chunk_weak.upgrade().is_some());
        drop(pinned);
        assert!(chunk_weak.upgrade().is_none());
    }
    let report = serde_json::to_string_pretty(&reports)?;
    println!("{report}");
    if let Some(path) = std::env::var_os("SOP_FOOT_SHADE_REPORT") {
        std::fs::write(path, report)?;
    }
    Ok(())
}
