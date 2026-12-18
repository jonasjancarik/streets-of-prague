use flate2::read::GzDecoder;
use serde::Deserialize;
use sop_world::{
    bounded::Polygon,
    canvas_lines::{self, Draw, Limits, Paint},
};
use std::io::Read;
#[derive(Deserialize)]
struct Input {
    #[serde(rename = "box")]
    box_: [f64; 4],
    low: Vec<Polygon>,
    joins: Vec<Polygon>,
}
#[derive(Deserialize)]
struct Coverage {
    w: usize,
    h: usize,
    alpha: Vec<u8>,
}
#[derive(Deserialize)]
struct Pictures {
    low: Coverage,
    join: Coverage,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Input,
    coverage: Pictures,
}
#[derive(Deserialize)]
struct Proof {
    images: usize,
    pixels: usize,
    raw_mismatches: usize,
    threshold_mismatches: usize,
    near_threshold_cells: usize,
}
#[derive(Deserialize)]
struct Fixture {
    browser: String,
    cases: Vec<Case>,
    proof: Proof,
}
fn fixture() -> Fixture {
    let mut bytes = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/kerb-raster.json.gz")[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&bytes).unwrap()
}
#[test]
fn source_transparent_alpha_matches_complete_opaque_red_byte_for_byte() {
    let fixture = fixture();
    assert_eq!(fixture.browser, "159.0.8154.59");
    assert_eq!(fixture.proof.raw_mismatches, 0);
    assert_eq!(fixture.proof.threshold_mismatches, 0);
    assert!(fixture.proof.near_threshold_cells > 0);
    assert_eq!(fixture.proof.images, fixture.cases.len() * 2);
    let mut pixels = 0;
    let mut failures = Vec::new();
    for c in fixture.cases {
        for (polys, coverage, res, pad) in [
            (&c.input.low, &c.coverage.low, 4., 0.),
            (&c.input.joins, &c.coverage.join, 1., 25.),
        ] {
            let [x0, y0, x1, y1] = c.input.box_;
            assert_eq!(coverage.w, ((x1 - x0 + 2. * pad) * res).ceil() as usize);
            assert_eq!(coverage.h, ((y1 - y0 + 2. * pad) * res).ceil() as usize);
            let device: Vec<canvas_lines::Polygon> = polys
                .iter()
                .map(|p| {
                    p.iter()
                        .map(|r| {
                            r.iter()
                                .map(|[x, y]| {
                                    [((x - x0 + pad) * res) as f32, ((y - y0 + pad) * res) as f32]
                                })
                                .collect()
                        })
                        .collect()
                })
                .collect();
            let result = canvas_lines::render_opaque(
                coverage.w,
                coverage.h,
                &[Draw::Fill {
                    polygons: &device,
                    paint: Paint::White,
                }],
                Limits::default(),
            );
            match result {
                Err(e) => failures.push(format!("{} res{res} {e:?}", c.name)),
                Ok(image) => {
                    let mut bad = 0;
                    let mut first = None;
                    for (i, (&a, &b)) in image.red.iter().zip(&coverage.alpha).enumerate() {
                        if a != b {
                            bad += 1;
                            first.get_or_insert((i, a, b));
                        }
                    }
                    if bad != 0 {
                        failures.push(format!("{} res{res}: {bad} bytes, first{first:?}", c.name));
                    }
                    assert_eq!(image.red.len(), coverage.alpha.len());
                }
            }
            pixels += coverage.alpha.len();
        }
    }
    assert_eq!(pixels, fixture.proof.pixels);
    eprintln!(
        "Kerb coverage: {pixels} complete source alpha bytes, {} failures",
        failures.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
