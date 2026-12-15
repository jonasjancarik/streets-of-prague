use sop_render::{native_finish, native_windows};
#[test]
fn actual_finish_shader_uses_existing_windows_resources_and_source_materials() {
    fn parse(code: &str) -> wgpu::naga::Module {
        let m = wgpu::naga::front::wgsl::parse_str(code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        m
    }
    let code = native_finish::shader();
    let m = parse(&code);
    let old = parse(native_windows::WGSL);
    let windows = parse(&native_windows::sun_shader());
    let bindings = |m: &wgpu::naga::Module| {
        m.global_variables
            .iter()
            .filter_map(|(_, v)| v.binding.as_ref().map(|b| (b.group, b.binding)))
            .collect::<std::collections::BTreeSet<_>>()
    };
    // The production window shader adds the six sun resources to the
    // raw WGSL. No facade-only resource may enter either comparison.
    let mut expected = bindings(&old);
    expected.extend((12..18).map(|binding| (3, binding)));
    assert_eq!(bindings(&windows),expected);
    assert_eq!(
        bindings(&m),
        bindings(&windows),
        "no additional material resources"
    );
    assert!(m.entry_points.iter().any(|e| e.name == "fs_finish"));
    assert!(!m.entry_points.iter().any(|e| e.name == "fs_windows"));
    let source = include_str!("../../../../src/webgpu/buildings.ts").replace(' ', "");
    for colour in [
        ".022,.032,.040",
        ".66,.65,.60",
        ".046,.070,.083",
        ".16,.21,.24",
    ] {
        assert!(source.contains(colour));
        assert!(code.contains(colour));
    }
    assert!(code.contains("kind==10."));
    assert!(code.contains("grime(diffuse,f,"));
    assert!(code.contains("kind==7.||kind==16."));
    assert!(code.contains("window_glow(input,f,b,diffuse"));
    fn send(r: &mut sop_render::Renderer) {
        fn is_send(_: impl Send) {}
        is_send(r.prepare_native_finish());
    }
    let _ = send;
}
