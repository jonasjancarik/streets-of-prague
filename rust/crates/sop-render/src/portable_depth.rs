//! Browser GLES compatibility for the actual Source posed-lamp depth lookup.
//! Native and browser WebGPU retain the original shader and linear sun sampler.
use std::borrow::Cow;

// Paid by the existing Source material 4MiB metadata allowance, not a new
// texture/buffer charge. Native/WebGPU leave this optional handle empty.
const _: () = assert!(std::mem::size_of::<Option<wgpu::Sampler>>() <= 64);

pub(crate) fn is_gl(device: &wgpu::Device) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        device.as_webgpu().is_none()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = device;
        false
    }
}

/// GLES cannot express WGSL depth textureLoad. A nearest comparison at the
/// exact clamped texel centre computes the same ref <= depth as step(ref,depth).
/// The Source 4x4 weights, /9 normalization, bias and slot clamps stay unchanged.
pub(crate) fn posed<'a>(source: Cow<'a, str>) -> Cow<'a, str> {
    const LOAD: &str = "let depth=textureLoad(lamp_close,vec2(c.x+i32(slot)*2048,c.y),0);";
    if !source.contains(LOAD) {
        return source;
    }
    const DECL: &str = "@group(3) @binding(17) var lamp_close:texture_depth_2d;";
    const SAMPLE: &str = "let depth=textureSampleCompareLevel(lamp_close,source_lamp_point, (vec2<f32>(vec2<i32>(c.x+i32(slot)*2048,c.y))+vec2<f32>(0.5))/vec2<f32>(textureDimensions(lamp_close)),ndc.z);";
    Cow::Owned(
        source
            .replace(
                DECL,
                &format!(
                    "{DECL}\n@group(3) @binding(18) var source_lamp_point:sampler_comparison;"
                ),
            )
            .replace(LOAD, SAMPLE)
            .replace("step(ndc.z,depth)*wx", "depth*wx"),
    )
}

/// Same creation/error-scope boundary with an immutable cold Source filter.
/// A preparation refusal becomes a real validation failure in the caller's
/// existing LIFO scope; it cannot publish a module with a fake pixel position.
pub(crate) fn create_with_quality(
    device:&wgpu::Device,
    mut desc:wgpu::ShaderModuleDescriptor<'_>,
    quality:crate::shadow_quality::Quality,
)->wgpu::ShaderModule {
    desc.source=match desc.source {
        wgpu::ShaderSource::Wgsl(source)=>wgpu::ShaderSource::Wgsl(
            match crate::shadow_quality::adapt_for_device(source,quality.soft,device) {
                Ok(source)=>source,
                Err(error)=>Cow::Owned(format!("// Source Ultra preparation refused: {error:#}\n@fragment fn source_ultra_refused()->@location(0) vec4<f32>{{return SOURCE_ULTRA_PREPARATION_REFUSED;}}")),
            }),
        other=>other,
    };
    create(device,desc)
}

/// One shader-creation boundary also covers immutable installed/frozen shader
/// adapters and the separate no-normal mist receiver. No source/frame state.
pub(crate) fn create(
    device: &wgpu::Device,
    mut desc: wgpu::ShaderModuleDescriptor<'_>,
) -> wgpu::ShaderModule {
    {desc.source=match desc.source{wgpu::ShaderSource::Wgsl(source)=>wgpu::ShaderSource::Wgsl(crate::shadow_quality::declare(source,false).unwrap_or_else(|error|Cow::Owned(format!("// Source filter declaration refused: {error:#}\nSOURCE_FILTER_DECLARATION_REFUSED")))),other=>other};}
    desc.source = match desc.source {
        wgpu::ShaderSource::Wgsl(source) => wgpu::ShaderSource::Wgsl(crate::eye_relative::place(source)),
        other => other,
    };
    if is_gl(device) {
        desc.source = match desc.source {
            wgpu::ShaderSource::Wgsl(source) => wgpu::ShaderSource::Wgsl(posed(source)),
            other => other,
        };
    }
    if crate::shadow_quality::portable::needed(device){
        desc.source=match desc.source{
            wgpu::ShaderSource::Wgsl(source)=>wgpu::ShaderSource::Wgsl(
                crate::shadow_quality::portable::adapt(source,device).unwrap_or_else(|error|
                    Cow::Owned(format!("// Source GLES resource census refused: {error:#}\nSOURCE_GLES_RESOURCES_REFUSED")))),
            other=>other,
        };
    }
    #[cfg(not(target_arch = "wasm32"))]
    if crate::source_streaks::rays::enabled(device)
        && let wgpu::ShaderSource::Wgsl(source) = desc.source
    {
        desc.source = wgpu::ShaderSource::Wgsl(crate::source_streaks::rays::shader(source));
    }
    device.create_shader_module(desc)
}
