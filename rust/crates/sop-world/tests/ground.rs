use sop_world::{
    HeightGrid, MapIndex, Mesh, TileMetadata,
    bounded::{Tile, World},
    unpack,
};
#[test]
fn ground_level_route_matches_typescript_height_sampler() {
    let index =
        MapIndex::decode(include_bytes!("../../../tests/fixtures/ujezd/index.json")).unwrap();
    let mut tiles = Vec::new();
    for (j, json, bytes) in [
        (
            1,
            include_bytes!("../../../tests/fixtures/ujezd/2_1.json").as_slice(),
            include_bytes!("../../../tests/fixtures/ujezd/2_1.height.bin.gz").as_slice(),
        ),
        (
            2,
            include_bytes!("../../../tests/fixtures/ujezd/2_2.json").as_slice(),
            include_bytes!("../../../tests/fixtures/ujezd/2_2.height.bin.gz").as_slice(),
        ),
    ] {
        let metadata = TileMetadata::decode(json, &index, 2, j).unwrap();
        let grid =
            HeightGrid::decode(&unpack(bytes).unwrap(), &index.terrain, index.reference()).unwrap();
        tiles.push(Tile { metadata, grid });
    }
    let w = World::new(index, tiles, Mesh::default(), 0, 0).unwrap();
    let golden: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/ground.json")).unwrap();
    let tolerance = golden["tolerance_m"].as_f64().unwrap();
    for p in golden["samples"].as_array().unwrap() {
        let (x, y, h) = (
            p[0].as_f64().unwrap(),
            p[1].as_f64().unwrap(),
            p[2].as_f64().unwrap(),
        );
        assert!(
            (w.ground(x, y) - h).abs() <= tolerance,
            "at {x},{y}: {} != {h}",
            w.ground(x, y)
        );
    }
}
