use sop_render::native_metals;
#[test]
fn actual_opaque_source_shader_and_layout_are_qualified_without_device() {
    let code = native_metals::shader();
    let module = wgpu::naga::front::wgsl::parse_str(&code)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert!(module.entry_points.iter().any(|e| e.name == "fs_metals"));
    assert!(!module.entry_points.iter().any(|e| e.name == "fs_windows"));
    let source = include_str!("../../../../src/webgpu/buildings.ts");
    for colour in [".131, .102, .064", ".031, .034, .033", ".66,.69,.68"] {
        assert!(source.contains(colour));
        assert!(code.replace(' ', "").contains(&colour.replace(' ', "")));
    }
    assert!(code.contains("frame.parameters.y*.16"));
    assert!(code.contains("input.detail.y*mix(1.,.84,frame.parameters.x)"));
    fn send(r: &mut sop_render::Renderer) {
        fn is_send(_: impl Send) {}
        is_send(r.prepare_native_metals());
    }
    let _ = send;
}
