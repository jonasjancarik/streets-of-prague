use super::*;

#[test]
fn first_shared_cell_matches_source_ray_grid_before_free_door_selection() {
    // rayGrid.ts on the z=63 wall returns B,C,D,A. D starts in cell 1
    // but its far endpoint enters cell 0. All four compete for one door.
    let rows = [(69.,56.,69.,70.), (62.,56.,65.,68.), (60.,58.,66.,74.),
        (68.,54.,60.,78.), (99.,56.,64.,70.)].map(|(x,z,px,pz)|
            Address(x,-z,px,-pz,String::new(),String::new()));
    for offset in [0., -128., 64.] {
        let shifted = rows.each_ref().map(|a|
            Address(a.0+offset,a.1-offset,a.2+offset,a.3-offset,String::new(),String::new()));
        let o = offset as f32;
        assert_eq!(super::super::address_order(&shifted, [[57.+o,0.,63.+o],[75.+o,4.,63.+o]]).unwrap(), [1,2,3,0]);
    }
}

#[test]
fn mount_selection_reads_only_needed_files_and_all_cross_boundary_address_cells() {
    use std::{cell::RefCell, task::{Context as Task, Poll, Waker}};
    struct Files(RefCell<Vec<String>>);
    impl AssetSource for Files {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            self.0.borrow_mut().push(path.into());
            match path {
                "addresses.json" => Ok(br#"{"cell":100,"cells":["1_0","0_0","0_0","0_-1","1_-1","2_0"]}"#.to_vec()),
                _ if path.starts_with("addresses/") => Ok(b"[]".to_vec()),
                _ => anyhow::bail!("unexpected read"),
            }
        }
    }
    let map = index();
    let tile = map.tile_ids().next().unwrap();
    let files = Files(RefCell::default());
    for bounds in [None, Some([[80.,-2.],[84.,2.]])] {
        let task = fetch(&files, &map, tile, bounds, false);
        let Poll::Ready(result) = std::pin::pin!(task).poll(&mut Task::from_waker(Waker::noop())) else {panic!() };
        assert_eq!(result.unwrap().tile_json_bytes,0);
        if bounds.is_none() { assert!(files.0.borrow().is_empty()); }
    }
    assert_eq!(files.0.into_inner(), ["addresses.json","addresses/0_-1.json","addresses/0_0.json",
        "addresses/1_-1.json","addresses/1_0.json"]);
}

#[test]
fn street_corner_uses_source_sampled_cell_order_and_only_local_junctions() {
    let edge = |name:&str, pts:[[f64;2];2]| -> Street {
        serde_json::from_value(serde_json::json!({"id":name,"name":name,
            "pts":pts,"u":"junction","v":name,"width":5.,"hw":"residential"})).unwrap()
    };
    let mut input = Inputs {
        addresses:vec![], roads:vec![edge("East",[[0.,0.],[22.,0.]]),
            edge("Remote",[[100.,100.],[120.,100.]])],
        bytes:0,peak_bytes:0,tile_json_bytes:0,road_json_bytes:0,digest:[0;32],
    };
    let mut work=0;
    assert!(input.corner(0.,4.,0.,-1.,&mut work).unwrap().is_none());
    input.roads.push(edge("West",[[0.,0.],[-22.,0.]]));
    for _ in 0..2 {
        // Literal streetCorner(new StreetNames(edges),0,4,0,-1).
        assert_eq!(input.corner(0.,4.,0.,-1.,&mut work).unwrap(),
            Some(("West".into(),"junction|West|2|-1".into(),4.)));
        input.roads.reverse();
    }
    assert!(work > 0);
    work = super::super::WORK - input.roads.len();
    assert!(input.corner(0.,4.,0.,-1.,&mut work).is_err());
}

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
    let mut tile = serde_json::json!({"i":id.0,"j":id.1,"box":map.tile_bounds(id).unwrap(),"drive":[edge("first","A"),edge("same","B")],"walk":[edge("same","duplicate"),edge("last","C"),edge("unnamed","")],"ignored_geometry":vec![0;TILE_INPUT_BYTES / 2]});
    let raw = serde_json::to_vec(&tile).unwrap();
    assert!(raw.len() > TILE_INPUT_BYTES); // Whole input guard remains real.
    assert!(header(&raw, &map, id).is_err());
    tile["ignored_geometry"] = serde_json::json!(vec![0; 300000]);
    let raw = serde_json::to_vec(&tile).unwrap();
    assert!(raw.len() > 512 * 1024 && raw.len() <= TILE_INPUT_BYTES);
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
    compare_praha_projection("SOP_NATIVE_DATA", 49, 379794);
}

#[test]
#[ignore = "installed Praha tile set including utility data via SOP_INSTALLED_PRAHA"]
fn installed_praha_utility_neighbors_keep_complete_original_road_projection() {
    compare_praha_projection("SOP_INSTALLED_PRAHA", 52, 380846);
}

fn compare_praha_projection(variable: &str, count: usize, largest: u64) {
    let root = std::path::PathBuf::from(std::env::var_os(variable).expect("actual Praha data"));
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
    assert_eq!(found, count);
    assert_eq!(max, largest);
}
