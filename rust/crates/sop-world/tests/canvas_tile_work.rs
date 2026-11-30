//! Replays explicit source recipe inputs directly against the shared raster.
//! Production recipe, step/flood and native world ownership remain integration.
use serde::Deserialize;
use sop_world::canvas_lines::{Cap, Draw, Limits, Paint, Polygon, Ring, render_opaque};
use std::io::Read;
type WorldPolygon = Vec<Vec<[f64; 2]>>;
#[derive(Deserialize)]
struct Golden {
    browser: String,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Input,
    width: usize,
    height: usize,
    red: Vec<u8>,
}
#[derive(Deserialize)]
struct Input {
    size: [f64; 2],
    origin: [f64; 2],
    areas: Areas,
    roads: Roads,
    walls: Vec<Wall>,
    buildings: Vec<Building>,
    sheds: Vec<Vec<f64>>,
    passages: Vec<Passage>,
    levels: bool,
}
#[derive(Deserialize)]
struct Areas {
    water: Vec<WorldPolygon>,
    bridge: Vec<WorldPolygon>,
}
#[derive(Deserialize)]
struct Roads {
    bridge: Vec<WorldPolygon>,
}
#[derive(Deserialize)]
struct Wall {
    pts: Vec<[f64; 2]>,
}
#[derive(Deserialize)]
struct Building {
    rings: WorldPolygon,
}
#[derive(Deserialize)]
struct Passage {
    pts: Vec<[f64; 2]>,
    w: f64,
}
impl Input {
    fn point(&self, p: [f64; 2]) -> [f32; 2] {
        [
            ((p[0] + self.origin[0]) * 2.) as f32,
            ((self.size[1] - (p[1] + self.origin[1])) * 2.) as f32,
        ]
    }
    fn ring(&self, p: &[[f64; 2]]) -> Ring {
        p.iter().map(|p| self.point(*p)).collect()
    }
    fn polygon(&self, p: &WorldPolygon) -> Polygon {
        p.iter().map(|r| self.ring(r)).collect()
    }
}
#[test]
fn complete_source_tile_raw_bytes_fit_unchanged_default_work_budget() {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/tile-grid.json.gz")[..])
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    let golden: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(golden.browser, "158.0.8127.89");
    assert_eq!(golden.cases.len(), 92);
    let mut pixels = 0;
    let mut max_work = (String::new(), 0);
    let mut reproduced = false;
    for case in golden.cases {
        let input = &case.input;
        let water: Vec<_> = input.areas.water.iter().map(|p| input.polygon(p)).collect();
        let walls: Vec<_> = input.walls.iter().map(|p| input.ring(&p.pts)).collect();
        let bridges: Vec<_> = input
            .areas
            .bridge
            .iter()
            .chain(&input.roads.bridge)
            .map(|p| input.polygon(p))
            .collect();
        let buildings: Vec<_> = input
            .buildings
            .iter()
            .map(|p| input.polygon(&p.rings))
            .collect();
        let sheds: Vec<_> = input
            .sheds
            .iter()
            .map(|s| {
                let [x, y, h, l, w] = [s[0], s[1], s[2], s[3] / 2., s[4] / 2.];
                let c = h.cos();
                let a = h.sin();
                vec![
                    [[-l, -w], [l, -w], [l, w], [-l, w]]
                        .into_iter()
                        .map(|[u, v]| input.point([x + u * c - v * a, y + u * a + v * c]))
                        .collect::<Ring>(),
                ]
            })
            .collect();
        let passages: Vec<_> = input
            .passages
            .iter()
            .map(|p| vec![input.ring(&p.pts)])
            .collect();
        let mut draws = vec![
            Draw::Fill {
                polygons: &water,
                paint: Paint::White,
            },
            Draw::Stroke {
                lines: &walls,
                width: 1.8,
                cap: Cap::Butt,
                paint: Paint::White,
            },
        ];
        if !input.levels {
            draws.push(Draw::Fill {
                polygons: &bridges,
                paint: Paint::Black,
            });
        }
        draws.push(Draw::Fill {
            polygons: &buildings,
            paint: Paint::White,
        });
        draws.push(Draw::Fill {
            polygons: &sheds,
            paint: Paint::White,
        });
        for (p, lines) in input.passages.iter().zip(&passages) {
            draws.push(Draw::Stroke {
                lines,
                width: (p.w * 2.) as f32,
                cap: Cap::Square,
                paint: Paint::Black,
            });
        }
        let image = render_opaque(case.width, case.height, &draws, Limits::default())
            .unwrap_or_else(|e| panic!("{}: {e:?}", case.name));
        assert_eq!(image.red, case.red, "{}", case.name);
        pixels += case.red.len();
        if image.work > max_work.1 {
            max_work = (case.name.clone(), image.work);
        }
        if case.name == "praha:73_46:levels=true" {
            let old_min = 2 * case.width * case.height * input.buildings.len();
            assert_eq!(old_min, 120_240_000);
            assert!(old_min as u64 > Limits::default().work);
            eprintln!(
                "{}: old full-scan minimum {old_min}, current work {}",
                case.name, image.work
            );
            reproduced = true;
        }
    }
    assert!(reproduced);
    assert_eq!(pixels, 6_806_460);
    assert!(max_work.1 <= Limits::default().work);
    eprintln!("Full tile Canvas: {pixels} bytes, maximum work {max_work:?}");
}
