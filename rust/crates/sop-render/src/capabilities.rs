//! Backend choices stay here; scene geometry and gameplay do not select GPU features.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Native direct/instanced baseline. Optional fast paths require Stage 3 measurements.
    Native,
    /// Diagnostic WebGL2-shaped layout/limit budget, not proof of browser execution.
    Portable,
}
#[derive(Debug)]
pub struct Capabilities {
    pub profile: Profile,
    pub backend: wgpu::Backend,
    pub available_features: wgpu::Features,
    pub available_limits: wgpu::Limits,
}
impl Capabilities {
    pub fn inspect(adapter: &wgpu::Adapter, profile: Profile) -> Self {
        Self {
            profile,
            backend: adapter.get_info().backend,
            available_features: adapter.features(),
            available_limits: adapter.limits(),
        }
    }
    pub fn device_descriptor(&self) -> wgpu::DeviceDescriptor<'static> {
        wgpu::DeviceDescriptor {
            label: Some("Streets of Prague"),
            required_features: wgpu::Features::empty(),
            required_limits: match self.profile {
                Profile::Native => wgpu::Limits::default(),
                Profile::Portable => wgpu::Limits::downlevel_webgl2_defaults(),
            },
            ..Default::default()
        }
    }
}
