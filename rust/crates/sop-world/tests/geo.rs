use serde::Deserialize;
use sop_world::geo::{LocalProjection, compass_from_heading, heading_from_compass};
#[derive(Deserialize)]
struct Pair {
    input: [f64; 2],
    output: [f64; 2],
}
#[derive(Deserialize)]
struct Case {
    name: String,
    bbox: [f64; 4],
    forward: Vec<Pair>,
    inverse: Vec<Pair>,
}
#[derive(Deserialize)]
struct Heading {
    h: f64,
    compass: f64,
}
#[derive(Deserialize)]
struct Golden {
    cases: Vec<Case>,
    headings: Vec<Heading>,
}
#[test]
fn local_projection_matches_source_geographic_saves_and_inverse() {
    let g: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/geo.json.gz")).unwrap(),
    )
    .unwrap();
    for c in g.cases {
        let p = LocalProjection::new(c.bbox).unwrap();
        for q in c.forward {
            let got = p.to_local(q.input[0], q.input[1]).unwrap();
            for i in 0..2 {
                assert!(
                    (got[i] - q.output[i]).abs() < 1e-6,
                    "{} forward {:?}: {got:?} != {:?}",
                    c.name,
                    q.input,
                    q.output
                );
            }
            let reverse = p.to_lon_lat(got[0], got[1]).unwrap();
            for (a, b) in reverse.iter().zip(q.input) {
                assert!((a - b).abs() < 1e-10, "{} round trip", c.name);
            }
        }
        for q in c.inverse {
            let got = p.to_lon_lat(q.input[0], q.input[1]).unwrap();
            for i in 0..2 {
                assert!(
                    (got[i] - q.output[i]).abs() < 1e-11,
                    "{} inverse {:?}: {got:?} != {:?}",
                    c.name,
                    q.input,
                    q.output
                );
            }
        }
        let [w, s, e, n] = c.bbox;
        assert!(p.contains((w + e) / 2., (s + n) / 2.));
        assert!(!p.contains(w, s));
        assert!(!p.contains(e, n));
    }
    for h in g.headings {
        assert!((compass_from_heading(h.h).unwrap() - h.compass).abs() < 1e-7);
        let local = heading_from_compass(h.compass).unwrap();
        assert!((local - h.h).sin().abs() < 1e-9);
    }
}
#[test]
fn invalid_coordinates_or_missing_reference_do_not_become_fake_locations() {
    assert!(LocalProjection::new([10., 50., 9., 51.]).is_err());
    assert!(LocalProjection::new([10., 50., 11., f64::NAN]).is_err());
    let p = LocalProjection::new([14., 50., 15., 51.]).unwrap();
    assert!(p.to_local(f64::NAN, 50.).is_err());
    assert!(p.to_local(14., 91.).is_err());
    assert!(p.to_lon_lat(f64::INFINITY, 0.).is_err());
    assert!(p.to_lon_lat(1e9, 0.).is_err());
    assert!(compass_from_heading(f64::NAN).is_err());
    let mut raw: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/ujezd/index.json")).unwrap();
    raw.as_object_mut().unwrap().remove("bbox_wgs84");
    let m = sop_world::MapIndex::decode(&serde_json::to_vec(&raw).unwrap()).unwrap();
    assert!(m.projection().is_err());
    raw["bbox_wgs84"] = serde_json::json!([14., 91., 15., 92.]);
    assert!(sop_world::MapIndex::decode(&serde_json::to_vec(&raw).unwrap()).is_err());
}
