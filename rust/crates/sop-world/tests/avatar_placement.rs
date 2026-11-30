use glam::DMat4;
use serde_json::Value;
use sop_world::models::avatar::{
    AvatarChoice, AvatarClipSample, AvatarClips, AvatarPhone, AvatarSeat, AvatarSource,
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
fn close(actual: &[f64], expected: &Value, tolerance: f64) {
    for (i, &a) in actual.iter().enumerate() {
        let b = expected[i].as_f64().unwrap();
        assert!((a - b).abs() <= tolerance, "value {i}: {a} != {b}");
    }
}
#[test]
fn actual_source_seat_curve_and_retained_phone_match_geometry_and_posed_normals() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let mut e = clips.evaluator(&source).unwrap();
    let phone = AvatarPhone::prepare(&source).unwrap();
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-placement.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    close(&clips.seated_hips, &f["seated_hips"], 1e-12);
    for c in f["cases"].as_array().unwrap() {
        let seat = AvatarSeat {
            seat: DMat4::from_cols_array(&values(&c["seat"])),
            door: values(&c["door"]),
            elapsed: c["elapsed"].as_f64().unwrap(),
            duration: c["duration"].as_f64().unwrap(),
        };
        assert!((seat.standing_weight() - c["standing"].as_f64().unwrap()).abs() < 1e-12);
        assert!((seat.seated_phase() - c["phase"].as_f64().unwrap()).abs() < 1e-12);
        close(
            &seat
                .place(
                    DMat4::from_cols_array(&values(&c["target"])),
                    clips.seated_hips,
                )
                .unwrap()
                .to_cols_array(),
            &c["placed"],
            1e-12,
        );
    }
    let p = &f["phone"];
    close(&phone.local().to_cols_array(), &p["local"], 1e-12);
    assert_eq!(
        (
            phone.vertices.len(),
            phone.surface.len(),
            phone.indices.len()
        ),
        (24, 24, 36)
    );
    assert_eq!(phone.stream_bytes(), 2064);
    for (i, v) in phone.vertices.iter().enumerate() {
        for j in 0..3 {
            assert_eq!(
                f64::from(v.position[j]),
                p["positions"][i * 3 + j].as_f64().unwrap()
            );
            assert_eq!(
                f64::from(v.normal[j]),
                p["normals"][i * 3 + j].as_f64().unwrap()
            );
        }
    }
    for (i, &index) in phone.indices.iter().enumerate() {
        assert_eq!(u64::from(index), p["indices"][i].as_u64().unwrap());
    }
    close(&phone.color.map(f64::from), &p["color"], 1e-8);
    assert_eq!(p["type"], "MeshLambertMaterial");
    assert_eq!(p["side"], 0);
    assert_eq!(p["cast_shadow"], false);
    assert_eq!(p["receive_shadow"], false);
    for pose in p["poses"].as_array().unwrap() {
        let sample = AvatarClipSample {
            clip: clips.index(pose["clip"].as_str().unwrap()).unwrap(),
            time: pose["time"].as_f64().unwrap(),
            weight: 1.,
        };
        e.sample(&source, &clips, &[sample]).unwrap();
        let root = DMat4::from_cols_array(&values(&pose["root"]));
        let result = phone.pose(&source, &e, root, true).unwrap().unwrap();
        // Source mixer keys are Float32; tolerate the same small quaternion
        // interpolation differences as the complete source palette oracle.
        close(&result.model.to_cols_array(), &pose["model"], 2e-6);
        close(&result.normal.to_cols_array(), &pose["normal"], 2e-6);
        assert!(phone.pose(&source, &e, root, false).unwrap().is_none());
    }
}
#[test]
fn seat_and_phone_reject_foreign_owners_and_invalid_transforms() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let other =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let e = clips.evaluator(&source).unwrap();
    let phone = AvatarPhone::prepare(&source).unwrap();
    assert!(phone.pose(&other, &e, DMat4::IDENTITY, false).is_err());
    assert!(phone.pose(&source, &e, DMat4::ZERO, true).is_err());
    let seat = AvatarSeat {
        seat: DMat4::IDENTITY,
        door: [0.; 2],
        elapsed: 0.,
        duration: 0.62,
    };
    for bad in [
        AvatarSeat {
            elapsed: f64::NAN,
            ..seat
        },
        AvatarSeat {
            duration: 0.,
            ..seat
        },
        AvatarSeat {
            seat: DMat4::ZERO,
            ..seat
        },
        AvatarSeat {
            door: [f64::INFINITY, 0.],
            ..seat
        },
    ] {
        assert!(bad.place(DMat4::IDENTITY, clips.seated_hips).is_err());
    }
    assert!(seat.place(DMat4::ZERO, clips.seated_hips).is_err());
    assert!(seat.place(DMat4::IDENTITY, [f64::NAN; 3]).is_err());
}
