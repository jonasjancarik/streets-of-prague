use serde::Deserialize;
use sop_world::canvas_lines::{Draw, Error, Limits, Paint, Polygon, render_opaque};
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
    device: Vec<Fill>,
    draws: Vec<WorldFill>,
    geo: Geo,
    red: Vec<u8>,
}
#[derive(Deserialize)]
struct Geo {
    size: [f64; 2],
    origin: [f64; 2],
}
#[derive(Deserialize)]
struct Fill {
    paint: String,
    polys: Vec<Polygon>,
}
#[derive(Deserialize)]
struct WorldFill {
    paint: String,
    polys: Vec<Vec<Vec<[f64; 2]>>>,
}
fn load() -> Golden {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/canvas-opaque.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
fn draws(fills: &[Fill]) -> Vec<Draw<'_>> {
    fills
        .iter()
        .map(|f| Draw::Fill {
            polygons: &f.polys,
            paint: match f.paint.as_str() {
                "black" => Paint::Black,
                "white" => Paint::White,
                _ => panic!("unsupported source paint"),
            },
        })
        .collect()
}
#[test]
fn actual_source_ordered_opaque_fills_match_every_raw_byte() {
    let g = load();
    assert_eq!(g.browser, "158.0.8127.89");
    assert_eq!(g.cases.len(), 1542);
    let mut pixels = 0;
    let mut failures = Vec::new();
    for c in g.cases {
        assert_eq!(c.device.len(), c.draws.len());
        for (d, l) in c.device.iter().zip(&c.draws) {
            assert_eq!(d.paint, l.paint);
            assert_eq!(d.polys.len(), l.polys.len());
            for (d, l) in d.polys.iter().zip(&l.polys) {
                assert_eq!(d.len(), l.len());
                for (d, l) in d.iter().zip(l) {
                    assert_eq!(d.len(), l.len());
                    for (d, l) in d.iter().zip(l) {
                        let expected = [
                            ((l[0] + c.geo.origin[0]) * 2.) as f32,
                            ((c.geo.size[1] - (l[1] + c.geo.origin[1])) * 2.) as f32,
                        ];
                        assert_eq!(d.map(f32::to_bits), expected.map(f32::to_bits));
                    }
                }
            }
        }
        let result = render_opaque(c.width, c.height, &draws(&c.device), Limits::default());
        match result {
            Err(e) => failures.push(format!("{} {e:?}", c.name)),
            Ok(image) => {
                assert_eq!(image.red.len(), c.red.len());
                let mut count = 0;
                let mut first = Vec::new();
                for (i, (a, b)) in image.red.iter().zip(&c.red).enumerate() {
                    if a != b {
                        count += 1;
                        if first.len() < 5 {
                            first.push((i, *a, *b));
                        }
                    }
                }
                if count != 0 {
                    failures.push(format!("{} {count} differences {first:?}", c.name));
                }
            }
        }
        pixels += c.red.len();
    }
    eprintln!(
        "Opaque Canvas: {pixels} raw bytes, {} failed images",
        failures.len()
    );
    assert_eq!(pixels, 16_281_182);
    for f in &failures {
        eprintln!("{f}");
    }
    assert!(failures.is_empty());
}

#[test]
fn opaque_draws_share_global_preflight_and_discard_exhausted_output() {
    let polygon = vec![vec![vec![[1., 1.], [8., 1.], [4., 9.]]]];
    let fills = [
        Draw::Fill {
            polygons: &polygon,
            paint: Paint::White,
        },
        Draw::Fill {
            polygons: &polygon,
            paint: Paint::Black,
        },
    ];
    let good = render_opaque(16, 16, &fills, Limits::default()).unwrap();
    assert_eq!((good.width, good.height), (16, 16));
    assert!(matches!(
        render_opaque(
            16,
            16,
            &fills,
            Limits {
                edges: 11,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    assert!(matches!(
        render_opaque(
            16,
            16,
            &fills,
            Limits {
                polygons: 1,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    assert!(matches!(
        render_opaque(
            16,
            16,
            &fills,
            Limits {
                work: good.work - 1,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    let exact = render_opaque(
        16,
        16,
        &fills,
        Limits {
            work: good.work,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(exact.red, good.red);
    assert_eq!(exact.work, good.work);
    let empty = [Draw::Fill {
        polygons: &[],
        paint: Paint::Black,
    }; 3];
    assert!(matches!(
        render_opaque(
            1,
            1,
            &empty,
            Limits {
                work: 8,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    assert!(matches!(
        render_opaque(
            16,
            16,
            &empty,
            Limits {
                polygons: 2,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    assert_eq!(
        render_opaque(2, 2, &[], Limits::default()).unwrap().red,
        [0; 4]
    );
}
