//! GLES binds the SAME genuine Depth view twice: raw texelFetch and the
//! original comparison sampler. No copied/reconstructed depth or new clock.
use super::soft::Tokens;
use anyhow::{Result, ensure};
use std::{borrow::Cow, mem::size_of};
pub(crate) const RAW_BINDING: u32 = 19;
// These fields exist even when None on non-GLES. The ordinary cold recipe
// owner pays their actual headers on every backend before constructing kits.
pub(crate) const OWNER_CPU_BYTES: usize =
    size_of::<Option<wgpu::BindGroupLayout>>() + size_of::<Option<wgpu::BindGroup>>();
// One additional layout entry plus simultaneous current/candidate ordinary,
// caster-fallback and private-probe bind descriptors. The image is NOT new.
pub(crate) const RETAINED_CPU_BYTES: usize = 6 * size_of::<wgpu::BindGroupEntry<'static>>()
    // Actual GLES mosaic layout and current/candidate bind handles. No texture
    // or upload is added. Probe/MIRROR/caster passes never draw ground pages.
    + size_of::<[wgpu::BindGroupLayoutEntry;19]>()
    + 2 * size_of::<[wgpu::BindGroupEntry<'static>;19]>();
pub(crate) const CPU_BYTES: usize = size_of::<[wgpu::BindGroupLayoutEntry; 20]>()
    + size_of::<[wgpu::BindGroupLayoutEntry; 19]>()
    + RETAINED_CPU_BYTES
    + size_of::<[wgpu::BindGroupEntry<'static>; 19]>()
    + size_of::<Census>();
#[derive(Default)]
struct Census {
    images: u32,
    samplers: u32,
    uniforms: u32,
}
pub(crate) fn needed(device: &wgpu::Device) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        device.as_webgpu().is_none()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        device.adapter_info().backend == wgpu::Backend::Gl
    }
}
// Finite installed Source envelope outside G3: near/formed pose+paint+env
// (including G1), VAT, facade relief and Metro camera/draw/material owners.
// The existing coherent validator checks every actual declared module and the
// per-entry emitted mapping; no runtime shader IR or allocation is introduced.
const OTHER_IMAGES: u32 = 5;
const OTHER_SAMPLERS: u32 = 5;
const OTHER_UNIFORMS: u32 = 3;
pub(crate) fn limits(l: &wgpu::Limits) -> Result<()> {
    ensure!(
        l.max_bindings_per_bind_group > RAW_BINDING,
        "Source GLES raw depth binding unsupported"
    );
    let entries = crate::shared_atmosphere::layout_entries_portable();
    // Ordinary families: at most five non-G3 images. Mosaic: four actual
    // material images plus mask + relief, and the G3 cloud-bank is not read.
    for mosaic in [false, true] {
        for stage in [wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT] {
            let mut c = Census {
                images: if mosaic { 6 } else { OTHER_IMAGES },
                samplers: OTHER_SAMPLERS,
                uniforms: if mosaic { 5 } else { OTHER_UNIFORMS },
            };
            for entry in &entries {
                if !entry.visibility.contains(stage) || (mosaic && entry.binding == 6) {
                    continue;
                }
                let count = entry.count.map_or(1, std::num::NonZeroU32::get);
                match entry.ty {
                    wgpu::BindingType::Texture { .. } => c.images += count,
                    wgpu::BindingType::Sampler(_) => c.samplers += count,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        ..
                    } => c.uniforms += count,
                    _ => {}
                }
            }
            ensure!(
                c.images <= 16
                    && c.images <= l.max_sampled_textures_per_shader_stage
                    && c.samplers <= l.max_samplers_per_shader_stage
                    && c.uniforms <= l.max_uniform_buffers_per_shader_stage
                    && c.images + c.uniforms <= l.max_non_sampler_bindings,
                "Source GLES installed layout stage {stage:?} refused: images={} samplers={} uniforms={}",
                c.images,
                c.samplers,
                c.uniforms
            );
        }
    }
    Ok(())
}
/// Inspect the descriptors actually installed by the finite family, including
/// unused-but-bound entries: GLES combined units are not just fragment globals.
pub(crate) fn layout_limits(
    l: &wgpu::Limits,
    groups: &[&[wgpu::BindGroupLayoutEntry]],
) -> Result<()> {
    ensure!(
        groups.len() <= l.max_bind_groups as usize
            && groups
                .iter()
                .flat_map(|g| g.iter())
                .all(|e| e.binding < l.max_bindings_per_bind_group),
        "Source GLES actual group/binding slots"
    );
    let images = groups
        .iter()
        .flat_map(|g| g.iter())
        .filter(|e| matches!(e.ty, wgpu::BindingType::Texture { .. }))
        .map(|e| e.count.map_or(1, std::num::NonZeroU32::get))
        .sum::<u32>();
    ensure!(
        images <= 16,
        "Source GLES complete bound image union {images} exceeds16"
    );
    for stage in [wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT] {
        let mut c = Census::default();
        for e in groups
            .iter()
            .flat_map(|g| g.iter())
            .filter(|e| e.visibility.contains(stage))
        {
            let n = e.count.map_or(1, std::num::NonZeroU32::get);
            match e.ty {
                wgpu::BindingType::Texture { .. } => c.images += n,
                wgpu::BindingType::Sampler(_) => c.samplers += n,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    ..
                } => c.uniforms += n,
                _ => {}
            }
        }
        ensure!(
            c.images <= l.max_sampled_textures_per_shader_stage
                && c.samplers <= l.max_samplers_per_shader_stage
                && c.uniforms <= l.max_uniform_buffers_per_shader_stage
                && c.uniforms <= l.max_buffers_and_acceleration_structures_per_shader_stage
                && c.images + c.uniforms <= l.max_non_sampler_bindings,
            "Source GLES bound {stage:?} images={} samplers={} uniforms={}",
            c.images,
            c.samplers,
            c.uniforms
        );
    }
    Ok(())
}
/// All declared resources bound every entry's transitive/stage use, including
/// vertex+fragment combined GLES units. Raw-only globals map to sampler=None;
/// each other image must retain its ONE existing reflected sampler pairing.
fn census(source: &str, l: &wgpu::Limits) -> Result<()> {
    let mut tokens = Tokens::new(source);
    let mut out = Census::default();
    while let Some(t) = tokens.next() {
        if t.text != "var" {
            continue;
        }
        let mut uniform = false;
        let Some(mut name) = tokens.next() else {
            break;
        };
        if name.text == "<" {
            loop {
                let Some(t) = tokens.next() else {
                    anyhow::bail!("Source GLES resource declaration truncated");
                };
                uniform |= t.text == "uniform";
                if t.text == ">" {
                    break;
                }
            }
            name = tokens
                .next()
                .ok_or_else(|| anyhow::anyhow!("Source GLES global name"))?;
        }
        let _ = name;
        if !tokens.next().is_some_and(|t| t.text == ":") {
            continue;
        }
        let ty = tokens
            .next()
            .ok_or_else(|| anyhow::anyhow!("Source GLES global type"))?
            .text;
        out.images += u32::from(ty.starts_with("texture_"));
        out.samplers += u32::from(matches!(ty, "sampler" | "sampler_comparison"));
        out.uniforms += u32::from(uniform);
    }
    ensure!(
        out.images <= 16
            && out.images <= l.max_sampled_textures_per_shader_stage
            && out.samplers <= 16
            && out.samplers <= l.max_samplers_per_shader_stage
            && out.uniforms <= l.max_uniform_buffers_per_shader_stage,
        "Source GLES complete declared resource census refused: images={} samplers={} uniforms={}",
        out.images,
        out.samplers,
        out.uniforms
    );
    Ok(())
}
pub(crate) fn adapt<'a>(source: Cow<'a, str>, device: &wgpu::Device) -> Result<Cow<'a, str>> {
    adapt_source(source, &device.limits())
}
pub(crate) fn adapt_source<'a>(
    source: Cow<'a, str>,
    device_limits: &wgpu::Limits,
) -> Result<Cow<'a, str>> {
    // No storage buffers here: the ground goes without its dirt cues.
    let source = if source.contains(crate::ground_relief::CUES) {
        source.replace(crate::ground_relief::CUES, crate::ground_relief::PLAIN_CUES).into()
    } else {
        source
    };
    let source = if source.contains(crate::source_streaks::street::WGSL) {
        source.replace(crate::source_streaks::street::WGSL, crate::source_mirror::PLAIN_HIGHLIGHTS).into()
    } else {
        source
    };
    if source.contains("source_sun_depth:texture_depth_2d")
        || source.contains("source_sun_raw_depth:texture_depth_2d")
    {
        limits(device_limits)?;
    }
    const LOAD: &str = "textureLoad(source_sun_depth,";
    let source = if source.contains(LOAD) {
        const SAMPLER: &str = "@group(3) @binding(14) var source_sun_sampler:sampler_comparison;";
        const ALIAS: &str = "\n@group(3) @binding(19) var source_sun_raw_depth:texture_depth_2d;";
        const RAW_LOAD: &str = "textureLoad(source_sun_raw_depth,";
        let at = source
            .find(SAMPLER)
            .ok_or_else(|| anyhow::anyhow!("Source GLES sun sampler declaration changed"))?
            + SAMPLER.len();
        ensure!(
            source.matches(SAMPLER).count() == 1 && !source[..at].contains(LOAD),
            "Source GLES sun declaration/order changed"
        );
        let size = source
            .len()
            .checked_add(ALIAS.len())
            .and_then(|n| {
                n.checked_add(source.matches(LOAD).count() * (RAW_LOAD.len() - LOAD.len()))
            })
            .ok_or_else(|| anyhow::anyhow!("Source GLES depth alias byte overflow"))?;
        let mut out = String::new();
        out.try_reserve_exact(size)?;
        ensure!(
            out.capacity() == size,
            "Source GLES exact depth alias allocation"
        );
        out.push_str(&source[..at]);
        out.push_str(ALIAS);
        let mut tail = &source[at..];
        while let Some(at) = tail.find(LOAD) {
            out.push_str(&tail[..at]);
            out.push_str(RAW_LOAD);
            tail = &tail[at + LOAD.len()..];
        }
        out.push_str(tail);
        ensure!(out.len() == size, "Source GLES depth alias output bound");
        Cow::Owned(out)
    } else {
        source
    };
    // Both genuine uses address the SAME one-level R8 Source noise at LOD0.
    // Repeat U/V and linear min/mag are identical. Mip-filter/LOD maxima cannot
    // affect that image; GLES requires one image->sampler identity per program.
    // The gritty, mipmapped material image keeps its separate sampler unchanged.
    const NOISE: &str = "textureSampleLevel(source_noise,asphalt_noise_sampler,";
    let source = if source.contains(NOISE) {
        ensure!(
            source.contains("var cloud_sampler:sampler"),
            "Source noise canonical sampler declaration"
        );
        Cow::Owned(source.replace(NOISE, "textureSampleLevel(source_noise,cloud_sampler,"))
    } else {
        source
    };
    let source = if source.contains("@fragment fn fs_tram_mosaic(") {
        let mut tokens = Tokens::new(&source);
        let mut banks = 0;
        while let Some(t) = tokens.next() {
            banks += usize::from(t.text == "cloud_bank");
        }
        ensure!(
            banks == 1,
            "Source tram mosaic acquired a real cloud-bank consumer"
        );
        const BANK: &str = "@group(3) @binding(6) var cloud_bank:texture_2d<f32>;";
        ensure!(
            source.matches(BANK).count() == 1,
            "Source tram cloud-bank declaration changed"
        );
        Cow::Owned(source.replace(BANK, ""))
    } else {
        source
    };
    census(&source, device_limits)?;
    Ok(source)
}
