use sop_world::{sound_surface::SoundTile, streaming::TileId, tile_sources::TileSources};
#[test]
fn actual_source_landmark_selection_proves_only_unaffected_tiles_ready() {
    let data: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/tile-sources.json"))
            .unwrap();
    let mut affected = 0;
    for case in data["cases"].as_array().unwrap() {
        let manifest =
            (!case["landmarks"].is_null()).then(|| serde_json::to_vec(&case["landmarks"]).unwrap());
        let sources = TileSources::decode(manifest.as_deref()).unwrap();
        assert!(sources.known());
        let (i, j) = case["key"].as_str().unwrap().split_once('_').unwrap();
        let id = TileId(i.parse().unwrap(), j.parse().unwrap());
        let tile = SoundTile::decode(&serde_json::to_vec(&case["tile"]).unwrap()).unwrap();
        let result = sources.prepare_sound(id, tile);
        assert_eq!(
            result.is_err(),
            case["affected"].as_bool().unwrap(),
            "{}",
            case["name"]
        );
        if case["affected"] == true {
            affected += 1;
            assert!(result.err().unwrap().to_string().contains("Hus lawn"));
        }
    }
    assert!(affected > 0);
}
#[test]
fn unknown_and_malformed_effective_inputs_never_publish_fake_hard_ground() {
    let tile = || {
        SoundTile::decode(br#"{"box":[0,0,10,10],"areas":{},"roads":{},"buildings":[]}"#).unwrap()
    };
    assert!(!TileSources::default().known());
    assert!(
        TileSources::default()
            .prepare_sound(TileId(0, 0), tile())
            .is_err()
    );
    assert!(
        TileSources::decode(None)
            .unwrap()
            .prepare_sound(TileId(0, 0), tile())
            .is_ok()
    );
    for bytes in [
        b"null".as_slice(),
        b"{}",
        br#"[{"name":"hus","tiles":["0_0"],"polygons":[]}]"#,
        br#"[{"name":"hus","tiles":["00_0"],"polygons":[[[[0,0],[1,0],[0,1]]]]}]"#,
    ] {
        assert!(TileSources::decode(Some(bytes)).is_err());
    }
    assert!(TileSources::decode(Some(&vec![b' '; 4 * 1024 * 1024 + 1])).is_err());
    assert!(TileSources::decode(Some(&[b'['; 33])).is_err());
}
