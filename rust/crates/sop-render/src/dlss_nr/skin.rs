//! Velocity for the near, fully skinned characters. Reuse the game's resident
//! vertex and index buffers. Keep only the pose from the last rendered frame.
use super::Renderer;
use sop_world::models::avatar::AvatarBodyUniform;
use wgpu::*;

const SHADER: &str = include_str!("../../../../shaders/dlss_nr_skin.wgsl");
const MAX: usize = 32;
#[repr(C)]
#[derive(bytemuck::Pod, bytemuck::Zeroable, Clone, Copy)]
struct Pose {
    vp: [[f32; 4]; 4],
    body: AvatarBodyUniform,
}
const BYTES: usize = 2 * std::mem::size_of::<Pose>();
const STRIDE: usize = BYTES.next_multiple_of(256);
const _: () = assert!(std::mem::size_of::<Pose>() == 5328);
pub(super) const GPU: u64 = (MAX * STRIDE) as u64;
pub(super) const CPU: usize = MAX
    * (STRIDE + 2 * std::mem::size_of::<Last>() + std::mem::size_of::<Draw>())
    + std::mem::size_of::<AvatarBodyUniform>();

pub(crate) struct Body<'a> {
    pub id: u64,
    pub pose: &'a AvatarBodyUniform,
    pub vertices: &'a Buffer,
    pub indices: &'a Buffer,
}
struct Last {
    id: u64,
    mesh: u64,
    pose: Pose,
}
struct Draw {
    vertices: Buffer,
    indices: Buffer,
}
pub(super) struct Skin {
    pipeline: RenderPipeline,
    bind: BindGroup,
    buffer: Buffer,
    previous: Vec<Last>,
    current: Vec<Last>,
    draws: Vec<Draw>,
    upload: Vec<u8>,
}
impl Skin {
    pub fn source(msaa: bool) -> String {
        let mut s = super::motion::source_code(msaa);
        s.push_str(SHADER);
        s
    }
    pub fn new(device: &Device, depth: &TextureView) -> Self {
        let multisampled = depth.texture().sample_count() > 1;
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("DLSS NR skin reprojection"),
            source: ShaderSource::Wgsl(Self::source(multisampled).into()),
        });
        let bytes = BufferSize::new(BYTES as u64);
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("DLSS NR skin layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2,
                        multisampled,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::VERTEX,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: bytes,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("DLSS NR skin pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let [vertices, _] = crate::avatar::vertex_layouts();
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("DLSS NR skinned velocity"),
            layout: Some(&pl),
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs_skin"),
                compilation_options: Default::default(),
                buffers: &[Some(vertices)],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs_skin"),
                compilation_options: Default::default(),
                targets: &[TextureFormat::R32Float, TextureFormat::Rg16Float].map(|format| {
                    Some(ColorTargetState {
                        format,
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })
                }),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("DLSS NR skin pose pairs"),
            size: GPU,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: Some("DLSS NR skin bind"),
            layout: &layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(depth),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Buffer(BufferBinding {
                        buffer: &buffer,
                        offset: 0,
                        size: bytes,
                    }),
                },
            ],
        });
        Self {
            pipeline,
            bind,
            buffer,
            previous: Vec::with_capacity(MAX),
            current: Vec::with_capacity(MAX),
            draws: Vec::with_capacity(MAX),
            upload: vec![0; GPU as usize],
        }
    }
    pub fn prepare(
        &mut self,
        r: &Renderer,
        player: Option<&AvatarBodyUniform>,
        vp: [[f32; 4]; 4],
        reset: bool,
    ) {
        let own = r
            .detailed_avatar
            .as_ref()
            .zip(player)
            .filter(|_| r.detailed_avatar_visible && !r.cockpit_self_hidden())
            .map(|(model, pose)| model.nr_body(pose));
        let others = r
            .city_avatars
            .iter()
            .chain(r.police_people.iter().flatten())
            .chain(r.medical_people.iter().flatten())
            .chain(r.refuse_people.iter().flatten())
            .chain(r.fire_people.iter().flatten())
            .flat_map(|b| b.nr_bodies());
        self.pack(own.into_iter().chain(others), vp, reset);
        self.upload(r);
    }
    fn pack<'a>(&mut self, bodies: impl Iterator<Item = Body<'a>>, vp: [[f32; 4]; 4], reset: bool) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if reset {
            self.previous.clear();
        }
        self.current.clear();
        self.draws.clear();
        for body in bodies.take(MAX) {
            // A donor / LOD change must not reuse a different skeleton.
            let mut key = DefaultHasher::new();
            body.vertices.hash(&mut key);
            body.indices.hash(&mut key);
            let mesh = key.finish();
            self.current.push(Last {
                id: body.id,
                mesh,
                pose: Pose {
                    vp,
                    body: *body.pose,
                },
            });
            let Some(last) = self
                .previous
                .iter()
                .find(|p| p.id == body.id && p.mesh == mesh)
            else {
                continue;
            };
            let before = &last.pose.body;
            let position = |p: &AvatarBodyUniform| glam::Vec4::from(p.model[3]);
            if position(body.pose).distance_squared(position(before)) > 64.0
                || bytemuck::bytes_of(body.pose) == bytemuck::bytes_of(before)
            {
                continue;
            }
            // Camera-only movement is already covered by the fullscreen pass.
            let offset = self.draws.len() * STRIDE;
            let (now, old) = self.upload[offset..offset + BYTES].split_at_mut(BYTES / 2);
            now.copy_from_slice(bytemuck::bytes_of(&self.current.last().unwrap().pose));
            old.copy_from_slice(bytemuck::bytes_of(&last.pose));
            self.draws.push(Draw {
                vertices: body.vertices.clone(),
                indices: body.indices.clone(),
            });
        }
        std::mem::swap(&mut self.current, &mut self.previous);
    }
    fn upload(&self, r: &Renderer) {
        if let Some(n) = self.draws.len().checked_sub(1) {
            let bytes = &self.upload[..n * STRIDE + BYTES];
            r.queue.write_buffer(&self.buffer, 0, bytes);
            r.record_upload(bytes.len() as u64, 1);
        }
    }
    pub fn draw(&mut self, pass: &mut RenderPass<'_>) -> usize {
        let n = self.draws.len();
        if n > 0 {
            pass.set_pipeline(&self.pipeline);
            for (i, d) in self.draws.drain(..).enumerate() {
                pass.set_bind_group(0, &self.bind, &[(i * STRIDE) as u32]);
                pass.set_vertex_buffer(0, d.vertices.slice(..));
                pass.set_index_buffer(d.indices.slice(..), IndexFormat::Uint32);
                pass.draw_indexed(0..(d.indices.size() / 4) as u32, 0, 0..1);
            }
        }
        n
    }
}

#[cfg(test)]
impl Skin {
    /// Move only joint 1 on a rigid root. Half the weight is on joint 0.
    /// Draw a second person behind the depth plane to exercise rejection.
    pub(super) fn test_joint(
        &mut self,
        r: &Renderer,
        vp: [[f32; 4]; 4],
        targets: &[TextureView; 2],
    ) {
        use bytemuck::Zeroable;
        use glam::{Mat4, Vec3};
        use sop_world::models::ActorVertex;
        use wgpu::util::{BufferInitDescriptor, DeviceExt};
        let vertices = r.device.create_buffer_init(&BufferInitDescriptor {
            label: None,
            usage: BufferUsages::VERTEX,
            contents: bytemuck::cast_slice(&[[-2., -2., 0.], [2., -2., 0.], [0., 2., 0.]].map(
                |position| ActorVertex {
                    position,
                    joints: [0, 1, 0, 0],
                    weights: [0.5, 0.5, 0., 0.],
                    ..ActorVertex::zeroed()
                },
            )),
        });
        let indices = r.device.create_buffer_init(&BufferInitDescriptor {
            label: None,
            usage: BufferUsages::INDEX,
            contents: bytemuck::cast_slice(&[0u32, 1, 2]),
        });
        let mut pose = AvatarBodyUniform::zeroed();
        pose.model = Mat4::from_translation(Vec3::new(0., 1., -10.)).to_cols_array_2d();
        pose.bones[0] = Mat4::IDENTITY.to_cols_array_2d();
        for first in [true, false] {
            pose.bones[1] = Mat4::from_translation(if first {
                Vec3::new(0., 2., 0.)
            } else {
                Vec3::ZERO
            })
            .to_cols_array_2d();
            let mut hidden = pose;
            hidden.model[3][2] = -12.;
            if first {
                hidden.bones[1] = Mat4::from_translation(Vec3::new(2., 0., 0.)).to_cols_array_2d();
            }
            self.pack(
                [&pose, &hidden]
                    .into_iter()
                    .enumerate()
                    .map(|(i, pose)| Body {
                        id: i as u64,
                        pose,
                        vertices: &vertices,
                        indices: &indices,
                    }),
                vp,
                first,
            );
            assert_eq!(self.draws.len(), if first { 0 } else { 2 });
        }
        self.upload(r);
        let mut encoder = r.device.create_command_encoder(&Default::default());
        {
            let attachments = targets.each_ref().map(|view| {
                Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })
            });
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &attachments,
                ..Default::default()
            });
            assert_eq!(self.draw(&mut pass), 2);
        }
        r.queue.submit([encoder.finish()]);
    }
}
