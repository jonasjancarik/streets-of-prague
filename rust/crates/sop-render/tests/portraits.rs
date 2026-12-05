//! Source characters.ts picker portraits: shader validity, the exact GPU
//! invoice and the decode of every actual authored head and large portrait.
use sop_render::portraits::*;

#[test]
fn portrait_shader_validates_and_the_invoice_is_the_agreed_plan() {
    let m = wgpu::naga::front::wgsl::parse_str(include_str!("../../../shaders/portraits.wgsl"))
        .unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    // 1024^2 head atlas + 600x900 large + 128 quads x 64 B, one level each.
    assert_eq!(GPU_BYTES, 4_194_304 + 2_160_000 + 8_192);
    assert_eq!(GPU_BYTES, 6_362_496);
    assert_eq!(std::mem::size_of::<Instance>(), 64);
}

/// Each target format's pipeline: the override resolved as portraits_gpu sets
/// it (1 = sRGB surface encodes, 0 = Source UNORM output, shader OETF), and the
/// specialised fragment stage still validates.
#[test]
fn every_output_format_specialises_with_one_oetf() {
    use wgpu::naga::{self, back::pipeline_constants::process_overrides, valid};
    let module =
        naga::front::wgsl::parse_str(include_str!("../../../shaders/portraits.wgsl")).unwrap();
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .unwrap();
    for format in pipeline_formats(wgpu::TextureFormat::Bgra8UnormSrgb) {
        let value = srgb_output_constant(format);
        assert_eq!(value == 1., format.is_srgb(), "{format:?}");
        let mut constants = naga::back::PipelineConstants::default();
        constants.insert("srgb_output".to_string(), value);
        let (m, _) = process_overrides(
            &module,
            &info,
            Some((naga::ShaderStage::Fragment, "fs_main")),
            &constants,
        )
        .unwrap();
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
            .validate(&m)
            .unwrap();
        let resolved: Vec<_> = m
            .overrides
            .iter()
            .map(|(_, o)| o.init.map(|h| m.global_expressions[h].clone()))
            .collect();
        assert_eq!(
            resolved,
            [Some(naga::Expression::Literal(naga::Literal::Bool(
                value == 1.
            )))],
            "{format:?}"
        );
    }
}

#[test]
fn every_actual_source_portrait_decodes_as_credited() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/portraits/avatars");
    if !root.exists() {
        eprintln!("public portraits absent; decode check skipped");
        return;
    }
    for id in sop_world::models::avatar::CATALOGUE {
        let head = std::fs::read(root.join(format!("{id}-head.webp"))).unwrap();
        let h = decode(Kind::Head, &head).unwrap_or_else(|e| panic!("{id} head: {e:#}"));
        assert_eq!(h.retained_bytes(), HEAD_CPU_BYTES, "{id}");
        let large = std::fs::read(root.join(format!("{id}.webp"))).unwrap();
        let l = decode(Kind::Large, &large).unwrap_or_else(|e| panic!("{id} large: {e:#}"));
        assert_eq!(l.retained_bytes(), LARGE_CPU_BYTES, "{id}");
        assert!(decode(Kind::Head, &large).is_err() && decode(Kind::Large, &head).is_err());
    }
}
