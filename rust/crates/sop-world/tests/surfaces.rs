use serde::Deserialize;
use sop_world::{roof_surface::RoofSurface, water_surface::WaterSurface};
#[derive(Deserialize)]
struct Roof {
    name: String,
    positions: Vec<[f32; 3]>,
    samples: Vec<(f64, f64, Option<f64>)>,
}
#[derive(Deserialize)]
struct Water {
    name: String,
    polygons: Vec<sop_world::bounded::Polygon>,
    weirs: Vec<Vec<[f64; 2]>>,
    samples: Vec<(f64, f64, bool)>,
}
#[derive(Deserialize)]
struct Golden {
    roof: Vec<Roof>,
    water: Vec<Water>,
}
#[test]
fn actual_source_roof_and_open_water_queries() {
    let g: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/surfaces.json.gz")).unwrap(),
    )
    .unwrap();
    for c in g.roof {
        let s = RoofSurface::new(&c.positions).unwrap();
        assert!(s.retained_bytes() > 0);
        for (x, y, h) in c.samples {
            let got = s.at(x, y);
            match h {
                Some(h) => assert!((got - h).abs() < 1e-10, "{} {x},{y}: {got} vs {h}", c.name),
                None => assert_eq!(got, f64::NEG_INFINITY, "{} {x},{y}", c.name),
            }
        }
    }
    for c in g.water {
        let s = WaterSurface::new(&c.polygons, &c.weirs).unwrap();
        for (x, y, expected) in c.samples {
            assert_eq!(s.at(x, y), expected, "{} {x},{y}", c.name);
        }
    }
}
#[test]
fn malformed_or_excessive_roof_geometry_fails_before_bin_growth() {
    assert!(RoofSurface::new(&[[f32::NAN, 0., 0.]; 3]).is_err());
    assert!(RoofSurface::new(&[[0.; 3]; 2]).is_err());
    assert!(RoofSurface::new(&[[0., 0., 0.], [1e8, 0., 0.], [0., 0., -1e8]]).is_err());
    assert_eq!(RoofSurface::default().at(0., 0.), f64::NEG_INFINITY);
    assert!(WaterSurface::new(&[], &[vec![[f64::NAN, 0.]]]).is_err());
}
#[test]
fn survey_support_excludes_high_chimneys_and_roof_windows() {
    let mut bytes = Vec::from(4u32.to_le_bytes());
    bytes.extend(1u32.to_le_bytes());
    for h in [500i16, 2000, 3000, 800] {
        for p in [[0, h, 0], [1000, h, 0], [0, h, 1000]] {
            for v in p {
                bytes.extend(v.to_le_bytes());
            }
        }
    }
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    bytes.extend([128; 12]);
    bytes.extend([0, 10, 11, 0x40]);
    let mesh = sop_world::Mesh::ipr(
        &bytes,
        [0., 0.],
        &sop_world::IprCounts {
            triangles: 4,
            buildings: 1,
        },
    )
    .unwrap();
    let roof = RoofSurface::ipr(&mesh, &bytes).unwrap();
    assert_eq!(roof.at(2., 2.), 8.);
}
