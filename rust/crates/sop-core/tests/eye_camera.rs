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
fn corner_input()->EyeInput{
    EyeInput{x:0.,y:0.,heading:0.,yaw:0.2,pitch:0.1,dt:0.1,aspect:1.5,wall_probe:true,gait_active:true,motion:true,rise:0.,sway:0.4}
}
#[test]
fn actual_lens_offsets_retract_at_side_and_forward_walls_without_moving_actor(){
    let input=corner_input();let mut eye=EyeCamera::default();assert!(eye.follow_height(1.75,1.));
    let raw=eye.frame(input,|_,y|Ok::<_,()>(y>0.3)).unwrap().unwrap();
    assert!(-raw.camera.eye[2]>0.3,"Source side sway can enter a wall after its forward probes");
    let mut queries=0;
    let frame=eye.frame_with_clearance(input,|_,y|{queries+=1;Ok::<_,()>(y>0.3)}).unwrap().unwrap();
    assert_eq!(frame.camera.eye,[0.3,1.75,0.]);assert!(queries<=6);
    assert!(frame.close_wall);assert_eq!(frame.camera.near,0.055);
    let frame=eye.frame_with_clearance(EyeInput{sway:0.,..input},|x,_|Ok::<_,()>(x>0.1)).unwrap().unwrap();
    assert_eq!(frame.camera.eye,[input.x,1.75,-input.y]);assert_eq!(eye.ahead(),0.);
    assert!(frame.close_wall);
}
#[test]
fn final_eye_query_failure_retains_the_previous_lens_state(){
    let input=corner_input();let mut eye=EyeCamera::default();
    eye.frame(input,|_,_|Ok::<_,()>(true)).unwrap();let before=eye;
    let mut queries=0;
    assert!(eye.frame_with_clearance(input,|_,_|{queries+=1;if queries==4{Err("missing real tile")}else{Ok(false)}}).is_err());
    assert_eq!(format!("{eye:?}"),format!("{before:?}"));
    let frame=eye.frame_with_clearance(EyeInput{wall_probe:false,..input},|_,_|Err::<bool,_>("disabled probe called")).unwrap();
    assert!(frame.is_some());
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
