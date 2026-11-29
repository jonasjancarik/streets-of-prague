//! Foreground buffers/bindings retained for the player and occupied vehicle.
use sop_world::models::{ActorVertex, Model};
use wgpu::util::DeviceExt;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Pose {
    pub model: [[f32; 4]; 4],
    pub bones: [[[f32; 4]; 4]; 64],
}
pub struct Actor {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    pub pose: wgpu::Buffer,
    pub bind: wgpu::BindGroup,
}
impl Actor {
    pub fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, model: &Model) -> Self {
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
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("foreground pose"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: pose.as_entire_binding(),
            }],
        });
        Self {
            vertices,
            indices,
            count: model.indices.len() as u32,
            pose,
            bind,
        }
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
