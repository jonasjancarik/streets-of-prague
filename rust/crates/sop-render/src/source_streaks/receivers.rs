//! The ordinary ground, deck masks and projected tram track occupy different
//! group 2 layouts. They share these two frame resources, even when the planar
//! mirror is off. Never copy or rebuild the ray scene per receiver.
use super::{rays, street};
use std::sync::Mutex;

pub(crate) struct Receivers {
    pub buffer: Option<wgpu::Buffer>,
    pub rays: Option<Mutex<rays::Scene>>,
}

impl Receivers {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let native =
            !cfg!(target_arch = "wasm32") && !crate::shadow_quality::portable::needed(device);
        let buffer = native.then(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Wet street light sectors"),
                size: street::BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let rays =
            (native && rays::enabled(device)).then(|| Mutex::new(rays::Scene::new(device, queue)));
        Self { buffer, rays }
    }

    pub fn extend_layout(&self, entries: &mut Vec<wgpu::BindGroupLayoutEntry>) {
        if self.buffer.is_some() {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 24,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(street::BYTES),
                },
                count: None,
            });
        }
        if self.rays.is_some() {
            entries.push(rays::Scene::layout());
        }
    }

    pub fn bind(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        label: &str,
        base: &[wgpu::BindGroupEntry<'_>],
    ) -> wgpu::BindGroup {
        let scene = self.rays.as_ref().map(|r| r.lock().unwrap());
        let mut entries = Vec::with_capacity(base.len() + 2);
        entries.extend_from_slice(base);
        if let Some(b) = &self.buffer {
            entries.push(wgpu::BindGroupEntry {
                binding: 24,
                resource: b.as_entire_binding(),
            });
        }
        if let Some(scene) = &scene {
            entries.push(scene.entry());
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &entries,
        })
    }
}
