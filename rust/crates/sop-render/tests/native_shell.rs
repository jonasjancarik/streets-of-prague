//! Shader IR validation does not open a graphics adapter.
#[test]
fn shell_uses_window_layout_and_validates_without_gpu() {
    let code = format!(
        "{}\n{}",
        sop_render::native_windows::sun_shader(),
        include_str!("../../../shaders/native_shell.wgsl")
    );
    let m = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&m)
    .unwrap();
    assert!(m.entry_points.iter().any(|e| e.name == "fs_shell"));
}
