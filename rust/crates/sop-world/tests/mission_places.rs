use anyhow::Result;
use serde_json::json;
use sop_world::{
    MapIndex, mission_places,
    timetables::{self, Limits},
};

fn index() -> MapIndex {
    MapIndex::decode(include_bytes!(
        "../../../../public/data/ujezd_now/index.json"
    ))
    .unwrap()
}
#[test]
fn turns_nearby_stops_wrapping_and_stable_names_match_source() -> Result<()> {
    let raw = json!({"lines":[{"ref":"1","colour":null,"from":"A","to":"B","night":false,
        "pts":[[0,0],[100,0],[100,100],[0,100],[0,0]],"ends":[0,200],
        "stops":[[0,"A"],[10,"too close"],[100,"near turn"],[200,"B"],[399,"A"]],
        "turns":[{"at":120,"to":200,"where":"turn"}],"speed":[]} ]});
    let doc = timetables::parse_trams(&serde_json::to_vec(&raw)?, Limits::default())?;
    let result = mission_places::prepare(&index(), &doc)?;
    let p = result.items();
    assert_eq!(
        p.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["A", "turn", "B", "Újezd"]
    );
    assert_eq!([p[1].x, p[1].y], [100., 20.]);
    assert_eq!([p[2].x, p[2].y], [100., 100.]);
    Ok(())
}
#[test]
fn actual_lines_produce_complete_ordered_bounded_places() -> Result<()> {
    let doc = timetables::parse_trams(
        include_bytes!("../../../../public/data/ujezd_now/lines.json"),
        Limits::default(),
    )?;
    let places = mission_places::prepare(&index(), &doc)?;
    assert_eq!(places.items().len(), 465);
    assert_eq!(places.items()[0].name, "Sídliště Petřiny");
    assert_eq!(
        [places.items()[0].x, places.items()[0].y],
        [-4794.86, 616.47]
    );
    assert_eq!(places.items().last().unwrap().name, "Újezd");
    assert!(places.retained_bytes() < sop_core::taxi_mission::MAX_SNAPSHOT_BYTES);
    // Optional fresh execution of the unchanged Source constructors; no frozen
    // renderer/audio precision corpus is needed for this ordered data check.
    if let Some(path) = std::env::var_os("SOP_MISSION_PLACES_REFERENCE") {
        let expected: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        let expected = expected.as_array().unwrap();
        assert_eq!(expected.len(), places.items().len());
        for (i, (expected, actual)) in expected.iter().zip(places.items()).enumerate() {
            assert_eq!(expected["name"].as_str().unwrap(), actual.name, "place {i}");
            assert!(
                (expected["x"].as_f64().unwrap() - actual.x).abs() < 1e-6,
                "place {i} x"
            );
            assert!(
                (expected["y"].as_f64().unwrap() - actual.y).abs() < 1e-6,
                "place {i} y"
            );
        }
    }
    // A cold-source failure cannot become a successful empty catalogue.
    let mut invalid = doc.raw().clone();
    invalid["lines"][0]["pts"] = json!([[0, 0], [0, 0]]);
    let invalid = timetables::parse_trams(&serde_json::to_vec(&invalid)?, Limits::default())?;
    assert!(mission_places::prepare(&index(), &invalid).is_err());
    Ok(())
}

#[test]
fn actual_source_praha_sights_are_complete_ordered_and_projected() -> Result<()> {
    let index = MapIndex::decode(include_bytes!(
        "../../../../public/data/praha_now/index.json"
    ))?;
    let sights = mission_places::prepare_sights(&index)?;
    assert_eq!(sights.items().len(), 13);
    assert_eq!(sights.items()[0].name, "Pražský hrad");
    assert_eq!(sights.items()[12].name, "Výstaviště");
    let theatre = &sights.items()[5];
    assert_eq!(theatre.name, "Národní divadlo");
    let expected = index.projection()?.to_local(14.4134, 50.0810)?;
    assert_eq!([theatre.x, theatre.y], expected);
    assert!(sights.retained_bytes() < 16 * 1024);
    let small = mission_places::prepare_sights(&self::index())?;
    assert!(
        small.items().len() < 13,
        "strict source inMap must not import outside sights"
    );
    Ok(())
}
