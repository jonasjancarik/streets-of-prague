use super::*;
impl ReadyNativeDisplay {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
        stone: &ReadyNativeStone,
    ) -> wgpu::BindGroup {
        let base = crate::texture_filtering::BaseMaterial::new(d, q, stone, self);
        let layout = self.pipeline.get_bind_group_layout(1);
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("staged display filtering"),
            layout: &layout,
            entries: &base.entries(self.frame.as_entire_binding()),
        })
    }
    pub(crate) fn publish_filtering(&mut self, bind: wgpu::BindGroup) {
        self.material = bind;
    }
}
