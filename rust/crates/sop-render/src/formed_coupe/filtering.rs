use super::*;
impl ReadyFormedCoupe {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        sampler: &wgpu::Sampler,
        environment: &crate::car_environment::CarEnvironment,
    ) -> wgpu::BindGroup {
        let view = self.registration.create_view(&Default::default());

        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source shared car plate filtering candidate"),
            layout: &self.pipelines[0].get_bind_group_layout(2),
            entries: &environment.binding_entries(&[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.weather.as_entire_binding(),
                },
            ]),
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.material_bind = bind;
    }
}
