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
        vec![0, 64, 4160, 4176]
    );
    assert_eq!(std::mem::offset_of!(sop_render::actors::Pose, sample), 4160);
}
