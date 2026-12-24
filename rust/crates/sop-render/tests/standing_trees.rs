use anyhow::Result;
#[test]
fn canonical_source_tree_shapes_images_and_shader() -> Result<()> {
    let bank = sop_world::models::standing_trees::PreparedTrees::prepare()?;
    assert_eq!(bank.vertices().len(), 29024);
    assert_eq!(bank.indices().len(), 54378);
    assert_eq!(bank.parts().len(), 15);
    assert!(bank.retained_bytes() < 3400 * 1024);
    let pixels = sop_render::standing_trees::assets::Prepared::decode()?;
    assert_eq!(pixels.leaves.len() + pixels.bark.len(), 9 * 1024 * 1024);
    assert!(pixels.leaves.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    assert!(pixels.leaves.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
    let code = sop_render::standing_trees::shader()?;
    let module = wgpu::naga::front::wgsl::parse_str(&code)
        .map_err(|e| anyhow::anyhow!(e.emit_to_string(&code)))?;
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok(())
}
