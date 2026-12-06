use super::*;
impl TunnelMaterials {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> ([wgpu::BindGroup; 2], wgpu::Sampler) {
        let sampler = d.create_sampler(&q.sampler(sampler_descriptor()));
        let binds = self.finishes.each_ref().map(|f| {
            let view = f.texture.create_view(&Default::default());
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source tunnel filtering candidate"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            })
        });
        (binds, sampler)
    }
    pub(crate) fn publish_filtering(
        &mut self,
        (binds, sampler): ([wgpu::BindGroup; 2], wgpu::Sampler),
    ) {
        for (f, bind) in self.finishes.iter_mut().zip(binds) {
            f.bind = bind;
        }
        self._sampler = sampler;
    }
}
