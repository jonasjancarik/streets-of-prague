use serde::Deserialize;
use sop_world::models::{BonePalette, Model};

#[derive(Deserialize)]
struct Sample {
    idle_time: f64,
    walk_phase: f64,
    blend: f32,
    palette: Vec<[f32; 16]>,
}
#[derive(Deserialize)]
struct SourceModel {
    asset: String,
    avatar: bool,
    samples: Vec<Sample>,
}
#[derive(Deserialize)]
struct Golden {
    models: Vec<SourceModel>,
}
fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn check(actual: &BonePalette, sample: &Sample, model: &str) {
    assert_eq!(
        sample.palette.len(),
        64,
        "{model}: incomplete source palette"
    );
    for (joint, (got, want)) in actual.iter().zip(&sample.palette).enumerate() {
        for (component, (&a, &b)) in got.iter().flatten().zip(want).enumerate() {
            assert!(
                (a - b).abs() < 2e-5,
                "{model}: idle {} phase {} blend {}, joint {joint} component {component}: {a} != {b}",
                sample.idle_time,
                sample.walk_phase,
                sample.blend
            );
        }
    }
}
#[test]
fn retained_and_one_off_palettes_match_actual_three_gltf_animation() {
    let golden: Golden = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/poses.json.gz")).unwrap(),
    )
    .unwrap();
    for source in golden.models {
        let model = Model::decode(
            &std::fs::read(root().join(&source.asset)).unwrap(),
            source.avatar,
        )
        .unwrap();
        let mut evaluator = model.evaluator();
        let bytes = evaluator.retained_bytes();
        // Reverse and re-evaluate after different poses: no old keys or hierarchy
        // results may survive a time jump or blend change in retained storage.
        for sample in source
            .samples
            .iter()
            .chain(source.samples.iter().rev())
            .chain(source.samples.iter())
        {
            let actual = model
                .evaluate(
                    &mut evaluator,
                    sample.idle_time,
                    sample.walk_phase,
                    sample.blend,
                )
                .unwrap();
            check(actual, sample, &source.asset);
            assert_eq!(
                *actual,
                model.bones(sample.idle_time, sample.walk_phase, sample.blend)
            );
        }
        assert_eq!(bytes, evaluator.retained_bytes());
    }
}
#[test]
fn evaluator_rejects_a_different_model_and_bad_inputs_without_poisoning_later_samples() {
    let bytes = std::fs::read(root().join("public/figures.glb")).unwrap();
    let a = Model::decode(&bytes, true).unwrap();
    let b = Model::decode(&bytes, true).unwrap();
    let mut evaluator = a.evaluator();
    let before = *a.evaluate(&mut evaluator, 0.7, 0.4, 0.5).unwrap();
    assert!(b.evaluate(&mut evaluator, 0.7, 0.4, 0.5).is_err());
    for (time, phase, blend) in [
        (f64::NAN, 0., 0.),
        (0., f64::INFINITY, 0.),
        (0., 0., f32::NAN),
        (0., 0., -0.1),
        (0., 0., 1.1),
        (0., f64::MAX, 0.5),
    ] {
        assert!(a.evaluate(&mut evaluator, time, phase, blend).is_err());
    }
    assert_eq!(before, *a.evaluate(&mut evaluator, 0.7, 0.4, 0.5).unwrap());
}
