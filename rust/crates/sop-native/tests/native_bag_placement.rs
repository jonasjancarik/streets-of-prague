#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
use glam::{DMat4, DVec3};
use native_bag_placement::{BAG_SCALE, Error, scale, source_unit_matrix, source_unit_matrix_f32};
use sop_world::models::{
    avatar::{AvatarChoice, AvatarSource},
    cycles::{BagColour, BagPose, PreparedParts},
};

#[test]
fn one_unit_conversion_keeps_source_roots_and_refuses_double_scale_or_bad_bodies() {
    let body = DMat4::from_translation(DVec3::new(32., 7.25, -11.))
        * DMat4::from_rotation_y(3.35)
        * DMat4::from_rotation_x(0.18);
    assert_eq!(scale(false), 1.);
    assert_eq!(scale(true), BAG_SCALE);
    assert_eq!(source_unit_matrix(body, false).unwrap(), body);
    let adapted = source_unit_matrix(body, true).unwrap();
    assert_eq!(adapted.w_axis, body.w_axis);
    assert!((adapted.x_axis.truncate().length() - BAG_SCALE).abs() < 1e-14);
    assert!(
        (adapted.x_axis.truncate() / BAG_SCALE - body.x_axis.truncate())
            .abs()
            .max_element()
            < 1e-14
    );
    let body32 = body.as_mat4().to_cols_array_2d();
    let adapted32 = source_unit_matrix_f32(body32, true).unwrap();
    assert_eq!(adapted32[3], body32[3]);
    assert_eq!(source_unit_matrix_f32(body32, false).unwrap(), body32);
    assert_eq!(source_unit_matrix(adapted, true), Err(Error::InvalidBody));
    for mut bad in [
        DMat4::from_scale(DVec3::splat(1.35)),
        DMat4::from_scale(DVec3::new(-1., 1., 1.)),
        DMat4::IDENTITY,
    ] {
        if bad == DMat4::IDENTITY {
            bad.x_axis.y = 0.1;
        }
        assert_eq!(source_unit_matrix(bad, true), Err(Error::InvalidBody));
    }
    let mut bad = body;
    bad.w_axis.y = f64::NAN;
    assert_eq!(source_unit_matrix(bad, false), Err(Error::InvalidBody));
}

#[test]
fn authentic_ground_and_foot_have_equal_physical_edges_without_pickup_size_pop() {
    let source = PreparedParts::prepare().unwrap();
    for colour in [
        BagColour::Parcel,
        BagColour::Courier(sop_core::driving::CourierColour::Pink),
    ] {
        let meshes = [
            source.bag_picture(colour, BagPose::Ground),
            source.bag_picture(colour, BagPose::Foot),
        ];
        for actual_life_size in [false, true] {
            let m = source_unit_matrix(DMat4::IDENTITY, actual_life_size).unwrap();
            let positions = meshes.map(|mesh| {
                mesh.vertices()
                    .map(|v| m.transform_point3(DVec3::from_array(v.position.map(f64::from))))
            });
            for &[a, b, c] in meshes[0].indices().as_chunks::<3>().0 {
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    let ground = positions[0][u as usize].distance(positions[0][v as usize]);
                    let foot = positions[1][u as usize].distance(positions[1][v as usize]);
                    assert!(
                        (ground - foot).abs() < 2e-7,
                        "one actual bag has different Ground/Foot dimensions"
                    );
                }
            }
            // Actual first BoxGeometry face: factory depth .44, body height .36.
            let factor = if actual_life_size { 1. } else { 1.35 };
            for p in &positions {
                assert!((p[0].distance(p[1]) - 0.44 * factor).abs() < 2e-7);
                assert!((p[0].distance(p[2]) - 0.36 * factor).abs() < 2e-7);
            }
        }
    }
}

#[test]
fn actual_source_donor_bounds_explain_legacy_mismatch_and_bound_the_adaptation() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/rocketbox/female-adult-01.glb");
    let raw = std::fs::read(path).unwrap();
    let avatar = AvatarSource::decode(AvatarChoice::new(0).unwrap(), &raw).unwrap();
    let globals = avatar.rig.rest_globals();
    let palette: Vec<_> = avatar
        .rig
        .joints
        .iter()
        .enumerate()
        .map(|(i, &n)| globals[n] * avatar.rig.inverse[i])
        .collect();
    let mut head_top = f64::NEG_INFINITY;
    for v in &avatar.vertices {
        let p = DVec3::from_array(v.position.map(f64::from)).extend(1.);
        let skinned = v
            .joints
            .into_iter()
            .zip(v.weights)
            .map(|(joint, w)| palette[joint as usize] * p * f64::from(w))
            .sum::<glam::DVec4>();
        head_top = head_top.max(skinned.y);
    }
    let shoulder = avatar
        .rig
        .nodes
        .iter()
        .position(|n| n.name == "Bip01_L_Clavicle")
        .unwrap();
    let shoulder = globals[shoulder].w_axis.y;
    let parts = PreparedParts::prepare().unwrap();
    let mesh = parts.bag_picture(BagColour::Parcel, BagPose::Foot);
    let lo = mesh
        .vertices()
        .iter()
        .map(|v| f64::from(v.position[1]))
        .fold(f64::INFINITY, f64::min);
    let hi = mesh
        .vertices()
        .iter()
        .map(|v| f64::from(v.position[1]))
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        lo > shoulder && hi > head_top + 0.30,
        "legacy plain Lambert bag must reproduce the reported head-height mismatch"
    );
    let adapted = source_unit_matrix(DMat4::IDENTITY, true).unwrap();
    let low = adapted.transform_point3(DVec3::new(0., lo, 0.)).y;
    let high = adapted.transform_point3(DVec3::new(0., hi, 0.)).y;
    assert!(low < shoulder && high > shoulder);
    assert!(
        high < head_top - 0.10,
        "the upper head must remain above the physical-unit box"
    );
    eprintln!(
        "actual donor bind maxY={head_top}, shoulder={shoulder}; legacy bagY={lo}..{hi}; adaptedY={low}..{high}"
    );
}
