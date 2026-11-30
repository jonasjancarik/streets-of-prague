//! Actual Three ray/layer oracle against the shipped native hatch assembly.
//! No renderer or device. Matrices are explicit fixture frusta, not camera policy.
#![cfg(not(target_arch = "wasm32"))]
use glam::{DMat4, DVec3, DVec4};
use serde_json::Value;
use sop_world::models::{HatchSurface, Model};
fn matrix(v: &Value) -> DMat4 {
    DMat4::from_cols_array(&std::array::from_fn::<_, 16, _>(|i| {
        v[i / 4][i % 4].as_f64().unwrap()
    }))
}
fn intersection(a: DVec3, b: DVec3, c: DVec3, d: DVec3) -> Option<f64> {
    let ab = b - a;
    let ac = c - a;
    let p = d.cross(ac);
    let det = ab.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let t = -a;
    let u = t.dot(p) / det;
    if !(0. ..=1.).contains(&u) {
        return None;
    }
    let q = t.cross(ab);
    let v = d.dot(q) / det;
    if v < 0. || u + v > 1. {
        return None;
    }
    let distance = ac.dot(q) / det;
    (distance > 0.).then_some(distance)
}
#[test]
fn prepared_hatch_has_the_actual_source_glass_and_opaque_layers_at_selected_pixels() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/hatch-glazing-rays.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let hatch = Model::prepare_formed_hatch(
        include_bytes!("../../../../public/cars.glb"),
        include_bytes!("../../../../public/hatch-street.glb"),
    )
    .unwrap();
    let rows = fixture["template"]["rows"].as_array().unwrap();
    let extent = &fixture["template"]["extent"];
    let opaque = hatch
        .draws
        .iter()
        .find(|d| d.surface == HatchSurface::Opaque)
        .unwrap()
        .indices
        .clone();
    let glazing = hatch
        .draws
        .iter()
        .find(|d| d.surface == HatchSurface::Glazing)
        .unwrap()
        .indices
        .clone();
    let mut probes = 0;
    let mut cabin = 0;
    let mut background = 0;
    let mut multiple = 0;
    for expected in fixture["observations"].as_array().unwrap() {
        let row = rows.iter().find(|r| r["name"] == expected["name"]).unwrap();
        let model = matrix(&row["model"]);
        let inverse = matrix(&row["inverse_projection"]);
        let projection = matrix(&row["matrix"]);
        let positions = hatch
            .model
            .vertices
            .iter()
            .map(|v| model.transform_point3(DVec3::from_array(v.position.map(f64::from))))
            .collect::<Vec<_>>();
        for probe in expected["probes"].as_array().unwrap() {
            let sample = DVec4::new(
                (probe["pixel"][0].as_f64().unwrap() + 0.5) / extent[0].as_f64().unwrap() * 2. - 1.,
                1. - (probe["pixel"][1].as_f64().unwrap() + 0.5) / extent[1].as_f64().unwrap() * 2.,
                0.5,
                1.,
            );
            let direction = (inverse * sample).truncate().normalize();
            let mut hits = [Vec::new(), Vec::new()];
            for (kind, range) in [opaque.clone(), glazing.clone()].into_iter().enumerate() {
                for offset in (range.start as usize..range.end as usize).step_by(3) {
                    let ids = &hatch.model.indices[offset..offset + 3];
                    if let Some(distance) = intersection(
                        positions[ids[0] as usize],
                        positions[ids[1] as usize],
                        positions[ids[2] as usize],
                        direction,
                    ) {
                        let clip = projection * (direction * distance).extend(1.);
                        let depth = clip.z / clip.w;
                        if (0. ..=1.).contains(&depth) {
                            hits[kind].push((offset / 3, distance));
                        }
                    }
                }
            }
            hits[0].sort_by(|a, b| a.1.total_cmp(&b.1));
            let underlay = hits[0].first().copied();
            assert_eq!(
                underlay.map(|h| h.0 as u64),
                probe["opaque_face"].as_u64(),
                "opaque ray {} / {}",
                row["name"],
                probe["pixel"]
            );
            let depth = underlay.map_or(f64::INFINITY, |h| h.1);
            let passing = hits[1]
                .iter()
                .filter(|h| h.1 < depth)
                .map(|h| h.0 as u64)
                .collect::<Vec<_>>();
            let reference = probe["glass_faces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(
                passing, reference,
                "actual source glass primitive order {} / {}",
                row["name"], probe["pixel"]
            );
            assert!(!passing.is_empty());
            if let Some((face, _)) = underlay {
                let ids = &hatch.model.indices[face * 3..face * 3 + 3];
                cabin += usize::from(
                    ids.iter()
                        .all(|i| hatch.markers[*i as usize].hinge[2] > 11.5),
                );
            } else {
                background += 1;
            }
            multiple += usize::from(passing.len() > 1);
            probes += 1;
        }
    }
    assert_eq!(probes, 48);
    assert_eq!(cabin, 1);
    assert_eq!(background, 45);
    assert_eq!(multiple, 45);
}
