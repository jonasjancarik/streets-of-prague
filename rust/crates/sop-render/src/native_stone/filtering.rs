use super::*;
impl ReadyNativeStone {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> (wgpu::BindGroup, wgpu::Sampler) {
        let sampler =
            d.create_sampler(&q.sampler(crate::building_plaster_mips::material_sampler()));
        let view = self.plaster_view();
        let layout = self.pipeline.get_bind_group_layout(1);
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged stone filtering"),
            layout: &layout,
            entries: &[
                self.tags.image(), self.tags.relief(),
                crate::native_stone::tags::binding(&crate::native_stone::tags::sampler(d, q)),
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.frame.as_entire_binding(),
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
                    resource: wgpu::BindingResource::Sampler(&self._samplers[1]),
                },
            ],
        });
        (bind, sampler)
    }
    pub(crate) fn publish_filtering(&mut self, c: (wgpu::BindGroup, wgpu::Sampler)) {
        self.material = c.0;
        self._samplers[0] = c.1;
    }
}
