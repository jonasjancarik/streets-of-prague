//! Native Source probe.ts. Three real128 HDR cubes, not a side-camera mirror.
//! The browser keeps its existing bindings until its separate gate is met.
mod frame;
mod street;
pub use frame::{Input,FAR};
#[cfg(not(target_arch = "wasm32"))]
mod shader;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use shader::installed as installed_shader;
#[cfg(not(target_arch = "wasm32"))]
mod gpu;
#[cfg(not(target_arch = "wasm32"))]
mod recipes;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use recipes::Pipelines as FilterPipelines;
#[cfg(not(target_arch="wasm32"))]
pub(crate) const fn filter_scratch_bytes()->usize{recipes::FILTER_SCRATCH_BYTES}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use gpu::{Advance, Ready, Sampling, validate_adapter};
#[cfg(not(target_arch = "wasm32"))]
pub use gpu::{CacheHandoff, Reservation, Status};
#[cfg(not(target_arch = "wasm32"))]
pub const SHADER_CPU_BYTES: usize = shader::CPU_BYTES;
#[cfg(not(target_arch = "wasm32"))]
pub const OFF_CPU_BYTES: usize = gpu::OFF_CPU_BYTES;
#[cfg(not(target_arch = "wasm32"))]
pub const OFF_GPU_BYTES: u64 = gpu::OFF_GPU_BYTES;

#[cfg(test)]
pub(crate) use frame::assert_source_rules;
