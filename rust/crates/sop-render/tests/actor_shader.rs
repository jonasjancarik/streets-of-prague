//! Parse/validate shader IR and the CPU/WGSL uniform layout without opening a GPU.
//! Adapter pipeline creation remains an integrated native/Portable check.
#[test]
fn actor_shader_validates_and_matches_retained_pose_layout() {
    use wgpu::naga::{self, TypeInner};
    let source = include_str!("../../../shaders/actor.wgsl");
    let module = naga::front::wgsl::parse_str(source).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    let actor = module
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("Actor"))
        .unwrap()
        .1;
    let TypeInner::Struct { members, span } = &actor.inner else {
        panic!("Actor uniform is not a struct")
    };
    assert_eq!(
        *span as usize,
        std::mem::size_of::<sop_render::actors::Pose>()
    );
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        vec![0, 64, 80, 96]
    );
    assert_eq!(std::mem::offset_of!(sop_render::actors::Pose, sample), 64);
    assert_eq!(std::mem::offset_of!(sop_render::actors::Pose, bones), 96);
}

#[test]
fn baked_pose_uploads_exact_prefix_and_legacy_restores_the_full_palette() {
    use sop_render::actors::Pose;
    use sop_world::models::BakedSample;
    let legacy = Pose {
        model: [[1.; 4]; 4],
        sample: BakedSample::default(),
        bones: [[[2.; 4]; 4]; 64],
    };
    assert_eq!(legacy.upload_bytes().len(), 4192);
    let mut gpu = vec![0_u8; std::mem::size_of::<Pose>()];
    gpu.copy_from_slice(legacy.upload_bytes());
    let baked = Pose {
        model: [[3.; 4]; 4],
        sample: BakedSample {
            rows: [10, 11, 20, 21],
            mix: [0.2, 0.3, 0.4, 1.],
        },
        bones: [[[f32::NAN; 4]; 4]; 64],
    };
    let upload = baked.upload_bytes();
    assert_eq!(upload.len(), 96);
    gpu[..upload.len()].copy_from_slice(upload);
    assert_eq!(&gpu[..96], &bytemuck::bytes_of(&baked)[..96]);
    assert_eq!(
        &gpu[96..],
        &bytemuck::bytes_of(&legacy)[96..],
        "atlas upload touched unused palette"
    );
    let restored = Pose {
        model: [[4.; 4]; 4],
        sample: BakedSample::default(),
        bones: [[[5.; 4]; 4]; 64],
    };
    gpu.copy_from_slice(restored.upload_bytes());
    assert_eq!(gpu, bytemuck::bytes_of(&restored));
    assert_eq!(
        legacy.upload_bytes().len() + upload.len(),
        4288,
        "one atlas and one legacy actor upload accounting"
    );
    assert_eq!(
        legacy.upload_bytes().len() - upload.len(),
        4096,
        "per-atlas byte reduction"
    );
}
