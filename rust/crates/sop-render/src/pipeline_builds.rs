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
        #[cfg(not(target_arch = "wasm32"))]
        let begun = std::time::Instant::now();
        let pipeline = self.create_render_pipeline(desc);
        #[cfg(not(target_arch = "wasm32"))]
        tracing::debug!(label = desc.label, samples = desc.multisample.count, elapsed_ms = begun.elapsed().as_secs_f64() * 1000., "pipeline built");
        BUILDS.with(|n| n.set(n.get().wrapping_add(1)));
        pipeline
    }
}
