//! Count render pipeline creation on the calling thread only. Work done
//! by another device or worker must not be attributed to this frame.
use std::cell::Cell;
thread_local! { static BUILDS: Cell<u64> = const { Cell::new(0) }; }

pub fn count() -> u64 {
    BUILDS.with(Cell::get)
}

pub(crate) trait PipelineBuild {
    fn build_pipeline(&self, desc: &wgpu::RenderPipelineDescriptor<'_>) -> wgpu::RenderPipeline;
}
impl PipelineBuild for wgpu::Device {
    fn build_pipeline(&self, desc: &wgpu::RenderPipelineDescriptor<'_>) -> wgpu::RenderPipeline {
        let pipeline = self.create_render_pipeline(desc);
        BUILDS.with(|n| n.set(n.get().wrapping_add(1)));
        pipeline
    }
}
