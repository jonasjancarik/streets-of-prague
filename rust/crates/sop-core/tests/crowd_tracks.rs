//! Pedestrians on a double track crossing. The two track directions
//! and the walking edges may be recorded independently in the map.
use serde_json::{Value, json};
use sop_core::{
    city_identity::CityIds,
    crowd::{Crowd, Environment, Error, Limits, Obstruction, ObstructionKind, Person, Spot},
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
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut crowd = Crowd::new(&graph, Limits::default()).unwrap();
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
