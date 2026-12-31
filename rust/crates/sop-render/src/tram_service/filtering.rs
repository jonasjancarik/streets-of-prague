use super::*;
impl ReadyTrams {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> wgpu::BindGroup {
        let view = self._texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = crate::texture_filtering::clamp(d, q, 4);
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source tram_service.rs filtering candidate"),
            layout: &self.opaque.get_bind_group_layout(1),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.poses.binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::TextureView(&self.print)},
            ],
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.bind = bind;
    }
}
