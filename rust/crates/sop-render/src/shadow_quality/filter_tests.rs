use std::time::{Duration, Instant};
use wgpu::util::DeviceExt;

fn ready<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Waker};
    let mut f = std::pin::pin!(f);
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Poll::Ready(value) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return value;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
}

const STAGES: &str = r#"
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
  return vec4<f32>(f32((i<<1u)&2u)*2.-1., f32(i&2u)*2.-1., .25, 1.);
}
@fragment fn fs_main(@builtin(position) pos:vec4<f32>)->@location(0) vec4<f32>{
  // 20 cm per texel with the receiver about 28 m behind the caster.
  let p=vec3<f32>((pos.x-32.)*.2,(32.-pos.y)*.2,.27*1399.5);
  return vec4<f32>(vec3<f32>(source_sun_visibility(p,vec3<f32>(0.,0.,-1.))),1.);
}
"#;

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_uniform_filter_matches_specialized_receivers() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12;
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(descriptor);
    let r = ready(crate::Renderer::new(
        &instance,
        None,
        &sop_world::Mesh::default(),
        crate::Profile::Native,
    ))
    .unwrap();
    assert_ne!(r.adapter.get_info().device_type, wgpu::DeviceType::Cpu);

    let device = &r.device;
    let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let size = wgpu::Extent3d {
        width: 64,
        height: 64,
        depth_or_array_layers: 1,
    };
    let texture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
            view_formats: &[],
        })
    };
    let depth = texture(
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let output = texture(
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::COPY_SRC,
    );
    let depth_view = depth.create_view(&Default::default());
    let view = output.create_view(&Default::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        compare: Some(wgpu::CompareFunction::LessEqual),
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let compile = |source: String, caster: bool| {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let targets = [Some(wgpu::ColorTargetState::from(
            wgpu::TextureFormat::Rgba8Unorm,
        ))];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: (!caster).then_some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            primitive: Default::default(),
            depth_stencil: caster.then_some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let source = format!("{}\n{}", crate::sun_shadows::WGSL, STAGES);
    let assembled = |soft| {
        super::soft::adapt(source.clone().into(), soft)
            .unwrap()
            .replace("@group(3)", "@group(0)")
    };
    let dynamic = assembled(false);
    let fixed = |soft| {
        let mut s = assembled(soft);
        let start = s
            .find("if((source_sun_shadow.control.w > 2.5")
            .unwrap();
        let end = start
            + s[start..]
                .find("{return source_sun_visibility_soft")
                .unwrap();
        s.replace_range(start..end, "if(SOURCE_SUN_SOFT_FILTER)");
        s
    };
    let caster = compile(STAGES.split("@fragment").next().unwrap().into(), true);
    let t = Instant::now();
    let high = compile(fixed(false), false);
    let ultra = compile(fixed(true), false);
    let old = t.elapsed();
    let t = Instant::now();
    let shared = compile(dynamic, false);
    let new = t.elapsed();
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&caster);
        pass.set_scissor_rect(0, 0, 32, 64);
        pass.draw(0..3, 0..1);
    }
    const BYTES: usize = 64 * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (7 * BYTES) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let high_mode = crate::sun_shadows::filter_mode(false, true);
    let soft_mode = crate::sun_shadows::filter_mode(true, false);
    for (i, (pipeline, mode)) in [
        (&high, 1.),
        (&ultra, 1.),
        (&shared, high_mode),
        (&shared, soft_mode),
        (&shared, high_mode),
        (&shared, 0.),
        (&shared, 4.),
    ]
    .into_iter()
    .enumerate()
    {
        let control = crate::sun_shadows::Uniform {
            // The filter measures blockers in metres. At identity the half
            // map covers only 1 m, less than the 1.6 m search radius.
            matrix: glam::Mat4::from_scale(glam::Vec3::new(1. / 6.4, 1. / 6.4, 1. / 1399.5))
                .to_cols_array_2d(),
            control: [-0.0004, 0.4, 2. / 64., mode],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&control),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::TextureView(&depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: (i * BYTES) as u64,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            size,
        );
    }
    let submission = r.queue.submit([encoder.finish()]);
    if let Some(error) = ready(errors.pop()) {
        panic!("{error}");
    }
    buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    r.device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap().to_vec();
    buffer.unmap();

    let frames: Vec<_> = data.chunks_exact(BYTES).collect();
    assert!(frames[0] != frames[1]);
    assert!(frames[0].contains(&0) && frames[0].iter().any(|&v| v > 0 && v < 255));
    assert!(frames[0] == frames[2] && frames[1] == frames[3] && frames[0] == frames[4]);
    assert!(frames[5].iter().all(|v| *v == 255));
    for row in frames[6].chunks_exact(64 * 4) {
        let light = |x: usize| row[4 * x];
        assert!((0..16).all(|x| light(x) == 0));
        assert!((16..48).any(|x| (1..255).contains(&light(x))));
        assert!((48..64).all(|x| light(x) == 255));
    }
    eprintln!(
        "DX12 High, Ultra, High {BYTES} bytes per frame exact. Two fixed compiles {old:?}, shared {new:?}"
    );
}
