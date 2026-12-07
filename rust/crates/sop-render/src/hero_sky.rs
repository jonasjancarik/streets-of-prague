//! Existing Source skyAt sampled by actual hero enamel and coach glass only.
//! No texture/uniform/pose owner. Existing G3 owns every sampler and image.
use crate::source_scene::SourceProfile;
pub(crate) const SAMPLING: &str = include_str!("../../../shaders/source_sky_sampling.wgsl");
const COATING: &str = include_str!("../../../shaders/source_coach_sky.wgsl");
const BANK: &str = "\n@group(3) @binding(6) var cloud_bank:texture_2d<f32>;\n";
const NOISE: &str = "\n@group(3) @binding(7) var source_noise:texture_2d<f32>;\n";
const BASE: &str = "\nfn source_coach_reflection(base:vec3<f32>,n:vec3<f32>,v:vec3<f32>,world:vec3<f32>,enabled:bool,glass:bool)->vec3<f32>{return base;}\n";
// Two actual family assemblies, simultaneous original/expanded fragment capacity,
// and their cold descriptor/header scratch. Native Streaming prepays this before
// preparing either kit. No retained image, buffer, recipe or Queue payload is added.
pub const CPU_BYTES: usize = 4 * (SAMPLING.len() + COATING.len()
    + crate::sky_textures::WGSL.len() + crate::sky_composition::WGSL.len()
    + BANK.len() + NOISE.len())
    + 4 * std::mem::size_of::<String>()
    + 2 * std::mem::size_of::<bool>()
    + 40 * std::mem::size_of::<wgpu::BindGroupLayoutEntry>()
    + 3 * std::mem::size_of::<Vec<wgpu::BindGroupLayoutEntry>>()
    + 4 * std::mem::size_of::<&[wgpu::BindGroupLayoutEntry]>();
pub(crate) fn append(source: &mut String, profile: SourceProfile) {
    let atmosphere = profile == SourceProfile::BaseLightingAtmosphereNoPost;
    let bank = if atmosphere && !source.contains("var cloud_bank:") { BANK } else { "" };
    let noise = if atmosphere && !source.contains("var source_noise:") { NOISE } else { "" };
    let fragments = if atmosphere {
        [bank, noise, crate::sky_textures::WGSL, crate::sky_composition::WGSL, SAMPLING, COATING]
    } else { [BASE, "", "", "", "", ""] };
    let added = fragments.iter().map(|s| s.len()).sum::<usize>();
    assert!(source.len().checked_add(added).is_some_and(|n| n <= crate::shadow_quality::MAX_SOURCE_BYTES),
        "Source hero sky module exceeds the existing shader admission");
    source.reserve_exact(added);
    for fragment in fragments { source.push_str(fragment); }
}

#[cfg(test)]
pub(crate) fn assert_source_contract(code:&str,profile:SourceProfile){
    if profile==SourceProfile::BaseLightingAtmosphereNoPost{
        for rule in ["smoothstep(.26,.67,ray.y)","source_sky_at(ray,world.xz)","vec3(4.)", "select(.075+rim*.60,.36+rim*.52,glass)","if !enabled || weight<=.01"]{assert!(code.contains(rule),"actual Source sky-coat rule missing: {rule}");}
        assert_eq!(code.matches("fn source_sky_at(").count(),1);
        assert_eq!(code.matches("fn sky_compose(").count(),1);
        assert!(code.contains("fn source_coach_probe_active()->bool{return false;}"));
    }else{assert!(!code.contains("fn source_sky_at("));}
    assert!(code.len()<crate::shadow_quality::MAX_SOURCE_BYTES);
}
#[cfg(test)]
pub(crate) fn assert_portable_layout(pose:&[wgpu::BindGroupLayoutEntry],own:&[wgpu::BindGroupLayoutEntry]){
    let material=crate::car_environment::CarEnvironment::owner_layout_entries(own,#[cfg(not(target_arch="wasm32"))]false);
    let camera=crate::camera_layout_entries();
    let atmosphere=crate::shared_atmosphere::layout_entries_portable();
    let groups:[&[wgpu::BindGroupLayoutEntry];4]=[&camera,pose,&material,&atmosphere];
    let images=groups.iter().flat_map(|g|g.iter()).filter(|e|matches!(e.ty,wgpu::BindingType::Texture{..})).count();
    assert_eq!(images,16,"all installed groups, including unused-but-bound images");
    let limits=wgpu::Limits::downlevel_webgl2_defaults();
    crate::shadow_quality::portable::layout_limits(&limits,&groups).unwrap();
    let too_small=wgpu::Limits{max_sampled_textures_per_shader_stage:10,..limits};
    assert!(crate::shadow_quality::portable::layout_limits(&too_small,&groups).is_err());
    println!("hero sky CPU={}B GPU=0 Queue=0 portable bound images={images}",CPU_BYTES);
}

/// The descriptors are the SAME functions the real owners use at creation.
/// Validate complete bound/stage unions before any image/buffer/module allocation.
pub(crate) fn validate(
    r: &crate::Renderer, profile: SourceProfile,
    pose: &[wgpu::BindGroupLayoutEntry], own: &[wgpu::BindGroupLayoutEntry],
) -> anyhow::Result<()> {
    let material = r.car_environment()?.material_layout_entries(own);
    let shared = if profile == SourceProfile::BaseLightingAtmosphereNoPost {
        if crate::shadow_quality::portable::needed(&r.device) {
            crate::shared_atmosphere::layout_entries_portable().to_vec()
        } else { crate::shared_atmosphere::layout_entries().to_vec() }
    } else { crate::shared_lighting::layout_entries().to_vec() };
    crate::shadow_quality::portable::layout_limits(
        &r.device.limits(), &[&crate::camera_layout_entries(), pose, &material, &shared],
    )
}
