use serde::Deserialize;
use sop_core::{
    driving::{Car, Controls},
    physical::Landing,
    play::Ground,
    vehicle::{self, FourWheelClass},
};
use std::io::Read;
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    definition: Definition,
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Definition {
    kind: FourWheelClass,
    drop: f64,
    grade: f64,
    cross: f64,
    base: f64,
    change_frame: usize,
}
#[derive(Deserialize)]
struct Frame {
    dt: f64,
    controls: Controls,
    landing: Option<Landing>,
    state: Option<Vec<f64>>,
}
struct Plane<'a> {
    d: &'a Definition,
    frame: usize,
}
impl Ground for Plane<'_> {
    fn height(&self, x: f64, y: f64) -> f64 {
        self.d.base + self.d.grade * x + self.d.cross * y
            - if self.frame >= self.d.change_frame {
                self.d.drop
            } else {
                0.
            }
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn close(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-7, "{label}: {a}!={b}");
}
#[test]
fn exact_actual_source_hardest_hull_contact_location_and_unchanged_trajectories() {
    const CAP: usize = 32 * 1024 * 1024;
    let decoder = flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/physical-contacts.json.gz")[..],
    );
    let mut bytes = Vec::new();
    decoder
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    let g: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(g.cases.len(), 108);
    let (mut count, mut contacts, mut hard) = (0, 0, 0);
    for c in g.cases {
        let mut car = Car::from_profile(
            vehicle::profile(c.definition.kind, None).unwrap(),
            12.5,
            -18.25,
            0.37,
        )
        .unwrap();
        for (frame, f) in c.frames.into_iter().enumerate() {
            count += 1;
            let p = Plane {
                d: &c.definition,
                frame,
            };
            let actual = car.velocity_contact(f.controls, &p, f.dt).unwrap();
            match (actual, f.landing) {
                (Some(a), Some(b)) => {
                    contacts += 1;
                    if b.speed > 0.8 {
                        hard += 1;
                    }
                    close(a.speed, b.speed, "landing speed");
                    close(a.x, b.x, "actual contact x");
                    close(a.y, b.y, "actual contact y");
                }
                (None, None) => {}
                (a, b) => panic!(
                    "contact presence {:?} drop{} frame{frame}: {a:?}!={b:?}",
                    c.definition.kind, c.definition.drop
                ),
            }
            car.x += car.vx * f.dt;
            car.y += car.vy * f.dt;
            if let Some(expected) = f.state {
                let mut state = vec![car.x, car.y, car.h, car.vx, car.vy, car.w];
                state.extend(car.origin);
                for a in car.axes {
                    state.extend(a);
                }
                state.push(car.steer);
                state.extend(car.travel);
                state.extend([car.skid_front, car.skid_back]);
                assert_eq!(state.len(), expected.len());
                for (a, b) in state.into_iter().zip(expected) {
                    close(a, b, "unchanged actual source trajectory");
                }
            }
        }
    }
    assert_eq!((count, contacts, hard), (36_450, 418, 160));
}
