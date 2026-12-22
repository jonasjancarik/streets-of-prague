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
    /// Explicit authentic road banks: same Source materials with their actual
    /// fixed read-only pose/external/dent storage, or the lossless Uint texture
    /// transport after actual adapter validation when storage is unavailable.
    PortableSourceRoad,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timing_is_optional_and_does_not_enable_fast_paths() {
        const BC: wgpu::Features = wgpu::Features::TEXTURE_COMPRESSION_BC;
        let mut c = Capabilities {
            profile: Profile::NativeTimed,
            backend: wgpu::Backend::Vulkan,
            available_features: wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT,
            available_limits: wgpu::Limits::default(),
        };
        assert_eq!(c.enabled_features(), wgpu::Features::TIMESTAMP_QUERY);
        c.available_features |= wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        assert_eq!(c.enabled_features(), wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        c.available_features |= wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES;
        assert!(c.enabled_features().contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES));
        c.available_features = wgpu::Features::empty();
        assert!(c.enabled_features().is_empty());
        c.available_features = wgpu::Features::all();
        assert_eq!(
            c.enabled_features(),
            BC | wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
                | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES
        );
        // Block compression is a way to store textures, not a way to draw.
        c.profile = Profile::Native;
        assert_eq!(c.enabled_features(), BC);
        for p in [Profile::Portable, Profile::PortableSource, Profile::PortableSourceRoad] {
            c.profile = p;
            assert!(c.enabled_features().is_empty());
        }
        c.available_features = wgpu::Features::all() - BC;
        c.profile = Profile::Native;
        assert!(c.enabled_features().is_empty());
        c.available_features = wgpu::Features::empty();
        assert!(c.enabled_features().is_empty());
    }
    #[test]
    fn source_road_requests_exact_existing_storage_without_changing_plain_source(){
        let mut c=Capabilities{profile:Profile::PortableSource,backend:wgpu::Backend::Vulkan,available_features:wgpu::Features::all(),available_limits:wgpu::Limits::default()};
        let plain=c.device_descriptor().required_limits;
        assert_eq!(plain.max_storage_buffers_per_shader_stage,0);
        assert_eq!(plain.max_storage_buffer_binding_size,0);
        c.profile=Profile::PortableSourceRoad;
        let road=c.device_descriptor().required_limits;
        assert_eq!(road.max_storage_buffers_per_shader_stage,3);
        assert_eq!(road.max_storage_buffer_binding_size,(crate::bus_service::MAX_INSTANCES*crate::bus_service::POSE_BYTES)as u64);
        assert_eq!(road.max_texture_dimension_2d,plain.max_texture_dimension_2d);
        assert!(road.check_limits(&c.available_limits));assert!(c.enabled_features().is_empty());
        let unavailable=wgpu::Limits{max_storage_buffer_binding_size:road.max_storage_buffer_binding_size-1,..c.available_limits.clone()};
        assert!(!road.check_limits(&unavailable));
        let unavailable=wgpu::Limits{max_storage_buffers_per_shader_stage:2,..c.available_limits.clone()};
        assert!(!road.check_limits(&unavailable));
        let gl2=wgpu::Limits{max_texture_dimension_2d:c.available_limits.max_texture_dimension_2d,..wgpu::Limits::downlevel_webgl2_defaults()};
        assert!(!road.check_limits(&gl2));assert!(plain.check_limits(&gl2));
        c.available_limits=gl2;c.backend=wgpu::Backend::Gl;
        let fallback=c.device_descriptor().required_limits;
        assert_eq!(fallback.max_storage_buffers_per_shader_stage,0);assert_eq!(fallback.max_storage_buffer_binding_size,0);
        assert_eq!(fallback.max_sampled_textures_per_shader_stage,16);assert!(fallback.check_limits(&c.available_limits));assert!(c.enabled_features().is_empty());
        let mut q=crate::shadow_quality::Quality{sun_size:8192,soft:true,..Default::default()};
        c.available_limits.max_texture_dimension_2d=8192;
        let wanted=c.device_descriptor_for_shadows(q).unwrap();assert_eq!(wanted.required_limits.max_texture_dimension_2d,8192);
        c.available_limits.max_texture_dimension_2d=6144;assert!(c.device_descriptor_for_shadows(q).is_err(),"saved shadow request must not silently clamp");
        q.sun_size=2048;q.lamp_level=3;let wanted=c.device_descriptor_for_shadows(q).unwrap();assert_eq!(wanted.required_limits.max_texture_dimension_2d,6144);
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
                Profile::PortableSource | Profile::PortableSourceRoad => {
                    let mut limits=wgpu::Limits::downlevel_webgl2_defaults();
                    limits.max_texture_dimension_2d=if self.available_limits.max_texture_dimension_2d>=6144 {6144}else{self.available_limits.max_texture_dimension_2d.clamp(crate::sky_textures::BANK_WIDTH,4096)};
                    if self.profile==Profile::PortableSourceRoad&&crate::road_pose::Mode::storage_available(&self.available_limits){
                        limits.max_storage_buffers_per_shader_stage=3;
                        limits.max_storage_buffer_binding_size=(crate::bus_service::MAX_INSTANCES*crate::bus_service::POSE_BYTES)as u64;
                    }
                    limits
                },
            },
            ..Default::default()
        }
    }
    /// Same descriptor, extended only for actual captured Source shadow images.
    /// Existing Native/default constructors continue using device_descriptor.
    pub fn device_descriptor_for_shadows(&self,q:crate::shadow_quality::Quality)->anyhow::Result<wgpu::DeviceDescriptor<'static>>{
        q.validate()?;
        let mut d=self.device_descriptor();
        let need=d.required_limits.max_texture_dimension_2d.max(q.sun_size)
            .max(if q.lamp_level>=3{6144}else{q.lamp_size});
        anyhow::ensure!(need<=self.available_limits.max_texture_dimension_2d,
            "actual Source shadow size {need} exceeds adapter limit {}",self.available_limits.max_texture_dimension_2d);
        d.required_limits.max_texture_dimension_2d=need;
        anyhow::ensure!(d.required_limits.check_limits(&self.available_limits),"Source shadow descriptor exceeds actual adapter limits");
        Ok(d)
    }
    pub fn enabled_features(&self) -> wgpu::Features {
        // Compressed textures only change how much memory an image takes. Cards without
        // them, and every portable profile, read an uncompressed copy instead.
        let stored = wgpu::Features::TEXTURE_COMPRESSION_BC;
        let timed = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES;
        self.available_features & match self.profile {
            Profile::Native => stored,
            Profile::NativeTimed => stored | timed,
            Profile::Portable | Profile::PortableSource | Profile::PortableSourceRoad => wgpu::Features::empty(),
        }
    }
}
