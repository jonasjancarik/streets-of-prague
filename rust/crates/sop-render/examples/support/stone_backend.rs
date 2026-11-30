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
    pub fn parse(value: Option<&str>, sampler_source: bool) -> Result<Self> {
        let b = match value {
            None | Some("vulkan") => Self::Vulkan,
            Some("dx12") => Self::Dx12,
            _ => anyhow::bail!("diagnostic --backend requires vulkan or dx12"),
        };
        ensure!(
            b != Self::Dx12 || sampler_source,
            "explicit dx12 control requires --sampler-source; frozen130 route stays Vulkan"
        );
        Ok(b)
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
