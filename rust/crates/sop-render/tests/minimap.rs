use sop_render::minimap::{Frame, MASK_SIZE, MAX_SEGMENTS, Segment, WIDTHS};
#[test]
fn shader_and_fixed_packet_layout_validate_without_device() {
    let m =
        wgpu::naga::front::wgsl::parse_str(include_str!("../../../shaders/minimap.wgsl")).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    assert_eq!(std::mem::size_of::<Segment>(), 16);
    assert_eq!(MAX_SEGMENTS * std::mem::size_of::<Segment>(), 1_048_576);
    assert_eq!(MASK_SIZE * MASK_SIZE * 3, 2_430_000);
    assert_eq!(WIDTHS, [1.5, 2.4, 3.2]);
    let f = Frame {
        width: 960,
        height: 640,
        dpr: 1.25,
        touch: false,
        magnification: 1.,
        offset: [0., 0.],
        heading: 0.,
        goal: None,
    };
    assert!(f.validate().is_ok());
    assert!(
        Frame {
            heading: f32::NAN,
            ..f
        }
        .validate()
        .is_err()
    );
    assert!(Frame { width: 0, ..f }.validate().is_err());
    for goal in [[f32::NAN, 0.], [f32::INFINITY, 0.], [16_777_218., 0.]] {
        assert!(
            Frame {
                goal: Some(goal),
                ..f
            }
            .validate()
            .is_err()
        );
    }
}
