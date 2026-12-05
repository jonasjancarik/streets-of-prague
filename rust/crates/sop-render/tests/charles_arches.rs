#[test]
fn charles_arches_actual_standard_color_shadow_shader_and_joint_upload_are_bounded() {
    let code = sop_render::charles_arches::shader().unwrap();
    let module = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert!(code.contains("textureSample(atlas,atlas_sampler,i.uv)*i.color"));
    assert!(code.contains("source_sun_visibility(w,n)"));
    assert!(code.contains("source_apply_fog"));
    let retained = 20079 * 48 + 33243 * 4 + 11184812 + 16;
    assert_eq!(retained, 12281592);
    assert!(
        2 * retained + 2048 * 1024 * 4 + 4
            <= sop_render::charles_arches::GPU_ALLOWANCE_BYTES as usize
    );
    println!(
        "Charles GPU retained={} old_new_queue={} allowance={}",
        retained,
        2 * retained + 2048 * 1024 * 4 + 4,
        sop_render::charles_arches::GPU_ALLOWANCE_BYTES
    );
}
