use anyhow::Result;
#[test]
fn actual_source_fence_view_shader_and_season_inputs() -> Result<()> {
    let code = sop_render::mapped_fences::shader()?;
    let module = wgpu::naga::front::wgsl::parse_str(&code)
        .map_err(|e| anyhow::anyhow!(e.emit_to_string(&code)))?;
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let source = sop_core::weather::Conditions::default();
    for day in [1., 106., 196., 309., 365.] {
        for (street, detail) in [(false, false), (true, true), (false, true)] {
            sop_render::mapped_fences::Input::from_source(day, source, 12., street, detail)?;
        }
    }
    assert!(
        sop_render::mapped_fences::Input::from_source(f64::NAN, source, 12., true, true).is_err()
    );
    assert!(
        sop_render::mapped_fences::Input::from_source(196., source, f64::INFINITY, true, true)
            .is_err()
    );
    Ok(())
}
#[test]
fn actual_photographed_fences_and_hedges_share_bounded_original_atlases() -> Result<()> {
    use sop_render::mapped_fences::assets::{FILES, Prepared};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let files = FILES.map(|(name, _, _, _)| std::fs::read(root.join(name)).unwrap());
    let source = Prepared::decode([&files[0], &files[1], &files[2]])?;
    assert!(source.gpu_bytes > 15_029_572 && source.gpu_bytes < 16 * 1024 * 1024);
    assert!(source.retained_bytes() < 16 * 1024 * 1024);
    let mut corrupt = files[1].clone();
    corrupt[100] ^= 1;
    assert!(Prepared::decode([&files[0], &corrupt, &files[2]]).is_err());
    Ok(())
}
