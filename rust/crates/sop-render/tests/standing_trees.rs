use anyhow::Result;
#[test]
fn canonical_source_tree_shapes_images_and_shader() -> Result<()> {
    let bank = sop_world::models::standing_trees::PreparedTrees::prepare()?;
    assert_eq!(bank.vertices().len(), 5869);
    assert_eq!(bank.indices().len(), 16464);
    assert_eq!(bank.parts().len(), 10);
    assert!(bank.retained_bytes() < 1024 * 1024);
    let public = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let leaves = std::fs::read(public.join("street-trees.webp"))?;
    let bark = std::fs::read(public.join("bark.webp"))?;
    let pixels = sop_render::standing_trees::assets::Prepared::decode(&leaves, &bark)?;
    assert_eq!(pixels.leaves.len() + pixels.bark.len(), 4 * 1024 * 1024);
    assert!(pixels.leaves.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    assert!(pixels.leaves.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
    let mut corrupt = leaves;
    corrupt[64] ^= 1;
    assert!(sop_render::standing_trees::assets::Prepared::decode(&corrupt, &bark).is_err());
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
