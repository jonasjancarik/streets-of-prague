//! Explicit diagnostic control only; never selects the host renderer backend.
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeBackend {
    Vulkan,
    Dx12,
}
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else {
        "non-text Rust panic payload (no diagnostic message available)".to_owned()
    }
}
impl ProbeBackend {
    pub fn parse(value: Option<&str>) -> Result<Self> {
        let b = match value {
            None | Some("vulkan") => Self::Vulkan,
            Some("dx12") => Self::Dx12,
            _ => anyhow::bail!("diagnostic --backend requires vulkan or dx12"),
        };
        Ok(b)
    }
    /// Scope is descriptive even on failure, never a backend or release pass.
    pub fn scope(self, actual: Option<wgpu::Backend>, sampler: bool) -> serde_json::Value {
        serde_json::json!({"workload":if sampler{"sampler63"}else{"frozen130_native_recreated"},"requested_backend":self.name(),"actual_backend":actual.map(|b|format!("{b:?}")),"other_backends_qualified":false,"production_backend_selected":false,"vulkan_failures_waived":false,"frozen_gates_changed":false})
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Vulkan => "vulkan",
            Self::Dx12 => "dx12",
        }
    }
    pub fn backends(self) -> wgpu::Backends {
        match self {
            Self::Vulkan => wgpu::Backends::VULKAN,
            Self::Dx12 => wgpu::Backends::DX12,
        }
    }
    pub fn require_actual(self, actual: wgpu::Backend) -> Result<()> {
        let expected = match self {
            Self::Vulkan => wgpu::Backend::Vulkan,
            Self::Dx12 => wgpu::Backend::Dx12,
        };
        ensure!(
            actual == expected,
            "requested {} but actual backend {actual:?}; no backend fallback permitted",
            self.name()
        );
        Ok(())
    }
}
