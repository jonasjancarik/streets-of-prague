use sop_render::tunnel_materials::{TextureChain, sampler_descriptor};

#[test]
fn shipped_textures_decode_to_complete_bounded_srgb_mip_chains() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let mut bytes = 0;
    for name in ["tunnel-wall.webp", "tunnel-soffit.webp"] {
        let encoded = std::fs::read(root.join(name)).unwrap();
        let texture = TextureChain::decode_webp(&encoded, 2048).unwrap();
        assert_eq!(texture.levels.len(), 11);
        assert_eq!(
            (texture.levels[0].width, texture.levels[0].height),
            (1024, 768)
        );
        assert_eq!(
            (texture.levels[10].width, texture.levels[10].height),
            (1, 1)
        );
        assert_eq!(texture.bytes(), 4_194_300);
        for mip in &texture.levels {
            assert_eq!(mip.rgba.len(), mip.width as usize * mip.height as usize * 4);
            assert!(mip.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        }
        bytes += texture.bytes();
        assert!(TextureChain::decode_webp(&encoded, 512).is_err());
        assert!(TextureChain::decode_webp(&encoded[..100], 2048).is_err());
    }
    assert_eq!(bytes, 8_388_600);
    assert!(TextureChain::decode_webp(&[], 2048).is_err());
    assert!(TextureChain::validate_dimensions(0, 1, 2048).is_err());
    assert!(TextureChain::validate_dimensions(2048, 2048, 2048).is_err());
    assert!(TextureChain::validate_dimensions(u32::MAX, u32::MAX, u32::MAX).is_err());
    assert!(TextureChain::from_rgba(2, 2, vec![0; 4], 2048).is_err());
}

#[test]
fn mips_filter_in_linear_light_at_source_webgpu_texel_centers() {
    // Black/white linear average encodes to188, not the gamma-space128.
    let texture =
        TextureChain::from_rgba(2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255], 2048).unwrap();
    assert_eq!(texture.levels[1].rgba, [188, 188, 188, 255]);
    // Three WebGPU mip passes use bilinear-center sampling, so3→1 reads the
    // middle texel. An area resize would accidentally introduce both red edges.
    let texture = TextureChain::from_rgba(
        1,
        3,
        vec![255, 0, 0, 255, 0, 255, 0, 255, 255, 0, 0, 255],
        2048,
    )
    .unwrap();
    assert_eq!(texture.levels[1].rgba, [0, 255, 0, 255]);
    // One-axis NPOT downsample chooses symmetric bilinear source samples.
    let texture = TextureChain::from_rgba(
        5,
        1,
        vec![
            0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0,
        ],
        2048,
    )
    .unwrap();
    assert_eq!(
        texture.levels[1].rgba,
        [225, 225, 225, 191, 225, 225, 225, 191]
    );
}

#[test]
fn source_material_settings_and_shader_preserve_unlit_uv_color_semantics() {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Material {
        r#type: String,
        color: [f32; 3],
        side: u32,
        visible: bool,
        #[serde(default)]
        color_space: String,
        #[serde(default)]
        wrap_s: u32,
        #[serde(default)]
        wrap_t: u32,
        #[serde(default)]
        min_filter: u32,
        #[serde(default)]
        mag_filter: u32,
        #[serde(default)]
        anisotropy: u16,
        #[serde(default)]
        generate_mipmaps: bool,
        #[serde(default)]
        flip_y: bool,
    }
    #[derive(serde::Deserialize)]
    struct Golden {
        before: std::collections::BTreeMap<String, Material>,
        after: std::collections::BTreeMap<String, Material>,
        hidden: [bool; 2],
    }
    let fixture: Golden = serde_json::from_str(include_str!(
        "../../../tests/fixtures/tunnel-materials.json"
    ))
    .unwrap();
    let sampler = sampler_descriptor();
    for (kind, side) in [("wall", 2), ("soffit", 0)] {
        let before = &fixture.before[kind];
        let after = &fixture.after[kind];
        assert!(!before.visible && after.visible);
        assert_eq!(after.r#type, "MeshBasicMaterial");
        assert_eq!(after.side, side);
        assert_eq!(after.color, [1.; 3]);
        assert_eq!(after.color_space, "srgb");
        assert_eq!((after.wrap_s, after.wrap_t), (1000, 1001));
        assert_eq!((after.min_filter, after.mag_filter), (1008, 1006));
        assert_eq!(after.anisotropy, sampler.anisotropy_clamp);
        assert!(after.generate_mipmaps && after.flip_y);
    }
    assert_eq!(fixture.hidden, [true; 2]);
    assert_eq!(
        sop_render::tunnel_materials::TEXTURE_FORMAT,
        wgpu::TextureFormat::Rgba8UnormSrgb
    );
    assert_eq!(sampler.address_mode_u, wgpu::AddressMode::Repeat);
    assert_eq!(sampler.address_mode_v, wgpu::AddressMode::ClampToEdge);
    assert_eq!(sampler.mag_filter, wgpu::FilterMode::Linear);
    assert_eq!(sampler.min_filter, wgpu::FilterMode::Linear);
    assert_eq!(sampler.mipmap_filter, wgpu::MipmapFilterMode::Linear);
    assert_eq!(sampler.anisotropy_clamp, 4);
    assert_eq!(std::mem::size_of::<sop_world::Vertex>(), 44);
    assert_eq!(std::mem::offset_of!(sop_world::Vertex, uv), 36);
    let layout = sop_render::tunnel_materials::vertex_layout();
    assert_eq!(layout.array_stride, 44);
    assert_eq!(layout.attributes[3].shader_location, 3);
    assert_eq!(layout.attributes[3].offset, 36);
    assert_eq!(layout.attributes[3].format, wgpu::VertexFormat::Float32x2);
    let source = include_str!("../../../shaders/tunnel.wgsl");
    let module = wgpu::naga::front::wgsl::parse_str(source).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert!(source.contains("vec2(uv.x, 1.0 - uv.y)"));
    assert!(source.contains("return textureSample(finish, finish_sampler, in.uv);"));
}

#[test]
fn unsupported_texture_and_filtering_capabilities_fail_explicitly() {
    use sop_render::tunnel_materials::validate_capabilities;
    let format = wgpu::TextureFormatFeatures {
        allowed_usages: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        flags: wgpu::TextureFormatFeatureFlags::FILTERABLE,
    };
    let aniso = wgpu::DownlevelFlags::ANISOTROPIC_FILTERING;
    assert!(validate_capabilities(format, aniso).is_ok());
    assert!(validate_capabilities(format, wgpu::DownlevelFlags::empty()).is_err());
    assert!(
        validate_capabilities(
            wgpu::TextureFormatFeatures {
                flags: wgpu::TextureFormatFeatureFlags::empty(),
                ..format
            },
            aniso
        )
        .is_err()
    );
    assert!(
        validate_capabilities(
            wgpu::TextureFormatFeatures {
                allowed_usages: wgpu::TextureUsages::TEXTURE_BINDING,
                ..format
            },
            aniso
        )
        .is_err()
    );
}
