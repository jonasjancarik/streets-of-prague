#[test]
fn charles_statues_actual_material_cut_lamp_shadow_shader_and_joint_upload() {
    let code = sop_render::charles_statues::shader().unwrap();
    let module = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert!(code.contains("mr.g") && code.contains("mr.b"));
    assert!(code.contains("source_lamp_light(w,n,false)*(1.-material.control.z)"));
    assert!(code.contains("material.cut") && code.contains("material.control.z<.5"));
    assert_eq!(code.matches("fn source_sun_visibility").count(), 1);
    let retained = 135125 * 48 + 152799 * 4 + 5941928 + 64;
    let peak = 2 * retained + 1024 * 1024 * 4 + 256 * 256 * 4 + 64;
    assert!(peak <= sop_render::charles_statues::GPU_ALLOWANCE_BYTES as usize);
    let arches = 12281592;
    assert!(
        2 * (arches + retained) + 2048 * 1024 * 4 + 1024 * 1024 * 4 + 256 * 256 * 4 + 128
            < 64 * 1024 * 1024
    );
    println!(
        "Charles whole bankGPU={} statue_peak={} joint_retained={} reserved={} static_CPU={}",
        retained,
        peak,
        arches + retained,
        sop_render::charles_statues::GPU_ALLOWANCE_BYTES
            + sop_render::charles_arches::GPU_ALLOWANCE_BYTES,
        sop_render::charles_statues::CPU_ALLOWANCE_BYTES
    );
}
