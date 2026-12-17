use super::*;
impl Ready {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> wgpu::BindGroup {
        self.with_paint_setts(d,q,self.paint_setts.as_ref())
    }
    pub(crate) fn with_paint_setts(
        &self, d:&wgpu::Device, q:crate::texture_filtering::Filtering,
        setts:Option<&wgpu::TextureView>,
    )->wgpu::BindGroup {
        let scan = self.scan_view();
        let grit = self.grit_view();
        let sampler = crate::texture_filtering::repeat(d, q, 4);
        let noise = crate::texture_filtering::repeat(d, q, 1);
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged asphalt filtering"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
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
                    resource: wgpu::BindingResource::TextureView(setts.unwrap_or(&scan)),
                },
            ],
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.bind = bind;
    }
}
