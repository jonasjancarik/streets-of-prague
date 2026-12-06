use super::*;
impl Ready {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        ground: &crate::native_asphalt::Ready,
    ) -> wgpu::BindGroup {
        let scan = self._textures[0].create_view(&Default::default());
        let grit = ground.grit_view();
        let far = self._textures[1].create_view(&Default::default());
        let row = self._textures[2].create_view(&Default::default());
        let sampler = crate::texture_filtering::repeat(d, q, 4);
        let noise = crate::texture_filtering::repeat(d, q, 1);
        let far_sampler = crate::texture_filtering::repeat(d, q, 8);
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged pavement filtering"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ground.frame_buffer().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&scan),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&grit),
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
                    resource: wgpu::BindingResource::TextureView(&far),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&row),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&far_sampler),
                },
            ],
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.bind = bind;
    }
}
