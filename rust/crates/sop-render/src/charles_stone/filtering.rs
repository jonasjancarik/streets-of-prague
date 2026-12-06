use super::*;
impl Ready {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        ground: &crate::native_asphalt::Ready,
        setts: wgpu::BindGroup,
    ) -> [wgpu::BindGroup; 2] {
        let view = self.texture.create_view(&Default::default());
        let sampler = d.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        }));
        let noise = crate::texture_filtering::repeat(d, q, 1);
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source Charles filtering candidate"),
            layout: &self.pipelines[0][0].get_bind_group_layout(1),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ground.frame_buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&ground.grit_view()),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&noise),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self.cut.as_entire_binding(),
                },
            ],
        });
        [bind, setts]
    }
    pub(crate) fn publish_filtering(&mut self, [bind, setts]: [wgpu::BindGroup; 2]) {
        self.bind = bind;
        self.setts_bind = setts;
    }
}
