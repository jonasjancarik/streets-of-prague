use anyhow::Result;
#[test]
fn actual_land_shader_and_season_inputs() -> Result<()> {
    let code = sop_render::land_use::shader()?;
    let module = wgpu::naga::front::wgsl::parse_str(&code)
        .map_err(|e| anyhow::anyhow!(e.emit_to_string(&code)))?;
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    for day in [1., 106., 196., 309., 365.] {
        sop_render::land_use::Input::from_source(day, None)?;
    }
    assert!(sop_render::land_use::Input::from_source(f64::NAN, None).is_err());
    assert!(sop_render::land_use::Input::from_source(196., Some([1., 2., 3., f32::NAN])).is_err());
    assert_eq!(sop_world::land_use::BASE.rgb, [146, 144, 140]);
    Ok(())
}

#[test]
fn actual_court_shader_preserves_uniformity_and_shared_layout()->Result<()>{
 let code=sop_render::native_asphalt::shader()?;let module=wgpu::naga::front::wgsl::parse_str(&code).map_err(|e|anyhow::anyhow!(e.emit_to_string(&code)))?;
 wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::all()).validate(&module).map_err(|e|anyhow::anyhow!("{e:?}"))?;
 assert!(module.entry_points.iter().any(|p|p.name=="vs_court"));assert!(module.entry_points.iter().any(|p|p.name=="fs_court"));assert_eq!(sop_render::land_use::SPORTS_GPU_BYTES,320);assert_eq!(std::mem::size_of::<sop_world::Vertex>(),44);const {assert!(sop_render::land_use::SPORTS_COORDINATOR_CPU_BYTES>0);};Ok(())
}
