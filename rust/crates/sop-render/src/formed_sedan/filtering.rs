use super::*;
impl ReadyFormedSedan {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        registration_sampler: &wgpu::Sampler,
        environment: &crate::car_environment::CarEnvironment,
    ) -> wgpu::BindGroup {
        let plate = self.registration.create_view(&Default::default());
        let views = self
            ._textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()));
        let [e0, e1, e2] = environment.entries();
        let instrument = d.create_sampler(&q.sampler(textures::sampler(true)));
        let weave = d.create_sampler(&q.sampler(textures::sampler(false)));
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source formed Sedan filtering candidate"),
            layout: &self.pipelines[0].color_ref().get_bind_group_layout(2),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&plate),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(registration_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&instrument),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&weave),
                },
                e0,
                e1,
                e2,
            ],
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.material_bind = bind;
    }
}
