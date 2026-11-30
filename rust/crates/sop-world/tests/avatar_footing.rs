use glam::DMat4;
use serde_json::Value;
use sop_world::models::avatar::{
    AvatarChoice, AvatarClipSample, AvatarClips, AvatarContactInput, AvatarCorrections,
    AvatarSource,
};
fn data(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/rocketbox")
            .join(name),
    )
    .unwrap()
}
fn values<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
fn ground(kind: &str, x: f64, z: f64) -> f64 {
    match kind {
        "flat" => 0.,
        "slope" => 0.12 * x + 0.08 * z,
        "step" => {
            if z > 0. {
                0.16
            } else {
                0.
            }
        }
        "drop" => {
            if z > 0. {
                0.45
            } else {
                0.
            }
        }
        _ => f64::NAN,
    }
}
#[test]
fn source_gaze_and_two_bone_footing_match_ground_queries_and_all_palettes() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let mut e = clips.evaluator(&source).unwrap();
    let mut corrections = AvatarCorrections::new(&source).unwrap();
    let retained = (e.retained_bytes(), corrections.retained_bytes());
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-footing.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let mut total = 0;
    for (frame, want) in f["frames"].as_array().unwrap().iter().enumerate() {
        let input = &want["input"];
        let mut calls = Vec::new();
        if input["release"] == true {
            corrections.release(&source, &mut e).unwrap();
        } else {
            corrections.restore(&source, &mut e).unwrap();
            let sample = AvatarClipSample {
                clip: clips.index(input["clip"].as_str().unwrap()).unwrap(),
                time: input["time"].as_f64().unwrap(),
                weight: 1.,
            };
            e.sample(&source, &clips, &[sample]).unwrap();
            let root = DMat4::from_cols_array(&values::<16>(&input["root"]));
            let kind = input["ground"].as_str().unwrap();
            let mut height = |x, z| {
                calls.push([x, z]);
                ground(kind, x, z)
            };
            corrections
                .apply(
                    &source,
                    &mut e,
                    AvatarContactInput {
                        root,
                        camera_forward: values(&input["camera_forward"]),
                        dt: input["dt"].as_f64().unwrap(),
                        gaze: input["gaze"].as_f64().unwrap(),
                        floor: input["position"][1].as_f64().unwrap(),
                        grounded: input["grounded"].as_f64().unwrap(),
                        phase: input["phase"].as_f64().unwrap(),
                        plant: input["plant"].as_f64().unwrap(),
                    },
                    Some(&mut height),
                )
                .unwrap();
        }
        assert_eq!(
            calls.len(),
            want["calls"].as_array().unwrap().len(),
            "frame{frame} ground calls"
        );
        for (i, (got, w)) in calls
            .iter()
            .zip(want["calls"].as_array().unwrap())
            .enumerate()
        {
            for j in 0..2 {
                assert!(
                    (got[j] - w[j].as_f64().unwrap()).abs() < 2e-5,
                    "frame{frame} call{i} axis{j}"
                );
            }
        }
        total += calls.len();
        for (i, (got, w)) in e
            .palette()
            .iter()
            .flatten()
            .flatten()
            .zip(want["palette"].as_array().unwrap())
            .enumerate()
        {
            let want = w.as_f64().unwrap() as f32;
            assert!(
                (*got - want).abs() < 2e-5,
                "frame{frame} palette{i}: {got} != {want}"
            );
        }
    }
    assert_eq!(total, 162);
    assert_eq!(retained, (e.retained_bytes(), corrections.retained_bytes()));
}
#[test]
fn invalid_correction_inputs_and_foreign_owners_fail_without_changing_palette() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let other =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let mut e = clips.evaluator(&source).unwrap();
    let mut corrections = AvatarCorrections::new(&source).unwrap();
    let input = AvatarContactInput {
        root: DMat4::IDENTITY,
        camera_forward: [0., 0., 1.],
        dt: 0.016,
        gaze: 1.,
        floor: 0.,
        grounded: 1.,
        phase: 0.04,
        plant: 0.9,
    };
    let palette = *e.palette();
    assert!(corrections.restore(&other, &mut e).is_err());
    assert!(corrections.release(&other, &mut e).is_err());
    assert!(corrections.apply(&other, &mut e, input, None).is_err());
    for bad in [
        AvatarContactInput {
            root: DMat4::ZERO,
            ..input
        },
        AvatarContactInput {
            dt: f64::NAN,
            ..input
        },
        AvatarContactInput {
            camera_forward: [0.; 3],
            ..input
        },
        AvatarContactInput {
            plant: 1.5,
            ..input
        },
        AvatarContactInput {
            phase: 1e20,
            ..input
        },
    ] {
        assert!(corrections.apply(&source, &mut e, bad, None).is_err());
        assert_eq!(*e.palette(), palette);
    }
}
