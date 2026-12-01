use anyhow::{Result, bail};
use sop_world::{
    AssetSource, MapIndex, asset_hash,
    streaming::TileId,
    tile_job::{PreparedTile, TileBytes},
};
use std::{cell::Cell, collections::BTreeMap, io::Write, sync::Arc};

#[derive(Default)]
struct Memory {
    files: BTreeMap<String, Vec<u8>>,
    index_reads: Cell<usize>,
    fail: bool,
}
impl AssetSource for Memory {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        if path == "index.json" {
            self.index_reads.set(self.index_reads.get() + 1);
        }
        if self.fail {
            bail!("source transport failed");
        }
        Ok(self
            .files
            .get(path)
            .ok_or_else(|| anyhow::anyhow!("missing {path}"))?
            .clone())
    }
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        if self.fail {
            bail!("cache transport failed");
        }
        Ok(self.files.get(path).cloned())
    }
}
fn immediate<F: std::future::Future>(future: F) -> F::Output {
    let mut f = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        _ => panic!("fixture read pending"),
    }
}
fn sha(b: &[u8]) -> String {
    asset_hash::sha256(b)
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}
fn gzip(b: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(b).unwrap();
    z.finish().unwrap()
}
fn inputs() -> (Arc<MapIndex>, Memory) {
    let mut s = Memory::default();
    let i=br#"{"format":2,"area":"test","built":"fixture","size":[20,20],"origin":[0,0],"tile":20,"cols":1,"rows":1,"tiles":[[0,0,0]],"gzip":true,"terrain":{"n":3,"step":10,"unit":0.01},"iprRef":180}"#.to_vec();
    let index = Arc::new(MapIndex::decode(&i).unwrap());
    s.files.insert("index.json".into(), i);
    s.files.insert(
        "tiles/0_0.json".into(),
        br#"{"i":0,"j":0,"box":[0,0,20,20],"ipr":{"triangles":2,"buildings":1}}"#.to_vec(),
    );
    let h: Vec<u8> = [8000u16; 9].iter().flat_map(|v| v.to_le_bytes()).collect();
    s.files.insert("tiles/0_0.height.bin.gz".into(), gzip(&h));
    let mut ipr = Vec::new();
    ipr.extend(2u32.to_le_bytes());
    ipr.extend(1u32.to_le_bytes());
    for p in [
        [0i16, 500, 0],
        [200, 500, 0],
        [0, 500, 200],
        [200, 500, 0],
        [200, 500, 200],
        [0, 500, 200],
    ] {
        for v in p {
            ipr.extend(v.to_le_bytes());
        }
    }
    ipr.resize(ipr.len().div_ceil(4) * 4, 0);
    ipr.extend([100u8; 6]);
    s.files.insert("tiles/0_0.ipr.bin.gz".into(), gzip(&ipr));
    (index, s)
}
fn cache(s: &Memory, kind: f32) -> Vec<u8> {
    let ipr = sop_world::unpack(&s.files["tiles/0_0.ipr.bin.gz"]).unwrap();
    let hashes: BTreeMap<_, _> = s.files.iter().map(|(k, v)| (k.clone(), sha(v))).collect();
    let metadata=serde_json::to_vec(&serde_json::json!({"version":1,"area":"test","built":"fixture","size":[20.,20.],"origin":[0.,0.],"bbox":null,"reference":180.,"tile":[0,0],"box":[0.,0.,20.,20.],"ipr_sha256":sha(&ipr),"ipr_triangles":2,"groups":1,"source_hashes":{"source":"0".repeat(64)},"input_hashes":hashes,"profile":{"test":true}})).unwrap();
    let fields: [Vec<f32>; 12] = [
        vec![0., 0., 0., 1., 0., 0., 0., 1., 0.],
        vec![0., 0., 1., 0., 0., 1., 0., 0., 1.],
        vec![0.3; 9],
        vec![0., 0., 1., 0., 1., 0., 1., 0., 0., 1., 1., 0.],
        vec![0.5; 3],
        vec![0., 0., kind, 0., 0., 0., kind, 0., 0., 0., kind, 0.],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
    ];
    let mut b = vec![0; 64];
    b[..8].copy_from_slice(b"SOPFACA1");
    for (offset, v) in [(8, 1u32), (12, metadata.len() as u32), (16, 1), (20, 2)] {
        b[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
    }
    b.extend(metadata);
    b.resize(b.len().div_ceil(4) * 4, 0);
    let at = b.len();
    b.resize(at + 64, 0);
    b[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
    for (i, f) in fields.iter().enumerate() {
        b[at + 4 + i * 4..at + 8 + i * 4].copy_from_slice(&(f.len() as u32).to_le_bytes());
    }
    b.extend(0u32.to_le_bytes());
    for f in fields {
        for v in f {
            b.extend(v.to_le_bytes());
        }
    }
    let n = (b.len() - 64) as u32;
    b[24..28].copy_from_slice(&n.to_le_bytes());
    let h = asset_hash::sha256(&b[64..]);
    b[32..64].copy_from_slice(&h);
    b
}
fn bytes(s: &Memory, i: &MapIndex) -> TileBytes {
    immediate(TileBytes::fetch(s, i, TileId(0, 0))).unwrap()
}
fn shape(t: &PreparedTile) -> Vec<([f32; 3], [f32; 3], [f32; 3])> {
    t.chunks
        .iter()
        .flat_map(|c| {
            c.indices.iter().map(|i| {
                let v = c.vertices[*i as usize];
                (v.position, v.normal, v.color)
            })
        })
        .collect()
}
#[test]
fn absent_and_transport_error_preserve_coarse_without_index_read() {
    let (i, s) = inputs();
    let empty = Memory::default();
    let base = bytes(&s, &i).build(i.clone()).unwrap();
    let mut b = bytes(&s, &i);
    immediate(b.fetch_facades(&empty, &s));
    let missing = b.build(i.clone()).unwrap();
    assert_eq!(s.index_reads.get(), 0);
    assert!(missing.facades.is_none() && missing.facade_error.is_none());
    assert_eq!(shape(&base), shape(&missing));
    let bad = Memory {
        fail: true,
        ..Default::default()
    };
    let mut b = bytes(&s, &i);
    immediate(b.fetch_facades(&bad, &s));
    let failed = b.build(i).unwrap();
    assert!(failed.facade_error.as_ref().unwrap().contains("transport"));
    assert_eq!(shape(&base), shape(&failed));
    assert!(failed.cpu_budget_bytes > base.cpu_budget_bytes);
}
#[test]
fn cache_applies_visibility_after_roofs_and_keeps_cpu_owner() {
    let (i, s) = inputs();
    let mut caches = Memory::default();
    let c = cache(&s, 2.);
    let extra = c.len() + s.files["index.json"].len();
    caches.files.insert("tiles/0_0.facades.bin".into(), c);
    let baseline = bytes(&s, &i).build(i.clone()).unwrap();
    let mut b = bytes(&s, &i);
    let original = b.encoded_bytes;
    immediate(b.fetch_facades(&caches, &s));
    assert_eq!(b.encoded_bytes, original + extra);
    immediate(b.fetch_facades(&caches, &s));
    assert_eq!(b.encoded_bytes, original + extra);
    let t = b.build(i).unwrap();
    assert!(t.facade_error.is_none(), "{:?}", t.facade_error);
    assert_eq!(
        t.facade_chunks
            .iter()
            .map(|c| c.geometry.indices.len())
            .sum::<usize>(),
        3
    );
    assert!(t.chunks.iter().any(|c| c.visibility.above_only));
    assert_eq!(
        sop_core::play::Ground::rooftop_at(&t.world, 0.5, 0.5),
        sop_core::play::Ground::rooftop_at(&baseline.world, 0.5, 0.5)
    );
    let owner = Arc::downgrade(t.facades.as_ref().unwrap());
    assert!(t.cpu_budget_bytes >= baseline.cpu_budget_bytes + extra);
    drop(t);
    assert!(owner.upgrade().is_none());
}
#[test]
fn supported_families_are_typed_once_and_keep_original_geometry() {
    for (kind, typed) in [
        (0., true),
        (6., true),
        (8., true),
        (15., true),
        (13., true),
        (11., true),
        (12., true),
        (9., true),
        (5., true),
        (1., true),
        (7., true),
        (10., true),
        (14., true),
        (16., true),
    ] {
        let (i, s) = inputs();
        let mut caches = Memory::default();
        caches
            .files
            .insert("tiles/0_0.facades.bin".into(), cache(&s, kind));
        let mut b = bytes(&s, &i);
        immediate(b.fetch_facades(&caches, &s));
        let t = b.build(i).unwrap();
        assert!(t.facade_error.is_none(), "{:?}", t.facade_error);
        let fine = t
            .chunks
            .iter()
            .filter(|c| c.visibility.street_only)
            .map(|c| c.indices.len())
            .sum::<usize>();
        assert_eq!(fine, if typed { 0 } else { 3 });
        assert_eq!(t.facade_chunks.len(), usize::from(typed));
        if typed {
            let c = &t.facade_chunks[0];
            assert_eq!(
                c.family,
                if kind == 0. {
                    sop_world::facade_route::FacadeFamily::Masonry
                } else if kind == 11. || kind == 12. {
                    sop_world::facade_route::FacadeFamily::Paint
                } else if matches!(kind, 7. | 10. | 14. | 16.) {
                    sop_world::facade_route::FacadeFamily::Finish
                } else if kind == 13. {
                    sop_world::facade_route::FacadeFamily::ShopSign
                } else if kind == 6. || kind == 8. || kind == 15. {
                    sop_world::facade_route::FacadeFamily::Metal
                } else if kind == 9. {
                    sop_world::facade_route::FacadeFamily::Display
                } else {
                    sop_world::facade_route::FacadeFamily::Atlas
                }
            );
            assert_eq!(c.geometry.indices, [0, 1, 2]);
            assert!(c.geometry.attributes.iter().all(|a| a.detail[2] == kind));
            assert_eq!(c.bytes(), 3 * (44 + 36 + 4));
        }
        assert!(t.chunks.iter().any(|c| c.visibility.above_only));
    }
}
#[test]
fn finish_primary_keeps_genuine_fallback_vertices_and_street_visibility() {
    let (i, s) = inputs();
    let mut caches = Memory::default();
    caches
        .files
        .insert("tiles/0_0.facades.bin".into(), cache(&s, 7.));
    let mut b = bytes(&s, &i);
    immediate(b.fetch_facades(&caches, &s));
    let t = b.build(i).unwrap();
    assert!(t.facades.is_some());
    assert_eq!(t.facade_chunks.len(), 1);
    let c = &t.facade_chunks[0];
    assert_eq!(c.family, sop_world::facade_route::FacadeFamily::Finish);
    assert!(c.geometry.visibility.street_only);
    assert_eq!(
        c.geometry
            .vertices
            .iter()
            .map(|v| v.position)
            .collect::<Vec<_>>(),
        [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
    );
    assert!(
        c.geometry
            .vertices
            .iter()
            .all(|v| v.normal == [0., 0., 1.] && v.color == [0.3; 3])
    );
    assert_eq!(c.geometry.indices, [0, 1, 2]);
    assert!(!t.chunks.iter().any(|c| c.visibility.street_only));
    assert!(t.chunks.iter().any(|c| c.visibility.above_only));
}
#[test]
fn stale_raw_inputs_or_corruption_fall_back_atomically() {
    for key in [
        "index.json",
        "tiles/0_0.json",
        "tiles/0_0.height.bin.gz",
        "tiles/0_0.ipr.bin.gz",
        "corrupt",
    ] {
        let (i, mut s) = inputs();
        let mut caches = Memory::default();
        let mut c = cache(&s, 2.);
        if key == "corrupt" {
            let n = c.len();
            c[n - 1] ^= 1;
        } else if key.ends_with(".gz") {
            // A different valid gzip header preserves identical decoded data.
            s.files.get_mut(key).unwrap()[4] ^= 1;
        } else {
            s.files.get_mut(key).unwrap().push(b' ');
        }
        caches.files.insert("tiles/0_0.facades.bin".into(), c);
        let base = bytes(&s, &i).build(i.clone()).unwrap();
        let mut b = bytes(&s, &i);
        immediate(b.fetch_facades(&caches, &s));
        let t = b.build(i).unwrap();
        assert!(t.facades.is_none() && t.facade_chunks.is_empty(), "{key}");
        assert!(t.facade_error.is_some(), "{key}");
        assert_eq!(shape(&t), shape(&base), "{key}");
    }
}
#[test]
fn oversized_payload_is_rejected_before_index_read() {
    let (i, s) = inputs();
    let mut caches = Memory::default();
    caches.files.insert(
        "tiles/0_0.facades.bin".into(),
        vec![0; sop_world::facade_route::MAX_CACHE_BYTES + 1],
    );
    let mut b = bytes(&s, &i);
    let encoded = b.encoded_bytes;
    immediate(b.fetch_facades(&caches, &s));
    assert_eq!(s.index_reads.get(), 0);
    assert_eq!(
        b.encoded_bytes,
        encoded + sop_world::facade_route::MAX_CACHE_BYTES + 1
    );
    let t = b.build(i).unwrap();
    assert!(t.facades.is_none());
    assert!(t.facade_error.unwrap().contains("encoded byte budget"));
}

#[test]
fn cancelled_optional_index_read_can_be_retried_without_double_counting() {
    struct Pending;
    impl AssetSource for Pending {
        async fn read(&self, _: &str) -> Result<Vec<u8>> {
            std::future::pending().await
        }
    }
    let (i, s) = inputs();
    let mut caches = Memory::default();
    let cache = cache(&s, 2.);
    let extra = cache.len() + s.files["index.json"].len();
    caches.files.insert("tiles/0_0.facades.bin".into(), cache);
    let mut b = bytes(&s, &i);
    let original = b.encoded_bytes;
    {
        let future = b.fetch_facades(&caches, &Pending);
        let mut future = std::pin::pin!(future);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(std::future::Future::poll(future.as_mut(), &mut cx).is_pending());
    }
    immediate(b.fetch_facades(&caches, &s));
    assert_eq!(b.encoded_bytes, original + extra);
    assert!(b.build(i).unwrap().facades.is_some());
}

struct Files(std::path::PathBuf);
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
#[test]
#[ignore = "requires original-source route caches; set SOP_FACADE_CACHE then run --ignored"]
fn actual_source_route_cache_prepares_real_fetched_tiles() -> Result<()> {
    let data = Files(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"),
    );
    let caches = Files(
        std::env::var_os("SOP_FACADE_CACHE")
            .context("set SOP_FACADE_CACHE")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        data.0.join("index.json"),
    )?)?);
    for id in [TileId(2, 1), TileId(2, 2)] {
        let baseline = immediate(TileBytes::fetch(&data, &index, id))?.build(index.clone())?;
        let mut b = immediate(TileBytes::fetch(&data, &index, id))?;
        immediate(b.fetch_facades(&caches, &data));
        let t = b.build(index.clone())?;
        assert!(t.facade_error.is_none(), "{:?}", t.facade_error);
        assert!(t.facades.is_some());
        assert!(!t.facade_chunks.is_empty());
        assert!(t.chunks.iter().any(|c| c.visibility.above_only));
        assert!(t.cpu_budget_bytes > baseline.cpu_budget_bytes);
    }
    Ok(())
}
use anyhow::Context;
