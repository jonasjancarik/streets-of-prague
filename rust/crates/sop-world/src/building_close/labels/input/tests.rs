use super::*;

fn index() -> Arc<MapIndex> {
    Arc::new(
        MapIndex::decode(include_bytes!(
            "../../../../../../tests/fixtures/ujezd/index.json"
        ))
        .unwrap(),
    )
}
fn edge(id: &str, name: &str) -> serde_json::Value {
    serde_json::json!({"id":id,"name":name,"hw":"residential","pts":[[0.,0.],[2.,1.]],"u":"a","v":"b","width":5.})
}
#[test]
fn road_projection_preserves_authentication_order_filter_and_preallocation_refusal() {
    let map = index();
    let id = map.tile_ids().next().unwrap();
    let mut tile = serde_json::json!({"i":id.0,"j":id.1,"box":map.tile_bounds(id).unwrap(),"drive":[edge("first","A"),edge("same","B")],"walk":[edge("same","duplicate"),edge("last","C"),edge("unnamed","")],"ignored_geometry":vec![0;300000]});
    let raw = serde_json::to_vec(&tile).unwrap();
    assert!(raw.len() > TILE_INPUT_BYTES); // Whole input guard remains real.
    assert!(header(&raw, &map, id).is_err());
    tile["ignored_geometry"] = serde_json::json!(vec![0; 140000]);
    let raw = serde_json::to_vec(&tile).unwrap();
    assert!(raw.len() > 256 * 1024 && raw.len() <= TILE_INPUT_BYTES);
    let mut roads = Vec::new();
    let mut peak = 0;
    append_roads(
        &raw,
        &map,
        id,
        &Vec::new(),
        &mut roads,
        raw.capacity(),
        &mut peak,
    )
    .unwrap();
    assert_eq!(
        roads.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        ["first", "same", "last"]
    );
    assert_eq!(roads[1].name.as_deref(), Some("B"));
    assert!(peak < INPUT_PHASE_BYTES);
    let held = format!("{roads:?}");
    assert!(
        append_roads(
            &raw,
            &map,
            id,
            &Vec::new(),
            &mut roads,
            INPUT_PHASE_BYTES,
            &mut peak
        )
        .is_err()
    );
    assert_eq!(
        format!("{roads:?}"),
        held,
        "refuse before allocating/altering accepted rows"
    );
    tile["i"] = serde_json::json!(id.0 + 1);
    assert!(header(&serde_json::to_vec(&tile).unwrap(), &map, id).is_err());
    tile["i"] = serde_json::json!(id.0);
    tile["box"][0] = serde_json::json!(999999.);
    assert!(header(&serde_json::to_vec(&tile).unwrap(), &map, id).is_err());
    tile["box"] = serde_json::json!(map.tile_bounds(id).unwrap());
    tile["drive"][0]["pts"] = serde_json::json!("bad");
    assert!(
        append_roads(
            &serde_json::to_vec(&tile).unwrap(),
            &map,
            id,
            &Vec::new(),
            &mut roads,
            0,
            &mut peak
        )
        .is_err()
    );
}

#[test]
#[ignore = "actual immutable Praha JSON via SOP_NATIVE_DATA; no World/graphics build"]
fn actual_praha_oversized_neighbors_keep_complete_original_road_projection() {
    let root =
        std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").expect("actual Praha data"));
    let map = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    assert_eq!(map.area, "praha");
    let mut found = 0;
    let mut max = 0;
    for id in map.tile_ids() {
        let path = root.join(format!("tiles/{}_{}.json", id.0, id.1));
        let length = std::fs::metadata(&path).unwrap().len();
        if length <= 256 * 1024 {
            continue;
        }
        found += 1;
        max = max.max(length);
        let raw = std::fs::read(path).unwrap();
        let old = crate::TileMetadata::decode(&raw, &map, id.0, id.1).unwrap();
        let mut expected = Vec::<Street>::new();
        for e in old.drive.into_iter().chain(old.walk) {
            if e.name.as_ref().is_none_or(String::is_empty)
                || e.bridge
                || e.tunnel
                || e.level.is_some_and(|l| l != 0)
                || e.hw == "steps"
                || expected.iter().any(|r| r.id == e.id)
            {
                continue;
            }
            expected.push(e);
        }
        let mut actual = Vec::new();
        let mut peak = 0;
        let road_bytes = append_roads(
            &raw,
            &map,
            id,
            &Vec::new(),
            &mut actual,
            raw.capacity(),
            &mut peak,
        )
        .unwrap();
        assert_eq!(
            format!("{actual:?}"),
            format!("{expected:?}"),
            "actual Source order+all Street fields {id:?}"
        );
        println!(
            "{}",
            serde_json::json!({"tile":[id.0,id.1],"raw":raw.len(),"roads_json":road_bytes,"eligible":actual.len(),"retained":retained(&Vec::new(),&actual),"peak_bound":peak})
        );
    }
    assert_eq!(found, 49);
    assert_eq!(max, 379794);
}
