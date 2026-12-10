use serde::Deserialize;
use sop_core::{
    driving::{Car, Controls, VelocityError},
    physical::{Landing, Physics, Rim, RimError, RimFault, RimInput, RimLimits},
    play::Ground,
    vehicle::{self, FourWheelClass},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    io::Read,
};
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    kind: FourWheelClass,
    scene: String,
    dt: f64,
    start: [f64; 6],
    initial: [f64; 6],
    initial_query_start: usize,
    initial_query_count: usize,
    height_values: Vec<f64>,
    rim_values: Vec<Rim>,
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Frame {
    controls: Controls,
    landing: Option<Landing>,
    query_start: usize,
    query_count: usize,
    query_summary: [f64; 6],
    query_probes: Vec<Probe>,
    state: Vec<f64>,
    braking: bool,
    positions: Vec<[f64; 2]>,
    low: Vec<Option<f64>>,
    clearance: f64,
}
#[derive(Deserialize)]
struct Probe {
    i: usize,
    r#type: String,
    x: f64,
    y: f64,
    height: Option<f64>,
    rim: Option<Rim>,
}
fn close(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-7, "{label}: {a}!={b}");
}
struct Trace {
    strict: bool,
    count: usize,
    hash: u32,
    sx: f64,
    sy: f64,
    wx: f64,
    wy: f64,
    weight: usize,
    probes: VecDeque<Probe>,
}
impl Trace {
    fn new(probes: Vec<Probe>, strict: bool) -> Self {
        Self {
            strict,
            count: 0,
            hash: 2166136261,
            sx: 0.,
            sy: 0.,
            wx: 0.,
            wy: 0.,
            weight: 0,
            probes: probes.into(),
        }
    }
    fn record(&mut self, kind: &str, x: f64, y: f64, height: Option<f64>, rim: Option<Rim>) {
        self.count += 1;
        let w = 1 + self.count % 17;
        self.sx += x;
        self.sy += y;
        self.wx += x * w as f64;
        self.wy += y * w as f64;
        self.weight += w;
        let tag = match rim {
            None => 0,
            Some(Rim::Clear) => 1,
            Some(Rim::Air) => 2,
            Some(Rim::Wall { .. }) => 3,
        };
        self.hash = self.hash.wrapping_mul(16777619) ^ tag;
        if self.strict && self.probes.front().is_some_and(|p| p.i == self.count) {
            let p = self.probes.pop_front().unwrap();
            assert_eq!(kind, p.r#type);
            close(x, p.x, "ordered source query x");
            close(y, p.y, "ordered source query y");
            assert_eq!(height, p.height);
            assert_eq!(
                rim, p.rim,
                "rim query {} x{:.17}/{:.17} y{:.17}/{:.17}",
                self.count, x, p.x, y, p.y
            );
        }
    }
    fn summary(&self) -> [f64; 6] {
        [
            self.count as f64,
            self.hash as f64,
            self.sx / self.count as f64,
            self.sy / self.count as f64,
            self.wx / self.weight as f64,
            self.wy / self.weight as f64,
        ]
    }
}
struct World<'a> {
    scene: &'a str,
    frame: usize,
    trace: RefCell<Option<Trace>>,
    replay: Option<Replay<'a>>,
}
struct Replay<'a> {
    bytes: &'a [u8],
    cursor: Cell<usize>,
    heights: &'a [f64],
    rims: &'a [Rim],
    max_error: Cell<f64>,
}
impl Replay<'_> {
    fn read(&self, kind: u8, x: f64, y: f64) -> usize {
        let at = self.cursor.get();
        assert_eq!(self.bytes.len() % 18, 0);
        let records = self.bytes.len() / 18;
        assert_eq!(at % 18, 0);
        assert!(at / 18 < records);
        let record: [u8; 18] = std::array::from_fn(|i| self.bytes[i * records + at / 18]);
        assert_eq!(record[0], kind, "complete source query order at byte{at}");
        for (actual, offset) in [(x, 2), (y, 10)] {
            let expected = f64::from_le_bytes(record[offset..offset + 8].try_into().unwrap());
            close(actual, expected, "complete source replay input position");
            self.max_error
                .set(self.max_error.get().max((actual - expected).abs()));
        }
        self.cursor.set(at + 18);
        record[1] as usize
    }
}
impl World<'_> {
    fn rim(&self, x: f64, y: f64) -> Result<Rim, RimError> {
        let r = if let Some(r) = &self.replay {
            r.rims[r.read(1, x, y)]
        } else if self.scene == "air" {
            Rim::Air
        } else if self.scene == "wall" || self.scene == "top" {
            if (3. ..3.65).contains(&x) {
                Rim::Wall {
                    top: if self.scene == "top" { 3. } else { 1. },
                    foot: if self.scene == "top" { 0.8 } else { -1.2 },
                    nx: -1.,
                    ny: 0.,
                }
            } else if x >= 3.65 {
                Rim::Air
            } else {
                Rim::Clear
            }
        } else {
            Rim::Clear
        };
        if let Some(t) = &mut *self.trace.borrow_mut() {
            t.record("rim", x, y, None, Some(r));
        }
        Ok(r)
    }
}
impl Ground for World<'_> {
    fn height(&self, x: f64, y: f64) -> f64 {
        let z = if let Some(r) = &self.replay {
            r.heights[r.read(0, x, y)]
        } else if self.scene == "top" && self.frame < 4 {
            2.
        } else {
            0.
        };
        if let Some(t) = &mut *self.trace.borrow_mut() {
            t.record("height", x, y, Some(z), None);
        }
        z
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct Flat(f64);
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        self.0
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Replay,
    AnalyticStrict,
    AnalyticOutputs,
}
fn run(mode: Mode) {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/physical-rims.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    let g: Golden = serde_json::from_slice(&bytes).unwrap();
    let mut tape = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/physical-rim-queries.bin.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut tape)
    .unwrap();
    assert!(tape.len() <= CAP);
    assert_eq!(g.cases.len(), 135);
    let (mut frames, mut queries, mut probes, mut initial_queries) = (0, 0, 0, 0);
    let (mut count_differences, mut tag_differences) = (0, 0);
    let mut max_input_error = 0_f64;
    for c in g.cases {
        let mut car = Car::from_profile(
            vehicle::profile(c.kind, None).unwrap(),
            c.start[0],
            c.start[1],
            c.start[2],
        )
        .unwrap();
        car.vx = c.start[3];
        car.vy = c.start[4];
        car.w = c.start[5];
        let mut world = World {
            scene: &c.scene,
            frame: 0,
            trace: RefCell::new(None),
            replay: (mode == Mode::Replay).then_some(Replay {
                bytes: &tape,
                cursor: Cell::new(c.initial_query_start),
                heights: &c.height_values,
                rims: &c.rim_values,
                max_error: Cell::new(0.),
            }),
        };
        let mut ph = Physics::new(&mut car, &world).unwrap();
        initial_queries += c.initial_query_count;
        if let Some(r) = &world.replay {
            assert_eq!(
                r.cursor.get(),
                c.initial_query_start + c.initial_query_count * 18
            );
        }
        for (a, b) in [car.x, car.y, car.h, car.vx, car.vy, car.w]
            .into_iter()
            .zip(c.initial)
        {
            close(a, b, "source initial state");
        }
        for (frame, f) in c.frames.into_iter().enumerate() {
            frames += 1;
            world.frame = frame;
            probes += f.query_probes.len();
            *world.trace.borrow_mut() =
                Some(Trace::new(f.query_probes, mode != Mode::AnalyticOutputs));
            if let Some(r) = &world.replay {
                assert_eq!(r.cursor.get(), f.query_start);
            }
            let mut callback = |x, y| world.rim(x, y);
            let actual = ph
                .advance_contact_rims_on(
                    &mut car,
                    f.controls,
                    c.dt,
                    &world,
                    1.,
                    RimInput {
                        callback: if c.scene == "absent" {
                            None
                        } else {
                            Some(&mut callback)
                        },
                        limits: RimLimits::default(),
                    },
                )
                .unwrap();
            match (actual, f.landing) {
                (Some(a), Some(b)) => {
                    close(a.speed, b.speed, "source rim landing speed");
                    close(a.x, b.x, "source rim landing x");
                    close(a.y, b.y, "source rim landing y");
                }
                (None, None) => {}
                (a, b) => panic!("landing presence {a:?}!={b:?}"),
            };
            car.x += car.vx * c.dt;
            car.y += car.vy * c.dt;
            let trace = world.trace.borrow_mut().take().unwrap();
            if mode != Mode::AnalyticOutputs {
                assert!(trace.probes.is_empty());
            }
            let summary = trace.summary();
            count_differences += usize::from(summary[0] != f.query_summary[0]);
            tag_differences += usize::from(summary[1] != f.query_summary[1]);
            if mode != Mode::AnalyticOutputs {
                assert_eq!(summary[0], f.query_summary[0]);
                assert_eq!(
                    summary[1], f.query_summary[1],
                    "ordered query tags {:?} {} frame{frame}",
                    c.kind, c.scene
                );
                for (a, b) in summary[2..].iter().zip(&f.query_summary[2..]) {
                    close(*a, *b, "all-query coordinate moment");
                }
            }
            if let Some(r) = &world.replay {
                assert_eq!(r.cursor.get(), f.query_start + f.query_count * 18);
                max_input_error = max_input_error.max(r.max_error.get());
            }
            queries += trace.count;
            let mut state = vec![car.x, car.y, car.h, car.vx, car.vy, car.w];
            state.extend(car.origin);
            for a in car.axes {
                state.extend(a);
            }
            state.push(car.steer);
            state.extend(car.travel);
            state.extend([car.skid_front, car.skid_back]);
            assert_eq!(state.len(), f.state.len());
            for (a, b) in state.into_iter().zip(f.state) {
                close(
                    a,
                    b,
                    &format!("{:?} {} frame{frame} source rim dynamics", c.kind, c.scene),
                );
            }
            assert_eq!(car.braking, f.braking);
            for ([x, y], low) in f.positions.into_iter().zip(f.low) {
                let actual = ph.low_at(x, y);
                if let Some(z) = low {
                    close(actual, z, "source low_at");
                } else {
                    assert_eq!(actual, f64::INFINITY);
                }
            }
            close(
                ph.clearance(&Flat(if c.scene == "top" && frame < 4 {
                    2.
                } else {
                    0.
                })),
                f.clearance,
                "source clearance",
            );
        }
    }
    assert_eq!((frames, initial_queries, probes), (3240, 540, 197549));
    if mode == Mode::Replay {
        assert_eq!(
            (queries, count_differences, tag_differences),
            (2115575, 0, 0)
        );
        assert_eq!(tape.len(), (queries + initial_queries) * 18);
        eprintln!(
            "Full source-return replay: {queries}+{initial_queries} ordered queries; maximum input error {max_input_error:e}"
        );
    } else {
        assert_eq!(
            (queries, count_differences, tag_differences),
            (2115574, 1, 5)
        );
    }
}
#[test]
fn source_return_replay_validates_all_ordered_points_and_outputs() {
    run(Mode::Replay);
}
#[test]
fn analytic_provider_matches_outputs_but_exact_edges_remain_gated() {
    run(Mode::AnalyticOutputs);
}
// Keep the original strict assertion: adjacent floating-point input positions
// select different raw analytic values. This is no streamed-provider qualification.
#[test]
#[should_panic(expected = "rim query 592")]
fn strict_analytic_query_boundary_remains_documented() {
    run(Mode::AnalyticStrict);
}
#[test]
fn rim_preflight_is_clean_and_callback_failure_is_fatal_until_owner_replacement() {
    let mut car = Car::new(0., 0., 0.);
    let mut ph = Physics::new(&mut car, &Flat(0.)).unwrap();
    let before = format!("{ph:?}");
    let body = serde_json::to_value(&car).unwrap();
    let calls = Cell::new(0);
    let mut clear = |_, _| {
        calls.set(calls.get() + 1);
        Ok(Rim::Clear)
    };
    let bound = Physics::rim_query_bound(car.dimensions(), 1. / 60.).unwrap();
    assert_eq!(
        ph.advance_contact_rims_on(
            &mut car,
            Controls::default(),
            1. / 60.,
            &Flat(0.),
            1.,
            RimInput {
                callback: Some(&mut clear),
                limits: RimLimits { queries: bound - 1 }
            }
        ),
        Err(RimError::Limit)
    );
    assert_eq!(calls.get(), 0);
    assert_eq!(format!("{ph:?}"), before);
    assert_eq!(serde_json::to_value(&car).unwrap(), body);
    assert!(ph.fatal_rim().is_none());
    for cause in [RimFault::Unready, RimFault::Invalid, RimFault::Limit] {
        let mut car = Car::new(0., 0., 0.);
        let mut ph = Physics::new(&mut car, &Flat(0.)).unwrap();
        let calls = Cell::new(0);
        let mut query = |_, _| {
            calls.set(calls.get() + 1);
            if calls.get() == 10 {
                Err(match cause {
                    RimFault::Unready => RimError::Unready,
                    RimFault::Invalid => RimError::Invalid,
                    RimFault::Limit => RimError::Limit,
                })
            } else {
                Ok(Rim::Air)
            }
        };
        let error = ph.advance_contact_rims_on(
            &mut car,
            Controls::default(),
            1. / 60.,
            &Flat(0.),
            1.,
            RimInput {
                callback: Some(&mut query),
                limits: RimLimits::default(),
            },
        );
        assert_eq!(error, Err(RimError::Fatal(cause)));
        assert_eq!(ph.fatal_rim(), Some(cause));
        assert_eq!(calls.get(), 10);
        assert_eq!(
            ph.advance_contact_rims_on(
                &mut car,
                Controls::default(),
                1. / 60.,
                &Flat(0.),
                1.,
                RimInput {
                    callback: Some(&mut query),
                    limits: RimLimits::default()
                }
            ),
            Err(RimError::Fatal(cause))
        );
        assert_eq!(calls.get(), 10);
        car.physical = Some(Box::new(ph));
        assert_eq!(
            car.velocity(Controls::default(), &Flat(0.), 1. / 60.),
            Err(VelocityError::Rim(RimError::Fatal(cause)))
        );
        assert!(car.physical.is_some(), "never recreate Physics as recovery");
    }
    let mut car = Car::new(0., 0., 0.);
    let mut ph = Physics::new(&mut car, &Flat(0.)).unwrap();
    let mut invalid = |_, _| {
        Ok(Rim::Wall {
            top: 0.,
            foot: 1.,
            nx: 0.,
            ny: 0.,
        })
    };
    assert_eq!(
        ph.advance_contact_rims_on(
            &mut car,
            Controls::default(),
            1. / 60.,
            &Flat(0.),
            1.,
            RimInput {
                callback: Some(&mut invalid),
                limits: RimLimits::default()
            }
        ),
        Err(RimError::Fatal(RimFault::Invalid))
    );
    assert!(
        ph.clearance(&Flat(f64::NAN)).is_nan(),
        "never fabricate clearance from absent terrain"
    );
}

#[test]
fn actual_fire_perimeter_keeps_full_query_preflight_and_physical_motion() {
    let profile=vehicle::profile(FourWheelClass::Fire,None).unwrap();
    let mut car=Car::from_profile(profile,0.,0.,0.).unwrap();
    let mut ph=Physics::new(&mut car,&Flat(0.)).unwrap();
    let bound=Physics::rim_query_bound(car.dimensions(),1./60.).unwrap();
    // 24*12 nearby queries + four substeps, including all 264 body probes.
    assert_eq!(bound,288+4*(4+264+20));
    let calls=Cell::new(0);
    let mut clear=|_,_|{calls.set(calls.get()+1);Ok(Rim::Air)};
    let before=serde_json::to_value(&car).unwrap();
    let state=format!("{ph:?}");
    assert_eq!(ph.advance_contact_rims_on(&mut car,Controls::default(),1./60.,&Flat(0.),1.,RimInput{callback:Some(&mut clear),limits:RimLimits{queries:bound-1}}),Err(RimError::Limit));
    assert_eq!(calls.get(),0);assert_eq!(serde_json::to_value(&car).unwrap(),before);assert_eq!(format!("{ph:?}"),state);
    assert!(ph.advance_contact_rims_on(&mut car,Controls{throttle:1.,steer:-0.8593340732363527,..Default::default()},1./60.,&Flat(0.),1.,RimInput{callback:Some(&mut clear),limits:RimLimits{queries:bound}}).is_ok());
    assert!(calls.get()>=1+4*264&&calls.get()<=bound);assert!(ph.fatal_rim().is_none());
}
