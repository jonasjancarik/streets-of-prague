//! Foreground buffers/bindings retained for the player and occupied vehicle.
use sop_world::models::{ActorVertex, BakedSample, Model, ModelIdentity};
use wgpu::util::DeviceExt;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Pose {
    pub model: [[f32; 4]; 4],
    pub sample: BakedSample,
    pub bones: [[[f32; 4]; 4]; 64],
}
impl Pose {
    /// Match the shader's atlas branch. The retained binding remains full-sized;
    /// baked instances need only their contiguous transform/sample prefix.
    pub fn upload_bytes(&self) -> &[u8] {
        let bytes = bytemuck::bytes_of(self);
        if self.sample.mix[3] > 0.5 {
            &bytes[..std::mem::offset_of!(Self, bones)]
        } else {
            bytes
        }
    }
}
pub struct Actor {
    pub(crate) model_owner: ModelIdentity,
    pub(super) source_actions: bool,
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    pub pose: wgpu::Buffer,
    pub bind: wgpu::BindGroup,
    pub(crate) position_frames: wgpu::Texture,
    pub(crate) normal_frames: wgpu::Texture,
}
impl Actor {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        model: &Model,
    ) -> Self {
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("foreground vertices"),
            contents: bytemuck::cast_slice(&model.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("foreground indices"),
            contents: bytemuck::cast_slice(&model.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let pose = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("foreground pose"),
            size: std::mem::size_of::<Pose>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas = model.baked_actions();
        let (width, rows) = atlas.map_or((1, 1), |a| (a.width, a.rows));
        let upload = |label, frames: &[[f32; 4]]| {
            let size = wgpu::Extent3d {
                width,
                height: rows,
                depth_or_array_layers: 1,
            };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(frames),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 16),
                    rows_per_image: Some(rows),
                },
                size,
            );
            texture
        };
        let position_frames = upload(
            "prepared avatar positions",
            atlas.map_or(&[[0., 0., 0., 1.]], |a| a.positions.as_slice()),
        );
        let normal_frames = upload(
            "prepared avatar normals",
            atlas.map_or(&[[0., 1., 0., 0.]], |a| a.normals.as_slice()),
        );
        let positions = position_frames.create_view(&Default::default());
        let normals = normal_frames.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("foreground pose"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: pose.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&positions),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&normals),
                },
            ],
        });
        Self {
            model_owner: model.identity(),
            source_actions: atlas.is_some(),
            vertices,
            indices,
            count: model.indices.len() as u32,
            pose,
            bind,
            position_frames,
            normal_frames,
        }
    }
    pub fn texture_bytes(&self) -> u64 {
        [&self.position_frames, &self.normal_frames]
            .iter()
            .map(|t| t.width() as u64 * t.height() as u64 * 16)
            .sum()
    }
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Uint32x4,4=>Float32x4];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ActorVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRIBUTES,
        }
    }
}
