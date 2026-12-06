use glam::{DMat4, Mat3, Mat4, Vec3, Vec4};
use serde_json::Value;
use sop_world::models::avatar::{
    AvatarAppearance, AvatarBodyUniform, AvatarChoice, AvatarClipSample, AvatarClips,
    AvatarDrawPacket, AvatarLook, AvatarPhone, AvatarSource, AvatarUniform, AvatarWardrobe,
    MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar,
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
#[test]
fn skin_packet_matches_actual_source_attached_positions_and_normals_in_seated_scales() {
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &data("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &data("clips.bin"), &data("actions.bin")).unwrap();
    let mut e = clips.evaluator(&source).unwrap();
    let phone = AvatarPhone::prepare(&source).unwrap();
    let dye = AvatarWardrobe::prepare(source.choice)
        .unwrap()
        .wear(0)
        .unwrap();
    let meta: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/avatar-skin-packet.json"
    ))
    .unwrap();
    let bytes = sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/avatar-skin-packet.bin.gz"
    ))
    .unwrap();
    assert_eq!(&bytes[..4], b"AVS1");
    assert_eq!(
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize,
        meta["cases"].as_array().unwrap().len()
    );
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize,
        source.vertices.len()
    );
    assert_eq!(meta["nonunit_weight_vertices"], 1438);
    let mut at = 12;
    let mut amplified_correction = 0f32;
    for (frame, c) in meta["cases"].as_array().unwrap().iter().enumerate() {
        e.sample(
            &source,
            &clips,
            &[AvatarClipSample {
                clip: clips.index(c["clip"].as_str().unwrap()).unwrap(),
                time: c["time"].as_f64().unwrap(),
                weight: 1.,
            }],
        )
        .unwrap();
        let packet = AvatarDrawPacket::new(
            &source,
            &e,
            DMat4::from_cols_array(&values(&c["root"])),
            dye,
            &phone,
            false,
        )
        .unwrap();
        assert!(packet.owns(&source));
        assert_eq!(packet.upload_bytes(), 5264);
        let b = &packet.uniform().body;
        let root = Mat4::from_cols_array_2d(&b.model);
        let translation = Vec3::new(b.normal[0][3], b.normal[1][3], b.normal[2][3]);
        let normal = Mat3::from_cols_array(&[
            b.normal[0][0],
            b.normal[0][1],
            b.normal[0][2],
            b.normal[1][0],
            b.normal[1][1],
            b.normal[1][2],
            b.normal[2][0],
            b.normal[2][1],
            b.normal[2][2],
        ]);
        let scale = c["weight_scale"].as_f64().unwrap() as f32;
        for (index, v) in source.vertices.iter().enumerate() {
            let p = Vec4::new(v.position[0], v.position[1], v.position[2], 1.);
            let n = Vec3::from_array(v.normal);
            let mut weighted = Vec4::ZERO;
            let mut direction = Vec3::ZERO;
            for k in 0..4 {
                let matrix = Mat4::from_cols_array_2d(&b.bones[v.joints[k] as usize]);
                let weight = v.weights[k] * scale;
                weighted += matrix * p * weight;
                direction += matrix.transform_vector3(n) * weight;
            }
            let correction = translation * (1. - weighted.w);
            amplified_correction = amplified_correction.max(correction.length());
            let p = root.transform_point3(weighted.truncate() + correction);
            let n = (normal * direction).normalize();
            for (component, got) in p.to_array().into_iter().chain(n.to_array()).enumerate() {
                let want = f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
                at += 4;
                assert!(
                    (got - want).abs() < 3e-5,
                    "frame {frame} vertex {index} component {component}: {got} != {want}"
                );
            }
        }
    }
    assert!(
        amplified_correction > 0.05,
        "controlled nonunit stress must catch a lost weighted-w correction"
    );
    assert_eq!(at, bytes.len());
    assert_eq!(std::mem::size_of::<AvatarBodyUniform>(), 5264);
    assert_eq!(std::mem::offset_of!(AvatarBodyUniform, normal), 64);
    assert_eq!(std::mem::offset_of!(AvatarBodyUniform, dye), 112);
    assert_eq!(std::mem::offset_of!(AvatarBodyUniform, bones), 144);
    assert_eq!(std::mem::size_of::<AvatarUniform>(), 5376);
    assert_eq!(std::mem::offset_of!(AvatarUniform, phone_model), 5264);
    assert_eq!(std::mem::offset_of!(AvatarUniform, phone_normal), 5328);
    let visible = AvatarDrawPacket::new(&source, &e, DMat4::IDENTITY, dye, &phone, true).unwrap();
    assert_eq!(visible.upload_bytes(), 5376);
    let other = AvatarSource::decode(source.choice, &data("female-adult-01.glb")).unwrap();
    assert!(!visible.owns(&other));
    assert!(AvatarDrawPacket::new(&other, &e, DMat4::IDENTITY, dye, &phone, false).is_err());
    assert!(AvatarDrawPacket::new(&source, &e, DMat4::ZERO, dye, &phone, false).is_err());
}
#[test]
fn complete_cpu_bundle_bounds_and_separates_uploaded_pixels_from_retained_actor_resources() {
    let appearance = AvatarAppearance {
        look: Some(AvatarLook::from_hex([0xd9612c, 0x2f3a4f, 0xe3b99a, 0x3a2618], false).unwrap()),
        outfit: 0,
    };
    let mut prepared = PreparedAvatar::prepare(
        AvatarChoice::new(0).unwrap(),
        &data("female-adult-01.glb"),
        &data("clips.bin"),
        &data("actions.bin"),
        appearance,
    )
    .unwrap();
    let quote=prepared.controller_quote().unwrap();
    let controller = prepared.controller(0, 0).unwrap();
    assert_eq!(controller.retained_bytes(),quote.retained_bytes,"same real source rig must allocate exactly the prepaid evaluator capacities");
    assert!(quote.construction_bytes>=quote.retained_bytes&&quote.construction_bytes<=PreparedAvatar::CONTROLLER_BYTES);

    let before = prepared.retained_bytes();
    assert!(before + controller.retained_bytes() < MAX_FOREGROUND_AVATAR_CPU_BYTES);
    assert_eq!(prepared.texture_bytes(), 19_573_412);
    assert_eq!(prepared.textures.len(), 5);
    assert_eq!(prepared.dye.top, [0.; 4]);
    assert!(prepared.pose(&controller).is_ok());
    let pixels = prepared.release_upload_pixels();
    assert_eq!(pixels, 19_573_412);
    assert_eq!(prepared.texture_bytes(), 0);
    assert!(before - prepared.retained_bytes() >= pixels);
    assert!(prepared.pose(&controller).is_ok());
    assert_eq!(prepared.controller_quote().unwrap().retained_bytes,quote.retained_bytes,"pixel ownership does not change rig/controller obligations");
    assert_eq!(prepared.source.choice, AvatarChoice::new(0).unwrap());
    assert!(
        PreparedAvatar::prepare(
            AvatarChoice::new(0).unwrap(),
            &[],
            &[],
            &[],
            AvatarAppearance {
                outfit: 99,
                ..appearance
            }
        )
        .is_err()
    );
}
#[test]
fn shared_mounted_evaluator_matches_first_real_clip_and_isolates_two_weight_states(){
    use sop_world::models::avatar::{AvatarAction,AvatarIdleDraw,AvatarVisualInput,MountedWeights};
    let prepared=PreparedAvatar::prepare(AvatarChoice::new(9).unwrap(),&data("male-adult-07.glb"),&data("clips.bin"),&data("actions.bin"),AvatarAppearance{look:None,outfit:-1}).unwrap();
    let mut evaluator=prepared.clips.evaluator(&prepared.source).unwrap();
    let mut controller=prepared.civilian_controller(2,0).unwrap();
    let action=AvatarAction{name:"bike",time:0.73,from:None,from_time:0.,from_weight:0.,looped:true,from_looped:false,blend:false,gait:0.,phase:0.,foot_down:0.35};
    let root=DMat4::from_rotation_y(0.31);
    controller.update_with_idle_choice(&prepared.source,&prepared.clips,AvatarVisualInput{target:root,action,seat:None,dt:1./60.,camera_forward:[1.,0.,0.],idle_choice:0.},None,&mut||AvatarIdleDraw::new(0.4).unwrap()).unwrap();
    let expected=prepared.pose(&controller).unwrap();
    let mut first=MountedWeights::default();first.consume(0.35,1./60.).unwrap();
    let packet=prepared.mounted_packet(&mut evaluator,first,action,root,1.,-1).unwrap();
    for (a,b) in bytemuck::cast_slice::<_,f32>(std::slice::from_ref(packet.uniform())).iter().zip(bytemuck::cast_slice::<_,f32>(std::slice::from_ref(expected.uniform()))){assert!((a-b).abs()<2e-6,"first actual mounted palette/root mismatch: {a} {b}");}
    let mut second=MountedWeights::default();second.consume(0.9,1./60.).unwrap();
    let _other=prepared.mounted_packet(&mut evaluator,second,action,DMat4::from_translation(glam::dvec3(9.,3.,1.)),1.35,-1).unwrap();
    first.consume(0.9,0.).unwrap();
    let again=prepared.mounted_packet(&mut evaluator,first,action,root,1.,-1).unwrap();
    assert_eq!(packet.bytes(),again.bytes(),"another identity or a held frame changed this pose");
}
