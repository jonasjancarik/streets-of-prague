use super::*;
impl ReadyAmbulances {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> wgpu::BindGroup {
        let view = self._texture.create_view(&Default::default());
        let sampler = crate::texture_filtering::clamp(d, q, 4);
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source ambulance_service.rs filtering candidate"),
            layout: &self.opaque.color_ref().get_bind_group_layout(1),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self._mounts.as_entire_binding(),
                },
            ],
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.bind = bind;
    }
}
