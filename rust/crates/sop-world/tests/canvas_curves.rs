use flate2::read::GzDecoder;
use serde::Deserialize;
use sop_world::canvas_lines::{
    Cap, CurveDraw, CurveLimits, Draw, Error, Limits, Paint, Polygon, render_opaque,
    render_opaque_curves,
};
use std::io::Read;
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    width: usize,
    height: usize,
    red: u8,
    pixels: Vec<u8>,
    args: Vec<[f64; 3]>,
}
fn rect(w: f32, h: f32) -> Vec<Polygon> {
    vec![vec![vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]]]
}

#[test]
fn public_mixed_entry_executes_actual_source_ordered_stroke_and_circles() {
    let mut bytes = Vec::new();
    GzDecoder::new(
        include_bytes!("../../../tests/fixtures/canvas-circles-audit.json.gz").as_slice(),
    )
    .take(32 * 1024 * 1024 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= 32 * 1024 * 1024);
    let f: Fixture = serde_json::from_slice(&bytes).unwrap();
    let c = f
        .cases
        .iter()
        .find(|c| c.name == "ordered:stroke-then-circles")
        .unwrap();
    let bg = rect(c.width as f32, c.height as f32);
    let left = rect(36.25, 64.0);
    let line = vec![vec![[0.0, 26.75], [64.0, 26.75]]];
    let mut draws = vec![
        CurveDraw::Existing(Draw::Fill {
            polygons: &bg,
            paint: Paint::Red(c.red),
        }),
        CurveDraw::Existing(Draw::Fill {
            polygons: &left,
            paint: Paint::Red(40),
        }),
        CurveDraw::Existing(Draw::Stroke {
            lines: &line,
            width: 5.0,
            cap: Cap::Butt,
            paint: Paint::Black,
        }),
    ];
    draws.extend(c.args.iter().map(|p| CurveDraw::FullCircle {
        center: [p[0], p[1]],
        radius: p[2],
        paint: Paint::Black,
    }));
    let image = render_opaque_curves(
        c.width,
        c.height,
        &draws,
        Limits::default(),
        CurveLimits::default(),
    )
    .unwrap();
    assert_eq!(image.red, c.pixels);
}

#[test]
fn public_circle_domain_and_shared_budget_fail_explicitly() {
    let render = |center, radius, limits, curves| {
        render_opaque_curves(
            32,
            32,
            &[CurveDraw::FullCircle {
                center,
                radius,
                paint: Paint::White,
            }],
            limits,
            curves,
        )
    };
    for radius in [
        0.0,
        0.5,
        -f64::from_bits(1),
        f64::from_bits((1.0 - 2.0_f64.powi(-25)).to_bits() - 1),
    ] {
        assert_eq!(
            render(
                [16.0, 16.0],
                radius,
                Limits::default(),
                CurveLimits::default()
            )
            .unwrap_err(),
            Error::Unsupported
        );
    }
    assert_eq!(
        render(
            [16.0, 16.0],
            -1.0,
            Limits::default(),
            CurveLimits::default()
        )
        .unwrap_err(),
        Error::Invalid
    );
    assert_eq!(
        render(
            [f64::NAN, 16.0],
            4.0,
            Limits::default(),
            CurveLimits::default()
        )
        .unwrap_err(),
        Error::Invalid
    );
    assert!(
        render(
            [16.0, 16.0],
            1.0 - 2.0_f64.powi(-25),
            Limits::default(),
            CurveLimits::default()
        )
        .is_ok()
    );
    let good = render([16.0, 16.0], 4.0, Limits::default(), CurveLimits::default()).unwrap();
    assert_eq!(
        render(
            [16.0, 16.0],
            4.0,
            Limits {
                work: good.work - 1,
                ..Limits::default()
            },
            CurveLimits::default()
        )
        .unwrap_err(),
        Error::Limit
    );
    assert_eq!(
        render(
            [16.0, 16.0],
            4.0,
            Limits::default(),
            CurveLimits {
                curve_bytes: 0,
                ..CurveLimits::default()
            }
        )
        .unwrap_err(),
        Error::Limit
    );
    assert_eq!(
        render(
            [16.0, 16.0],
            4.0,
            Limits {
                scratch_bytes: 0,
                ..Limits::default()
            },
            CurveLimits::default()
        )
        .unwrap_err(),
        Error::Limit
    );
    let empty =
        render_opaque_curves(32, 32, &[], Limits::default(), CurveLimits::default()).unwrap();
    let legacy = render_opaque(32, 32, &[], Limits::default()).unwrap();
    assert_eq!(empty.red, legacy.red);
    assert_eq!(empty.work, legacy.work);
}
