//! The actual correctness example's shader must validate before root runs a GPU.
use wgpu::naga;
#[test]
fn qualification_hash_compute_is_valid_wgsl() {
    let source = format!(
        "{}\n{}\n{}",
        sop_render::sky_textures::WGSL,
        sop_render::sky_composition::WGSL,
        include_str!("../../../shaders/sky_hash_probe.wgsl")
    );
    let module = naga::front::wgsl::parse_str(&source).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    let entry = module
        .entry_points
        .iter()
        .find(|e| e.name == "main")
        .unwrap();
    assert_eq!(entry.stage, naga::ShaderStage::Compute);
    assert_eq!(entry.workgroup_size, [64, 1, 1]);
}
