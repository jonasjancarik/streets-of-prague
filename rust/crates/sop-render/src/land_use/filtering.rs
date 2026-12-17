use super::*;
impl Ready {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        ground: &crate::native_asphalt::Ready,
    ) -> Result<Vec<wgpu::BindGroup>> {
        ensure!(
            self.binds.len() == self._layers.len(),
            "Source land layer filtering census"
        );
        let layout = self.pipeline.get_bind_group_layout(1);
        let stone_sampler = walls::sampler(d, q);
        let scan = ground.scan_view();
        let grit = ground.grit_view();
        let sampler = crate::texture_filtering::repeat(d, q, 4);
        let noise = crate::texture_filtering::repeat(d, q, 1);
        let mut out = Vec::new();
        out.try_reserve_exact(self.binds.len())?;
        ensure!(
            out.capacity() == self.binds.len(),
            "Source land filtering exact candidate capacity"
        );
        for layer in &self._layers {
            out.push(d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("staged Source land filtering"),
                layout: &layout,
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
                        resource: self.season.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: layer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::TextureView(&self.maps[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: wgpu::BindingResource::TextureView(&self.maps[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 9,
                        resource: wgpu::BindingResource::Sampler(&stone_sampler),
                    },
                ],
            }));
        }
        Ok(out)
    }
    pub(crate) fn filtering_bind_count(&self) -> usize {
        self.binds.len()
    }
    pub(crate) fn publish_filtering(&mut self, binds: Vec<wgpu::BindGroup>) {
        self.binds = binds;
    }
}
