use glam::{Mat4, Vec3};
use serde::Deserialize;
use sop_world::models::Model;

#[derive(Deserialize)]
struct Sample {
    angles: [f32; 4],
    vertices: Vec<[f32; 6]>,
}
#[derive(Deserialize)]
struct Golden {
    hinges: Vec<[f32; 3]>,
    materials: Vec<String>,
    samples: Vec<Sample>,
}
fn car() -> Model {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/cars.glb");
    Model::decode(&std::fs::read(path).unwrap(), false).unwrap()
}
#[test]
fn all_door_vertices_and_mirrors_match_actual_source_hinges_and_shader() {
    let source: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/doors.json.gz")).unwrap(),
    )
    .unwrap();
    let model = car();
    assert_eq!(model.vertices.len(), source.hinges.len());
    let mut evaluator = model.evaluator();
    let bytes = evaluator.retained_bytes();
    let mut mirrors = 0;
    let mut static_body = 0;
    for (i, vertex) in model.vertices.iter().enumerate() {
        assert_eq!(vertex.joints[0], source.hinges[i][2] as u32);
        if source.materials[i] == "DoorMirror" {
            assert!((1..=2).contains(&vertex.joints[0]));
            mirrors += 1;
        }
        if vertex.joints[0] == 0 {
            static_body += 1;
        }
    }
    assert_eq!(mirrors, 32);
    assert!(static_body > 0);
    for sample in source
        .samples
        .iter()
        .chain(source.samples.iter().rev())
        .chain(source.samples.iter())
    {
        let palette = model.evaluate_doors(&mut evaluator, sample.angles).unwrap();
        for (i, (vertex, expected)) in model.vertices.iter().zip(&sample.vertices).enumerate() {
            let matrix = Mat4::from_cols_array_2d(&palette[vertex.joints[0] as usize]);
            let p = matrix.transform_point3(Vec3::from(vertex.position));
            let n = matrix.transform_vector3(Vec3::from(vertex.normal));
            for (got, want) in p.to_array().into_iter().chain(n.to_array()).zip(expected) {
                assert!(
                    (got - want).abs() < 2e-6,
                    "vertex {i} angles {:?}: {got} != {want}",
                    sample.angles
                );
            }
        }
    }
    assert_eq!(bytes, evaluator.retained_bytes());
}
#[test]
fn door_sampling_rejects_invalid_inputs_and_restores_neutral_without_stale_slots() {
    let model = car();
    let other = car();
    let mut evaluator = model.evaluator();
    assert!(other.evaluate_doors(&mut evaluator, [0.; 4]).is_err());
    assert!(model.evaluate_doors(&mut evaluator, [f32::NAN; 4]).is_err());
    assert!(
        model
            .evaluate_doors(&mut evaluator, [f32::INFINITY; 4])
            .is_err()
    );
    model.evaluate_doors(&mut evaluator, [1.1; 4]).unwrap();
    let partial = model
        .evaluate_doors(&mut evaluator, [0., 0.5, 0., 0.])
        .unwrap();
    for i in [0, 1, 3, 4, 63] {
        assert_eq!(partial[i], Mat4::IDENTITY.to_cols_array_2d());
    }
    let closed = *model.evaluate_doors(&mut evaluator, [0.; 4]).unwrap();
    assert_eq!(closed, [Mat4::IDENTITY.to_cols_array_2d(); 64]);
    model.evaluate_doors(&mut evaluator, [1.1; 4]).unwrap();
    assert_eq!(*model.evaluate(&mut evaluator, 0., 0., 0.).unwrap(), closed);
}
