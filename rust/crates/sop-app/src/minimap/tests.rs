use super::*;
use sop_core::network::DriveGraph;

type Seg = ([f32; 2], [f32; 2]);
fn seg(a: [f32; 2], b: [f32; 2]) -> Seg {
    (a, b)
}
fn edge(id: &str, u: &str, v: &str, hw: &str, pts: &[[f64; 2]]) -> RawStreetEdge {
    serde_json::from_value(serde_json::json!({"id":id,"u":u,"v":v,"hw":hw,"pts":pts,"width":6.}))
        .unwrap()
}
/// Two tiles: a two-way side street (both directions), a one-way main road,
/// and the same side street again in the neighbouring tile's receipt.
fn tiles() -> [Vec<RawStreetEdge>; 2] {
    let side = edge(
        "a",
        "1",
        "2",
        "residential",
        &[[0., 0.], [10., 0.], [20., 5.]],
    );
    let back = edge(
        "a-",
        "2",
        "1",
        "residential",
        &[[20., 5.], [10., 0.], [0., 0.]],
    );
    let main = edge("m", "2", "3", "primary", &[[20., 5.], [40., 5.]]);
    let mid = edge("t", "3", "4", "tertiary", &[[40., 5.], [40., 30.]]);
    [
        vec![side.clone(), back.clone(), main],
        vec![back, mid, side],
    ]
}
fn actor() -> Actor {
    Actor {
        x: 5.,
        y: 1.,
        h: 0.5,
    }
}
fn picture(state: &State<Seg>) -> (Vec<Seg>, [u32; 3]) {
    let (_, segments, ends) = state.layer().unwrap();
    (segments.to_vec(), ends)
}

#[test]
fn raw_tile_streets_draw_the_same_picture_as_the_drive_graph() {
    let mut graph = DriveGraph::default();
    let batches = tiles().map(|t| graph.add_batch(t).unwrap());
    let mut from_graph = State::new(seg).unwrap();
    assert!(
        from_graph
            .update(0., true, actor(), graph.count(), 1., None, |_, _, b| {
                for batch in &batches {
                    for e in batch.edges() {
                        b.add(e)?;
                    }
                }
                Ok(KnownRoads {
                    known_tiles: 2,
                    missing_tiles: 0,
                })
            })
            .unwrap()
    );
    let mut from_raw = State::new(seg).unwrap();
    from_raw
        .update(0., true, actor(), 4, 1., None, |_, _, b| {
            for tile in tiles() {
                for e in &tile {
                    b.add_raw(e)?;
                }
            }
            Ok(KnownRoads {
                known_tiles: 2,
                missing_tiles: 0,
            })
        })
        .unwrap();
    let raw = picture(&from_raw);
    assert_eq!(raw, picture(&from_graph));
    // Side street once (2 segments, not its twin), then middle, then main.
    assert_eq!(raw.1, [2, 3, 4]);
    assert_eq!(
        raw.0[0],
        ([-5., -1.], [5., -1.]),
        "relative to the picture centre"
    );
    assert_eq!(from_raw.status().roads, 3);
}

#[test]
fn looks_follow_source_cadence_and_rebuild_rules() {
    let mut state = State::new(seg).unwrap();
    let mut queries = 0;
    let mut look = |state: &mut State<Seg>, dt: f64, a: Actor, count: u64, dpr: f32| {
        state
            .update(
                dt,
                true,
                a,
                count,
                dpr,
                Some([a.x + 3., a.y - 4.]),
                |centre, radius, b| {
                    queries += 1;
                    assert_eq!(radius, RADIUS * 3. * 0.75);
                    b.add_raw(&edge(
                        "s",
                        "1",
                        "2",
                        "service",
                        &[centre, [centre[0] + 1., centre[1]]],
                    ))?;
                    Ok(KnownRoads {
                        known_tiles: 1,
                        missing_tiles: 2,
                    })
                },
            )
            .unwrap()
    };
    assert!(look(&mut state, 0., actor(), 1, 1.));
    assert_eq!(state.status().missing_tiles, 2);
    let p = state.placement().unwrap();
    assert_eq!((p.offset, p.goal, p.dpr), ([0., 0.], Some([3., -4.]), 1.));
    // Within a twelfth of a second: no look.
    assert!(!look(&mut state, 0.05, actor(), 1, 1.));
    // A look, near the centre, same streets: no new picture.
    let moved = Actor { x: 50., ..actor() };
    assert!(look(&mut state, 0.05, moved, 1, 1.));
    assert_eq!(state.status().rebuilds, 1);
    assert_eq!(state.placement().unwrap().offset, [45., 0.]);
    // More streets learnt: again only once 2 s have passed since the last.
    assert!(look(&mut state, 0.1, moved, 2, 1.));
    assert_eq!(state.status().rebuilds, 1);
    assert!(look(&mut state, 2., moved, 2, 1.));
    assert_eq!(state.status().rebuilds, 2);
    // Pixel ratio change (capped at 2) and going far each rebuild.
    assert!(look(&mut state, 0.1, moved, 2, 3.));
    assert_eq!(
        (state.status().rebuilds, state.placement().unwrap().dpr),
        (3, 2.)
    );
    assert!(look(&mut state, 0.1, Actor { x: 400., ..actor() }, 2, 2.));
    assert_eq!(state.status().rebuilds, 4);
    assert_eq!(queries, 4);
}

#[test]
fn hidden_failed_and_unknown_keep_the_previous_picture() {
    let mut state = State::new(seg).unwrap();
    // Nothing learnt yet: no picture, never an empty one.
    state
        .update(0., true, actor(), 0, 1., None, |_, _, _| {
            Ok(KnownRoads {
                known_tiles: 0,
                missing_tiles: 9,
            })
        })
        .unwrap();
    assert!(state.layer().is_none() && state.placement().is_none());
    state
        .update(0.1, true, actor(), 1, 1., None, |_, _, b| {
            b.add_raw(&edge("x", "1", "2", "primary", &[[0., 0.], [1., 0.]]))?;
            Ok(KnownRoads {
                known_tiles: 1,
                missing_tiles: 0,
            })
        })
        .unwrap();
    let before = picture(&state);
    let revision = state.status().revision;
    let far = Actor {
        x: 2000.,
        ..actor()
    };
    assert!(
        state
            .update(0.1, true, far, 1, 1., None, |_, _, _| anyhow::bail!(
                "not ready"
            ))
            .is_err()
    );
    assert_eq!(
        (picture(&state), state.status().revision),
        (before, revision)
    );
    assert_eq!(state.status().refusals, 1);
    // Hidden: no look, no placement, the picture kept for the next show.
    assert!(
        !state
            .update(10., false, far, 1, 1., None, |_, _, _| unreachable!())
            .unwrap()
    );
    assert!(state.placement().is_none() && state.layer().is_some());
    state.reset_scene();
    assert!(state.layer().is_none() && state.status().revision > revision);
    assert!(
        state
            .update(
                f64::NAN,
                true,
                actor(),
                1,
                1.,
                None,
                |_, _, _| unreachable!()
            )
            .is_err()
    );
}
#[test]
fn storage_is_paid_before_it_is_reserved_and_never_grows() {
    // The invoice is the struct plus current (16 B), candidate (tagged) and
    // the 65,536-slot key table, computed without allocating.
    let bound = State::<Seg>::retained_bytes_bound().unwrap();
    assert_eq!(
        bound,
        size_of::<State<Seg>>()
            + MAX_SEGMENTS * size_of::<Seg>()
            + MAX_SEGMENTS * size_of::<Tagged<Seg>>()
            + TABLE * size_of::<u64>()
    );
    let mut state = State::new(seg).unwrap();
    let before = state.retained_bytes();
    assert!(before <= bound);
    // A full rebuild and a scene reset keep the same storage.
    let [a, b] = tiles();
    state
        .update(0., true, actor(), 1, 1., None, |_, _, builder| {
            for e in a.iter().chain(&b) {
                builder.add_raw(e)?;
            }
            Ok(KnownRoads {
                known_tiles: 2,
                missing_tiles: 0,
            })
        })
        .unwrap();
    state.reset_scene();
    assert_eq!(state.retained_bytes(), before);
}
