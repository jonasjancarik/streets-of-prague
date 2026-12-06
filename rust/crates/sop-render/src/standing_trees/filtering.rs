use super::*;
impl Ready {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> wgpu::BindGroup {
        let views = self
            ._textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()));
        let leaf = d.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        }));
        let bark = d.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::MirrorRepeat,
            address_mode_v: wgpu::AddressMode::MirrorRepeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        }));
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source standing filtering candidate"),
            layout: &self.pipeline.get_bind_group_layout(1),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&leaf),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&bark),
                },
            ],
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.bind = bind;
    }
}
