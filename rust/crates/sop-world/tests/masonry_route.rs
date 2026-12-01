//! One existing genuine route, no regenerated corpus or render/device execution.
use sop_world::{
    MapIndex, Mesh, TileMetadata,
    facade_route::{self, FacadeFamily},
};
#[test]
#[ignore = "set SOP_FACADE_CACHE to the existing directed Prague route cache"]
fn actual_directed_route_retains_every_masonry_primary_and_ticket_stream() {
    let data =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
    let cache = std::path::PathBuf::from(
        std::env::var_os("SOP_FACADE_CACHE").expect("actual existing cache path"),
    );
    let index = MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap();
    for (key, i, j, expected) in [("2_1", 2, 1, 53201), ("2_2", 2, 2, 52813)] {
        let tile = TileMetadata::decode(
            &std::fs::read(data.join(format!("tiles/{key}.json"))).unwrap(),
            &index,
            i,
            j,
        )
        .unwrap();
        let ipr = sop_world::unpack(
            &std::fs::read(data.join(format!("tiles/{key}.ipr.bin.gz"))).unwrap(),
        )
        .unwrap();
        let encoded = std::fs::read(cache.join(format!("tiles/{key}.facades.bin"))).unwrap();
        let p = facade_route::prepare(&encoded, &index, &tile, &ipr).unwrap();
        let mut mesh = Mesh::ipr(
            &ipr,
            [tile.r#box[0], tile.r#box[1]],
            tile.ipr.as_ref().unwrap(),
        )
        .unwrap();
        let chunks = p.apply_families(&mut mesh).unwrap();
        let selected = chunks
            .iter()
            .filter(|c| c.family == FacadeFamily::Masonry)
            .collect::<Vec<_>>();
        assert_eq!(
            selected
                .iter()
                .map(|c| c.geometry.indices.len() / 3)
                .sum::<usize>(),
            expected
        );
        assert_eq!(p.triangle_counts()[0], expected);
        for c in &selected {
            assert_eq!(c.geometry.vertices.len(), c.geometry.attributes.len());
            assert!(c.geometry.attributes.iter().all(|a| a.detail[2] == 0.));
            assert!(c.geometry.visibility.street_only);
        }
        let metal = chunks
            .iter()
            .filter(|c| c.family == FacadeFamily::Metal)
            .collect::<Vec<_>>();
        let expected_metal = if key == "2_1" { 12353 } else { 16284 };
        assert_eq!(
            metal
                .iter()
                .map(|c| c.geometry.indices.len() / 3)
                .sum::<usize>(),
            expected_metal
        );
        assert!(metal.iter().all(|c| {
            c.geometry
                .attributes
                .iter()
                .all(|a| matches!(a.detail[2], 6. | 8. | 15.))
        }));
        let signs = chunks
            .iter()
            .filter(|c| c.family == FacadeFamily::ShopSign)
            .collect::<Vec<_>>();
        let sign_count = if key == "2_1" { 81 } else { 56 };
        assert_eq!(
            signs
                .iter()
                .map(|c| c.geometry.indices.len() / 3)
                .sum::<usize>(),
            sign_count
        );
        assert!(
            signs
                .iter()
                .all(|c| c.geometry.attributes.iter().all(|a| a.detail[2] == 13.))
        );
        let paint = chunks
            .iter()
            .filter(|c| c.family == FacadeFamily::Paint)
            .collect::<Vec<_>>();
        let n = if key == "2_1" { 28075 } else { 24568 };
        assert_eq!(
            paint
                .iter()
                .map(|c| c.geometry.indices.len() / 3)
                .sum::<usize>(),
            n
        );
        assert!(paint.iter().all(|c| {
            c.geometry
                .attributes
                .iter()
                .all(|a| matches!(a.detail[2], 11. | 12.))
        }));
        let finish = chunks
            .iter()
            .filter(|c| c.family == FacadeFamily::Finish)
            .collect::<Vec<_>>();
        let n = if key == "2_1" { 192 } else { 176 };
        assert_eq!(
            finish
                .iter()
                .map(|c| c.geometry.indices.len() / 3)
                .sum::<usize>(),
            n
        );
        assert!(finish.iter().all(|c| {
            c.geometry
                .attributes
                .iter()
                .all(|a| matches!(a.detail[2], 7. | 10. | 14. | 16.))
        }));
        let typed = chunks
            .iter()
            .map(|c| c.geometry.indices.len() / 3)
            .sum::<usize>();
        let fine = (mesh.vertices.len() - p.provenance().ipr_triangles * 3) / 3;
        assert_eq!(typed + fine, p.primary_triangles());
        println!(
            "{key} source_masonry={expected} chunks={} payload={} retained={} all_primaries={}",
            selected.len(),
            selected.iter().map(|c| c.bytes()).sum::<usize>(),
            selected.iter().map(|c| c.retained_bytes()).sum::<usize>(),
            p.primary_triangles()
        );
    }
}
