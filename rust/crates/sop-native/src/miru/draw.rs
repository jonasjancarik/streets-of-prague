use super::mesh::Mesh;
use glam::{Mat4, Vec3};
use wgpu::{util::DeviceExt, *};
pub struct Draw {
    pipeline: RenderPipeline,
    vertices: Buffer,
    count: u32,
    uniform: Buffer,
    bind: BindGroup,
    depth: Option<([u32; 2], TextureView)>,
}
pub struct View {
    pub p: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub top: bool,
    pub time: f32,
}
impl Draw {
    pub fn new(device: &Device, format: TextureFormat, mesh: Mesh) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Míru"),
            source: ShaderSource::Wgsl(include_str!("station.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Míru"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: 28,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32],
                })],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let vertices = device.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&mesh.0),
            usage: BufferUsages::VERTEX,
        });
        let uniform = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 96,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            vertices,
            count: mesh.0.len() as u32,
            uniform,
            bind,
            depth: None,
        }
    }
    pub fn render(
        &mut self,
        device: &Device,
        queue: &Queue,
        out: &TextureView,
        size: [u32; 2],
        v: &View,
    ) {
        let [w, h] = size;
        let aspect = w as f32 / h as f32;
        let vp = if v.top {
            Mat4::orthographic_rh(-19. * aspect, 19. * aspect, -19., 19., 0.1, 150.)
                * Mat4::look_to_rh(v.p + Vec3::Z * 70., -Vec3::Z, Vec3::Y)
        } else {
            let dir = Vec3::new(
                v.yaw.cos() * v.pitch.cos(),
                v.yaw.sin() * v.pitch.cos(),
                v.pitch.sin(),
            );
            Mat4::perspective_rh(1.23, aspect, 0.045, 180.)
                * Mat4::look_to_rh(v.p + Vec3::Z * 1.65, dir, Vec3::Z)
        };
        let mut data = [0f32; 24];
        data[..16].copy_from_slice(&vp.to_cols_array());
        data[16..].copy_from_slice(&[
            v.p.x,
            v.p.y,
            v.p.z,
            v.top as u8 as f32,
            v.time,
            v.yaw,
            0.,
            0.,
        ]);
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        if self.depth.as_ref().map(|d| d.0) != Some(size) {
            self.depth = Some((
                size,
                device
                    .create_texture(&TextureDescriptor {
                        label: None,
                        size: Extent3d {
                            width: w,
                            height: h,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format: TextureFormat::Depth32Float,
                        usage: TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    })
                    .create_view(&Default::default()),
            ));
        }
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: out,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color {
                            r: 0.045,
                            g: 0.07,
                            b: 0.09,
                            a: 1.,
                        }),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth.as_ref().unwrap().1,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..self.count, 0..1);
        }
        queue.submit([enc.finish()]);
    }
}
