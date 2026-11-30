use serde::Deserialize;
use sop_core::{
    rollover::{Error, Face, Rollover, Snapshot, Step},
    vehicle::{self, FourWheelClass},
};
use std::io::Read;
#[derive(Deserialize)]
struct Golden {
    queries: Vec<Query>,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Query {
    kind: FourWheelClass,
    trip_speed: f64,
    faces: Vec<FaceQuery>,
}
#[derive(Deserialize)]
struct FaceQuery {
    angle: f64,
    state: Snapshot,
    face: Face,
}
#[derive(Deserialize)]
struct Case {
    definition: Definition,
    initial: Snapshot,
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Definition {
    kind: FourWheelClass,
    method: String,
    angle: Option<f64>,
    side: Option<i8>,
    speed: Option<f64>,
}
#[derive(Deserialize)]
struct Frame {
    dt: f64,
    push: Option<(i8, f64)>,
    step: Step,
    state: Snapshot,
    face: Face,
}
fn close(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-7, "{label}: {a}!={b}");
}
fn state(a: Snapshot, b: Snapshot) {
    for (a, b) in [a.angle, a.rate, a.lift, a.pivot_x]
        .into_iter()
        .zip([b.angle, b.rate, b.lift, b.pivot_x])
    {
        close(a, b, "source rollover snapshot");
    }
    assert_eq!(a.moving, b.moving);
    assert_eq!(a.pivot, b.pivot);
}
#[test]
fn actual_source_ordinary_rollover_corners_ties_lying_push_faces_and_restore() {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/rollover.json.gz")[..])
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    let g: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(g.queries.len(), 9);
    assert_eq!(g.cases.len(), 279);
    for q in g.queries {
        let p = vehicle::profile(q.kind, None).unwrap();
        close(
            Rollover::trip_speed(&p).unwrap(),
            q.trip_speed,
            "source trip threshold",
        );
        for f in q.faces {
            let r = Rollover::lying(&p, f.angle).unwrap();
            state(r.snapshot(), f.state);
            assert_eq!(r.face(), f.face);
        }
    }
    let (mut count, mut corners, mut negative) = (0, 0, 0);
    for c in g.cases {
        let p = vehicle::profile(c.definition.kind, None).unwrap();
        let mut r = if c.definition.method == "lying" {
            Rollover::lying(&p, c.definition.angle.unwrap()).unwrap()
        } else {
            Rollover::new(&p, c.definition.side.unwrap(), c.definition.speed.unwrap()).unwrap()
        };
        state(r.snapshot(), c.initial);
        for (frame, f) in c.frames.into_iter().enumerate() {
            count += 1;
            if let Some((side, speed)) = f.push {
                r.push(side, speed).unwrap();
            }
            let actual = r.step(f.dt, 4096).unwrap();
            close(actual.across, f.step.across, "source lateral movement");
            close(actual.landing, f.step.landing, "source corner impact");
            match (actual.corner, f.step.corner) {
                (Some(a), Some(b)) => {
                    corners += 1;
                    for (a, b) in a.into_iter().zip(b) {
                        close(a, b, "source corner");
                    }
                }
                (None, None) => {}
                (a, b) => panic!("corner presence {a:?}!={b:?}"),
            };
            state(r.snapshot(), f.state);
            assert_eq!(r.face(), f.face);
            if f.state.lift < 0. {
                negative += 1;
            }
            if frame % 25 == 0 {
                let wire = serde_json::to_vec(&r.snapshot()).unwrap();
                r = Rollover::restore(&p, serde_json::from_slice(&wire).unwrap()).unwrap();
            }
        }
    }
    assert_eq!(count, 53190);
    assert_eq!((corners, negative), (956, 11453));
}
#[test]
fn invalid_or_unbounded_rollover_inputs_preserve_owned_state() {
    let p = vehicle::profile(FourWheelClass::Hatch, None).unwrap();
    let mut r = Rollover::new(&p, 1, 8.).unwrap();
    let before = r.snapshot();
    assert_eq!(r.step(1., 1), Err(Error::Limit));
    assert_eq!(r.snapshot(), before);
    assert_eq!(r.step(f64::NAN, 4096), Err(Error::Invalid));
    assert_eq!(r.snapshot(), before);
    assert_eq!(r.push(0, 4.), Err(Error::Invalid));
    assert_eq!(r.snapshot(), before);
    assert!(Rollover::restore(&p, Snapshot { pivot: 6, ..before }).is_err());
    assert!(
        Rollover::restore(
            &p,
            Snapshot {
                angle: f64::INFINITY,
                ..before
            }
        )
        .is_err()
    );
    let mut invalid = p;
    invalid.spec.height = 0.;
    assert!(Rollover::new(&invalid, 1, 8.).is_err());
}
