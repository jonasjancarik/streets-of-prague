//! Pedestrians on a double track crossing. The two track directions
//! and the walking edges may be recorded independently in the map.
use serde_json::{Value, json};
use sop_core::{
    city_identity::CityIds,
    crowd::{Crowd, Environment, Error, Hold, Limits, Obstruction, ObstructionKind, Person, Spot},
    network::{WalkBatch, WalkGraph},
    play::TramTrack,
    signals::{Catalogue, Definitions, Junction, WalkHead, WalkSignal},
    trams::Part,
};

#[derive(Default)]
struct Street {
    signal: Option<(Catalogue, f64)>,
    tram: Option<(f64, f64)>, // nose y and speed, approaching the first track
    post: bool,
    flank: Option<([Part; 3], f64)>,
}

impl Environment for Street {
    fn tram_track(&self, x: f64, _: f64, level: i32) -> Option<TramTrack> {
        let dir = if x < 0. { 1. } else { -1. };
        let side = x * dir + 1.5;
        (level == 0 && side.abs() <= 1.65).then_some(TramTrack {
            along: [0., dir],
            side,
        })
    }

    fn signals(&self) -> Option<(&Catalogue, f64)> {
        self.signal.as_ref().map(|(c, t)| (c, *t))
    }

    fn rail_bodies(&self, visit: &mut sop_core::crowd::RailBodyVisitor<'_>) {
        if let Some((parts, _)) = &self.flank {
            visit(parts, &[None; 3]);
        }
    }

    fn rail_paths(&self, visit: &mut dyn FnMut([Part; 4], f64)) {
        if let Some((y, speed)) = self.tram {
            visit(
                std::array::from_fn(|i| Part {
                    x: -1.5,
                    y: y + 1. + i as f64 * 3.5,
                    angle: std::f64::consts::FRAC_PI_2,
                }),
                speed,
            );
        }
    }

    fn cell(&self, x: f64, _: f64) -> Result<u8, Error> {
        Ok(if self.post && (1. ..1.5).contains(&x) {
            255
        } else {
            0
        })
    }

    fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
        Ok(false)
    }

    fn road(&self, x: f64, _: f64) -> Result<Option<bool>, Error> {
        Ok(Some(x > 4.5))
    }

    fn obstacles(
        &self,
        _: f64,
        _: f64,
        _: f64,
        visit: &mut dyn FnMut(Obstruction),
    ) -> Result<(), Error> {
        if let Some((parts, speed)) = self.flank {
            for part in parts {
                for dy in [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85] {
                    visit(Obstruction {
                        x: part.x,
                        y: part.y + dy,
                        height: None,
                        radius: 1.25,
                        vx: 0.,
                        vy: -speed,
                        kind: ObstructionKind::Tram,
                    });
                }
            }
        }
        if let Some((y, speed)) = self.tram {
            visit(Obstruction {
                x: -1.5,
                y,
                height: None,
                radius: 1.25,
                vx: 0.,
                vy: speed,
                kind: ObstructionKind::Tram,
            });
        }
        Ok(())
    }
}

struct Trip {
    graph: WalkGraph,
    ids: CityIds,
    _batch: WalkBatch,
    crowd: Crowd,
    street: Street,
}

impl Trip {
    fn new(edges: Value, station: f64, forward: bool) -> Self {
        let mut graph = WalkGraph::default();
        let batch = graph
            .add_batch(serde_json::from_value(edges).unwrap())
            .unwrap();
        let ids = CityIds::new(graph.budget(), 2).unwrap();
        let mut crowd = Crowd::new(
            &graph,
            Limits {
                people: 2,
                ..Limits::default()
            },
        )
        .unwrap();
        let street = Street::default();
        let start = Spot {
            edge: graph.edges()[0].clone(),
            station,
        };
        let mut draws = [if forward { 0.75 } else { 0.25 }, 0.9].into_iter();
        crowd
            .prepare_at(&graph, &street, start, Default::default(), &mut || {
                draws.next().unwrap_or(0.5)
            })
            .unwrap();
        crowd.admit(&ids, &mut |_| true).unwrap().unwrap();
        Self {
            graph,
            ids,
            _batch: batch,
            crowd,
            street,
        }
    }

    fn person(&self) -> &Person {
        self.crowd.people()[0].person()
    }

    fn step(&mut self, draw: f64) -> &Person {
        self.crowd
            .update(
                &self.graph,
                &self.street,
                1. / 60.,
                &[],
                None,
                1.,
                &mut || draw,
                &mut |_| true,
                &mut |_, _| true,
            )
            .unwrap();
        self.person()
    }
}

#[test]
fn retry_an_entirely_rail_bound_link_after_the_pavement_loads() {
    use sop_core::crowd::SpawnProgress;

    // Both ends are still over the double track. The nearer
    // alternatives are a footbridge and a path in the road.
    let mut graph = WalkGraph::default();
    let _batch = graph.add_batch(serde_json::from_value(json!([
        {"id":"cross","u":"a","v":"b","hw":"footway","width":2,"pts":[[-0.5,0],[0.5,0]]},
        {"id":"bridge","u":"c","v":"d","hw":"footway","width":2,"level":1,"pts":[[0,-8],[0,8]]},
        {"id":"road","u":"e","v":"f","hw":"footway","width":2,"pts":[[6,-8],[6,8]]},
        {"id":"walk","u":"g","v":"h","hw":"footway","width":2,"pts":[[-12,-8],[-12,8]]}
    ])).unwrap()).unwrap();
    let street = Street::default();
    let mut group = Crowd::new(&graph, Limits::streamed(&graph, 1)).unwrap();
    let spot = Spot {
        edge: graph.edges()[0].clone(),
        station: 0.5,
    };
    let mut c = group.begin_population_add(&graph, spot).unwrap();
    let mut draws = 0;
    let hold = group
        .advance_spawn_at_cursor(
            &mut c,
            &street,
            Default::default(),
            &mut || {
                draws += 1;
                0.5
            },
            &mut |bounds| bounds[0][0] > -12.,
        )
        .unwrap();
    assert!(matches!(hold, SpawnProgress::Support(_)));
    assert!(group.pending().is_none() && draws > 0);
    // A closer footway loaded during suspension is outside this choice.
    let _extra = graph
        .add_batch(
            serde_json::from_value(json!([
                {"id":"late","u":"i","v":"j","hw":"footway","width":2,"pts":[[-8,-8],[-8,8]]}
            ]))
            .unwrap(),
        )
        .unwrap();
    group.sync_graph(&graph).unwrap();
    let ok = group
        .advance_spawn_at_cursor(
            &mut c,
            &street,
            Default::default(),
            &mut || panic!("constructor replay"),
            &mut |_| true,
        )
        .unwrap();
    assert_eq!(ok, SpawnProgress::Ready);
    let p = group.pending().unwrap();
    assert_eq!(p.edge.raw().id, "walk");
    assert_eq!(p.x, -12.);
    assert!(street.tram_track(p.x, p.y, 0).is_none());
}

#[test]
fn no_strolling_on_empty_tracks_but_the_footbridge_stays_open() {
    for level in [0, 1] {
        for forward in [true, false] {
            let mut t = Trip::new(
                json!([
                    {"id":"side","u":"a","v":"b","hw":"footway","width":2,"level":level,
                     "pts":[[-1.5,-25],[-1.5,25]]}
                ]),
                25.,
                forward,
            );
            let start = t.person().x;
            for _ in 0..360 {
                let p = t.step(0.5);
                if level == 0 {
                    assert!(p.x.abs() > 3.15 && p.x * start > 0., "{start} {}", p.x);
                } else {
                    assert!(p.x.abs() < 3.);
                }
            }
            assert!(t.person().y * if forward { 1. } else { -1. } > 5.);
        }
    }
}

fn crossing() -> Trip {
    Trip::new(
        json!([
            {"id":"cross","u":"a","v":"b","hw":"footway","width":3,"pts":[[-12,0],[12,0]]}
        ]),
        7.,
        true,
    )
}

#[test]
fn edge_past_a_queue_at_the_exit_of_a_crossing() {
    // At Učňovská the queue for the next light can fill up after
    // someone has already started crossing the double track.
    for offset_y in [0_f64, 0.1, 0.16, 0.22, 0.28, 0.34, 0.4, -0.1, -0.22, -0.4] {
        let mut t = crossing();
        for _ in 0..500 {
            if t.step(0.5).x > 2.83 {
                break;
            }
        }
        let (x, y) = (t.person().x, t.person().y);
        assert!((2.83..2.9).contains(&x));
        let offset_x = (0.605f64.powi(2) - offset_y.powi(2)).sqrt();
        let spot = Spot {
            edge: t.graph.edges()[0].clone(),
            station: 18.,
        };
        t.crowd
            .prepare_at(&t.graph, &t.street, spot, Default::default(), &mut || 0.5)
            .unwrap();
        let id = t.crowd.admit(&t.ids, &mut |_| true).unwrap().unwrap();
        let hold = Hold::ordinary(1, x + offset_x, y + offset_y, 0.);
        assert!(t.crowd.hold_person(id, hold, true).unwrap());
        for _ in 0..120 {
            let p = t.step(0.5);
            let gap = (p.x - hold.x).hypot(p.y - hold.y);
            assert!(gap >= 0.6 - 1e-8, "gap {gap} at offset {offset_y}");
            assert!((p.y - y).abs() < 0.8, "followed the rail");
            if p.x > 3.15 {
                break;
            }
        }
        assert!(
            t.person().x > 3.15,
            "blocked by the queue at offset {offset_y}"
        );
    }
}

#[test]
fn walkers_crossing_in_opposite_directions_can_pass() {
    let mut t = crossing();
    let spot = Spot {
        edge: t.graph.edges()[0].clone(),
        station: 17.,
    };
    let mut draws = [0.25, 0.9].into_iter();
    t.crowd
        .prepare_at(&t.graph, &t.street, spot, Default::default(), &mut || {
            draws.next().unwrap_or(0.5)
        })
        .unwrap();
    t.crowd.admit(&t.ids, &mut |_| true).unwrap().unwrap();
    let mut closest = 10_f64;
    for _ in 0..600 {
        t.step(0.5);
        let (a, b) = (t.person(), t.crowd.people()[1].person());
        closest = closest.min((a.x - b.x).hypot(a.y - b.y));
        if a.x > 3.15 && b.x < -3.15 {
            assert!(closest >= 0.6 - 1e-8, "gap {closest}");
            return;
        }
    }
    panic!(
        "walkers blocked one another at {} and {}",
        t.person().x,
        t.crowd.people()[1].person().x
    );
}

#[test]
fn wait_for_a_gap_then_keep_walking_even_if_a_pause_was_due() {
    let mut t = crossing();
    t.street.tram = Some((-17., 8.));
    for _ in 0..240 {
        assert!(t.step(0.5).x < -3.15);
    }
    t.street.tram = None;
    let mut pause = false;
    for _ in 0..480 {
        let before = t.person().x;
        let inside = before.abs() <= 3.15;
        let draw = if inside && !pause { 0. } else { 0.5 };
        pause |= inside;
        let p = t.step(draw);
        if inside {
            assert!(p.x > before && p.pace < 2.4);
        }
    }
    assert!(pause && t.person().x > 4.);
}

#[test]
fn finish_crossing_at_a_jog_if_a_tram_closes_in() {
    let mut t = crossing();
    for _ in 0..300 {
        if t.step(0.5).x > -1.3 {
            break;
        }
    }
    assert!((-1.3..-1.).contains(&t.person().x));
    for frame in 0..18 {
        t.street.tram = Some((-8. + frame as f64 * 5. / 60., 5.));
        let before = t.person().x;
        let p = t.step(0.5);
        assert!(p.pace > 2.8 && p.pace <= 3.31);
        assert!(p.x > before);
    }
    assert!(t.person().animation.gait > 0.75);
}

#[test]
fn wait_off_the_rails_if_a_wall_cuts_the_crossing() {
    let mut t = crossing();
    t.street.post = true;
    for _ in 0..540 {
        let p = t.step(0.5);
        assert!(p.x < -3.15, "entered the obstructed crossing at {}", p.x);
    }
    t.street.post = false;
    for _ in 0..420 {
        if t.step(0.5).x > 3.15 {
            return;
        }
    }
    panic!("failed to cross once the path was clear");
}

#[test]
fn retreat_if_a_tram_cuts_off_the_crossing() {
    // At Hlavní nádraží the second track became occupied while a
    // walker was already crossing the first. Reapply the same contact
    // response as the city after each stride. A blocked crossing must
    // not turn a diagonal stride into a walk along the car.
    for (slope, speed) in [(0., 0.), (0.5, 0.), (-0.5, 0.), (0.5, 3.5), (-0.5, 3.5)] {
        for when in [-1.4, -0.6, -0.08] {
            let mut t = Trip::new(
                json!([{
                    "id":"cross","u":"a","v":"b","hw":"footway","width":3,
                    "pts":[[-12,-12. * slope],[12,12. * slope]]
                }]),
                7.,
                true,
            );
            for _ in 0..360 {
                if t.step(0.5).x >= when {
                    break;
                }
            }
            assert!(t.person().x >= when);
            let start = t.person().y;
            let mut parts = std::array::from_fn(|i| Part {
                x: 1.5,
                y: (1. - i as f64) * 10.45 - 4.07 + start,
                angle: -std::f64::consts::FRAC_PI_2,
            });
            let mut pushes = 0;
            let mut drift = 0_f64;
            for _ in 0..360 {
                for part in &mut parts {
                    part.y -= speed / 60.;
                }
                t.street.flank = Some((parts, speed));
                let p = t.step(0.5);
                let point = [p.x, p.y];
                if let Some(hit) =
                    sop_core::trams::person_hit(&parts, &[None; 3], point, None, 0.3).unwrap()
                {
                    let id = t.crowd.people()[0].id();
                    t.crowd.push_contact(id, hit.target).unwrap();
                    pushes += 1;
                }
                if t.person().x < -3.15 {
                    break;
                }
                drift = drift.max((t.person().y - start).abs());
            }
            assert_eq!(pushes, 0, "slope {slope}, speed {speed}, at {when}");
            assert!(drift < 1., "slid {drift} m along the tram");
            assert!(t.person().x < -3.15, "waited on the first track");

            t.street.flank = None;
            for _ in 0..600 {
                if t.step(0.5).x > 3.15 {
                    break;
                }
            }
            assert!(t.person().x > 3.15, "never crossed after the tram left");
        }
    }
}

#[test]
fn a_new_barrier_cannot_push_walkers_through_a_wall() {
    let mut t = crossing();
    for _ in 0..180 {
        t.step(0.5);
    }
    assert!((-2. ..0.).contains(&t.person().x));
    t.street.post = true;
    for _ in 0..360 {
        assert!(t.step(0.5).x < 1.);
    }
}

#[test]
fn clear_the_last_track_before_waiting_for_the_next_light() {
    let mut t = Trip::new(
        json!([
            {"id":"rails","u":"a","v":"b","hw":"footway","width":3,"pts":[[-12,0],[3,0]]},
            {"id":"refuge","u":"b","v":"c","hw":"footway","width":3,"pts":[[3,0],[4.5,0]]},
            {"id":"street","u":"c","v":"d","hw":"footway","width":3,"pts":[[4.5,0],[14,0]]}
        ]),
        7.,
        true,
    );
    let defs = Definitions {
        junctions: vec![Junction {
            green: [10., 10.],
            offset: 0.,
        }],
        walks: vec![WalkSignal {
            edge: "street".into(),
            heads: vec![WalkHead {
                junction: 0,
                phase: 0,
                point: [4.5, 0.],
                heading: std::f64::consts::PI,
            }],
        }],
        ..Default::default()
    };
    t.street.signal = Some((
        Catalogue::prepare(t.graph.budget(), defs, Default::default()).unwrap(),
        18.,
    ));
    for _ in 0..720 {
        assert!(t.step(0.5).x <= 4.5);
    }
    assert!(t.person().x > 3.15);
    assert_eq!(t.person().edge.raw().id, "street");
    assert!(t.crowd.walking_stats().red_wait_steps > 60);
    t.street.signal.as_mut().unwrap().1 = 1.;
    for _ in 0..180 {
        t.step(0.5);
    }
    assert!(t.person().x > 6.);
}
