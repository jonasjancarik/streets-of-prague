use serde::Deserialize;
use sop_world::models::{HatchSurface, Model};
#[derive(Deserialize)]
struct Case {
    name: String,
    positions: Vec<f32>,
    normals: Vec<f32>,
    colors: Option<Vec<f32>>,
    hinges: Option<Vec<f32>>,
    painted: Option<Vec<f32>>,
    indices: Vec<u32>,
    groups: Vec<Group>,
}
#[derive(Deserialize)]
struct Group {
    start: u32,
    count: u32,
    #[serde(rename = "materialIndex")]
    material: usize,
}
#[derive(Deserialize)]
struct Golden {
    pivots: [[f32; 3]; 4],
    mounts: [f64; 16],
    layout: Vec<f64>,
    headlamp: [f64; 3],
    cases: Vec<Case>,
}
fn assets() -> (Vec<u8>, Vec<u8>) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    (
        std::fs::read(root.join("cars.glb")).unwrap(),
        std::fs::read(root.join("hatch-street.glb")).unwrap(),
    )
}
#[test]
fn complete_formed_hatch_matches_actual_source_assembly_and_canonical_fittings() {
    let (base, formed) = assets();
    let prepared = Model::prepare_formed_hatch(&base, &formed).unwrap();
    prepared.validate().unwrap();
    assert_eq!(std::mem::size_of::<sop_world::models::HatchVertex>(), 16);
    assert_eq!(std::mem::size_of::<sop_world::models::ActorVertex>(), 68);
    assert_eq!(std::mem::size_of::<sop_world::Vertex>(), 44);
    let source: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/formed-hatch.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let want = source.cases.iter().find(|c| c.name == "complete").unwrap();
    assert_eq!(prepared.model.vertices.len(), 29999);
    assert_eq!(prepared.model.indices.len(), 126840);
    assert_eq!(prepared.model.indices, want.indices);
    let positions: Vec<_> = prepared
        .model
        .vertices
        .iter()
        .flat_map(|v| v.position)
        .collect();
    let normals: Vec<_> = prepared
        .model
        .vertices
        .iter()
        .flat_map(|v| v.normal)
        .collect();
    let colors: Vec<_> = prepared
        .model
        .vertices
        .iter()
        .flat_map(|v| v.color)
        .collect();
    let hinges: Vec<_> = prepared.markers.iter().flat_map(|v| v.hinge).collect();
    let painted: Vec<_> = prepared.markers.iter().map(|v| v.painted).collect();
    for (name, got, want) in [
        ("position", &positions, &want.positions),
        ("normal", &normals, &want.normals),
        ("color", &colors, want.colors.as_ref().unwrap()),
        ("hinge", &hinges, want.hinges.as_ref().unwrap()),
        ("painted", &painted, want.painted.as_ref().unwrap()),
    ] {
        assert_eq!(got.len(), want.len(), "{name} count");
        for (i, (a, b)) in got.iter().zip(want).enumerate() {
            assert!((a - b).abs() < 2e-5, "{name}{i}: {a} != {b}");
        }
    }
    assert_eq!(prepared.draws.len(), want.groups.len());
    for (draw, group) in prepared.draws.iter().zip(&want.groups) {
        assert_eq!(draw.indices, group.start..group.start + group.count);
        assert_eq!(
            draw.surface,
            if group.material == 0 {
                HatchSurface::Opaque
            } else {
                HatchSurface::Glazing
            }
        );
    }
    assert_eq!(prepared.fittings.pivots, source.pivots);
    assert_eq!(prepared.fittings.wheel_mounts, source.mounts);
    assert_eq!(prepared.fittings.cabin_layout, source.layout);
    assert_eq!(prepared.fittings.headlamp, source.headlamp);
    assert_eq!(prepared.preparation_decoded_bytes, 2466652);
    assert!(prepared.retained_bytes() < 4 * 1024 * 1024);
    let mut evaluator = prepared.model.evaluator();
    #[derive(Deserialize)]
    struct Poses {
        samples: Vec<SourcePose>,
    }
    #[derive(Deserialize)]
    struct SourcePose {
        angles: [f32; 4],
        vertices: Vec<[f32; 6]>,
    }
    let poses: Poses = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/formed-hatch-poses.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    for sample in poses
        .samples
        .iter()
        .chain(poses.samples.iter().rev())
        .chain(poses.samples.iter())
    {
        let palette = prepared
            .model
            .evaluate_doors(&mut evaluator, sample.angles)
            .unwrap();
        for (i, v) in prepared.model.vertices.iter().enumerate() {
            let m = palette[v.joints[0] as usize];
            let p: [f32; 3] = std::array::from_fn(|i| {
                m[0][i] * v.position[0]
                    + m[1][i] * v.position[1]
                    + m[2][i] * v.position[2]
                    + m[3][i]
            });
            let n: [f32; 3] = std::array::from_fn(|i| {
                m[0][i] * v.normal[0] + m[1][i] * v.normal[1] + m[2][i] * v.normal[2]
            });
            for (a, b) in p.into_iter().chain(n).zip(sample.vertices[i]) {
                assert!((a - b).abs() < 2e-5, "source posed vertex{i}: {a} != {b}");
            }
        }
    }
    let other = Model::prepare_formed_hatch(&base, &formed).unwrap();
    assert!(other.model.evaluate_doors(&mut evaluator, [0.; 4]).is_err());
}
#[test]
fn prepared_hatch_rejects_mismatched_sidecars_and_invalid_source_assets() {
    let (base, formed) = assets();
    let mut p = Model::prepare_formed_hatch(&base, &formed).unwrap();
    let last = p.markers.pop().unwrap();
    assert!(p.validate().is_err());
    p.markers.push(last);
    let index = p.model.indices[0];
    p.model.indices[0] = u32::MAX;
    assert!(p.validate().is_err());
    p.model.indices[0] = index;
    let painted = p.markers[0].painted;
    p.markers[0].painted = f32::NAN;
    assert!(p.validate().is_err());
    p.markers[0].painted = painted;
    let pivot = p.fittings.pivots[0][0];
    p.fittings.pivots[0][0] += 1.;
    assert!(p.validate().is_err());
    p.fittings.pivots[0][0] = pivot;
    p.draws[0].indices.end -= 1;
    assert!(p.validate().is_err());
    p.draws[0].indices.end += 1;
    p.validate().unwrap();
    assert!(Model::prepare_formed_hatch(&formed, &base).is_err());
    assert!(Model::prepare_formed_hatch(&base, &formed[..100]).is_err());
}
