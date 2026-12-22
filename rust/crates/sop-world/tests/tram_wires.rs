//! Carrier for src/tram_wires.rs before the crate exports it (Root wiring).
//! Compares against the actual src/wires.ts on real local tiles (fixture from
//! rust/tests/tram-wires-oracle.mjs) and checks boundaries, refusals, caps and
//! cancellation.
#[allow(dead_code)]
#[path = "../src/tram_wires.rs"]
mod tram_wires;
use std::{cell::Cell, path::PathBuf};
use tram_wires::*;

fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}
// The oracle's analytic heights, in its evaluation order.
fn terrain(x: f64, y: f64) -> f64 {
    190. + 0.013 * x - 0.007 * y
}
fn ground(x: f64, y: f64) -> f64 {
    terrain(x, y) + 1.5 + 0.004 * x
}
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn actual_source_wires_on_real_tiles_match_the_oracle() {
    let fixture: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root().join("rust/tests/fixtures/tram-wires.json")).unwrap(),
    )
    .unwrap();
    let colours = &fixture["colors"];
    for (name, hex) in [("wire", WIRE_SRGB), ("pole", POLE_SRGB)] {
        let expected: Vec<f32> = serde_json::from_value(colours[name].clone()).unwrap();
        assert_eq!(linear_rgb(hex).to_vec(), expected, "{name} colour");
    }
    let tiles = fixture["tiles"].as_array().unwrap();
    assert_eq!(tiles.len(), 16);
    let mut checked = (0, 0, 0);
    for t in tiles {
        let area = t["area"].as_str().unwrap();
        let key = t["tile"].as_str().unwrap();
        let dir = root().join("public/data").join(area);
        let raw = std::fs::read(dir.join(format!("tiles/{key}.json"))).unwrap();
        assert_eq!(
            fnv(&raw),
            t["input_fnv"].as_str().unwrap(),
            "{area}/{key} changed since the oracle ran (sha256 {})",
            t["input_sha256"]
        );
        let (i, j) = key.split_once('_').unwrap();
        let landmarks = std::fs::read(dir.join("landmarks.json")).ok();
        let solids =
            landmark_solids(landmarks.as_deref(), i.parse().unwrap(), j.parse().unwrap()).unwrap();
        assert_eq!(solids.len(), t["landmarks"].as_u64().unwrap() as usize);
        let source = Source::decode(
            &sop_world::unpack(&raw).unwrap(),
            t["with_ipr"].as_bool().unwrap(),
            &solids,
        )
        .unwrap();
        let w = prepare_with(&source, ground, terrain, || false).unwrap();
        let what = format!("{area}/{key} ipr={}", t["with_ipr"]);
        assert_eq!(
            w.wires.len() as u64,
            t["wire_vertices"].as_u64().unwrap(),
            "{what}"
        );
        assert_eq!(
            fnv(bytemuck::cast_slice(&w.wires)),
            t["wire_fnv"].as_str().unwrap(),
            "{what}"
        );
        assert_eq!(
            w.poles.len() as u64,
            t["pole_vertices"].as_u64().unwrap(),
            "{what}"
        );
        assert_eq!(
            fnv(bytemuck::cast_slice(&w.poles)),
            t["pole_fnv"].as_str().unwrap(),
            "{what}"
        );
        let posts = t["posts"].as_array().unwrap();
        assert_eq!(w.standing.len(), posts.len(), "{what}");
        for (s, p) in w.standing.iter().zip(posts) {
            let p: [f64; 7] = serde_json::from_value(p.clone()).unwrap();
            assert_eq!([s.x, s.y, s.z], [p[0], p[1], p[2]], "{what}");
            assert_eq!(s.vertices, p[3] as u32..p[4] as u32, "{what}");
            assert_eq!(s.span, p[5] as u32..p[6] as u32, "{what}");
            if s.span.is_empty() {
                let braces = s.vertices.len()-POLE_VERTICES;
                assert!(braces.is_multiple_of(BRACE_VERTICES) && braces>=3*BRACE_VERTICES);
            } else {
                assert_eq!(s.vertices.len(), POLE_VERTICES);
                assert_eq!(s.span.len(), 6 * SPAN_SEGMENTS);
            }
        }
        let c = w.counts;
        assert_eq!(c.poles as usize, w.standing.len());
        assert_eq!(
            w.standing.iter().map(|s|s.vertices.len()).sum::<usize>() + c.rosettes as usize * ROSETTE_VERTICES,
            w.poles.len()
        );
        let b = w.bounds.unwrap();
        for p in &w.wires {
            assert!((0..3).all(|k| b[0][k] <= p[k] && p[k] <= b[1][k]));
        }
        checked = (checked.0 + 1, checked.1 + c.spans, checked.2 + c.rosettes);
    }
    // Real streets use both anchorings.
    assert!(checked.1 > 100 && checked.2 > 50, "{checked:?}");
}

fn tile(tram: Vec<Vec<Point>>, outlines: Vec<Vec<Point>>, roads: Vec<Polygon>) -> Source {
    Source {
        bounds: [0., 0., 250., 250.],
        tram,
        deck_rails: None,
        outlines,
        roads,
    }
}

#[test]
fn straight_track_spans_poles_walls_roads_and_tile_edge() {
    let flat = |_: f64, _: f64| 200.;
    let deck = |_: f64, _: f64| 203.;
    // 100 m east along y=100: spans at 15, 45, 75 m, a pole either side.
    let track = vec![vec![[50., 100.], [150., 100.]]];
    let w = prepare_with(&tile(track.clone(), vec![], vec![]), deck, flat, || false).unwrap();
    assert_eq!(
        w.counts,
        Counts {
            contact_segments: 10,
            spans: 3,
            rosettes: 0,
            poles: 6,
            spans_without_room: 0
        }
    );
    assert_eq!(w.wires.len(), 10 * 6 + 3 * 6 * SPAN_SEGMENTS);
    let feet: Vec<_> = w.standing.iter().map(|s| [s.x, s.y, s.z]).collect();
    // Normal (-dy, dx) = (0, 1): the -1 side first, POLE_OUT from the track.
    assert_eq!(
        feet[..2],
        [[65., 100. - (POLE_OUT + KERB_SET), 200.], [65., 100. + (POLE_OUT + KERB_SET), 200.]]
    );
    assert_eq!(w.standing[0].span, w.standing[1].span);
    assert_eq!(w.standing[1].vertices, 240..480);
    // The contact wire at the deck height + WIRE; span ends at the higher of
    // the pole top and the wire clearance, sagging SAG at the middle.
    assert_eq!(w.wires[0][1], (203. + WIRE) as f32);
    let span = &w.wires[w.standing[0].span.start as usize..w.standing[0].span.end as usize];
    let top = (200. + POLE_H - 0.6f64).max(203. + WIRE + 0.6);
    assert_eq!(span[0][1], top as f32);
    let middle = span[3 * 6 - 4][1];
    assert!((f64::from(middle) - (top - SAG)).abs() < 1e-4, "{middle}");

    // A building front 6 m north: rosettes there (ANCHOR_H up it), poles south.
    let wall = vec![[0., 106.], [250., 106.]];
    let w = prepare_with(&tile(track.clone(), vec![wall], vec![]), deck, flat, || {
        false
    })
    .unwrap();
    assert_eq!((w.counts.poles, w.counts.rosettes), (3, 3));
    assert!(w.standing.iter().all(|s| s.y == 100. - (POLE_OUT + KERB_SET)));
    assert_eq!(w.poles.len(), 3 * POLE_VERTICES + 3 * ROSETTE_VERTICES);
    assert!(
        w.poles[POLE_VERTICES..POLE_VERTICES + ROSETTE_VERTICES]
            .iter()
            .all(|v| v[6] == ROSETTE_WEAR_H)
    );

    // Carriageway south: the pole steps out 0.25 m at a time past its edge.
    let road = vec![vec![[0., 90.], [250., 90.], [250., 100.], [0., 100.]]];
    let w = prepare_with(&tile(track.clone(), vec![], vec![road]), deck, flat, || {
        false
    })
    .unwrap();
    // (3.3 m, then 0.25 m steps, first clear at 10.05 m plus 0.8 m setback.)
    assert!(
        w.standing
            .iter()
            .step_by(2)
            .all(|s| (s.y - 89.15).abs() < 1e-9),
        "{:?}",
        w.standing[0]
    );
    assert!(
        w.standing
            .iter()
            .skip(1)
            .step_by(2)
            .all(|s| s.y == 100. + (POLE_OUT + KERB_SET))
    );

    // Along the tile's south edge no pole may stand below it: no span.
    let edge = vec![vec![[50., 1.], [150., 1.]]];
    let w = prepare_with(&tile(edge, vec![], vec![]), deck, flat, || false).unwrap();
    assert_eq!(
        (
            w.counts.spans,
            w.counts.spans_without_room,
            w.standing.len()
        ),
        (0, 3, 0)
    );
    assert_eq!(w.wires.len(), 60);
    let home=tile(vec![vec![[50.,1.],[150.,1.]]],vec![],vec![]);
    let arms=prepare_with(&home,flat,flat,||false).unwrap();
    assert_eq!(arms.standing.len(),3);
    for s in &arms.standing {
        assert_eq!(s.y,3.5);
        assert_eq!(s.span,0..0);
        assert_eq!(s.vertices.len(),POLE_VERTICES+3*BRACE_VERTICES);
    }
    let nearby=[vec![[50.,-3.],[150.,-3.]]];
    let (parallel,_)=prepare_surveyed(&home,flat,flat,||false,MAX_WORK,&nearby,&NoDecks,false).unwrap();
    assert_eq!(parallel.wires,arms.wires);
    assert_eq!(parallel.standing[0].vertices.len(),POLE_VERTICES+4*BRACE_VERTICES);
    let (under,_)=prepare_surveyed(&home,flat,flat,||false,MAX_WORK,&[],&TestDecks(vec![(1,206.)]),false).unwrap();
    assert_eq!(under.wires[0][1],204.7_f32);
    assert!(under.standing.iter().all(|s|s.x>=100.));

    // A second track 4 m beside: one span for both, ends outside the outer track.
    let pair = vec![track[0].clone(), vec![[50., 104.], [150., 104.]]];
    let w = prepare_with(&tile(pair, vec![], vec![]), deck, flat, || false).unwrap();
    assert_eq!(w.counts.spans, 3);
    assert_eq!(
        [w.standing[0].y, w.standing[1].y],
        [100. - (POLE_OUT + KERB_SET), 104. + (POLE_OUT + KERB_SET)]
    );

    // No tram track: nothing, and no bounds.
    let w = prepare_with(&tile(vec![], vec![], vec![]), deck, flat, || false).unwrap();
    assert!(w.is_empty() && w.bounds.is_none() && w.standing.is_empty());
}

struct TestDecks(Vec<(i32, f64)>);
impl Decks for TestDecks {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn level(&self, d: usize) -> i32 {
        self.0[d].0
    }
    fn covers(&self, _: usize, x: f64, _: f64) -> bool {
        x < 100.
    }
    fn sample(&self, d: usize, _: f64, _: f64) -> f64 {
        self.0[d].1
    }
}

#[test]
fn track_height_follows_source_deck_rail_selection() {
    let ground = |_: f64, _: f64| 1.;
    let decks = TestDecks(vec![(1, f64::NAN), (2, 12.), (3, 13.)]);
    // No deckRails: the first covering deck with a height (NaN skipped).
    assert_eq!(track_height(None, &decks, ground, 50., 0.), 12.);
    assert_eq!(track_height(None, &decks, ground, 150., 0.), 1.);
    // deckRails present but empty: level 0 is named, so never a deck.
    assert_eq!(track_height(Some(&[][..]), &decks, ground, 50., 0.), 1.);
    // A stretch within 2 m names its level; the nearest wins; 2 m is outside.
    let rails = [
        DeckRail {
            level: 3,
            pts: vec![[0., 0.], [90., 0.]],
        },
        DeckRail {
            level: 2,
            pts: vec![[0., 1.5], [90., 1.5]],
        },
    ];
    assert_eq!(deck_rail_level(&rails, 50., 0.5), 3);
    assert_eq!(deck_rail_level(&rails, 50., 1.), 2);
    assert_eq!(deck_rail_level(&rails, 50., -2.), 0);
    assert_eq!(deck_rail_level(&rails, 50., -1.999), 3);
    assert_eq!(
        track_height(Some(&rails[..]), &decks, ground, 50., 0.5),
        13.
    );
    assert_eq!(track_height(Some(&rails[..]), &decks, ground, 50., 30.), 1.);
    // A one-point stretch is no stretch; a zero-length segment measures to its point.
    let point = [DeckRail {
        level: 2,
        pts: vec![[5., 5.], [5., 5.]],
    }];
    assert_eq!(deck_rail_level(&point, 6., 5.), 2);
    assert_eq!(
        deck_rail_level(
            &[DeckRail {
                level: 2,
                pts: vec![[5., 5.]]
            }],
            5.,
            5.
        ),
        0
    );
    // prepare composes it: absent decks fall back to the terrain.
    let src = tile(vec![vec![[10., 100.], [20., 100.]]], vec![], vec![]);
    let w = prepare(&src, &NoDecks, |_, _| 7., || false).unwrap();
    assert_eq!(w.wires[0][1], (7. + WIRE) as f32);
    let w = prepare(&src, &decks, |_, _| 7., || false).unwrap();
    assert_eq!(w.wires[0][1], (12. + WIRE) as f32);
}

#[test]
fn invalid_inputs_caps_and_cancellation_are_explicit() {
    let flat = |_: f64, _: f64| 0.;
    let track = || vec![vec![[50., 100.], [150., 100.]]];
    let run = |s: &Source| prepare_with(s, flat, flat, || false).map(|_| ());
    assert_eq!(
        run(&tile(vec![vec![[f64::NAN, 0.], [1., 1.]]], vec![], vec![])),
        Err(Error::Invalid("tram rails"))
    );
    assert_eq!(
        run(&tile(track(), vec![vec![[0., f64::INFINITY]]], vec![])),
        Err(Error::Invalid("building outlines"))
    );
    assert_eq!(
        run(&tile(track(), vec![], vec![vec![]])),
        Err(Error::Invalid("road polygon without rings"))
    );
    let mut bad = tile(track(), vec![], vec![]);
    bad.bounds = [1., 0., 1., 5.];
    assert_eq!(run(&bad), Err(Error::Invalid("tile box")));
    assert_eq!(
        run(&tile(vec![vec![]; MAX_RAILS + 1], vec![], vec![])),
        Err(Error::Limit("tram rails"))
    );
    let long = tile(vec![vec![[0., 0.], [500_000., 0.]]], vec![], vec![]);
    assert_eq!(run(&long), Err(Error::Limit("wire vertices")));
    // A height that is not a number is refused rather than drawn.
    let nan = prepare_with(
        &tile(track(), vec![], vec![]),
        |_, _| f64::NAN,
        flat,
        || false,
    );
    assert_eq!(nan.unwrap_err(), Error::Invalid("sampled height"));
    let nan = prepare_with(
        &tile(track(), vec![], vec![]),
        flat,
        |_, _| f64::INFINITY,
        || false,
    );
    assert_eq!(nan.unwrap_err(), Error::Invalid("sampled height"));
    // Cancellation before or during the spans returns nothing partial.
    assert_eq!(
        prepare_with(&tile(track(), vec![], vec![]), flat, flat, || true).unwrap_err(),
        Error::Cancelled
    );
    let polls = Cell::new(0);
    let late = prepare_with(&tile(track(), vec![], vec![]), flat, flat, || {
        polls.set(polls.get() + 1);
        polls.get() > 3
    });
    assert_eq!(late.unwrap_err(), Error::Cancelled);
    // Decoding: malformed JSON, a building without rings, landmark filtering.
    assert_eq!(
        Source::decode(b"{", true, &[]).unwrap_err(),
        Error::Invalid("tile JSON")
    );
    let json = br#"{"box":[0,0,250,250],"rails":[{"kind":"tram","pts":[[0,1],[2,3]]},{"kind":"funicular","pts":[[4,5],[6,7]]}],
        "buildings":[{"rings":[[[0,0],[1,0],[1,1]]]},{"rings":[[[5,5],[6,5],[6,6]]],"minh":3},{"rings":[[[9,9],[8,9],[8,8]]],"noIpr":true}],
        "solid":[[[[20,20],[21,20],[21,21]]]],"roads":{"road":[[[[0,0],[1,0],[1,1]]]],"sett":null,"pavement":[[[[2,2],[3,2],[3,3]]]]},"deckRails":[]}"#;
    let s = Source::decode(json, true, &[]).unwrap();
    assert_eq!(s.tram, vec![vec![[0., 1.], [2., 3.]]]);
    assert_eq!(
        s.outlines.iter().map(|o| o[0]).collect::<Vec<_>>(),
        [[9., 9.], [20., 20.]]
    );
    assert_eq!(
        (s.roads.len(), s.deck_rails.as_ref().map(Vec::len)),
        (1, Some(0))
    );
    let s = Source::decode(json, false, &[vec![vec![[30., 30.]]]]).unwrap();
    assert_eq!(
        s.outlines.iter().map(|o| o[0]).collect::<Vec<_>>(),
        [[0., 0.], [9., 9.], [30., 30.]]
    );
    let empty = br#"{"box":[0,0,250,250],"buildings":[{"rings":[]}]}"#;
    assert_eq!(
        Source::decode(empty, false, &[]).unwrap_err(),
        Error::Invalid("building outline without rings")
    );
    let marks = br#"[{"name":"a","tiles":["1_2"],"polygons":[[[[1,1]]]],"solid":true},
        {"name":"b","tiles":["1_2"],"polygons":[[[[2,2]]]]},{"name":"c","tiles":["2_1"],"polygons":[[[[3,3]]]],"solid":true}]"#;
    assert_eq!(
        landmark_solids(Some(marks), 1, 2).unwrap(),
        vec![vec![vec![[1., 1.]]]]
    );
    assert!(landmark_solids(None, 1, 2).unwrap().is_empty());
    assert_eq!(
        landmark_solids(Some(b"{}"), 1, 2).unwrap_err(),
        Error::Invalid("landmarks JSON")
    );
}
