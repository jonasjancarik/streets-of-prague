use super::*;
impl Ready {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> [wgpu::BindGroup; 10] {
        let views = self
            ._textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()));
        let atlas = crate::texture_filtering::clamp(d, q, 1);
        let stock = crate::texture_filtering::clamp(d, q, 4);
        std::array::from_fn(|i| {
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source passage filtering candidate"),
                layout: &self.pipeline.get_bind_group_layout(1),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self._finish[i].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&atlas),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&stock),
                    },
                ],
            })
        })
    }
    pub(crate) fn publish_filtering(&mut self, binds: [wgpu::BindGroup; 10]) {
        self.binds = binds;
    }
}
