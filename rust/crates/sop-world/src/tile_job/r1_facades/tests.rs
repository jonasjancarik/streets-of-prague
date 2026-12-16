use super::*;
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, path: &str) -> Result<Vec<u8>> {
        crate::validate_path(path)?;
        let file = self.0.join(path);
        ensure!(
            std::fs::metadata(&file)?.len() <= crate::MAX_ASSET_BYTES as u64,
            "fixture encoded cap"
        );
        Ok(std::fs::read(file)?)
    }
    async fn read_optional(&self, path: &str) -> Result<Option<Vec<u8>>> {
        match self.read(path).await {
            Ok(v) => Ok(Some(v)),
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture source must be immediate"),
    }
}
#[test]
#[ignore = "requires explicit genuine local SOP_R1_FACADE_CACHE; CPU only"]
fn actual_authentic_cache_has_bounded_sequenced_capture_and_same_support() {
    let data =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let cache = Files(
        std::env::var_os("SOP_R1_FACADE_CACHE")
            .expect("explicit actual cache path")
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&ready(data.read("index.json")).unwrap()).unwrap());
    let id = match std::env::var("SOP_R1_FACADE_TILE")
        .as_deref()
        .unwrap_or("2_1")
    {
        "2_1" => crate::streaming::TileId(2, 1),
        "2_2" => crate::streaming::TileId(2, 2),
        _ => panic!("bounded actual fixture tile"),
    };
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&data)).unwrap());
    let catalogue = Arc::new(
        crate::native_bins::Catalogue::decode(
            index.clone(),
            &ready(data.read("street-furniture.json")).unwrap(),
            &ready(data.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let standing=if std::env::var_os("SOP_STANDING_TREES").is_some(){crate::standing_trees::Request::Requested}else{crate::standing_trees::Request::Unrequested};
    let baseline = ready(TileBytes::fetch(&data, &index, id))
        .unwrap()
        .with_standing_request(standing)
        .build_r1(
            index.clone(),
            Some(sources.clone()),
            Some(catalogue.clone()),
            || false,
        )
        .unwrap();
    let mut input = ready(TileBytes::fetch(&data, &index, id)).unwrap().with_standing_request(standing);
    ready(input.fetch_facades(&cache, &data));
    let encoded = input.facade_staging_bytes;
    let tile = TileMetadata::decode(&input.metadata, &index, id.0, id.1).unwrap();
    let raw = unpack(input.ipr.as_ref().unwrap()).unwrap();
    let plan = crate::facade_route::plan(
        input.facades.as_ref().unwrap().as_ref().unwrap(),
        &index,
        &tile,
        &raw,
    )
    .unwrap();
    let result = input.build_r1(index.clone(), Some(sources), Some(catalogue), || false);
    let prepared = result.unwrap();
    // The historical refusal fixture must really cross the old target and
    // must still pass every geometry comparison below.
    if std::env::var_os("SOP_R1_EXPECT_RETAINED_REFUSAL").is_some() {
        assert!(prepared.cpu_budget_bytes > physics_budget::RETAINED_BYTES);
        assert!(physics_budget::retained_room(
            physics_budget::INPUT_BYTES+physics_budget::RETAINED_BYTES,
            prepared.cpu_budget_bytes).is_err());
    }
    assert!(
        prepared.facade_error.is_none(),
        "{:?}",
        prepared.facade_error
    );
    let facade = prepared.facades.as_ref().unwrap();
    assert!(facade.retained_bytes() <= plan.retained_bound);
    physics_budget::retained_room(physics_budget::WORKER_BYTES,prepared.cpu_budget_bytes).unwrap();
    let source = prepared.physics.as_ref().unwrap().as_ref().unwrap();
    let before = baseline.physics.as_ref().unwrap().as_ref().unwrap();
    source
        .check_world(&index, &prepared.world, id, prepared.source_digest)
        .unwrap();
    assert_eq!(baseline.source_digest, prepared.source_digest);
    assert_eq!(source.layers().len(), before.layers().len());
    for (a, b) in source.layers().iter().zip(before.layers()) {
        assert_eq!(a.kind(), b.kind());
        assert_eq!(
            bytemuck::cast_slice::<[f64; 3], u8>(a.positions()),
            bytemuck::cast_slice::<[f64; 3], u8>(b.positions())
        );
        assert_eq!(a.triangles(), b.triangles());
    }
    for [x, y] in [[2.7, -184.], [81.3, -214.2], [80.6, -206.], [0., -180.]] {
        assert_eq!(prepared.world.ground(x, y), baseline.world.ground(x, y));
    }
    let normal = prepared
        .chunks
        .iter()
        .map(crate::chunks::Chunk::bytes)
        .sum::<usize>();
    let typed = prepared
        .facade_chunks
        .iter()
        .map(crate::facade_route::FacadeChunk::bytes)
        .sum::<usize>();
    assert_eq!(
        prepared
            .facade_chunks
            .iter()
            .map(|c| c.geometry.indices.len() / 3)
            .sum::<usize>(),
        facade.primary_triangles()
    );
    assert!(
        prepared
            .facade_chunks
            .iter()
            .all(|c| c.bytes() <= 4 * 1024 * 1024)
    );
    eprintln!(
        "R1 facade actual encodedCapacity={encoded} plan={plan:?} retainedTile={} facadeOwner={} sourceIR={} normalGPU={normal} typedGPU={typed} groups={} primaryTriangles={}",
        prepared.cpu_budget_bytes,
        facade.retained_bytes(),
        source.retained_bytes(),
        facade.groups().len(),
        facade.primary_triangles()
    );
}
