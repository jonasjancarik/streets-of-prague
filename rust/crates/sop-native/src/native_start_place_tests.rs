use super::*;
use sop_app::start::place::STARTS;

#[test]
fn held_start_map_commands_stay_on_actual_choosing_new_source_owner(){
    use sop_app::{mvp::Command,start::{Screen,Open,Saved,Card,Supports,Key,Item,Phase}};
    use sop_app::persistence::preferences::SourceView;
    let mut screen=Screen::default();
    screen.open(Open{lang:Lang::Cs,now:[18,33],today:342.,place:Place::Link,view:SourceView::Third,sound:true,character:None,supports:Supports{time:true,season:true,weather:true,view:true,character:true,place:true}},Saved::Found(Box::new(std::array::from_fn(|_|Card{look:None,place:"Malá Strana".into(),info:"Source auto".into()}))));
    let mut place=State::default();place.launch(Some(0),Some([-4191.7086831193865,2248.0276864637276]));place.set_map(Map::Open);
    let map:Command=serde_json::from_str(r#"{"op":"map","action":"zoom_in"}"#).unwrap();
    assert!(screen.resuming());assert!(!place.owns_map_command(&screen,true,true,true,true,&map),"Continue is still held by its save owner");
    screen.input(Key::Down,342.);assert_eq!(screen.selected(),Item::Fresh);screen.input(Key::Activate,342.);assert!(!screen.resuming());assert_eq!(screen.phase(),Phase::Choosing);
    for _ in 0..2 {screen.input(Key::Down,342.);}assert_eq!(screen.selected(),Item::Place);
    assert_eq!(screen.input(Key::Activate,342.),sop_app::start::Action::Place(sop_app::start::PlaceAction::OpenMap));
    let before=place.target(Place::Link);
    for raw in [r#"{"op":"map","action":"zoom_in"}"#,r#"{"op":"map","action":"close"}"#,r#"{"op":"map_pointer","x":480,"y":320}"#,r#"{"op":"wheel","delta_y":-120}"#]{
        let command:Command=serde_json::from_str(raw).unwrap();assert!(place.owns_map_command(&screen,true,true,true,true,&command));
        assert!(!place.owns_map_command(&screen,false,true,true,true,&command));assert!(!place.owns_map_command(&screen,true,false,true,true,&command));assert!(!place.owns_map_command(&screen,true,true,false,true,&command));assert!(!place.owns_map_command(&screen,true,true,true,false,&command));
    }
    for raw in [r#"{"op":"step","dt":0.016666666666666666}"#,r#"{"op":"save"}"#,r#"{"op":"drive_route","x":1,"y":2}"#,r#"{"op":"map_search","action":"open"}"#]{let command:Command=serde_json::from_str(raw).unwrap();assert!(!place.owns_map_command(&screen,true,true,true,true,&command),"unrelated restore input {raw}");}
    assert_eq!(place.target(Place::Link),before,"admission never retargets or publishes a Scene");
    place.set_map(Map::Waiting);assert!(!place.owns_map_command(&screen,true,true,true,true,&map));place.set_map(Map::Closed);assert!(!place.owns_map_command(&screen,true,true,true,true,&map));place.set_map(Map::Open);
    for _ in 0..2 {screen.input(Key::Up,342.);}assert_eq!(screen.selected(),Item::Go);assert!(matches!(screen.input(Key::Activate,342.),sop_app::start::Action::Start(_)));assert_eq!(screen.phase(),Phase::Starting);assert!(!place.owns_map_command(&screen,true,true,true,true,&map),"a pressed Start belongs to its real publication owner");
}

/// Source startmap.ts inPrague over src/prague.json (the same outline the
/// native map draws and picks with).
fn in_prague(lon: f64, lat: f64) -> bool {
    let raw: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../../src/prague.json")).unwrap();
    let mut odd = false;
    for r in raw["rings"].as_array().unwrap() {
        let r: Vec<f64> = r
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let mut j = r.len() - 2;
        for i in (0..r.len()).step_by(2) {
            let (yi, yj) = (r[i + 1], r[j + 1]);
            if (yi > lat) != (yj > lat) && lon < r[j] + (lat - yj) / (yi - yj) * (r[i] - r[j]) {
                odd = !odd;
            }
            j = i;
        }
    }
    odd
}

#[test]
fn every_source_start_is_in_prague_and_on_indexed_ground_of_the_real_map() {
    for (name, lon, lat) in STARTS {
        assert!(in_prague(lon, lat), "{name} inside the red line");
    }
    // The actual streamed map index (generated data; read only).
    let dir = std::env::var("SOP_PUBLIC_DATA")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../public/data").into());
    let Ok(bytes) = std::fs::read(format!("{dir}/praha_now/index.json")) else {
        eprintln!("praha_now index not present here; real-map check skipped");
        return;
    };
    let index: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let f = |v: &serde_json::Value| v.as_f64().unwrap();
    let bbox: [f64; 4] = std::array::from_fn(|i| f(&index["bbox_wgs84"][i]));
    let (size, origin, tile) = (
        [f(&index["size"][0]), f(&index["size"][1])],
        [f(&index["origin"][0]), f(&index["origin"][1])],
        f(&index["tile"]),
    );
    let tiles: std::collections::HashSet<(u64, u64)> = index["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t[0].as_u64().unwrap(), t[1].as_u64().unwrap()))
        .collect();
    let mut seen = std::collections::HashSet::new();
    for k in 0..16u64 {
        let (r, at) = random_local(Some(bbox), (k << 60) + (1 << 59))
            .unwrap()
            .unwrap();
        let i = r.start.expect("every Source start is inside the praha map");
        seen.insert(i);
        for a in 0..2 {
            assert!(
                at[a] > -origin[a] && at[a] < size[a] - origin[a],
                "{r:?} {at:?}"
            );
        }
        let id = (
            ((at[0] + origin[0]) / tile).floor() as u64,
            ((at[1] + origin[1]) / tile).floor() as u64,
        );
        assert!(tiles.contains(&id), "{} on an indexed tile", STARTS[i].0);
    }
    assert_eq!(
        seen.len(),
        STARTS.len(),
        "all ten can be drawn on the real map"
    );
}

#[test]
fn targets_follow_the_place_and_random_resolves_once() {
    let mut s = State::default();
    s.launch(Some(0), Some([10., 20.]));
    assert!(s.offered());
    assert_eq!(
        s.target(Place::Random),
        None,
        "not before the index is known"
    );
    let bbox = [14.2244, 49.9419, 14.7068, 50.1774];
    let at = s.resolve_random(Some(bbox)).unwrap().unwrap();
    assert_eq!(s.resolve_random(None).unwrap(), Some(at), "resolved once");
    assert_eq!(
        Some(at),
        random_local(Some(bbox), 0).unwrap().map(|r| r.1),
        "loader and App land on the same point"
    );
    assert_eq!(s.target(Place::Random), Some(at));
    assert_eq!(s.target(Place::Link), Some([10., 20.]));
    assert_eq!(s.target(Place::Map), None, "no spot yet");
    assert_eq!(s.target(Place::Default), None);
    s.set_spot(Spot {
        point: [-500., 300.],
        name: "Karmelitská".into(),
    });
    assert_eq!(s.target(Place::Map), Some([-500., 300.]));
    s.clear_spot();
    assert_eq!(s.target(Place::Map), None);
    // No bounds to project with: the places are withdrawn, never faked.
    let mut s = State::default();
    s.launch(Some(1), None);
    assert_eq!(s.resolve_random(None).unwrap(), None);
    assert!(!s.offered() && s.resolved());
    // No start screen: nothing is drawn.
    let mut s = State::default();
    s.launch(None, None);
    assert!(!s.offered());
}

#[test]
fn map_rows_are_the_source_dialog_in_both_languages_within_the_hud() {
    let mut s = State::default();
    s.set_map(Map::Waiting);
    let rows = s.rows(Lang::En, false, Note::Hint, None).to_vec();
    assert_eq!(rows[0], "Where do you want to start?");
    assert_eq!(rows[2], "Loading the map...");
    s.set_map(Map::Open);
    let rows = s.rows(Lang::En, false, Note::Hint, None).to_vec();
    assert_eq!(rows[2], "Tap a street anywhere in Prague.");
    assert_eq!(rows[5], "ENTER PICK THE MIDDLE - ESC CLOSE THE MAP");
    assert_eq!(rows[6], "ARROWS PAN  +/- OR WHEEL ZOOM");
    let rows = s.rows(Lang::Cs, true, Note::Outside, None).to_vec();
    assert_eq!(rows[0], "Kde chcete začít?");
    assert_eq!(
        format!("{} {}", rows[2], rows[3]),
        "Hra se odehrává v Praze. Vyberte místo uvnitř červené čáry."
    );
    assert_eq!(rows[6], "DPAD/LS POSUN  LB/RB PŘIBLÍŽENÍ");
    let rows = s
        .rows(Lang::En, false, Note::Picked, Some("Karmelitská"))
        .to_vec();
    assert_eq!(rows[1], "Karmelitská");
    assert_eq!(rows[2], "");
    assert_eq!(rows[5], "ENTER START HERE - ESC CLOSE THE MAP");
    let long = "Náměstí Jiřího z Poděbrad a ještě mnohem, mnohem delší jméno ulice";
    for lang in [Lang::En, Lang::Cs] {
        for note in [Note::Hint, Note::Loading, Note::Outside, Note::Picked] {
            for pad in [false, true] {
                let rows = s.rows(lang, pad, note, Some(long));
                assert!(rows.iter().all(|r| r.chars().count() <= WIDTH), "{rows:?}");
                assert!(rows.iter().all(|r| !r.contains('…')));
            }
        }
    }
    assert_eq!(Note::from_map(Some("outside"), true, false), Note::Outside);
    assert_eq!(Note::from_map(None, false, true), Note::Loading);
    assert_eq!(Note::from_map(Some("pick"), true, false), Note::Picked);
    assert_eq!(Note::from_map(Some("pick"), false, false), Note::Hint);
}
