#[path = "../src/building_stone_frame.rs"]
mod building_stone_frame;
use building_stone_frame::{HOT_BYTES, StoneTransforms, TRANSFORM_BYTES};
const WGSL: &str = include_str!("../../../shaders/building_stone_gpu.wgsl");
#[test]
fn literal_source_derivative_header_and_all_entries_validate() {
    let m = wgpu::naga::front::wgsl::parse_str(WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    assert_eq!(m.entry_points.len(), 10);
    assert!(WGSL.contains("diagnostic(off, derivative_uniformity)"));
    assert!(WGSL.find("cut(input.world);let f").is_some());
    let (_, t) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some("StoneTransforms"))
        .unwrap();
    let wgpu::naga::TypeInner::Struct { members, span } = &t.inner else {
        panic!()
    };
    assert_eq!(*span, 320);
    assert_eq!(
        members.iter().map(|m| m.offset).collect::<Vec<_>>(),
        [0, 64, 128, 144, 160, 224, 272]
    );
}
#[test]
fn source_packed_signed_zero_and_immutable_scope_are_preserved() {
    let i4 =
        bytemuck::cast_slice::<[f32; 4], u8>(&glam::Mat4::IDENTITY.to_cols_array_2d()).to_vec();
    let i3 = bytemuck::cast_slice::<[f32; 4], u8>(&[
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
    ])
    .to_vec();
    let mut view = i4.clone();
    view[4..8].copy_from_slice(&(-0f32).to_le_bytes());
    let sun = bytemuck::cast_slice(&[1f32, 2., 3.]);
    let zero = bytemuck::cast_slice(&[0f32; 3]);
    let t = StoneTransforms::captured(&i4, &view, sun, zero, &i4, &i3, &i3).unwrap();
    assert_eq!(t.bytes().len(), TRANSFORM_BYTES);
    assert_eq!(t.hot_bytes().len(), HOT_BYTES);
    assert_eq!(&t.bytes()[64..128], view);
    let mut rotated = i3.clone();
    rotated[0..4].copy_from_slice(&0f32.to_le_bytes());
    assert!(StoneTransforms::captured(&i4, &view, sun, zero, &i4, &rotated, &i3).is_err());
}
