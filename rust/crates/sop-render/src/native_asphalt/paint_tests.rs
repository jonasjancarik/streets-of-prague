//! Exercise the actual first-instance path against all eight specialized vertices.
use super::*;
use crate::test_device::{dx12, ready};
use sop_world::MaterialFamily::*;

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_paint_widths_match_specialized_draws() {
    let r = dx12();
    let d = &r.device;
    let errors = d.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut code = String::from(
        r#"
 struct Output { @builtin(position) clip:vec4<f32>, @location(0) world:vec3<f32>, @location(1) normal:vec3<f32>, @location(2) color:vec3<f32>, @location(3) view_depth:f32, @location(10) paint_hold:vec4<f32> }
 struct Camera {view_projection:mat4x4<f32>}
 struct Frame {eye:vec4<f32>}
 const camera=Camera(mat4x4<f32>(vec4(1.,0.,0.,0.),vec4(0.,1.,0.,0.),vec4(0.,0.,1.,0.),vec4(0.,0.,0.,1.)));
 const asphalt_frame=Frame(vec4(0.,0.,0.,4.));
 @fragment fn fs(i:Output)->@location(0) vec4<f32>{return vec4(i.color,1.);}
 "#,
    );
    code.push_str(
        include_str!("../../../../shaders/court_paint.wgsl")
            .split_once("fn paint_colour")
            .unwrap()
            .0,
    );
    let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(code.into()),
    });
    let size = wgpu::Extent3d {
        width: 64,
        height: 64,
        depth_or_array_layers: 1,
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let pipeline = |name: &str| {
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
 label:None,layout:None,vertex:wgpu::VertexState{module:&shader,entry_point:Some(name),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:44,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2]})]},
 fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs"),compilation_options:Default::default(),targets:&[Some(format.into())]}),
 primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None})
    };
    let shared = pipeline("vs_paint");
    let vertices = [[-0.9f32, -0.8], [0.05, -0.8], [-0.9, 0.85]]
        .map(|[x, y]| [x, y, 0.5, 0., 1., 0., 1., 1., 1., 0.08, 0.]);
    let vb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ib = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&[0u32, 1, 2]),
        usage: wgpu::BufferUsages::INDEX,
    });
    const BYTES: usize = 256 * 64;
    let buffer = d.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (16 * BYTES) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = d.create_command_encoder(&Default::default());
    let cases = [
        (CourtPaint, "vs_court"),
        (ZebraPaint, "vs_zebra"),
        (LanePaint, "vs_lane_paint"),
        (ParkingPaint, "vs_parking_paint"),
        (ArrowPaint, "vs_arrow"),
        (HatchPaint,"vs_hatch"),(TaperPaint,"vs_taper"),(CyclePaint,"vs_cycle"),
    ];
    for (i, (family, entry)) in cases.into_iter().enumerate() {
        let old = pipeline(entry);
        let (slot, kind) = material_slot(family);
        assert_eq!(slot, 6);
        for (j, (p, first)) in [(&old, 0), (&shared, kind)].into_iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(p);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..3, 0, first..first + 1);
            drop(pass);
            encoder.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: ((2 * i + j) * BYTES) as u64,
                        bytes_per_row: Some(256),
                        rows_per_image: None,
                    },
                },
                size,
            );
        }
    }
    let submission = r.queue.submit([encoder.finish()]);
    if let Some(error) = ready(errors.pop()) {
        panic!("{error}");
    }
    buffer.map_async(wgpu::MapMode::Read, .., |v| v.unwrap());
    d.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(Duration::from_secs(30)),
    })
    .unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let images: Vec<_> = data.chunks_exact(BYTES).collect();
    for i in 0..8 {
        assert!(images[2 * i].contains(&255));
        assert!(
            images[2 * i] == images[2 * i + 1],
            "width mismatch for {:?}",
            cases[i].0
        );
        for j in 0..i {
            // Both the court and the parking bay use a 12 cm stripe.
            // Every other pair must still have distinct screen coverage.
            let shared_width = matches!(
                (cases[j].0, cases[i].0),
                (CourtPaint, ParkingPaint) | (ParkingPaint, CourtPaint)
            );
            assert_eq!(
                images[2 * j] == images[2 * i],
                shared_width,
                "unexpected coverage for {:?} and {:?}",
                cases[j].0, cases[i].0
            );
        }
    }
}
