//! Actual medic uniform/animation data: shared scratch must not leak another
//! actor's pose or restart the current Source action. No GPU or game actor.
use sop_world::models::avatar::{AvatarAction, PreparedAvatar};
use std::path::PathBuf;
#[test]
fn actual_medical_role_shared_scratch_preserves_source_action_and_identity_boundaries() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let read = |name: &str| std::fs::read(root.join(name)).unwrap();
    for (member, name) in [(0, "male-adult-10"), (1, "female-adult-05")] {
        let role = PreparedAvatar::prepare_medic_member(
            member,
            &read(&format!("{name}.glb")),
            &read(&format!("medic-{name}.ktx2")),
            &read("clips.bin"),
            &read("actions.bin"),
        )
        .unwrap();
        assert_eq!(role.source.choice.id(), name);
        let action = |name, time, from, from_time, weight| AvatarAction {
            name,
            time,
            from,
            from_time,
            from_weight: weight,
            looped: matches!(name, "attend" | "walk" | "jog" | "run" | "idle"),
            from_looped: from
                .is_some_and(|name| matches!(name, "attend" | "walk" | "jog" | "run" | "idle")),
            blend: false,
            gait: 0.,
            phase: 0.31,
            foot_down: 0.,
        };
        let mut shared = role.clips.evaluator(&role.source).unwrap();
        for current in [
            action("attend", 0.63, Some("walk"), 0.4, 0.2),
            action("fall", 0.75, None, 0., 0.),
            action("getup", 0.82, Some("fall"), 0.9, 0.2),
            action("jog", 0.4, Some("run"), 0.5, 0.36),
            action("idle", 2.73, None, 0., 0.),
        ] {
            let target = glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(0.7),
                glam::DVec3::new(-4180., 12., -1969.),
            );
            let before = (current.time, current.from_time, current.from_weight);
            let first = role
                .source_action_packet(&mut shared, current, target, 1.)
                .unwrap();
            // Different actual Source action, target, time and scale contaminate
            // every relevant scratch input before this same full-ID snapshot returns.
            role.source_action_packet(
                &mut shared,
                action("fall", 99., Some("idle"), 0.2, 0.7),
                glam::DMat4::IDENTITY,
                1.35,
            )
            .unwrap();
            let returned = role
                .source_action_packet(&mut shared, current, target, 1.)
                .unwrap();
            let mut fresh = role.clips.evaluator(&role.source).unwrap();
            let expected = role
                .source_action_packet(&mut fresh, current, target, 1.)
                .unwrap();
            assert_eq!(first.bytes(), returned.bytes());
            assert_eq!(returned.bytes(), expected.bytes());
            assert_eq!(
                (current.time, current.from_time, current.from_weight),
                before
            );
            assert!(
                returned
                    .uniform()
                    .body
                    .bones
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|v| v.is_finite())
            );
        }
        eprintln!(
            "actual member{member} {name} medic: vertices={} role_retained={} evaluator_retained={}; Attend/Fall/Getup/gait/idle scratch reuse preserves clocks and packets",
            role.source.vertices.len(),
            role.retained_bytes(),
            shared.retained_bytes()
        );
    }
}
