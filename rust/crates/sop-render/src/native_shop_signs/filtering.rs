use super::*;
impl ReadyNativeShopSigns {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        stone: &ReadyNativeStone,
        display: &ReadyNativeDisplay,
        windows: &ReadyNativeWindow,
    ) -> wgpu::BindGroup {
        let base = crate::texture_filtering::BaseMaterial::new(d, q, stone, display);
        let atlas = windows.masonry_atlas();
        let atlas_sampler = d.create_sampler(&q.sampler(crate::native_windows::sampler()));
        let mask = self._texture.create_view(&Default::default());
        let mask_sampler = d.create_sampler(&q.sampler(mask_sampler()));
        let layout = self.pipeline.get_bind_group_layout(1);
        let [a, b, c, e, mut f, g, h, i] = base.entries(windows.material_frame_binding());
        f.resource = wgpu::BindingResource::TextureView(&display.layer_view);
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged facade filtering"),
            layout: &layout,
            entries: &[
                a,
                b,
                c,
                e,
                f,
                g,
                h,
                i,
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&atlas),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: windows.masonry_tables(),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&mask),
                },
                wgpu::BindGroupEntry {
                    binding:13,resource:wgpu::BindingResource::TextureView(&display.front_view)},
                wgpu::BindGroupEntry{binding: 12,
                    resource: wgpu::BindingResource::Sampler(&mask_sampler),
                },
            ],
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.material = bind;
    }
}
