//! Count this thread's allocations, not timings: concurrent feature builds must
//! not turn a component work regression into an invalid performance benchmark.
use sop_world::models::{ActionSample, Model};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {
    static ALLOCATIONS:Cell<Option<usize>>=const {Cell::new(None)};
}
struct Counted;
fn count() {
    let _ = ALLOCATIONS.try_with(|n| {
        if let Some(value) = n.get() {
            n.set(Some(value + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, layout, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
#[test]
fn source_avatar_gaze_and_footing_first_use_restore_and_plane_queries_allocate_zero() {
    use sop_world::models::avatar::{
        AvatarChoice, AvatarClipSample, AvatarClips, AvatarContactInput, AvatarCorrections,
        AvatarSource,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let source = AvatarSource::decode(
        AvatarChoice::new(0).unwrap(),
        &std::fs::read(root.join("female-adult-01.glb")).unwrap(),
    )
    .unwrap();
    let clips = AvatarClips::prepare(
        &source,
        &std::fs::read(root.join("clips.bin")).unwrap(),
        &std::fs::read(root.join("actions.bin")).unwrap(),
    )
    .unwrap();
    let mut evaluator = clips.evaluator(&source).unwrap();
    let mut corrections = AvatarCorrections::new(&source).unwrap();
    let retained = (evaluator.retained_bytes(), corrections.retained_bytes());
    let idle = clips.index("idle_neutral_01").unwrap();
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        let k = if i % 2 == 0 { i } else { 2048 - i };
        corrections.restore(&source, &mut evaluator).unwrap();
        evaluator
            .sample(
                &source,
                &clips,
                &[AvatarClipSample {
                    clip: idle,
                    time: 0.37,
                    weight: 1.,
                }],
            )
            .unwrap();
        let mut height = |x, z| 0.1 * x + 0.08 * z;
        let root = glam::DMat4::from_translation(glam::DVec3::new(k as f64 * 0.00001, 0., 0.))
            * glam::DMat4::from_rotation_y(std::f64::consts::FRAC_PI_2);
        corrections
            .apply(
                &source,
                &mut evaluator,
                AvatarContactInput {
                    root,
                    camera_forward: [0.8, 0., 0.6],
                    dt: 0.016,
                    gaze: 1.,
                    floor: 0.,
                    grounded: 1.,
                    phase: 0.04,
                    plant: 0.9,
                },
                Some(&mut height),
            )
            .unwrap();
        std::hint::black_box(evaluator.palette());
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(
        retained,
        (evaluator.retained_bytes(), corrections.retained_bytes())
    );
}
#[test]
fn full_source_avatar_first_named_action_and_reordered_mixing_allocate_zero() {
    use sop_world::models::avatar::{AvatarChoice, AvatarClipSample, AvatarClips, AvatarSource};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let source = AvatarSource::decode(
        AvatarChoice::new(0).unwrap(),
        &std::fs::read(root.join("female-adult-01.glb")).unwrap(),
    )
    .unwrap();
    let clips = AvatarClips::prepare(
        &source,
        &std::fs::read(root.join("clips.bin")).unwrap(),
        &std::fs::read(root.join("actions.bin")).unwrap(),
    )
    .unwrap();
    let mut evaluator = clips.evaluator(&source).unwrap();
    let retained = evaluator.retained_bytes();
    let walk = clips.index("walk").unwrap();
    let jump = clips.index("jump").unwrap();
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        let k = if i % 2 == 0 { i } else { 2048 - i };
        let samples = [
            AvatarClipSample {
                clip: walk,
                time: k as f64 * 0.007,
                weight: 0.6,
            },
            AvatarClipSample {
                clip: jump,
                time: k as f64 * 0.003,
                weight: 0.4,
            },
        ];
        std::hint::black_box(evaluator.sample(&source, &clips, &samples).unwrap());
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(evaluator.retained_bytes(), retained);
}
#[test]
fn ready_evaluators_do_not_allocate_during_reordered_pose_sampling() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    for (name, avatar) in [("figures.glb", true), ("cars.glb", false)] {
        let model = Model::decode(&std::fs::read(root.join(name)).unwrap(), avatar).unwrap();
        let mut evaluator = model.evaluator();
        let bytes = evaluator.retained_bytes();
        // First use is included: initialization belongs to evaluator(), not an
        // accidental warm-up call hidden from the allocation count.
        ALLOCATIONS.with(|n| n.set(Some(0)));
        for i in 0..2048 {
            let k = if i % 2 == 0 { i } else { 2048 - i };
            let palette = model
                .evaluate(
                    &mut evaluator,
                    k as f64 * 0.013,
                    k as f64 * 0.007,
                    (i % 5) as f32 / 4.,
                )
                .unwrap();
            std::hint::black_box(palette);
        }
        let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
        assert_eq!(
            count, 0,
            "{name}: retained sampling allocated {count} times"
        );
        assert_eq!(evaluator.retained_bytes(), bytes);
    }
}
#[test]
fn prepared_named_actions_do_not_allocate_during_selection_or_vertex_sampling() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let mut model = Model::decode(&std::fs::read(root.join("figures.glb")).unwrap(), true).unwrap();
    model.prepare_actions().unwrap();
    let bytes = model.retained_atlas_bytes();
    let clips = ["idle", "walk", "jog", "run", "jump", "fall", "getup"];
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        let sample = model
            .action_sample(ActionSample {
                clip: clips[i % clips.len()],
                time: i as f64 * 0.013,
                from: Some("run"),
                from_time: 0.42,
                weight: 0.35,
            })
            .unwrap();
        std::hint::black_box(
            model
                .baked_actions()
                .unwrap()
                .sample_vertex(sample, i % model.vertices.len())
                .unwrap(),
        );
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(model.retained_atlas_bytes(), bytes);
}
#[test]
fn rigid_doors_allocate_neither_on_first_use_nor_reordered_restore() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/cars.glb");
    let model = Model::decode(&std::fs::read(path).unwrap(), false).unwrap();
    let mut evaluator = model.evaluator();
    let bytes = evaluator.retained_bytes();
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        let angle = (i % 11) as f32 * 0.1;
        std::hint::black_box(
            model
                .evaluate_doors(&mut evaluator, [angle, 0., 1.1 - angle, 0.])
                .unwrap(),
        );
        std::hint::black_box(model.evaluate_doors(&mut evaluator, [0.; 4]).unwrap());
        std::hint::black_box(model.evaluate(&mut evaluator, 0., 0., 0.).unwrap());
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(bytes, evaluator.retained_bytes());
}
#[test]
fn source_seat_and_phone_first_visibility_and_repeated_updates_allocate_zero() {
    use sop_world::models::avatar::{
        AvatarChoice, AvatarClips, AvatarPhone, AvatarSeat, AvatarSource,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let source = AvatarSource::decode(
        AvatarChoice::new(0).unwrap(),
        &std::fs::read(root.join("female-adult-01.glb")).unwrap(),
    )
    .unwrap();
    let clips = AvatarClips::prepare(
        &source,
        &std::fs::read(root.join("clips.bin")).unwrap(),
        &std::fs::read(root.join("actions.bin")).unwrap(),
    )
    .unwrap();
    let e = clips.evaluator(&source).unwrap();
    let phone = AvatarPhone::prepare(&source).unwrap();
    let retained = phone.retained_bytes();
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        let seat = AvatarSeat {
            seat: glam::DMat4::IDENTITY,
            door: [1., 2.],
            elapsed: (i % 31) as f64 * 0.025,
            duration: 0.62,
        };
        let root = seat
            .place(glam::DMat4::IDENTITY, clips.seated_hips)
            .unwrap();
        std::hint::black_box(phone.pose(&source, &e, root, i % 2 == 0).unwrap());
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(retained, phone.retained_bytes());
}
#[test]
fn source_visual_controller_first_actions_mounting_seating_and_reclaim_allocate_zero() {
    use sop_world::models::avatar::{
        AvatarAction, AvatarChoice, AvatarClips, AvatarController, AvatarDrawPacket, AvatarPhone,
        AvatarSeat, AvatarSource, AvatarVisualInput, AvatarWardrobe,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let source = AvatarSource::decode(
        AvatarChoice::new(0).unwrap(),
        &std::fs::read(root.join("female-adult-01.glb")).unwrap(),
    )
    .unwrap();
    let clips = AvatarClips::prepare(
        &source,
        &std::fs::read(root.join("clips.bin")).unwrap(),
        &std::fs::read(root.join("actions.bin")).unwrap(),
    )
    .unwrap();
    let mut controller = AvatarController::new(&source, &clips, 0, 0).unwrap();
    let phone = AvatarPhone::prepare(&source).unwrap();
    let dye = AvatarWardrobe::prepare(source.choice)
        .unwrap()
        .wear(0)
        .unwrap();
    let retained = controller.retained_bytes();
    let names = [
        "run", "jump", "fall", "idle", "getin", "bike", "moto", "getup",
    ];
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        if i % 59 == 0 {
            controller.release(&source).unwrap();
        }
        let name = names[(i / 7) % names.len()];
        let mut ground = |x: f64, z: f64| 0.01 * x + 0.02 * z;
        let input = AvatarVisualInput {
            target: glam::DMat4::from_translation(glam::DVec3::new(i as f64 * 0.01, 0., 0.)),
            action: AvatarAction {
                name,
                time: if name == "fall" { 99. } else { i as f64 * 0.01 },
                from: Some("jump"),
                from_time: 0.3,
                from_weight: 0.4,
                looped: matches!(name, "run" | "idle" | "bike" | "moto"),
                from_looped: false,
                blend: false,
                gait: 2.,
                phase: 0.2,
                foot_down: 0.5,
            },
            seat: if i % 13 == 0 {
                Some(AvatarSeat {
                    seat: glam::DMat4::IDENTITY,
                    door: [1., 2.],
                    elapsed: 0.2,
                    duration: 0.62,
                })
            } else {
                None
            },
            dt: 0.016,
            camera_forward: [1., 0., 0.],
            idle_choice: 0.75,
        };
        std::hint::black_box(
            controller
                .update(&source, &clips, input, Some(&mut ground))
                .unwrap(),
        );
        let state = controller.state();
        std::hint::black_box(
            AvatarDrawPacket::new(
                &source,
                controller.evaluator(),
                state.root,
                dye,
                &phone,
                i % 2 == 0,
            )
            .unwrap(),
        );
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(retained, controller.retained_bytes());
}
#[test]
fn complete_formed_hatch_palette_first_and_reordered_updates_allocate_zero() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let prepared = Model::prepare_formed_hatch(
        &std::fs::read(root.join("cars.glb")).unwrap(),
        &std::fs::read(root.join("hatch-street.glb")).unwrap(),
    )
    .unwrap();
    let retained = prepared.retained_bytes();
    let mut evaluator = prepared.model.evaluator();
    let scratch = evaluator.retained_bytes();
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        let phase = if i % 2 == 0 { i } else { 2048 - i };
        let angle = (phase % 12) as f32 * 0.1;
        std::hint::black_box(
            prepared
                .model
                .evaluate_doors(&mut evaluator, [angle, 0., 1.1 - angle, 0.])
                .unwrap(),
        );
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(evaluator.retained_bytes(), scratch);
    assert_eq!(prepared.retained_bytes(), retained);
}
#[test]
fn source_driver_seat_and_cabin_fit_first_and_repeated_calls_allocate_zero() {
    use sop_world::models::avatar::AvatarDriverSeats;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let seats =
        AvatarDriverSeats::prepare(&std::fs::read(root.join("car-drivers.glb")).unwrap()).unwrap();
    let hatch = Model::prepare_formed_hatch(
        &std::fs::read(root.join("cars.glb")).unwrap(),
        &std::fs::read(root.join("hatch-street.glb")).unwrap(),
    )
    .unwrap();
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        std::hint::black_box(
            seats
                .seat(
                    &hatch.fittings,
                    i % 2,
                    i % 7 == 0,
                    glam::DMat4::IDENTITY,
                    Some([0.08, 0.88]),
                )
                .unwrap(),
        );
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert_eq!(seats.retained_bytes(), 24);
}
#[test]
fn source_idle_choice_callback_is_event_only_and_allocates_zero() {
    use sop_world::models::avatar::{
        AvatarAction, AvatarChoice, AvatarClips, AvatarController, AvatarIdleDraw, AvatarSource,
        AvatarVisualInput,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
    let read = |n| std::fs::read(root.join(n)).unwrap();
    let source =
        AvatarSource::decode(AvatarChoice::new(0).unwrap(), &read("female-adult-01.glb")).unwrap();
    let clips = AvatarClips::prepare(&source, &read("clips.bin"), &read("actions.bin")).unwrap();
    let mut controller = AvatarController::new(&source, &clips, 0, 0).unwrap();
    let mut draws = 0;
    let mut bits = 0x4b1d87c3u64;
    let input = AvatarVisualInput {
        target: glam::DMat4::IDENTITY,
        action: AvatarAction {
            name: "idle",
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
        seat: None,
        dt: 0.125,
        camera_forward: [1., 0., 0.],
        idle_choice: 0.,
    };
    ALLOCATIONS.with(|n| n.set(Some(0)));
    for _ in 0..2048 {
        controller
            .update_with_idle_choice(&source, &clips, input, None, &mut || {
                draws += 1;
                bits ^= bits << 13;
                bits ^= bits >> 7;
                bits ^= bits << 17;
                AvatarIdleDraw::from_u64(bits)
            })
            .unwrap();
    }
    let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
    assert!(
        draws > 0 && draws < 100,
        "idle RNG consumption should follow idle completions, not render frames: {draws}"
    );
}
