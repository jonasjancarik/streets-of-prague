use sop_world::*;
fn index() -> MapIndex {
    MapIndex::decode(include_bytes!("../../../tests/fixtures/ujezd/index.json")).unwrap()
}
fn tile() -> TileMetadata {
    TileMetadata::decode(
        include_bytes!("../../../tests/fixtures/ujezd/tile.json"),
        &index(),
        2,
        1,
    )
    .unwrap()
}
fn heights() -> Vec<u8> {
    unpack(include_bytes!(
        "../../../tests/fixtures/ujezd/2_1.height.bin.gz"
    ))
    .unwrap()
}
fn ipr() -> Vec<u8> {
    unpack(include_bytes!(
        "../../../tests/fixtures/ujezd/2_1.ipr.bin.gz"
    ))
    .unwrap()
}
#[test]
fn real_tile_matches_typescript_golden() {
    let index = index();
    let tile = tile();
    let golden: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/ujezd/golden.json"))
            .unwrap();
    let grid = HeightGrid::decode(&heights(), &index.terrain, index.reference()).unwrap();
    for pair in golden["heights"].as_array().unwrap() {
        let i = pair[0].as_u64().unwrap() as usize;
        assert!((grid.heights[i] - pair[1].as_f64().unwrap()).abs() < 0.00001);
    }
    let ground = Mesh::terrain(&grid, [tile.r#box[0], tile.r#box[1]]);
    assert_eq!(ground.vertices.len() / 3, 62 * 62 * 2);
    assert!(
        ground.vertices.iter().all(|v| v.normal[1] > 0.0),
        "terrain faces upward with back-face culling"
    );
    let mesh = Mesh::ipr(
        &ipr(),
        [tile.r#box[0], tile.r#box[1]],
        tile.ipr.as_ref().unwrap(),
    )
    .unwrap();
    assert_eq!(mesh.vertices.len(), 5196 * 3);
    for (vertex, expected) in mesh
        .vertices
        .iter()
        .zip(golden["first_ipr_triangle"].as_array().unwrap())
    {
        for k in 0..3 {
            assert!((vertex.position[k] as f64 - expected[k].as_f64().unwrap()).abs() < 0.0001);
        }
    }
    assert_eq!(grid.sample(0.0, 0.0), grid.heights[0]);
    assert!((grid.sample(125.0, 125.0) - grid.heights[31 * 63 + 31]).abs() < 1e-10);
}
#[test]
fn malformed_and_future_data_rejected() {
    let index = index();
    let tile = tile();
    let counts = tile.ipr.as_ref().unwrap();
    for bytes in [vec![], vec![0; 7], ipr()[..ipr().len() - 1].to_vec()] {
        assert!(Mesh::ipr(&bytes, [0.0; 2], counts).is_err());
    }
    let mut bytes = ipr();
    bytes[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Mesh::ipr(&bytes, [0.0; 2], counts).is_err());
    assert!(
        Mesh::ipr(
            &ipr(),
            [0.0; 2],
            &IprCounts {
                triangles: 5196,
                buildings: 0
            }
        )
        .is_err()
    );
    for size in [0, 1, 63 * 63 * 2 - 1, 63 * 63 * 3 + 1] {
        assert!(HeightGrid::decode(&vec![0; size], &index.terrain, 180.0).is_err());
    }
    assert!(unpack(&[0x1f, 0x8b, 8, 0]).is_err());
    let mut json: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/ujezd/index.json")).unwrap();
    json["format"] = 3.into();
    assert!(MapIndex::decode(&serde_json::to_vec(&json).unwrap()).is_err());
    json["format"] = 2.into();
    json["terrain"]["n"] = u64::MAX.into();
    assert!(MapIndex::decode(&serde_json::to_vec(&json).unwrap()).is_err());
    assert!(
        TileMetadata::decode(
            include_bytes!("../../../tests/fixtures/ujezd/tile.json"),
            &index,
            1,
            1
        )
        .is_err()
    );
    for path in [
        "../index.json",
        "/index.json",
        "tiles\\x",
        "http://a",
        "tiles//x",
        "tiles/%2e%2e/x",
    ] {
        assert!(validate_path(path).is_err());
    }
}
#[test]
fn legacy_optional_bytes_and_zero_mesh() {
    let index = index();
    let tile = tile();
    let mut data = heights();
    data.truncate(63 * 63 * 2);
    assert!(
        HeightGrid::decode(&data, &index.terrain, 180.0)
            .unwrap()
            .labels
            .is_none()
    );
    let mut data = ipr();
    data.truncate(data.len() - 5196);
    assert_eq!(
        Mesh::ipr(&data, [0.0; 2], tile.ipr.as_ref().unwrap())
            .unwrap()
            .vertices
            .len(),
        5196 * 3
    );
    assert!(
        Mesh::ipr(
            &[0; 8],
            [0.0; 2],
            &IprCounts {
                triangles: 0,
                buildings: 0
            }
        )
        .unwrap()
        .vertices
        .is_empty()
    );
}
