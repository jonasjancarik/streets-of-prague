use super::*;
impl Ready {
    pub(crate) fn filtering_bind_count(&self) -> usize {
        self.binds.len()
    }
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> Result<Vec<wgpu::BindGroup>> {
        ensure!(
            self.binds.len() == self._textures.len()
                && self.binds.len() == self._materials.len()
                && self.binds.len() == SLOT.len()
                && self.pipelines.len() == PIPELINE_COUNT,
            "Source fence filtering owners"
        );
        let mut binds = Vec::new();
        binds.try_reserve_exact(self.binds.len())?;
        ensure!(
            binds.capacity() == self.binds.len(),
            "Source fence filtering capacity"
        );
        let noise = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        for kind in 0..self.binds.len() {
            let view = self._textures[kind].create_view(&Default::default());
            let sampler = d.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
                address_mode_u: if kind == 7 {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                address_mode_v: if kind == 1 || kind == 6 {
                    wgpu::AddressMode::Repeat
                } else {
                    wgpu::AddressMode::ClampToEdge
                },
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: if kind == 1 {
                    1
                } else if matches!(kind, 5 | 6) {
                    8
                } else {
                    4
                },
                ..Default::default()
            }));
            binds.push(d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source fence filtering candidate"),
                layout: &self.pipelines[SLOT[kind]].get_bind_group_layout(1),
                entries: &[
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
                        resource: self._materials[kind].as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&noise),
                    },
                ],
            }));
        }
        Ok(binds)
    }
    pub(crate) fn publish_filtering(&mut self, binds: Vec<wgpu::BindGroup>) {
        self.binds = binds;
    }
}
