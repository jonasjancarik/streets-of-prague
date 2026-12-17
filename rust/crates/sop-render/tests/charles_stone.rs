#[test]
fn charles_stone_and_existing_setts_shaders_and_joint_upload_are_bounded() {
    for code in [
        sop_render::charles_stone::shader().unwrap(),
        sop_render::static_tram::charles_setts_shader().unwrap(),
    ] {
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert_eq!(code.matches("fn source_sun_visibility").count(), 1);
    }
    let retained = (0..11)
        .map(|m| (1024u64 >> m).max(1) * (1024u64 >> m).max(1) * 4)
        .sum::<u64>()
        + 16;
    assert_eq!(retained, 5_592_420);
    let peak = 2 * retained + 1024 * 1024 * 4 + 20;
    assert!(peak <= sop_render::charles_stone::GPU_ALLOWANCE_BYTES);
    let arch_retained = 12_281_592;
    let statue_retained = 13_039_188;
    // The three paid banks, with both old/new owners and the largest of their
    // sequential Queue uploads. Shared GRIT/setts textures remain paid once.
    let joint = 2 * (retained + arch_retained + statue_retained) + 2048 * 1024 * 4 + 128;
    assert!(
        joint
            <= sop_render::charles_stone::GPU_ALLOWANCE_BYTES
                + sop_render::charles_arches::GPU_ALLOWANCE_BYTES
                + sop_render::charles_statues::GPU_ALLOWANCE_BYTES
    );
    println!(
        "CHARLES_STONE retained={retained} old_new_queue={peak} three_family_overlap={joint} reserve={} CPU={} prepare={}",
        sop_render::charles_stone::GPU_ALLOWANCE_BYTES,
        sop_render::charles_stone::CPU_ALLOWANCE_BYTES,
        sop_render::charles_stone::PREPARATION_BYTES
    );
}
