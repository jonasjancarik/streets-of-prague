use anyhow::{Result, bail};
use sop_world::{
    AssetSource, MapIndex, asset_hash,
    streaming::TileId,
    tile_job::{PreparedTile, TileBytes},
};
use std::{cell::Cell, collections::BTreeMap, io::Write, sync::Arc};
#[cfg(not(target_arch="wasm32"))]
#[path="../../sop-native/src/native_close_facades/outcome.rs"]
mod native_close_outcome;
#[cfg(not(target_arch="wasm32"))]
#[path="../../sop-native/src/native_close_facades/selection.rs"]
mod native_close_selection;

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

#[cfg(not(target_arch = "wasm32"))]
fn mixed_sign_tile(id: TileId) -> Result<PreparedTile> {
    use sop_world::{building_shell, native_bins::Catalogue, tile_sources::TileSources};
    let data = Files(std::env::var_os("SOP_ACTUAL_PRAHA").context("Prague bank")?.into());
    let index = Arc::new(MapIndex::decode(&immediate(data.read("index.json"))?)?);
    let sources = Arc::new(immediate(TileSources::fetch(&data))?);
    let catalogue = Arc::new(Catalogue::decode(
        index.clone(),
        &immediate(data.read("street-furniture.json"))?,
        &immediate(data.read("lamps.bin.gz"))?,
    )?);
    let mut bytes = immediate(TileBytes::fetch(&data, &index, id))?;
    immediate(bytes.fetch_shell(&data, &index, building_shell::Request::Requested));
    bytes = bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);
    immediate(bytes.fetch_ground_relief(&data, &index));
    immediate(bytes.fetch_traffic_signs(&data, &index, &sources, Default::default(), &|| false))?;
    bytes.build_r1(index, Some(sources), Some(catalogue), || false)
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_ACTUAL_PRAHA with full Source sign and survey data"]
fn actual_malostranske_one_way_mount_on_mixed_tile() -> Result<()> {
    let tile = mixed_sign_tile(TileId(51, 64))?;
    let world = &tile.world;
    let signs = world.traffic_signs.get().context("missing mounted traffic signs")?;
    assert!(signs.owns_world(world) && world.tiles[0].metadata.ipr.is_some());
    assert!(matches!(
        signs.counts.roof_evidence,
        sop_world::traffic_signs::walls::RoofEvidence::PreparedOsm(2)
    ));
    assert_eq!(signs.counts.mounted, [1, 0]);
    let traffic = signs.traffic().context("traffic mesh")?;
    let [mount] = traffic.mounts() else { bail!("expected a single house bracket") };
    let [x, y, _, _, first, count] = *mount;
    assert!((x + 4409.8315).abs() < 0.001 && (y - 3115.9526).abs() < 0.001);
    assert_eq!(count, 120.);
    // Source signGeometry and mountOnWalls on the genuine worker post. Both
    // arm rays hit survey triangle 6244 at 1.407499535584657 m. Neither hit
    // the 78 OSM triangles. Include every plate and bracket coordinate.
    let vertices = &traffic.position()[first as usize..][..count as usize];
    let packed = vertices.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
    assert_eq!(sha(&packed), "7298cf90bfc78e8acc93c5782293a62d0dba1d4112f0701cdea875fa1d776795");
    Ok(())
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_ACTUAL_PRAHA with full Source sign and survey data"]
fn actual_main_road_osm_mount_on_mixed_tile() -> Result<()> {
    let tile = mixed_sign_tile(TileId(51, 53))?;
    let world = &tile.world;
    let signs = world.traffic_signs.get().context("missing mounted traffic signs")?;
    // Source tiles.ts kerbs worker on 51_53, including both tunnel joins.
    // A missing Canvas silently removes the entire step in offline Source.
    let meta = &world.tiles[0].metadata;
    let kerbs = sop_world::physics_source::kerbs::Prepared::prepare(meta, || false)?;
    let raster = kerbs.raster.as_ref().context("missing kerb raster")?.source();
    let fade = raster.fade.as_ref().context("missing tunnel fade")?;
    assert_eq!((raster.w, raster.h, fade.w, fade.h), (1000, 1001, 268, 268));
    assert_eq!(sha(&raster.drop), "aff06ef6e99b464ff4df56e03ba563ece51a6b23e2bcf4c6833d3b05d2b50406");
    assert_eq!(sha(&fade.cells), "adee3e3ee4df6aff8b5c39fa857db83fe095547edee2179fec2528f055d20fd2");
    // Source withKerbs(tinSampler(...).sample, kerbs) in footprint order,
    // followed by the six wall posts in worker order, before f32 packing.
    assert!(world.relief_has_tin());
    let mut heights = Vec::new();
    for building in meta.buildings.iter().filter(|b| b.own && b.no_ipr) {
        for p in &building.rings[0] {
            heights.extend(world.ground(p[0], p[1]).to_le_bytes());
        }
    }
    assert_eq!(heights.len(), 30 * 8);
    let posts = &signs.worker().traffic.as_ref().context("missing traffic posts")?.posts;
    for p in posts.iter().filter(|p| p.wall) {
        assert_eq!(p.z, world.ground(p.x, p.y));
        heights.extend(p.z.to_le_bytes());
    }
    assert_eq!(heights.len(), 36 * 8);
    assert_eq!(sha(&heights), "40c9f26095f088a3775f631dae438da2ed847bad61e948ad5b4220382e015224");
    assert!(signs.owns_world(world) && world.tiles[0].metadata.ipr.is_some());
    let osm = world.osm_buildings.as_ref().context("missing OSM geometry")?;
    assert!(osm.belongs(world));
    assert_eq!(osm.stats.built, 7);
    assert!(matches!(
        signs.counts.roof_evidence,
        sop_world::traffic_signs::walls::RoofEvidence::PreparedOsm(7)
    ));
    assert_eq!(signs.counts.mounted, [2, 0]);
    let traffic = signs.traffic().context("traffic mesh")?;
    assert_eq!(traffic.mounts().len(), 6);
    // Both arms of Source point 19702 miss the survey and hit OSM triangle
    // 44 on way/30626077 at 1.4074703272574134 m. The nearby parking pair
    // hits that same wall at 1.4039730583761312 m, below the 5 mm cutoff.
    // Hash all Source signGeometry positions after mountOnWalls, including
    // the misses and the final parking pair that moves on the survey instead.
    let expected = [
        "5f88a715d5034e1552b31a8e7e56ed450545a68eba39e9f56c1dff3b55e7e934",
        "8fa68dca623e09eb45241a1f4ab1e7d21c5fdda827a77a446c6bce1e58dcb751",
        "e6c9c8600e9677fedf752b6811a9185396de2ea8f40b600b1f1b8e59acaf637e",
        "0b55238f628ce15e3bf236582abf5590ac64e499974b2724cbae3b8915ff46e6",
        "76eac823e27778ad11b13e6a42e7e019ede32140210fb0eb76baef41968c4138",
        "907cc42cd7fc6584528719d0a25dee0109e4e23a6e518f6a6ab27e4295d216c7",
    ];
    for (i, (mount, digest)) in traffic.mounts().iter().zip(expected).enumerate() {
        let [_, _, _, _, first, count] = *mount;
        assert_eq!(count, if i < 4 { 120. } else { 240. });
        let vertices = &traffic.position()[first as usize..][..count as usize];
        let packed = vertices.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
        assert_eq!(sha(&packed), digest, "wall mount {i}");
    }
    Ok(())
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

#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "R238 actual Native seed and exact retained wall comparison; CPU only"]
fn actual_native_r238_source_none_keeps_coarse_wall_and_real_failures() -> Result<()> {
    use anyhow::Context as _;
    use sop_world::{
        building_close::{Key, PREPARATION_BYTES, SourceNone, WORK, prepare_complete_bounded},
        streaming::{Ticket, TileId},
        tile_job::TileBytes,
    };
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
            _ => panic!("immediate actual source"),
        }
    }
    fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        match (a, b) {
            (serde_json::Value::Number(a), serde_json::Value::Number(b)) => {
                a.as_f64().map(f64::to_bits) == b.as_f64().map(f64::to_bits)
            }
            (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
            }
            (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
                a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same(a, b)))
            }
            _ => a == b,
        }
    }
    let data = Files(
        std::env::var_os("SOP_ACTUAL_PRAHA")
            .context("actual Prague path")?
            .into(),
    );
    let reference: serde_json::Value = serde_json::from_slice(&std::fs::read(
        std::env::var_os("SOP_CLOSE_REFERENCE")
            .context("preserved actual Source classification inputs")?,
    )?)?;
    let index = Arc::new(MapIndex::decode(&ready(data.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&data))?);
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(
        index.clone(),
        &ready(data.read("street-furniture.json"))?,
        &ready(data.read("lamps.bin.gz"))?,
    )?);
    let id = TileId(52, 61);
    let mut bytes = ready(TileBytes::fetch(&data, &index, id))?
        .with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_roof_clutter(true)
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .with_land_use_request(sop_world::land_use::Request::Requested)
        .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
        .with_static_tram_request(sop_world::static_tram::Request::Requested)
        .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
    ready(bytes.fetch_traffic_signs(&data, &index, &sources, Default::default(), &|| false))?;
    ready(bytes.fetch_shell(&data, &index, sop_world::building_shell::Request::Requested));
    ready(bytes.fetch_ground_relief(&data, &index));
    let p = bytes.build_r1(index.clone(), Some(sources), Some(catalogue), || false)?;
    assert!(
        p.world.source_ground && p.world.render_spacing.is_none() && p.world.render_roof_clutter
    );
    let source = p
        .shell
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .as_ref()
        .context("actual shell")?
        .close
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .clone();
    let world = Arc::downgrade(&p.world);
    let chunks = Arc::downgrade(&p.chunks);
    let pin = p.ground_world_pin_bytes();
    let eye = [
        -4202.315119124254,
        p.world.ground(-4202.315119124254, 2267.490058976831) + 1.6,
        -2267.490058976831,
    ];
    let collect = || {
        native_close_selection::collect(
            std::iter::once(native_close_selection::View {
                ticket: Ticket {
                    tile: id,
                    generation: 1,
                },
                source: &source,
                world: &p.world,
            }),
            eye,
            true,
            native_close_selection::Range { reach: 1024., keep: 1032., limit: 54, extend_authored: true },
            |_, _| false,
        )
    };
    // Wide collector-only reach fills the fixed54 slots using this SAME actual
    // Source and stationary recorded body; it is not a game/settings override.
    let (before, before_total) = collect()?;
    let before_ids = before.iter().map(|r| r.2).collect::<Vec<_>>();
    drop(before);
    assert_eq!(before_ids.len(), 54);
    assert!(before_ids.contains(&3428) && before_ids.contains(&4182));
    let mut row_slots = before_ids.clone();
    let row_capacity = row_slots.capacity();
    assert_eq!(source.empty_count(), 0);
    println!(
        "SOURCE_EMPTY_ACTUAL_BEFORE walls={} header={} bitmap={} context_bytes={} context_work={} packet={} shell_context={} shell_peak={}",
        source.walls.len(),
        std::mem::size_of::<sop_world::building_close::Source>(),
        source.inventory_bytes(),
        source.bytes,
        source.context_work,
        p.cpu_budget_bytes,
        p.shell
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .retained_context_bytes(),
        p.shell
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .stats
            .preparation_bound
    );
    assert_eq!(source.bytes, source.owned_bytes()?);
    // Current full-city survey, including the wall empty bitmap and wire fittings.
    // Keep the usage checks separate from the exact Source wall comparisons.
    assert_eq!(source.bytes, 330_233);
    assert_eq!(source.context_work, 357_881);
    assert_eq!(p.cpu_budget_bytes, 36_064_973);
    let mut last_eye = Some(eye);
    let mut proofs = Vec::new();
    for wall in [3428, 4182] {
        last_eye = Some(eye);
        let w = source
            .walls
            .iter()
            .find(|w| w.id == wall)
            .context("exact reported wall")?;
        let row = serde_json::json!({"tile":"52_61","wall":wall,"parents":w.parents,"bounds":w.bounds,"normal":w.normal,
            "position":w.input.iter().flat_map(|v|v.vertex.position).collect::<Vec<_>>(),
            "color":w.input.iter().flat_map(|v|v.vertex.color).collect::<Vec<_>>(),
            "facade":w.input.iter().flat_map(|v|v.facade).collect::<Vec<_>>(),
            "sky":w.input.iter().map(|v|v.sky).collect::<Vec<_>>(),"shops":w.shops.iter().flatten().copied().collect::<Vec<_>>(),"plaques":w.plaques});
        println!("R238_WALL_INPUT {row}");
        let classified = reference
            .as_array()
            .context("Source comparison rows")?
            .iter()
            .find(|r| r["wall"] == wall)
            .context("classified exact current wall")?;
        assert_eq!(classified["source"], "None");
        assert_eq!(classified["sourceVertices"], 0);
        assert!(
            same(&row, &classified["input"]),
            "current complete Source input differs from actual TS producer evaluation"
        );
        let key = Key {
            ticket: Ticket {
                tile: id,
                generation: 1,
            },
            wall,
            generation: 1,
            digest: source.digest,
        };
        let error = match ready(prepare_complete_bounded(
            source.clone(),
            key.clone(),
            &p.world,
            &data,
            &|| false,
            pin,
        )) {
            Ok(_) => panic!("Source None invented a replacement"),
            Err(e) => e,
        };
        let native_close_outcome::Outcome::SourceNone(none) =
            native_close_outcome::classify(Err(error))?
        else {
            panic!("Source None invented modeled outcome")
        };
        assert!(none.matches(&Arc::downgrade(&source), &key));
        assert!(none.work > 0 && none.work <= WORK);
        let mut stale = key.clone();
        stale.ticket.generation += 1;
        assert!(!none.matches(&Arc::downgrade(&source), &stale));
        let cancel = match ready(prepare_complete_bounded(
            source.clone(),
            key.clone(),
            &p.world,
            &data,
            &|| true,
            pin,
        )) {
            Ok(_) => panic!("cancelled replacement"),
            Err(e) => e,
        };
        assert!(cancel.downcast_ref::<SourceNone>().is_none());
        let low = match ready(prepare_complete_bounded(
            source.clone(),
            key.clone(),
            &p.world,
            &data,
            &|| false,
            PREPARATION_BYTES,
        )) {
            Ok(_) => panic!("unfunded replacement"),
            Err(e) => e,
        };
        assert!(low.downcast_ref::<SourceNone>().is_none());
        println!(
            "R238_SOURCE_NONE wall={wall} work={} original_links={} original_parents={:?} coarse_retained=true input_pin={pin}",
            none.work,
            w.links.len(),
            w.parents
        );
        assert!(!native_close_outcome::publish_empty(
            &none,
            &source,
            &key,
            &index,
            false,
            &|| false,
            &mut last_eye
        )?);
        assert!(!native_close_outcome::publish_empty(
            &none,
            &source,
            &key,
            &index,
            true,
            &|| true,
            &mut last_eye
        )?);
        assert!(!native_close_outcome::publish_empty(
            &none,
            &source,
            &stale,
            &index,
            true,
            &|| false,
            &mut last_eye
        )?);
        assert_eq!(last_eye, Some(eye));
        assert!(native_close_outcome::publish_empty(
            &none,
            &source,
            &key,
            &index,
            true,
            &|| false,
            &mut last_eye
        )?);
        assert_eq!(
            last_eye, None,
            "empty result must rebuild selection without motion"
        );
        proofs.push((none, key));
    }
    assert_eq!(
        last_eye, None,
        "stationary refill must be driven by production publication"
    );
    let retired = native_close_selection::retire_empty(&mut row_slots, |id| {
        native_close_selection::EmptyRowState {
            current: true,
            empty: proofs.iter().any(|(_, key)| key.wall == *id),
            cpu: if [3428, 4182].contains(id) { 0 } else { 1 },
            visible: ![3428, 4182].contains(id),
            summary: ![3428, 4182].contains(id),
            error: false,
        }
    })?;
    assert_eq!(retired, 2);
    assert_eq!(row_slots.len(), 52);
    assert_eq!(row_slots.capacity(), row_capacity);
    let (after, after_total) = collect()?;
    last_eye = Some(eye);
    let after_ids = after.iter().map(|r| r.2).collect::<Vec<_>>();
    drop(after);
    assert_eq!(after_ids.len(), 54);
    for id in &after_ids {
        if !row_slots.contains(id) {
            assert!(row_slots.len() < 54);
            row_slots.push(*id);
        }
    }
    assert_eq!(row_slots.len(), 54);
    assert_eq!(row_slots.capacity(), row_capacity);
    assert_eq!(before_total - after_total, 2);
    assert_eq!(source.empty_count(), 2);
    assert!(!after_ids.contains(&3428) && !after_ids.contains(&4182));
    assert_eq!(
        after_ids
            .iter()
            .copied()
            .filter(|id| before_ids.contains(id))
            .collect::<Vec<_>>(),
        before_ids
            .iter()
            .copied()
            .filter(|id| ![3428, 4182].contains(id))
            .collect::<Vec<_>>()
    );
    let mut bad_rows = vec![0u8];
    assert!(
        native_close_selection::retire_empty(&mut bad_rows, |_| {
            native_close_selection::EmptyRowState {
                current: true,
                empty: true,
                cpu: 0,
                visible: false,
                summary: false,
                error: true,
            }
        })
        .is_err()
    );
    assert_eq!(bad_rows, [0]);
    assert_eq!(
        native_close_selection::retire_empty(&mut bad_rows, |_| {
            native_close_selection::EmptyRowState {
                current: true,
                empty: false,
                cpu: 0,
                visible: false,
                summary: false,
                error: true,
            }
        })?,
        0
    );
    assert_eq!(bad_rows, [0]);
    let mut all_empty = (0..54).collect::<Vec<_>>();
    assert_eq!(
        native_close_selection::retire_empty(&mut all_empty, |_| {
            native_close_selection::EmptyRowState {
                current: true,
                empty: true,
                cpu: 0,
                visible: false,
                summary: false,
                error: false,
            }
        })?,
        54
    );
    assert!(all_empty.is_empty());
    let (off, off_count) = native_close_selection::collect(
        std::iter::once(native_close_selection::View {
            ticket: Ticket {
                tile: id,
                generation: 1,
            },
            source: &source,
            world: &p.world,
        }),
        eye,
        false,
        native_close_selection::Range { reach: 1024., keep: 1032., limit: 54, extend_authored: true },
        |_, _| panic!("inactive distance/visibility work"),
    )?;
    assert!(off.is_empty() && off_count == 0);
    drop(off);
    let (reentered, _) = collect()?;
    assert_eq!(reentered.iter().map(|r| r.2).collect::<Vec<_>>(), after_ids);
    drop(reentered);
    assert_eq!(source.empty_count(), 2);
    assert!(
        native_close_selection::collect(std::iter::empty(), eye, true,
            native_close_selection::Range { reach: 42., keep: 50., limit: 55, extend_authored: false },
            |_, _| false)
            .is_err()
    );
    let modeled_distance = source
        .walls
        .iter()
        .find(|w| w.id == 4334)
        .unwrap()
        .distance(eye)
        .unwrap();
    let (kept, _) = native_close_selection::collect(
        std::iter::once(native_close_selection::View {
            ticket: Ticket {
                tile: id,
                generation: 1,
            },
            source: &source,
            world: &p.world,
        }),
        eye,
        true,
        native_close_selection::Range {
            reach: modeled_distance - 0.01, keep: modeled_distance + 0.01,
            limit: 54, extend_authored: false,
        },
        |_, wall| wall == 4334,
    )?;
    assert!(kept.iter().any(|r| r.2 == 4334));
    drop(kept);
    let fresh = Arc::new(sop_world::building_close::Source::new(
        &index,
        id,
        source.digest,
        source
            .walls
            .iter()
            .map(|w| sop_world::building_close::Wall {
                id: w.id,
                parents: w.parents.clone(),
                input: w.input.clone(),
                links: w.links.clone(),
                bounds: w.bounds,
                normal: w.normal,
                shops: w.shops.clone(),
                plaques: w.plaques.clone(),
                foot: w.foot.clone(),
            })
            .collect(),
    )?);
    assert_eq!(fresh.empty_count(), 0);
    for (proof, key) in &proofs {
        assert!(!native_close_outcome::publish_empty(
            proof,
            &fresh,
            key,
            &index,
            true,
            &|| false,
            &mut last_eye
        )?);
    }
    drop(fresh);
    println!(
        "SOURCE_EMPTY_STATIONARY_REFILL before={} after={} excluded={} quota=54 unchanged_eye={eye:?} source_reentry_empty={}",
        before_ids.len(),
        after_ids.len(),
        before_total - after_total,
        source.empty_count()
    );
    let positive = Key {
        ticket: Ticket {
            tile: id,
            generation: 1,
        },
        wall: 4334,
        generation: 1,
        digest: source.digest,
    };
    let modeled = ready(prepare_complete_bounded(
        source.clone(),
        positive,
        &p.world,
        &data,
        &|| false,
        pin,
    ))?;
    assert!(
        !modeled.chunks.is_empty()
            && modeled.work <= WORK
            && modeled.peak_bytes <= PREPARATION_BYTES
    );
    assert!(
        world.ptr_eq(&Arc::downgrade(&p.world))
            && chunks.ptr_eq(&Arc::downgrade(&p.chunks))
            && p.close.is_empty()
    );
    println!(
        "R238_POSITIVE wall=4334 work={} peak={} retained={} chunks={}",
        modeled.work,
        modeled.peak_bytes,
        modeled.retained_bytes,
        modeled.chunks.len()
    );
    let native_close_outcome::Outcome::Modeled(modeled) =
        native_close_outcome::classify(Ok(modeled))?
    else {
        panic!("modeled wall classified empty")
    };
    assert_eq!(modeled.work, 4_271_583);
    drop(modeled);
    let weak = Arc::downgrade(&source);
    drop(p);
    drop(source);
    assert!(weak.upgrade().is_none() && world.upgrade().is_none() && chunks.upgrade().is_none());
    assert!(
        proofs.iter().all(|(proof, key)| !proof.matches(&weak, key)),
        "Source None proof cannot keep an owner alive"
    );
    Ok(())
}
