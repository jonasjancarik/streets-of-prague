use sop_world::{
    chunks::Chunk,
    streaming::{Ticket, TileId},
};
use std::time::{Duration, Instant};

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

fn frame(r: &crate::Renderer, reuses: u64) -> Vec<u8> {
    let errors = r.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let texture = r.texture(64, 64, false);
    let depth = r.texture(64, 64, true);
    let stats = r.draw_projected_frame(
        &texture.create_view(&Default::default()),
        &depth.create_view(&Default::default()),
        crate::CameraUniform {
            view_projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            eye: [0., 0., 2., 1.],
        },
        64,
        64,
        None,
    );
    assert_eq!(stats.world_draws, if reuses == 0 { 5 } else { 4 });
    assert_eq!(stats.world_draws_merged, u64::from(reuses != 0));
    assert_eq!(stats.world_culled, 1);
    assert_eq!(stats.world_stream_reuses, reuses);
    let data = readback(r, &texture);
    assert!(ready(errors.pop()).is_none());
    data
}

fn readback(r: &crate::Renderer, texture: &wgpu::Texture) -> Vec<u8> {
    let size = 64 * 256;
    let buffer = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());

    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            aspect: if texture.format() == wgpu::TextureFormat::Depth32Float {
                wgpu::TextureAspect::DepthOnly
            } else {
                wgpu::TextureAspect::All
            },
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(64),
            },
        },
        texture.size(),
    );
    let submission = r.queue.submit([encoder.finish()]);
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
}
// The colour fixture immediately before this pass wrote the identity
// matrix into the same camera. Compare the entire depth target including
// the culled chunk, pipeline change and final switch to a different run.
fn sun_depth(r: &crate::Renderer, shared: bool) -> Vec<u8> {
    let errors = r.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut kit = crate::sun_shadows::Static::new(r);
    kit.reuse_world_streams = shared;
    let depth = r.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = depth.create_view(&Default::default());
    let mut encoder = r.device.create_command_encoder(&Default::default());
    let mut stats = crate::diagnostics::DrawStats::default();
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &r.bind, &[]);
        for page in r.pages.values() {
            page.draw_sun_shadow(
                &mut pass,
                &kit,
                glam::Mat4::IDENTITY.to_cols_array_2d(),
                (false, false),
                true,
                &mut stats,
            );
        }
    }
    assert_eq!(stats.sun_shadow_world_draws, 5);
    assert_eq!(stats.sun_shadow_triangles, 5);
    assert_eq!(stats.sun_shadow_stream_reuses, if shared { 3 } else { 0 });
    r.queue.submit([encoder.finish()]);
    let data = readback(r, &depth);
    assert!(ready(errors.pop()).is_none());
    assert!(data.chunks_exact(4).any(|p| p == 0.5f32.to_le_bytes()));
    data
}

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_shared_chunk_streams_match_local_slices() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12;
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(descriptor);
    let mut r = ready(crate::Renderer::new(
        &instance,
        None,
        &sop_world::Mesh::default(),
        crate::Profile::Native,
    ))
    .unwrap();
    assert_ne!(r.adapter.get_info().device_type, wgpu::DeviceType::Cpu);

    ready(r.prepare_streaming()).unwrap();
    let ticket = Ticket {
        tile: TileId(0, 0),
        generation: 1,
    };
    let triangle = |x: f32, color, double_sided| Chunk {
        vertices: [[x - 0.2, -0.5, 0.5], [x + 0.2, -0.5, 0.5], [x, 0.5, 0.5]]
            .map(|position| sop_world::Vertex {
                position,
                normal: [0., 1., 0.],
                color,
                uv: [0.; 2],
            })
            .to_vec(),
        indices: vec![0, 1, 2],
        bounds: [[x - 0.2, -0.5, 0.5], [x + 0.2, 0.5, 0.5]],
        double_sided,
        visibility: Default::default(),
        material: sop_world::MaterialFamily::FlatLit,
        role: Default::default(),
    };
    let chunks = [
        triangle(-0.75, [1., 0., 0.], true),
        triangle(5., [1.; 3], true),
        // Same material across a gap, then a state change, then two
        // contiguous compatible ranges that should become one draw.
        triangle(-0.38, [0., 1., 0.], true),
        triangle(0., [0., 0., 1.], false),
        triangle(0.38, [1., 0., 1.], false),
        triangle(0.75, [1., 1., 0.], false),
    ];
    // The last draw must switch buffers even with no change of pipeline.
    let mut budget = chunks[0].bytes() * 5;
    assert_eq!(
        r.upload_primary_batch(ticket, &chunks, &[], 0, &mut budget)
            .unwrap(),
        5
    );
    budget = chunks[5].bytes();
    assert_eq!(
        r.upload_primary_batch(ticket, &chunks, &[], 5, &mut budget)
            .unwrap(),
        1
    );
    r.commit_tile(ticket);
    let packed = frame(&r, 3);
    let shared_depth = sun_depth(&r, true);
    let direct_depth = sun_depth(&r, false);
    assert!(
        shared_depth == direct_depth,
        "packed and direct sun caster depth"
    );
    for chunk in &mut r.pages.get_mut(&ticket).unwrap().chunks {
        let super::Storage::Run(_, span) = &mut chunk.storage else {
            panic!("expected packed upload")
        };
        span.shared = false;
    }
    let local = frame(&r, 0);
    assert!(packed == local);
    let colors = local
        .chunks_exact(4)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(colors.len(), 6);

    // Independent buffers preserve the original unadjusted local indices.
    // Compare the actual DX12 image and shadow depth byte for byte.
    r.retire_tile(ticket);
    for chunk in &chunks {
        r.stage_chunk(ticket, chunk, false).unwrap();
    }
    r.commit_tile(ticket);
    assert!(frame(&r, 0) == packed);
    assert!(sun_depth(&r, false) == shared_depth);

    use sop_world::render_roles::Role::*;
    let page = r.pages.get_mut(&ticket).unwrap();
    // Publishing a replacement must also forget roles that disappeared.
    for roles in [
        [GroundBase, StepWall, GroundBase, StonePanel, GroundCourtPaint, StepWall],
        [Opaque, GroundCourtPaint, StepWall, GroundCourtPaint, GroundCourtPaint, Opaque],
    ] {
        for (c, role) in page.chunks.iter_mut().zip(roles) {
            c.role = role;
        }
        page.publish();
        for role in [GroundBase, StepWall, StonePanel, GroundCourtPaint, Opaque] {
            let expected = roles.iter().enumerate().filter(|(_, r)| **r == role).map(|(i, _)| i);
            assert!(page.role_chunks(role).map(|(i, c)| {
                assert!(std::ptr::eq(c, &page.chunks[i]));
                i
            }).eq(expected));
        }
    }
}
