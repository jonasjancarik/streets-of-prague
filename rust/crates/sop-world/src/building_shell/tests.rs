use super::*;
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
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture disk source is immediate"),
    }
}
fn area(v: [Vertex; 3]) -> f64 {
    let p = v.map(|v| v.position.map(f64::from));
    let a = std::array::from_fn::<_, 3, _>(|i| p[1][i] - p[0][i]);
    let b = std::array::from_fn::<_, 3, _>(|i| p[2][i] - p[0][i]);
    (a[1] * b[2] - a[2] * b[1])
        .hypot(a[2] * b[0] - a[0] * b[2])
        .hypot(a[0] * b[1] - a[1] * b[0])
        * 0.5
}
#[test]
fn actual_source_shell_keeps_complete_parent_area_and_fine_exclusion_transaction() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let id = crate::streaming::TileId(2, 1);
    let inputs = ready(Inputs::fetch(&files, &index, id)).unwrap();
    let tile = ready(crate::tile_job::TileBytes::fetch(&files, &index, id))
        .unwrap()
        .build(index.clone())
        .unwrap();
    let raw = crate::unpack(&ready(files.read("tiles/2_1.ipr.bin.gz")).unwrap()).unwrap();
    let source = || {
        Mesh::ipr(
            &raw,
            [
                tile.world.tiles[0].metadata.r#box[0],
                tile.world.tiles[0].metadata.r#box[1],
            ],
            tile.world.tiles[0].metadata.ipr.as_ref().unwrap(),
        )
        .unwrap()
    };
    let made = prepare(&tile.world, &inputs, &raw, &[]).unwrap();
    assert!(
        made.owns(&index)
            && made.stats.output_triangles > 0
            && made.stats.party_groups > 0
            && made.stats.mapped_groups > 0
    );
    assert!(made.stats.roof_clutter.aerials>0&&made.stats.roof_clutter.pots>0&&made.stats.roof_clutter.dormers>0&&made.stats.roof_clutter.slope_chimneys>0);
    assert_eq!(made.roof_chunks.iter().map(|c|c.indices.len()/3).sum::<usize>(),made.stats.roof_clutter.triangles);
    assert!(made.stats.preparation_bound<=crate::facade_route::MAX_PREPARATION_BYTES);
    let mesh = source();
    let expected = made
        .parents
        .iter()
        .map(|&p| {
            area(
                mesh.vertices[p as usize * 3..p as usize * 3 + 3]
                    .try_into()
                    .unwrap(),
            )
        })
        .sum::<f64>();
    let actual = made
        .chunks
        .iter()
        .flat_map(|c| {
            c.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| area(p.map(|i| c.vertices[i as usize])))
        })
        .sum::<f64>();
    assert!(
        (actual - expected).abs() < expected * 0.0001,
        "bay split lost/duplicated source parent area: {actual}/{expected}"
    );
    let excluded = made.parents[0];
    let protected = prepare(&tile.world, &inputs, &raw, &[excluded]).unwrap();
    assert!(!protected.parents.contains(&excluded) && protected.stats.excluded_parents > 0);
    let mut mesh = source();
    mesh.visibility.push(crate::VisibilityRange {
        vertices: excluded as usize * 3..excluded as usize * 3 + 3,
        policy: crate::Visibility {
            above_only: true,
            ..Default::default()
        },
    });
    let bytes = crate::asset_hash::sha256(bytemuck::cast_slice(&mesh.vertices));
    let (receipt, chunks) = protected.install(&mut mesh, 0).unwrap();
    assert!(receipt.owns(&index) && !chunks.is_empty());
    assert_eq!(
        bytes,
        crate::asset_hash::sha256(bytemuck::cast_slice(&mesh.vertices))
    );
    let overlap = prepare(&tile.world, &inputs, &raw, &[]).unwrap();
    let count = mesh.visibility.len();
    assert!(overlap.install(&mut mesh, 0).is_err());
    assert_eq!(mesh.visibility.len(), count);
    assert!(prepare_limited(&tile.world, &inputs, &raw, &[], 1).is_err());
}
