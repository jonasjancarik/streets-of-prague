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

// Exercise production WGSL on the device. Each strip uses the same local
// material coordinates and a real eight-blow layout. No game actors involved.
const STAGES: &str = r#"
struct Sample {
 @builtin(position) clip:vec4<f32>,
 @location(0) hit:vec4<f32>,
}
@vertex fn vs_main(@builtin(vertex_index) i:u32,@builtin(instance_index) index:u32)->Sample{
 let ndc=vec2(f32((i<<1u)&2u)*2.-1., f32(i&2u)*2.-1.);
 let p=vec3(1.,1.,0.);
 let normal=select(vec3(0.,0.,1.),vec3(1.,0.,0.),index==3u);
 let painted=select(0.,1.,index==4u);
 let colour=select(vec3(.01,.02,.03),vec3(.3),index==5u);
 return Sample(vec4(ndc,.25,1.),impact_vertex(p,normal,colour,painted,dent_move(p,index),false,index));
}
@fragment fn fs_main(input:Sample)->@location(0) vec4<f32>{
 let p=vec3(input.clip.xy/16.,input.clip.x/16.);
 let hit=impact_finish(vec3(.2,.3,.4),p,input.hit,true);
 return vec4(hit.rgb,impact_alpha(.7,hit.a));
}
"#;

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_impact_materials_follow_the_live_blow_rows() {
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
    let output = texture(
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::COPY_SRC,
    );
    let view = output.create_view(&Default::default());
    use crate::city_cars::{Packed, Tagged, impacts};
    const BYTES: usize = 64 * 256;
    let read = |far: bool, lamps: bool| {
        let wgsl = if far {
            impacts::blow_shader().unwrap()
        } else {
            super::WGSL.into()
        };
        let stages = if lamps {
            // Encode the response of all four lamps in pixel channels.
            // Every pair of rows repeats 128 states. Include high row IDs,
            // ordinary pages, pristine/burnt sentinels and damaged wrecks.
            STAGES.replace(
                "return vec4(hit.rgb,impact_alpha(.7,hit.a));",
                r#"
 let flags = u32(input.clip.x) + 64u*(u32(input.clip.y)%2u);
 let kind = u32(input.clip.y)/2u;
 var word=f32(2048u+flags);
 if kind==1u {word=bitcast<f32>(0x47ffff00u+flags);}
 if kind==2u {word=2.;}
 if kind==3u {word=bitcast<f32>(0x47ffff80u);}
 if kind==4u {word=1.;}
 let w=word;
 if (kind==1u || kind==3u) && (far_flags(w)>>8u)!=7u {return vec4(0.);}
 return (vec4(far_lamp(2.,w),far_lamp(4.,w),far_lamp(6.,w),far_lamp(8.,w))+1.)*.4;
"#,
            )
        } else if far {
            STAGES.replace(
                "dent_move(p,index),false,index",
                "dent_move(p,index+14u),false,index+14u",
            )
        } else {
            STAGES.into()
        };
        let source = format!("{}\n{}", wgsl.replace("@group(1)", "@group(0)"), stages);
        let mut old = impacts::Bank::new(device, impacts::Bank::allocate(1024).unwrap(), None);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&old.layout)],
            immediate_size: 0,
        });
        let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let targets = [Some(wgpu::ColorTargetState::from(
            wgpu::TextureFormat::Rgba8Unorm,
        ))];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: far.then_some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let bank = [0., 0.17, 0.31, 0.31, 0.31, 0.31].map(|depth| {
            let mut dents = super::Dents::default();
            dents.rows[0] = [[1., 1., 0., 0.6], [-1., 0., 0., depth]];
            dents
        });
        let blows = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&bank),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let bind = if far {
            let mut scratch = [Tagged {
                class: 0,
                visible: true,
                packed: Packed {
                    model: [[0.; 4]; 4],
                    paint: [1.; 4],
                },
            }; 20];
            let entries = || (0usize..20).map(|i| (i, &bank[i.saturating_sub(14)]));
            assert_eq!(old.publish(&r.queue, &mut scratch, entries()), 8192);
            let mut grown = impacts::Bank::new(
                device,
                impacts::Bank::allocate(2590).unwrap(),
                Some(old.layout.clone()),
            );
            grown.grow_from(&old, &r.queue);
            assert_eq!(grown.publish(&r.queue, &mut scratch, entries()), 0);
            grown.bind
        } else {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 2,
                    resource: blows.as_entire_binding(),
                }],
            })
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (6 * BYTES) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        for i in 0..bank.len() {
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
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, i as u32..i as u32 + 1);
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

        data
    };
    let data = read(false, false);
    let far = read(true, false);
    let lights = read(true, true);
    for kind in 0..5 {
        for flags in 0..128 {
            let at = (kind * 128 + flags) * 4;
            for lamp in 0..4 {
                let lit = if kind >= 2 {
                    0.
                } else if flags & (1 << lamp) != 0 {
                    -1.
                } else if lamp < 2 {
                    ((flags >> 4) & 1) as f64
                } else if flags & 64 != 0 {
                    1.5
                } else if flags & 32 != 0 {
                    0.45
                } else {
                    0.
                };
                let expected = (lit + 1.) * 102.;
                assert!(
                    (f64::from(lights[at + lamp]) - expected).abs() <= 0.51,
                    "far lamp {lamp} state {flags} page {kind}"
                );
            }
        }
    }
    assert!(
        data == far,
        "far texture across row boundary and growth must match near storage"
    );
    if let Some(error) = ready(errors.pop()) {
        panic!("{error}");
    }
    let frames: Vec<_> = data.chunks_exact(BYTES).collect();
    let alpha = |index: usize| frames[index].chunks_exact(4).map(|p| p[3]);
    assert!(alpha(0).all(|a| (178..=179).contains(&a)));
    assert_eq!(frames[0], frames[1], "glass below threshold");
    assert_eq!(frames[0], frames[5], "unpainted trim");
    assert!(
        alpha(2).any(|a| a == 0) && alpha(2).any(|a| a > 200),
        "tempered holes and frost"
    );
    assert!(
        alpha(3).all(|a| a >= 178) && alpha(3).any(|a| a > 179),
        "laminated glass stays in"
    );
    assert!(alpha(4).eq(alpha(0)));
    assert_ne!(frames[4], frames[0], "paint scraped at displaced vertices");
}
