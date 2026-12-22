use super::*;
impl ReadyNativeDisplay {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        stone: &ReadyNativeStone,
    ) -> [wgpu::BindGroup; 2] {
        let base = crate::texture_filtering::BaseMaterial::new(d, q, stone, self);
        let vinyl = self.vinyl.create_view(&Default::default());
        let layout = self.pipeline.get_bind_group_layout(1);
        let [a, b, c, e, f, g, h, i] = base.entries(self.frame.as_entire_binding());
        let strips = self._textures[1].create_view(&Default::default());
        let views = [&vinyl, &self.front_view, &self.layer_view, &strips];
        let glass = glass::material(d, &self.glass.get_bind_group_layout(1), stone, q, views, self.frame.as_entire_binding());
        let display = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged display filtering"),
            layout: &layout,
            entries: &[
                stone.tags.image(), stone.tags.relief(),
                crate::native_stone::tags::binding(&crate::native_stone::tags::sampler(d, q)),
                a,
                b,
                c,
                e,
                f,
                g,
                h,
                i,
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&vinyl),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::TextureView(&self.front_view),
                },
            ],
        });
        [display, glass]
    }
    pub(crate) fn publish_filtering(&mut self, [display, glass]: [wgpu::BindGroup; 2]) {
        self.material = display;
        self.glass_material = glass;
    }
}
