use super::*;
impl ReadyHatch {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> (wgpu::BindGroup, Option<wgpu::BindGroup>, wgpu::Sampler) {
        let view = self._texture.create_view(&Default::default());
        let sampler = d.create_sampler(&q.sampler(registration_sampler()));
        let bind = |pose: &wgpu::Buffer, wheels: &wgpu::Buffer, dents: &wgpu::Buffer| {
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source Hatch filtering candidate"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: pose.as_entire_binding(),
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
                        resource: wheels.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: dents.as_entire_binding(),
                    },
                ],
            })
        };
        (
            bind(&self.pose, &self.external_wheels, &self.dents),
            self.secondary
                .as_ref()
                .map(|s| bind(&s.pose, &s.wheels, &s.dents)),
            sampler,
        )
    }
    pub(crate) fn publish_filtering(
        &mut self,
        (bind, secondary, sampler): (wgpu::BindGroup, Option<wgpu::BindGroup>, wgpu::Sampler),
    ) {
        self.bind = bind;
        if let (Some(s), Some(bind)) = (&mut self.secondary, secondary) {
            s.bind = bind;
        }
        self._sampler = sampler;
    }
}
