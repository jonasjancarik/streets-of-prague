use super::*;
use sop_core::network::DriveGraph;
use std::{cell::Cell, rc::Rc};

type Seg = ([f32; 2], [f32; 2]);
fn seg(a: [f32; 2], b: [f32; 2]) -> Seg {
    (a, b)
}
/// A same-owner test ledger: a credit is counted while it lives.
#[derive(Clone)]
struct Bank {
    limit: Rc<Cell<usize>>,
    used: Rc<Cell<usize>>,
    asked: Rc<Cell<usize>>,
}
struct Paid {
    bytes: usize,
    used: Rc<Cell<usize>>,
}
impl Credit for Paid {
    fn bytes(&self) -> usize {
        self.bytes
    }
}
impl Drop for Paid {
    fn drop(&mut self) {
        self.used.set(self.used.get() - self.bytes);
    }
}
impl Bank {
    fn new(limit: usize) -> Self {
        Self {
            limit: Rc::new(Cell::new(limit)),
            used: Rc::new(Cell::new(0)),
            asked: Rc::new(Cell::new(0)),
        }
    }
    fn admit(&self) -> impl FnMut(usize) -> Option<Paid> + '_ {
        move |bytes| {
            self.asked.set(self.asked.get() + 1);
            let total = self.used.get() + bytes;
            (total <= self.limit.get()).then(|| {
                self.used.set(total);
                Paid {
                    bytes,
                    used: self.used.clone(),
                }
            })
        }
    }
}
type Map = State<Seg, Paid>;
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
fn picture(state: &Map) -> (Vec<Seg>, [u32; 3]) {
    let (_, segments, ends) = state.layer().unwrap();
    (segments.to_vec(), ends)
}
fn two(b: &mut Builder<'_, Seg>) -> Result<KnownRoads> {
    b.add_raw(&edge("y", "1", "2", "primary", &[[0., 0.], [1., 0.], [2., 0.]]))?;
    Ok(KnownRoads {
        known_tiles: 1,
        missing_tiles: 0,
    })
}
fn one_street(b: &mut Builder<'_, Seg>) -> Result<KnownRoads> {
    b.add_raw(&edge("x", "1", "2", "primary", &[[0., 0.], [1., 0.]]))?;
    Ok(KnownRoads {
        known_tiles: 1,
        missing_tiles: 0,
    })
}

#[test]
fn raw_tile_streets_draw_the_same_picture_as_the_drive_graph() {
    let bank = Bank::new(usize::MAX);
    let mut graph = DriveGraph::default();
    let batches = tiles().map(|t| graph.add_batch(t).unwrap());
    let mut from_graph = Map::new(seg).unwrap();
    assert!(
        from_graph
            .update(0., true, actor(), graph.count(), 1., None, bank.admit(), |_, _, b| {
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
    let mut from_raw = Map::new(seg).unwrap();
    from_raw
        .update(0., true, actor(), 4, 1., None, bank.admit(), |_, _, b| {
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
    assert_eq!(from_raw.status().last, Rebuild::Accepted);
}

#[test]
fn looks_follow_source_cadence_and_rebuild_rules() {
    let bank = Bank::new(usize::MAX);
    let mut state = Map::new(seg).unwrap();
    let mut queries = 0;
    let mut look = |state: &mut Map, dt: f64, a: Actor, count: u64, dpr: f32| {
        state
            .update(
                dt,
                true,
                a,
                count,
                dpr,
                Some([a.x + 3., a.y - 4.]),
                bank.admit(),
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
    assert!(state.status().pending, "wanted, waiting for Source's 2 s");
    assert!(look(&mut state, 2., moved, 2, 1.));
    assert_eq!(state.status().rebuilds, 2);
    assert!(!state.status().pending);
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
    let bank = Bank::new(usize::MAX);
    let mut state = Map::new(seg).unwrap();
    // Nothing learnt yet: no picture, never an empty one.
    state
        .update(0., true, actor(), 0, 1., None, bank.admit(), |_, _, _| {
            Ok(KnownRoads {
                known_tiles: 0,
                missing_tiles: 9,
            })
        })
        .unwrap();
    assert!(state.layer().is_none() && state.placement().is_none());
    assert_eq!(state.status().last, Rebuild::Empty);
    assert_eq!(bank.used.get(), 0, "an empty query keeps nothing");
    // Streets learnt (count changed): asked again at once.
    state
        .update(0.1, true, actor(), 1, 1., None, bank.admit(), |_, _, b| one_street(b))
        .unwrap();
    let before = picture(&state);
    let revision = state.status().revision;
    let far = Actor {
        x: 2000.,
        ..actor()
    };
    assert!(
        state
            .update(0.1, true, far, 1, 1., None, bank.admit(), |_, _, _| anyhow::bail!(
                "not ready"
            ))
            .is_err()
    );
    assert_eq!(
        (picture(&state), state.status().revision),
        (before.clone(), revision)
    );
    assert_eq!((state.status().refusals, state.status().last), (1, Rebuild::Failed));
    assert_eq!(bank.used.get(), state.picture_bytes(), "candidate returned");
    // A failed rebuild is not repeated every look: Source's 2 s, or as soon
    // as more streets are learnt. The arrow keeps moving meanwhile.
    assert!(
        state
            .update(0.1, true, far, 1, 1., None, bank.admit(), |_, _, _| unreachable!())
            .unwrap()
    );
    assert!(state.status().pending && state.placement().unwrap().offset[0] > 1000.);
    state
        .update(0.1, true, far, 2, 1., None, bank.admit(), |_, _, b| one_street(b))
        .unwrap();
    assert_eq!(state.status().last, Rebuild::Accepted);
    // Hidden: no look, no placement, the picture kept for the next show.
    assert!(
        !state
            .update(10., false, far, 2, 1., None, bank.admit(), |_, _, _| unreachable!())
            .unwrap()
    );
    assert!(state.placement().is_none() && state.layer().is_some());
    let revision = state.status().revision;
    state.reset_scene();
    assert!(state.layer().is_none() && state.status().revision > revision);
    assert_eq!(bank.used.get(), 0, "a scene reset frees the picture and its credit");
    assert!(
        state
            .update(
                f64::NAN,
                true,
                actor(),
                1,
                1.,
                None,
                bank.admit(),
                |_, _, _| unreachable!()
            )
            .is_err()
    );
}

#[test]
fn candidate_is_paid_only_while_an_admitted_rebuild_runs() {
    // Retained between frames: the header, then exactly the accepted picture.
    assert_eq!(Map::retained_bytes_bound().unwrap(), size_of::<Map>());
    let candidate = Map::candidate_bytes_bound().unwrap();
    assert_eq!(
        candidate,
        MAX_SEGMENTS * size_of::<Tagged<Seg>>() + TABLE * size_of::<u64>()
    );
    assert_eq!(Map::picture_bytes_bound().unwrap(), MAX_SEGMENTS * size_of::<Seg>());
    let bank = Bank::new(usize::MAX);
    let mut state = Map::new(seg).unwrap();
    assert_eq!((state.retained_bytes(), bank.used.get()), (size_of::<Map>(), 0));
    // The credit is asked for before the query (and so before any storage).
    let paid_first = Rc::new(Cell::new(false));
    let seen = paid_first.clone();
    let asked = bank.asked.clone();
    let [a, b] = tiles();
    state
        .update(0., true, actor(), 1, 1., None, bank.admit(), |_, _, builder| {
            seen.set(asked.get() == 1);
            for e in a.iter().chain(&b) {
                builder.add_raw(e)?;
            }
            Ok(KnownRoads {
                known_tiles: 2,
                missing_tiles: 0,
            })
        })
        .unwrap();
    assert!(paid_first.get());
    // After the call: candidate freed and returned; the picture is exactly
    // its 4 segments and its credit is all that is still held.
    assert_eq!(state.picture_bytes(), 4 * size_of::<Seg>());
    assert_eq!(state.picture_credit().unwrap().bytes(), 4 * size_of::<Seg>());
    assert_eq!(bank.used.get(), state.picture_bytes());
    assert_eq!(state.retained_bytes(), size_of::<Map>() + 4 * size_of::<Seg>());
    // A new picture: the old one and its credit are replaced, never stacked.
    state
        .update(0.1, true, Actor { x: 900., ..actor() }, 1, 1., None, bank.admit(), |_, _, b| one_street(b))
        .unwrap();
    assert_eq!(bank.used.get(), size_of::<Seg>());
}

#[test]
fn refused_credit_defers_without_allocating_and_keeps_the_picture() {
    let candidate = Map::candidate_bytes_bound().unwrap();
    let bank = Bank::new(usize::MAX);
    let mut state = Map::new(seg).unwrap();
    state
        .update(0., true, actor(), 1, 1., None, bank.admit(), |_, _, b| one_street(b))
        .unwrap();
    let before = (picture(&state), state.status().revision);
    let held = bank.used.get();
    // A required tile job now holds the rest: the candidate is refused.
    bank.limit.set(held + candidate - 1);
    let far = Actor {
        x: 2000.,
        ..actor()
    };
    for (i, dt) in [0.1, 0.1, 0.1].into_iter().enumerate() {
        assert!(
            state
                .update(dt, true, far, 1, 1., None, bank.admit(), |_, _, _| unreachable!(
                    "no query, no storage while refused"
                ))
                .unwrap()
        );
        let s = state.status();
        assert_eq!((s.last, s.deferrals, s.pending), (Rebuild::Deferred, i as u64 + 1, true));
        assert_eq!((picture(&state), s.revision), before.clone());
        assert_eq!(bank.used.get(), held);
        // The accepted map and the arrow stay live meanwhile.
        assert_eq!(state.placement().unwrap().offset, [1995., 0.]);
    }
    // The job's loan returns: asked again at the very next look.
    bank.limit.set(usize::MAX);
    state
        .update(0.1, true, far, 1, 1., None, bank.admit(), |_, _, b| one_street(b))
        .unwrap();
    assert_eq!((state.status().last, state.status().pending), (Rebuild::Accepted, false));
    assert_eq!(state.placement().unwrap().offset, [0., 0.]);
}

#[test]
fn a_built_picture_without_retained_credit_is_discarded_then_retried_later() {
    let candidate = Map::candidate_bytes_bound().unwrap();
    let bank = Bank::new(usize::MAX);
    let mut state = Map::new(seg).unwrap();
    state
        .update(0., true, actor(), 1, 1., None, bank.admit(), |_, _, b| one_street(b))
        .unwrap();
    let before = (picture(&state), state.status().revision);
    let held = bank.used.get();
    // Room for the candidate, not for a second picture beside the first.
    bank.limit.set(held + candidate);
    let far = Actor {
        x: 2000.,
        ..actor()
    };
    state.update(0.1, true, far, 1, 1., None, bank.admit(), |_, _, b| two(b)).unwrap();
    assert_eq!((state.status().last, state.status().deferrals), (Rebuild::PictureDeferred, 1));
    assert_eq!((picture(&state), state.status().revision), before);
    assert_eq!(bank.used.get(), held, "the built candidate was freed and returned");
    // Not rebuilt (allocated) again every look: after 2 s.
    state
        .update(0.1, true, far, 1, 1., None, bank.admit(), |_, _, _| unreachable!())
        .unwrap();
    bank.limit.set(usize::MAX);
    state.update(2., true, far, 1, 1., None, bank.admit(), |_, _, b| two(b)).unwrap();
    assert_eq!(state.status().last, Rebuild::Accepted);
    assert_eq!(bank.used.get(), 2 * size_of::<Seg>());
}
