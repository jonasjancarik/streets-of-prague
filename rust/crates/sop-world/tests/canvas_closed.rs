use serde::Deserialize;
use sop_world::canvas_lines::{Draw, Error, Limits, Paint, Polygon, Ring, render_opaque};
use std::io::Read;
#[derive(Deserialize)]
struct Golden {
    browser: String,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    width: usize,
    height: usize,
    device: Vec<Command>,
    red: Vec<u8>,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Command {
    Fill {
        red: u8,
        polys: Vec<Polygon>,
    },
    Closed {
        red: u8,
        rings: Vec<Ring>,
        width: f32,
    },
}
#[test]
fn actual_source_explicit_closed_strokes_match_every_byte() {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/canvas-closed.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    let golden: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(golden.browser, "158.0.8127.89");
    assert_eq!(golden.cases.len(), 1_176);
    let mut failures = Vec::new();
    let mut pixels = 0;
    for case in golden.cases {
        let draws: Vec<_> = case
            .device
            .iter()
            .map(|d| match d {
                Command::Fill { red, polys } => Draw::Fill {
                    polygons: polys,
                    paint: Paint::Red(*red),
                },
                Command::Closed { red, rings, width } => Draw::ClosedStroke {
                    rings,
                    width: *width,
                    paint: Paint::Red(*red),
                },
            })
            .collect();
        match render_opaque(case.width, case.height, &draws, Limits::default()) {
            Err(e) => failures.push(format!("{}: {e:?}", case.name)),
            Ok(image) => {
                let count = image
                    .red
                    .iter()
                    .zip(&case.red)
                    .filter(|(a, b)| a != b)
                    .count();
                if count != 0 {
                    failures.push(format!(
                        "{}: {count} bytes, first {:?}",
                        case.name,
                        image
                            .red
                            .iter()
                            .zip(&case.red)
                            .enumerate()
                            .find(|(_, (a, b))| a != b)
                    ));
                }
            }
        }
        pixels += case.red.len();
    }
    eprintln!(
        "Closed Canvas: {pixels} bytes, {} failed images",
        failures.len()
    );
    assert_eq!(pixels, 5_195_031);
    for failure in &failures {
        eprintln!("{failure}");
    }
    assert!(failures.is_empty());
}

#[test]
fn closed_outlines_are_preflighted_and_budgeted_before_publish() {
    let rings = vec![vec![[2., 2.], [30., 2.], [30., 30.], [2., 30.]]];
    let draws = [Draw::ClosedStroke {
        rings: &rings,
        width: 2.,
        paint: Paint::Red(120),
    }];
    let good = render_opaque(33, 33, &draws, Limits::default()).unwrap();
    for limits in [
        Limits {
            contours: 1,
            ..Default::default()
        },
        Limits {
            vertices: 37,
            ..Default::default()
        },
        Limits {
            edges: 115,
            ..Default::default()
        },
        Limits {
            scratch_bytes: 1,
            ..Default::default()
        },
        Limits {
            work: good.work - 1,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            render_opaque(33, 33, &draws, limits),
            Err(Error::Limit)
        ));
    }
    assert_eq!(
        render_opaque(
            33,
            33,
            &draws,
            Limits {
                work: good.work,
                ..Default::default()
            }
        )
        .unwrap()
        .red,
        good.red
    );
    assert!(matches!(
        render_opaque(
            33,
            33,
            &[Draw::ClosedStroke {
                rings: &rings,
                width: 1.,
                paint: Paint::Black
            }],
            Limits::default()
        ),
        Err(Error::Unsupported)
    ));
}
