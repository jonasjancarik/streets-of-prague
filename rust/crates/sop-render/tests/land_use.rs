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
    for name in ["vs_land_road","fs_land_cut","vs_street_depth","fs_ground_depth","vs_step_wall","fs_wall_back","fs_step_wall"] { assert!(module.entry_points.iter().any(|e|e.name==name)); }
    assert!(code.contains("normal=land_tilt(i.world,normalize(normal),finish.a)"));
    for (offset, spec) in sop_world::land_use::ROAD_FINISHES.iter().enumerate() {
        let (family, colour) = sop_world::land_use::road_finish(spec.name).unwrap();
        // Slot 33 belongs to the legacy bridge. The lawn uses the next free slot.
        assert_eq!(family.index(), [30,31,32,53][offset]);
        assert_eq!(colour, spec.colour());
        assert_eq!(spec.laid(), spec.name == "path");
    }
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

#[test]
fn actual_zebra_tactile_shader_and_append_only_material_contract()->Result<()>{
 let code=sop_render::native_asphalt::shader()?;let module=wgpu::naga::front::wgsl::parse_str(&code).map_err(|e|anyhow::anyhow!(e.emit_to_string(&code)))?;wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::all()).validate(&module).map_err(|e|anyhow::anyhow!("{e:?}"))?;
 for name in ["vs_court","vs_zebra","vs_tactile","fs_court","fs_tactile_studs","fs_tactile_ribs"]{assert!(module.entry_points.iter().any(|e|e.name==name),"missing actual shader {name}");}assert_eq!(sop_world::MaterialFamily::CourtPaint.index(),21);assert_eq!(sop_world::MaterialFamily::ZebraPaint.index(),22);assert_eq!(sop_world::MaterialFamily::TactileStuds.index(),23);assert_eq!(sop_world::MaterialFamily::TactileRibs.index(),24);assert_eq!(std::mem::size_of::<sop_world::Vertex>(),44);Ok(())
}
#[test]
fn actual_lane_parking_arrow_shader_and_old_tags_remain_complete()->Result<()>{
 let code=sop_render::native_asphalt::shader()?;let module=wgpu::naga::front::wgsl::parse_str(&code).map_err(|e|anyhow::anyhow!(e.emit_to_string(&code)))?;wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::all()).validate(&module).map_err(|e|anyhow::anyhow!("{e:?}"))?;
 for name in ["vs_lane_paint","vs_parking_paint","vs_arrow","vs_court","vs_zebra","fs_court"]{assert!(module.entry_points.iter().any(|e|e.name==name));}assert_eq!(sop_world::MaterialFamily::LanePaint.index(),25);assert_eq!(sop_world::MaterialFamily::ParkingPaint.index(),26);assert_eq!(sop_world::MaterialFamily::ArrowPaint.index(),27);assert_eq!(sop_world::MaterialFamily::TactileRibs.index(),24);assert_eq!(std::mem::size_of::<sop_world::Vertex>(),44);const{assert!(sop_render::land_use::ROAD_PAINT_COORDINATOR_CPU_BYTES>0);};Ok(())
}
