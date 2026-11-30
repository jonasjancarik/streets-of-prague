// Deliberately NOT a library export: source-dispatch/scalar checkpoint only.
#[path = "../src/canvas_circle_audit.rs"]
mod audit;

use flate2::read::GzDecoder;
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Fixture {
    engines: Vec<Engine>,
    cases: Vec<Case>,
    samples: Vec<Sample>,
    scalar_adapter: Adapter,
}
#[derive(Deserialize)]
struct Engine {
    browser: String,
    args: Vec<String>,
}
#[derive(Deserialize)]
struct Case {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}
#[derive(Deserialize)]
struct Adapter {
    compiler: String,
}
#[derive(Deserialize)]
struct Sample {
    input_bits: [String; 3],
    arc_paint: bool,
    case: String,
    trace: Expected,
}
#[derive(Deserialize)]
struct Expected {
    cast: [u32; 3],
    route: u8,
    oval: [u32; 4],
    degrees: [u32; 2],
    points: [[u32; 2]; 9],
    weights: [u32; 4],
}

#[test]
fn pinned_cpp_scalar_operations_match_exactly() {
    let bytes = include_bytes!("../../../tests/fixtures/canvas-circles-audit.json.gz");
    let mut decoded = Vec::new();
    GzDecoder::new(bytes.as_slice())
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut decoded)
        .unwrap();
    assert!(decoded.len() <= 32 * 1024 * 1024);
    let fixture: Fixture = serde_json::from_slice(&decoded).unwrap();
    assert_eq!(fixture.engines.len(), 3);
    for engine in &fixture.engines {
        assert_eq!(engine.browser, "158.0.8127.89");
        assert!(engine.args.iter().any(|s| s == "--disable-gpu"));
        assert!(
            engine
                .args
                .iter()
                .any(|s| s == "--disable-software-rasterizer")
        );
    }
    assert!(fixture.scalar_adapter.compiler.contains("clang"));
    assert_eq!(fixture.cases.len(), 149);
    assert_eq!(fixture.samples.len(), 17_036);
    assert_eq!(
        fixture.cases.iter().map(|c| c.pixels.len()).sum::<usize>(),
        2_824_940
    );
    for case in fixture.cases {
        // Retained actual Chrome pixels are FUTURE AA reference, not a pixel
        // comparison against a native implementation in this checkpoint.
        assert_eq!(case.pixels.len(), case.width * case.height);
    }
    let mut routes = [0; 4];
    for sample in fixture.samples {
        let input = sample
            .input_bits
            .map(|s| f64::from_bits(s.parse().unwrap()));
        let actual = audit::trace(input, sample.arc_paint).unwrap();
        let expected = sample.trace;
        let compare = audit::Trace {
            cast: expected.cast,
            route: expected.route,
            oval: expected.oval,
            degrees: expected.degrees,
            points: expected.points,
            weights: expected.weights,
        };
        assert_eq!(actual, compare, "{}: {input:?}", sample.case);
        routes[actual.route as usize] += 1;
        if actual.route >= 2 {
            assert_eq!(f32::from_bits(actual.degrees[1]), 360.0);
        }
        if actual.route == 3 {
            assert_eq!(actual.points[0], actual.points[8]);
        }
    }
    assert_eq!(routes, [8, 32, 8510, 8486]);
}

#[test]
fn source_cast_precedes_negative_radius_check_and_feature_threshold() {
    assert_eq!(
        audit::trace([0.0, 0.0, -f64::from_bits(1)], true)
            .unwrap()
            .route,
        1
    );
    assert_eq!(audit::trace([0.0, 0.0, -1.0], true).unwrap().route, 0);
    let halfway = 1.0 - 2.0_f64.powi(-25);
    assert_eq!(audit::trace([0.0, 0.0, halfway], true).unwrap().route, 3);
    assert_eq!(
        audit::trace([0.0, 0.0, f64::from_bits(halfway.to_bits() - 1)], true)
            .unwrap()
            .route,
        2
    );
    assert_eq!(audit::trace([0.0, 0.0, 4.0], false).unwrap().route, 2);
    for bad in [f64::NAN, f64::INFINITY, 8192.00001] {
        for i in 0..3 {
            let mut input = [0.0, 0.0, 4.0];
            input[i] = bad;
            assert_eq!(
                audit::trace(input, true),
                Err(audit::Error::OutsideAuditDomain)
            );
        }
    }
}
