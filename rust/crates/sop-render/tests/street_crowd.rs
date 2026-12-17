#![cfg(not(target_arch = "wasm32"))]
use anyhow::Result;
use sop_render::{
    simple_people::middle::{Selection, atlas_pixels, shader},
    source_scene::SourceProfile,
};
use sop_world::models::avatar::middle::Atlas;
#[test]
fn actual_crowd_rows_and_shaders() -> Result<()> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/rocketbox/crowd.bin.gz");
    let cloth = std::fs::read(path.with_file_name("crowd.webp"))?;
    assert_eq!(atlas_pixels(&cloth)?.len(), 5592404);
    let bytes = std::fs::read(path)?;
    let atlas = Atlas::decode(&bytes)?;
    assert_eq!(atlas.members.len(), 14);
    // Independent little-endian row reconstruction from the shipped file.
    assert_eq!(
        sop_world::asset_hash::sha256(&atlas.texels),
        sop_world::asset_hash::digest(
            b"ea56bd2951e91f995e9675f4084cecdf8e1d8fa023bf10529a52446b5cda11da"
        )
    );
    assert_eq!(
        atlas.texels.len(),
        atlas.width as usize * atlas.height as usize * 8
    );
    assert!(Atlas::decode(&bytes[..bytes.len() / 2]).is_err());
    for profile in [
        SourceProfile::BaseLightingNoPost,
        SourceProfile::BaseLightingAtmosphereNoPost,
    ] {
        let code = shader(profile)?;
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .map_err(|e| anyhow::anyhow!(e.emit_to_string(&code)))?;
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    }
    let camera = sop_core::Camera {
        eye: [0., 1.7, 0.],
        target: [0., 1.7, -1.],
        up: [0., 1., 0.],
        fov: 60.,
        near: 0.1,
    };
    let mut cohort = Selection::default();
    cohort.bind(true, 1.);
    let offer = |s: &mut Selection, z: f32| {
        s.offer(
            glam::Mat4::from_translation(glam::Vec3::new(0., 0., z)).to_cols_array_2d(),
            1,
            1,
            Default::default(),
            None,
        )
    };
    cohort.finish(camera, 0.1, true, 12, 22.);
    cohort.begin();
    assert!(!offer(&mut cohort, 5.));
    for n in 1..=25 {
        assert_eq!(offer(&mut cohort, -(n as f32)), n <= 24);
    }
    cohort.finish(camera, 0.1, true, 12, 22.);
    cohort.begin();
    assert!(!offer(&mut cohort, -25.));
    assert!(offer(&mut cohort, -24.));
    cohort.finish(camera, 0.1, false, 12, 22.);
    assert_eq!(cohort.visible(), 0);
    cohort.finish(camera, 0.1, true, 12, 22.);
    cohort.reset();
    assert!(!offer(&mut cohort, -1.));
    Ok(())
}
