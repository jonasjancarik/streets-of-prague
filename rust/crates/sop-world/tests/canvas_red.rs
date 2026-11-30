use serde::Deserialize;
use sop_world::canvas_lines::{Cap, Draw, Limits, Paint, Polygon, Ring, render_opaque};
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
    Stroke {
        red: u8,
        lines: Vec<Ring>,
        width: f32,
        cap: String,
    },
}
fn load() -> Golden {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/canvas-red.json.gz")[..])
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
#[test]
fn actual_source_all_red_channels_and_land_labels_match_every_byte() {
    let golden = load();
    assert_eq!(golden.browser, "158.0.8127.89");
    assert_eq!(golden.cases.len(), 1594);
    let mut pixels = 0;
    let mut failures = Vec::new();
    for case in golden.cases {
        let draws: Vec<_> = case
            .device
            .iter()
            .map(|d| match d {
                Command::Fill { red, polys } => Draw::Fill {
                    polygons: polys,
                    paint: Paint::Red(*red),
                },
                Command::Stroke {
                    red,
                    lines,
                    width,
                    cap,
                } => Draw::Stroke {
                    lines,
                    width: *width,
                    cap: match cap.as_str() {
                        "butt" => Cap::Butt,
                        "square" => Cap::Square,
                        _ => panic!("source cap"),
                    },
                    paint: Paint::Red(*red),
                },
            })
            .collect();
        let image = render_opaque(case.width, case.height, &draws, Limits::default()).unwrap();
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
        pixels += case.red.len();
    }
    eprintln!(
        "Canvas red: {pixels} bytes, {} failed images",
        failures.len()
    );
    assert_eq!(pixels, 2_707_470);
    for failure in &failures {
        eprintln!("{failure}");
    }
    assert!(failures.is_empty());
}
