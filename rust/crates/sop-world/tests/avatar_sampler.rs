//! Actual Three mixer/palette oracle, CPU only. Source visual controller,
//! gaze/footing and GPU device execution remain later integration checks.
use glam::{DVec3, DVec4};
use serde_json::Value;
use sop_world::models::avatar::{AvatarChoice, AvatarClipSample, AvatarClips, AvatarSource};
fn data(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/rocketbox")
            .join(name),
    )
    .unwrap()
}
fn source() -> AvatarSource {
    AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap()
}
#[test]
fn actual_three_mixer_palettes_and_attached_skin_vertices_match_in_repeated_reverse_frames() {
    let source = source();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let mut evaluator = clips.evaluator(&source).unwrap();
    let retained = evaluator.retained_bytes();
    let meta: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/avatar-poses.json")).unwrap();
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/avatar-poses.bin.gz"
    ))
    .unwrap();
    let mut at = 4;
    let take_u32 = |at: &mut usize| {
        let n = u32::from_le_bytes(bytes[*at..*at + 4].try_into().unwrap());
        *at += 4;
        n
    };
    let take_f32 = |at: &mut usize| {
        let n = f32::from_le_bytes(bytes[*at..*at + 4].try_into().unwrap());
        *at += 4;
        n
    };
    assert_eq!(&bytes[..4], b"AVP1");
    let frames = take_u32(&mut at);
    assert_eq!(take_u32(&mut at) as usize, source.vertices.len());
    assert_eq!(take_u32(&mut at), 80);
    assert_eq!(frames as usize, meta["sequence"].as_array().unwrap().len());
    for (frame, id) in meta["sequence"].as_array().unwrap().iter().enumerate() {
        let id = id.as_u64().unwrap() as usize;
        assert_eq!(take_u32(&mut at) as usize, id);
        let samples: Vec<_> = meta["cases"][id]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| AvatarClipSample {
                clip: clips.index(s["clip"].as_str().unwrap()).unwrap(),
                time: s["time"].as_f64().unwrap(),
                weight: s["weight"].as_f64().unwrap(),
            })
            .collect();
        evaluator.sample(&source, &clips, &samples).unwrap();
        let palette = evaluator.palette();
        for (i, got) in palette.iter().flatten().flatten().enumerate() {
            let want = take_f32(&mut at);
            assert!(
                (*got - want).abs() < 2e-5,
                "frame{frame} case{id} palette{i}: {got} != {want}"
            );
        }
        let matrices: Vec<_> = palette
            .iter()
            .map(|m| glam::Mat4::from_cols_array_2d(m).as_dmat4())
            .collect();
        let mesh = evaluator.globals()[source.rig.mesh];
        let inverse = mesh.inverse();
        let normal_matrix = inverse.transpose();
        for (i, v) in source.vertices.iter().enumerate() {
            let position = DVec4::new(
                v.position[0] as f64,
                v.position[1] as f64,
                v.position[2] as f64,
                1.,
            );
            let normal = DVec3::from_array(v.normal.map(f64::from));
            let mut p = DVec4::ZERO;
            let mut n = DVec3::ZERO;
            for k in 0..4 {
                let m = matrices[v.joints[k] as usize];
                let w = f64::from(v.weights[k]);
                p += m * position * w;
                n += m.transform_vector3(normal) * w;
            }
            p = inverse * p;
            p.w = 1.;
            p = mesh * p;
            n = normal_matrix
                .transform_vector3(inverse.transform_vector3(n))
                .normalize();
            for (j, got) in [p.x, p.y, p.z, n.x, n.y, n.z].into_iter().enumerate() {
                let want = f64::from(take_f32(&mut at));
                assert!(
                    (got - want).abs() < 2e-5,
                    "frame{frame} case{id} vertex{i} component{j}: {got} != {want}"
                );
            }
        }
    }
    assert_eq!(at, bytes.len());
    assert_eq!(evaluator.retained_bytes(), retained);
}
#[test]
fn foreign_source_clip_sets_and_invalid_samples_preserve_the_last_valid_palette() {
    let source = source();
    let motion = data("clips.bin");
    let actions = data("actions.bin");
    let clips = AvatarClips::prepare(&source, &motion, &actions).unwrap();
    let other_clips = AvatarClips::prepare(&source, &motion, &actions).unwrap();
    let other =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    assert!(clips.evaluator(&other).is_err());
    let mut e = clips.evaluator(&source).unwrap();
    let sample = AvatarClipSample {
        clip: clips.index("jump").unwrap(),
        time: 0.31,
        weight: 1.,
    };
    e.sample(&source, &clips, &[sample]).unwrap();
    let palette = *e.palette();
    assert!(e.sample(&other, &clips, &[sample]).is_err());
    assert!(e.sample(&source, &other_clips, &[sample]).is_err());
    for invalid in [
        AvatarClipSample {
            time: f64::NAN,
            ..sample
        },
        AvatarClipSample {
            weight: -1.,
            ..sample
        },
        AvatarClipSample {
            clip: 999,
            ..sample
        },
    ] {
        assert!(e.sample(&source, &clips, &[invalid]).is_err());
        assert_eq!(*e.palette(), palette);
    }
    assert!(e.sample(&source, &clips, &[sample, sample]).is_err());
    assert_eq!(*e.palette(), palette);
}
