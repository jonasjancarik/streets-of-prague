use serde_json::Value;
use sop_core::camera::{EyeCamera, EyeInput};
fn values<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
fn close(a: &[f64], b: &[f64]) {
    for (&a, &b) in a.iter().zip(b) {
        assert!((a - b).abs() < 1e-11, "{a} != {b}");
    }
}
#[test]
fn actual_source_eye_offset_height_gait_pitch_and_short_circuit_wall_probes() {
    use std::io::Read;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/eye-camera.json.gz")[..])
        .read_to_end(&mut bytes)
        .unwrap();
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let mut camera = EyeCamera::default();
    for case in v["cases"].as_array().unwrap() {
        let i = &case["input"];
        let e = &case["expected"];
        let input = EyeInput {
            x: i["me"]["x"].as_f64().unwrap(),
            y: i["me"]["y"].as_f64().unwrap(),
            heading: i["me"]["h"].as_f64().unwrap(),
            yaw: i["eyes"]["yaw"].as_f64().unwrap().to_radians(),
            pitch: i["eyes"]["pitch"].as_f64().unwrap().to_radians(),
            dt: i["dt"].as_f64().unwrap(),
            aspect: i["aspect"].as_f64().unwrap(),
            wall_probe: i["wall_probe"].as_bool().unwrap(),
            gait_active: i["gaitActive"].as_bool().unwrap(),
            motion: true,
            rise: i["gait"]["rise"].as_f64().unwrap(),
            sway: i["gait"]["sway"].as_f64().unwrap(),
        };
        assert!(camera.follow_height(i["base"].as_f64().unwrap(), input.dt));
        let mut queries = Vec::new();
        let wall = i["wall_at"].as_u64().unwrap() as usize;
        let frame = camera
            .frame(input, |x, y| {
                queries.push([x, y, 0., 12.25]);
                Ok::<_, ()>(queries.len() == wall)
            })
            .unwrap()
            .unwrap();
        close(&frame.camera.eye, &values::<3>(&e["eye"]));
        close(&frame.camera.target, &values::<3>(&e["target"]));
        close(
            &[camera.height(), camera.ahead(), frame.camera.near],
            &[
                e["eyeH"].as_f64().unwrap(),
                e["eyeAhead"].as_f64().unwrap(),
                e["near"].as_f64().unwrap(),
            ],
        );
        assert_eq!(queries.len(), e["queries"].as_array().unwrap().len());
        for (q, w) in queries.iter().zip(e["queries"].as_array().unwrap()) {
            close(q, &values::<4>(w));
        }
        let before = camera;
        assert!(
            camera
                .frame(
                    EyeInput {
                        aspect: 0.,
                        ..input
                    },
                    |_, _| Ok::<_, ()>(false)
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(format!("{camera:?}"), format!("{before:?}"));
        assert!(
            camera
                .frame(
                    EyeInput {
                        wall_probe: true,
                        ..input
                    },
                    |_, _| Err::<bool, _>("unready")
                )
                .is_err()
        );
        assert_eq!(format!("{camera:?}"), format!("{before:?}"));
    }
}
