use super::*;
impl Ready {
    pub(crate) fn stage_filtering(
        &self,
        d: &wgpu::Device,
        q: crate::texture_filtering::Filtering,
    ) -> ([wgpu::BindGroup;3], wgpu::Sampler) {
        self.banners.stage_filtering(d, q, &self.models)
    }
    pub(crate) fn publish_filtering(&mut self, value: ([wgpu::BindGroup;3], wgpu::Sampler)) {
        self.banners.publish_filtering(value);
    }
}
