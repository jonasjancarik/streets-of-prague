use super::*;
impl ReadyNativeWindow {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        stone: &ReadyNativeStone,
        display: &ReadyNativeDisplay,
    ) -> [wgpu::BindGroup; 2] {
        let base = crate::texture_filtering::BaseMaterial::new(d, q, stone, display);
        let atlas = self.masonry_atlas();
        let sampler = d.create_sampler(&q.sampler(sampler()));
        let entries = || {
            let [a, b, c, e, f, g, h, i] = base.entries(self.frame.as_entire_binding());
            [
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
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: self._tables.as_entire_binding(),
                },
            ]
        };
        let tag_sampler = crate::native_stone::tags::sampler(d, q);
        let material = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged window filtering"),
            layout: &self.material_layout,
            entries: &{
                let mut all = entries().to_vec();
                all.extend([
                    stone.tags.image(), stone.tags.relief(),
                    crate::native_stone::tags::binding(&tag_sampler),
                ]);
                all
            },
        });
        let [a, b, c, e, f, g, h, i, j, k, l] = entries();
        let layout = self.roof_pipeline.get_bind_group_layout(1);
        let roof = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged roof filtering"),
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
                j,
                k,
                l,
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: self.roof_weather.as_entire_binding(),
                },
                stone.tags.image(),
                crate::native_stone::tags::binding(&tag_sampler),
            ],
        });
        [material, roof]
    }
    pub(crate) fn publish_filtering(&mut self, [material, roof]: [wgpu::BindGroup; 2]) {
        self.material = material;
        self.roof_material = roof;
    }
}
