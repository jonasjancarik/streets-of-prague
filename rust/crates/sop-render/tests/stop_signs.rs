use sop_render::stop_signs::plan;
use sop_world::{
    asset_hash::sha256,
    models::stop_signs::{Expected, PreparedStopSigns},
    timetables::buses::{Routes, Stops},
};

#[test]
#[ignore = "requires explicit authentic Canvas cache and source bus catalog; no device"]
fn actual_194_complete_preparation_accounts_for_all_retained_mips_and_fixed_pose_capacity() {
    let bytes = std::fs::read(std::env::var_os("SOP_STOP_SIGNS_CACHE").unwrap()).unwrap();
    let raw = std::fs::read(std::env::var_os("SOP_STOP_SIGNS_BUSES").unwrap()).unwrap();
    let routes = Routes::decode(&raw).unwrap();
    let stops = Stops::prepare(&routes);
    let source = PreparedStopSigns::decode(
        &bytes,
        Expected {
            catalog_sha256: sha256(&raw),
            routes: &routes,
            stops: &stops,
        },
    )
    .unwrap();
    let limits = wgpu::Limits::default();
    let p = plan(&source, &limits).unwrap();
    assert_eq!(p.retained_buffers, 19_056);
    assert_eq!(p.retained_textures, 3_582_600);
    assert_eq!(p.uploaded_base_bytes, 2_686_976);
    assert_eq!(p.mip_passes, 34);
    assert_eq!(p.temporary_uniform_bytes, 16);
    for kind in 0..5 {
        let mut bad = limits.clone();
        match kind {
            0 => bad.max_texture_array_layers = 1,
            1 => bad.max_texture_dimension_2d = 512,
            2 => bad.max_storage_buffer_binding_size = 447,
            3 => bad.max_vertex_buffer_array_stride = 44,
            _ => bad.max_uniform_buffers_per_shader_stage = 3,
        }
        assert!(plan(&source, &bad).is_err());
    }
}
