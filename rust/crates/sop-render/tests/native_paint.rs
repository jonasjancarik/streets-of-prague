use sop_render::native_paint::{self, NativePaintInput};
#[test]
fn actual_paint_shader_and_missing_inputs_have_no_fabricated_season() {
    for (leaf, cover, want) in [(1., 0., 0.), (0., 0., 1.), (0.7, 0.6, 0.6)] {
        let i = NativePaintInput::from_source(leaf, cover).unwrap();
        assert_eq!(i.bare(), want as f32);
    }
    for (a, b) in [(f64::NAN, 0.), (1., f64::INFINITY), (-0.1, 0.), (1., 1.1)] {
        assert!(NativePaintInput::from_source(a, b).is_err());
    }
    let code = native_paint::shader();
    let m = wgpu::naga::front::wgsl::parse_str(&code)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    assert!(m.entry_points.iter().any(|e| e.name == "fs_paint"));
    let source = include_str!("../../../../src/webgpu/buildings.ts");
    assert!(source.contains("vec3(.20, .15, .11), uBareBox"));
    assert!(code.contains("vec3(.20,.15,.11),frame.parameters.w"));
    fn send(r: &mut sop_render::Renderer) {
        fn is_send(_: impl Send) {}
        is_send(r.prepare_native_paint());
    }
    let _ = send;
}
