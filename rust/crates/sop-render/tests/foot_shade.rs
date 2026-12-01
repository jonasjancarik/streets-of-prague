use sop_render::{foot_shade, native_windows};
#[test]
fn actual_shared_resource_shader_validates_without_material_texture_additions() {
    fn parse(s: &str) -> wgpu::naga::Module {
        let m = wgpu::naga::front::wgsl::parse_str(s)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(s)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        m
    }
    let source = parse(native_windows::WGSL);
    let code = foot_shade::shader();
    let m = parse(&code);
    let bindings = |m: &wgpu::naga::Module| {
        m.global_variables
            .iter()
            .filter_map(|(_, v)| v.binding.as_ref().map(|b| (b.group, b.binding)))
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert!(bindings(&m).is_subset(&bindings(&source)));
    assert_eq!(
        m.entry_points
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["vs_foot_shade", "fs_foot_shade"]
    );
    assert_eq!(
        foot_shade::STRIDE,
        std::mem::size_of::<sop_world::facade_shade::Vertex>() as u64
    );
    fn send(r: &mut sop_render::Renderer) {
        fn is_send(_: impl Send) {}
        is_send(r.prepare_foot_shade());
    }
    let _ = send;
}
