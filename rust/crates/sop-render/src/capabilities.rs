//! Backend choices stay here; scene geometry and gameplay do not select GPU features.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Native direct/instanced baseline. Optional fast paths require Stage 3 measurements.
    Native,
    /// Same direct draws/layout, with optional pass timestamps for qualification.
    NativeTimed,
    /// Diagnostic WebGL2-shaped layout/limit budget, not proof of browser execution.
    Portable,
    /// Portable bindings with the authentic Source sky/material dimensions.
    /// Optional posed lamp maps use6144 only when the adapter supports it.
    PortableSource,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timing_is_optional_and_does_not_enable_fast_paths() {
        let mut c = Capabilities {
            profile: Profile::NativeTimed,
            backend: wgpu::Backend::Vulkan,
            available_features: wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT,
            available_limits: wgpu::Limits::default(),
        };
        assert_eq!(c.enabled_features(), wgpu::Features::TIMESTAMP_QUERY);
        c.available_features = wgpu::Features::empty();
        assert!(c.enabled_features().is_empty());
        c.available_features = wgpu::Features::all();
        for p in [Profile::Native, Profile::Portable, Profile::PortableSource] {
            c.profile = p;
            assert!(c.enabled_features().is_empty());
        }
    }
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
            required_features: self.enabled_features(),
            required_limits: match self.profile {
                Profile::Native | Profile::NativeTimed => wgpu::Limits::default(),
                Profile::Portable => wgpu::Limits::downlevel_webgl2_defaults(),
                Profile::PortableSource => {
                    let mut limits=wgpu::Limits::downlevel_webgl2_defaults();
                    limits.max_texture_dimension_2d=if self.available_limits.max_texture_dimension_2d>=6144 {6144}else{self.available_limits.max_texture_dimension_2d.clamp(crate::sky_textures::BANK_WIDTH,4096)};
                    limits
                },
            },
            ..Default::default()
        }
    }
    pub fn enabled_features(&self) -> wgpu::Features {
        if self.profile == Profile::NativeTimed {
            self.available_features & wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        }
    }
}
