use glam::DMat4;
#[test]
fn civilian_mode_keeps_source_smoothing_without_player_gaze_footing_or_stride_yaw() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let mut controller = AvatarController::new_civilian(&source, &clips, 1, 0).unwrap();
    let mut reference = clips.evaluator(&source).unwrap();
    let retained = controller.retained_bytes();
    let mut input = AvatarVisualInput {
        target: DMat4::IDENTITY,
        dt: 1. / 60.,
        camera_forward: [1., 0., 0.],
        idle_choice: 0.,
        seat: None,
        action: AvatarAction {
            name: "walk",
            time: 0.,
            from: None,
            from_time: 0.,
            from_weight: 0.,
            looped: true,
            from_looped: false,
            blend: false,
            gait: 0.,
            phase: 0.,
            foot_down: 0.,
        },
    };
    controller.update(&source, &clips, input, None).unwrap();
    let mut expected = 0.;
    for i in 1..=12 {
        // Sideways travel would trigger SELF strideYaw; a civilian retains the
        // logical controller heading and source non-self speed smoothing.
        input.target = DMat4::from_translation(glam::DVec3::new(0., 0., i as f64 / 60.));
        expected += (1. - expected) * (input.dt * 8.);
        let state = controller
            .update(
                &source,
                &clips,
                input,
                Some(&mut |_, _| panic!("civilian has no PlayerFooting")),
            )
            .unwrap();
        assert!((state.speed - expected).abs() < 1e-12);
        assert_eq!(state.stride_yaw, 0.);
        assert_eq!(state.stride_sign, 1.);
        reference.sample(&source, &clips, controller.samples()).unwrap();
        let frozen = AvatarVisualInput { dt: 0., camera_forward: [0., 0., -1.], ..input };
        for _ in 0..3 {
            controller.update(&source, &clips, frozen, None).unwrap();
            reference.sample(&source, &clips, controller.samples()).unwrap();
            assert_eq!(controller.evaluator().palette(), reference.palette());
            assert_eq!(controller.evaluator().globals(), reference.globals());
        }
    }
    assert_eq!(retained, controller.retained_bytes());
    controller.release(&source).unwrap();
}
use serde_json::Value;
use sop_world::models::avatar::{
    AvatarAction, AvatarChoice, AvatarClips, AvatarController, AvatarIdleDraw, AvatarSeat,
    AvatarSource, AvatarVisualInput,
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
fn input(v: &Value) -> AvatarVisualInput<'_> {
    AvatarVisualInput {
        target: DMat4::from_cols_array(&values(&v["target"])),
        dt: v["dt"].as_f64().unwrap(),
        camera_forward: values(&v["camera_forward"]),
        idle_choice: v["idle_choice"].as_f64().unwrap(),
        seat: if v["seat"].is_object() {
            let s = &v["seat"];
            Some(AvatarSeat {
                seat: DMat4::from_cols_array(&values(&s["seat"])),
                door: values(&s["door"]),
                elapsed: s["elapsed"].as_f64().unwrap(),
                duration: s["duration"].as_f64().unwrap(),
            })
        } else {
            None
        },
        action: AvatarAction {
            name: v["name"].as_str().unwrap(),
            time: v["time"].as_f64().unwrap(),
            from: v["from"].as_str(),
            from_time: v["from_time"].as_f64().unwrap(),
            from_weight: v["from_weight"].as_f64().unwrap(),
            looped: v["looped"].as_bool().unwrap(),
            from_looped: v["from_looped"].as_bool().unwrap(),
            blend: v["blend"].as_bool().unwrap(),
            gait: v["gait"].as_f64().unwrap(),
            phase: v["phase"].as_f64().unwrap(),
            foot_down: v["foot_down"].as_f64().unwrap(),
        },
    }
}
#[test]
fn actual_life_size_claim_pose_frame_matches_moving_actions_recovery_seat_phone_and_reuse() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let mut controller = AvatarController::new(&source, &clips, 0, 0).unwrap();
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-controller.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let retained = controller.retained_bytes();
    let mut phone_frames = 0;
    let mut queries = 0;
    for (frame, f) in fixture["frames"].as_array().unwrap().iter().enumerate() {
        let v = &f["input"];
        if v["release"] == true {
            controller.release(&source).unwrap();
            continue;
        }
        let mut calls = Vec::new();
        let mut random_calls = 0u64;
        let mut ground = |x: f64, z: f64| {
            calls.push([x, z]);
            if v["ground"] == "slope" {
                0.12 * x + 0.08 * z
            } else {
                0.
            }
        };
        let state = controller
            .update_with_idle_choice(&source, &clips, input(v), Some(&mut ground), &mut || {
                random_calls += 1;
                AvatarIdleDraw::new(v["idle_choice"].as_f64().unwrap()).unwrap()
            })
            .unwrap();
        assert_eq!(
            random_calls,
            f["random_calls"].as_u64().unwrap(),
            "random consumption frame {frame}"
        );
        let eq = |key: &str, a: f64| {
            assert!(
                (a - f[key].as_f64().unwrap()).abs() < 1e-10,
                "frame {frame} {key}: {a} != {}",
                f[key]
            )
        };
        eq("speed", state.speed);
        eq("phase", state.phase);
        eq("stride_sign", state.stride_sign);
        eq("stride_yaw", state.stride_yaw);
        assert_eq!(
            state.phone_visible,
            f["phone"].as_bool().unwrap(),
            "phone frame {frame}"
        );
        phone_frames += usize::from(state.phone_visible);
        assert_eq!(
            clips.clips[state.rest].key,
            f["rest"].as_str().unwrap(),
            "rest frame {frame}"
        );
        for (i, a) in state.root.to_cols_array().iter().enumerate() {
            assert!(
                (a - f["root"][i].as_f64().unwrap()).abs() < 1e-10,
                "root frame {frame} value {i}"
            );
        }
        assert_eq!(
            controller.samples().len(),
            f["samples"].as_array().unwrap().len()
        );
        for (a, b) in controller
            .samples()
            .iter()
            .zip(f["samples"].as_array().unwrap())
        {
            assert_eq!(
                clips.clips[a.clip].key,
                b["clip"].as_str().unwrap(),
                "registration frame {frame}"
            );
            assert!(
                (a.weight - b["weight"].as_f64().unwrap()).abs() < 1e-10,
                "weight frame {frame} {}",
                b["clip"]
            );
            assert!(
                (a.time - b["time"].as_f64().unwrap()).abs() < 1e-10,
                "time frame {frame} {}: {} != {}",
                b["clip"],
                a.time,
                b["time"]
            );
        }
        assert_eq!(
            calls.len(),
            f["calls"].as_array().unwrap().len(),
            "query count frame {frame}"
        );
        queries += calls.len();
        for (a, b) in calls.iter().flatten().zip(
            f["calls"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|v| v.as_array().unwrap()),
        ) {
            assert!(
                (a - b.as_f64().unwrap()).abs() < 2e-6,
                "query frame {frame}"
            );
        }
        for (i, a) in controller
            .evaluator()
            .palette()
            .iter()
            .flatten()
            .flatten()
            .enumerate()
        {
            assert!(
                (f64::from(*a) - f["palette"][i].as_f64().unwrap()).abs() < 2e-5,
                "palette frame {frame} value {i}: {a} != {}",
                f["palette"][i]
            );
        }
        assert_eq!(controller.retained_bytes(), retained);
    }
    assert_eq!(phone_frames, 99);
    assert!(queries > 0);
}
#[test]
fn idle_random_draw_is_validated_and_u64_mapping_uses_only_top53_bits() {
    for bad in [f64::NAN, f64::INFINITY, -0.01, 1.] {
        assert!(AvatarIdleDraw::new(bad).is_err());
    }
    assert_eq!(AvatarIdleDraw::new(0.).unwrap().fraction(), 0.);
    assert_eq!(AvatarIdleDraw::from_u64(0).fraction(), 0.);
    assert_eq!(AvatarIdleDraw::from_u64(2047).fraction(), 0.);
    assert_eq!(AvatarIdleDraw::from_u64(1 << 63).fraction(), 0.5);
    assert_eq!(
        AvatarIdleDraw::from_u64(u64::MAX).fraction(),
        1. - 1. / 9007199254740992.
    );
}
#[test]
fn invalid_controller_inputs_preserve_previous_pose_and_visual_state() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let other =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let other_clips =
        AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-controller.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let valid = input(&fixture["frames"][0]["input"]);
    let mut controller = AvatarController::new(&source, &clips, 0, 0).unwrap();
    controller.update(&source, &clips, valid, None).unwrap();
    let palette = *controller.evaluator().palette();
    let before = controller.state();
    assert!(controller.update(&other, &clips, valid, None).is_err());
    assert!(
        controller
            .update(&source, &other_clips, valid, None)
            .is_err()
    );
    assert!(controller.release(&other).is_err());
    for bad in [
        AvatarVisualInput {
            dt: f64::NAN,
            ..valid
        },
        AvatarVisualInput {
            target: DMat4::ZERO,
            ..valid
        },
        AvatarVisualInput {
            target: DMat4::from_translation(glam::DVec3::splat(1e300)),
            ..valid
        },
        AvatarVisualInput {
            camera_forward: [0.; 3],
            ..valid
        },
        AvatarVisualInput {
            idle_choice: 1.,
            ..valid
        },
        AvatarVisualInput {
            action: AvatarAction {
                name: "unknown",
                ..valid.action
            },
            ..valid
        },
        AvatarVisualInput {
            action: AvatarAction {
                time: f64::INFINITY,
                ..valid.action
            },
            ..valid
        },
        AvatarVisualInput {
            action: AvatarAction {
                gait: -1.,
                ..valid.action
            },
            ..valid
        },
        AvatarVisualInput {
            seat: Some(AvatarSeat {
                seat: DMat4::ZERO,
                door: [0.; 2],
                elapsed: 0.,
                duration: 0.62,
            }),
            ..valid
        },
    ] {
        assert!(controller.update(&source, &clips, bad, None).is_err());
        assert_eq!(palette, *controller.evaluator().palette());
        assert_eq!(before.root, controller.state().root);
        assert_eq!(before.phase, controller.state().phase);
        assert_eq!(before.speed, controller.state().speed);
    }
}

#[test]
fn actual_m013_umbrella_idle_arm_and_paused_hand_share_one_controller(){
 let source=AvatarSource::decode(AvatarChoice::new(9).unwrap(),&data("male-adult-07.glb")).unwrap();let clips=AvatarClips::prepare(&source,&data("clips.bin"),&data("actions.bin")).unwrap();let mut c=AvatarController::new_civilian(&source,&clips,1,0).unwrap();
 let mut input=AvatarVisualInput{target:DMat4::from_translation(glam::DVec3::new(-9.39,13.26,89.38)),dt:1./60.,camera_forward:[1.,0.,0.],idle_choice:0.,seat:None,action:AvatarAction{name:"idle",time:0.,from:None,from_time:0.,from_weight:0.,looped:true,from_looped:false,blend:false,gait:0.,phase:0.,foot_down:0.}};
 c.set_umbrella(true);c.update(&source,&clips,input,None).unwrap();let umbrella=clips.index("umbrella").unwrap();assert!(c.samples().iter().any(|s|s.clip==umbrella&&s.weight==1.));let before=*c.evaluator().palette();let hand=source.rig.nodes.iter().position(|n|n.name=="Bip01_L_Hand").unwrap();let grip=(c.state().root*c.evaluator().globals()[hand]).transform_point3(glam::DVec3::ZERO);assert!(grip.is_finite());
 input.dt=0.;c.update(&source,&clips,input,None).unwrap();assert_eq!(*c.evaluator().palette(),before);input.dt=1./60.;input.action.name="walk";for i in 0..60{input.action.phase=f64::from(i)/60.;c.update(&source,&clips,input,None).unwrap();}let arm=clips.index("arm").unwrap();assert!(c.samples().iter().any(|s|s.clip==arm&&s.weight>40.));assert!(c.evaluator().globals()[hand].is_finite());
 c.release(&source).unwrap();c.set_umbrella(false);input.action.name="idle";c.update(&source,&clips,input,None).unwrap();assert!(!c.samples().iter().any(|s|(s.clip==arm||s.clip==umbrella)&&s.weight>0.));
}

#[test]
fn texting_keeps_the_same_feet_and_restores_the_original_walk() {
    for (choice, file) in [(0, "female-adult-01.glb"), (9, "male-adult-07.glb")] {
        let source = AvatarSource::decode(AvatarChoice::new(choice).unwrap(), &data(file)).unwrap();
        let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
        let mut actor = AvatarController::new_civilian(&source, &clips, 1, 0).unwrap();
        let mut normal = AvatarController::new_civilian(&source, &clips, 1, 0).unwrap();
        let node = |name| source.rig.nodes.iter().position(|n| n.name == name).unwrap();
        let mut input = AvatarVisualInput {
            target: DMat4::IDENTITY, dt: 1. / 60., camera_forward: [1.,0.,0.],
            idle_choice: 0., seat: None,
            action: AvatarAction {
                name: "walk", time: 0., from: None, from_time: 0., from_weight: 0.,
                looped: true, from_looped: false, blend: false, gait: 0., phase: 0., foot_down: 0.,
            },
        };
        for frame in 0..150 {
            input.action.phase = (frame % 60) as f64 / 60.;
            actor.set_texting(Some(frame < 100));
            actor.update(&source, &clips, input, None).unwrap();
            normal.update(&source, &clips, input, None).unwrap();
            for name in ["Bip01_L_Foot", "Bip01_R_Foot"] {
                let i = node(name);
                assert_eq!(actor.evaluator().globals()[i], normal.evaluator().globals()[i]);
            }
            if frame == 60 {
                assert!(actor.state().phone_visible);
                for name in ["Bip01_R_Hand", "Bip01_Head"] {
                    let i = node(name);
                    assert_ne!(actor.evaluator().globals()[i], normal.evaluator().globals()[i]);
                }
            }
        }
        assert!(!actor.state().phone_visible);
        assert_eq!(actor.evaluator().palette(), normal.evaluator().palette());
        actor.reclaim_civilian(&source, &clips, 1, 2).unwrap();
        input.action.name = "idle";
        actor.set_texting(Some(true));
        for _ in 0..60 { actor.update(&source, &clips, input, None).unwrap(); }
        assert!(actor.state().phone_visible);
        actor.set_umbrella(true);
        actor.update(&source, &clips, input, None).unwrap();
        assert!(!actor.state().phone_visible);
    }
}
