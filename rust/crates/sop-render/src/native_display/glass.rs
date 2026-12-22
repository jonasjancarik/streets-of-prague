//! The glass of the modelled shopfronts and the rooms behind it (rust/shaders/shop_glass.wgsl),
//! drawn over the opaque street from the same facade streams.
use super::*;

pub(super) fn shader() -> String {
    let stage = layers::arrayed(include_str!("../../../../shaders/native_display.wgsl"));
    // The whole stream of shop windows comes through again; all but the modelled ones shrink
    // to a point behind the eye.
    let end = "out.clip=transforms.projection*vec4(out.view_position,1.);return out;";
    assert_eq!(stage.matches(end).count(), 1, "display vertex stage");
    let kept = "out.clip=select(transforms.projection*vec4(out.view_position,1.),vec4(0.,0.,-1.,1.),detail.x<1999.5);return out;";
    let source = [
        stage.replace(end, kept).as_str(),
        include_str!("../../../../shaders/shop_prints.wgsl"),
        include_str!("../../../../shaders/street_mirror.wgsl"),
        include_str!("../../../../shaders/pane_mirror.wgsl"),
        include_str!("../../../../shaders/shop_light.wgsl"),
        include_str!("../../../../shaders/shop_goods.wgsl"),
        include_str!("../../../../shaders/shop_glass.wgsl"),
        crate::native_stone::tags::SHADER,
    ]
    .join("\n");
    crate::sun_shadows::material_shader(&source)
}
#[test]
fn glass_shader_validates() {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(&shader()).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&shader())));
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty()).validate(&module).unwrap();
    let images = module.global_variables.iter().filter(|(_, v)| {
        matches!(module.types[v.ty].inner, wgpu::naga::TypeInner::Image { .. })
    });
    // As many as the shop windows' own shader declares.
    assert!(images.count() <= 17);
}
pub(super) fn layout(device: &wgpu::Device, mut entries: Vec<wgpu::BindGroupLayoutEntry>) -> wgpu::BindGroupLayout {
    layers::entry(&mut entries);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shopfront glass material"),
        entries: &crate::native_stone::tags::layout(entries),
    })
}
pub(super) fn material(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    stone: &ReadyNativeStone,
    filtering: crate::texture_filtering::Filtering,
    [vinyl, fronts, layers, strips]: [&wgpu::TextureView; 4],
    frame: wgpu::BindingResource<'_>,
) -> wgpu::BindGroup {
    let samplers = [
        (2, crate::building_plaster_mips::material_sampler()),
        (3, crate::native_stone::noise_sampler()),
        (5, sampler(false)),
        (7, sampler(true)),
    ]
    .map(|(binding, s)| (binding, device.create_sampler(&filtering.sampler(s))));
    let plaster = stone.plaster_view();
    let tags = crate::native_stone::tags::sampler(device, filtering);
    let mut entries = vec![
        stone.tags.image(),
        stone.tags.relief(),
        crate::native_stone::tags::binding(&tags),
        wgpu::BindGroupEntry { binding: 0, resource: frame },
    ];
    entries.extend(samplers.iter().map(|(binding, s)| wgpu::BindGroupEntry {
        binding: *binding,
        resource: wgpu::BindingResource::Sampler(s),
    }));
    let views = [(1, &plaster), (4, layers), (6, strips), (11, vinyl), (13, fronts)];
    entries.extend(views.map(|(binding, v)| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(v),
    }));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("shopfront glass textures"),
        layout,
        entries: &entries,
    })
}
pub(super) fn pipeline(
    device: &wgpu::Device,
    groups: [&wgpu::BindGroupLayout; 4],
    stone: &ReadyNativeStone,
) -> crate::antialiasing::Pipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shopfront glass groups"),
        bind_group_layouts: &groups.map(Some),
        immediate_size: 0,
    });
    let module = crate::portable_depth::create_with_quality(
        device,
        wgpu::ShaderModuleDescriptor {
            label: Some("shopfront glass"),
            source: wgpu::ShaderSource::Wgsl(shader().into()),
        },
        stone.shadow_quality(),
    );
    let a0 = wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3];
    let a1 = wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
    let over = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    crate::antialiasing::create(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("shopfront glass over the street"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 44,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &a0,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 36,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &a1,
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_shop_glass"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: crate::source_scene::SCENE_FORMAT,
                    blend: Some(wgpu::BlendState { color: over, alpha: over }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                // The room lies where the opaque pass drew its plain stand-in.
                bias: wgpu::DepthBiasState { constant: -2, slope_scale: -1., clamp: 0. },
            }),
            multisample: wgpu::MultisampleState { count: stone.sample_count(), ..Default::default() },
            multiview_mask: None,
            cache: None,
        },
    )
}
