use super::*;
impl ReadyMetroMarkers {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> (wgpu::BindGroup, wgpu::Sampler) {
        let sampler = d.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        }));
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source metro_markers filtering candidate"),
            layout: &self._material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.textures.views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.textures.views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.textures.views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.material.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self._icon_sampler),
                },
            ],
        });
        (bind, sampler)
    }
    pub(crate) fn publish_filtering(&mut self, (bind, sampler): (wgpu::BindGroup, wgpu::Sampler)) {
        self.material_bind = bind;
        self._sampler = sampler;
    }
}
