//! GLES binds the SAME genuine Depth view twice: raw texelFetch and the
//! original comparison sampler. No copied/reconstructed depth or new clock.
use super::soft::Tokens;
use anyhow::{Result, ensure};
use std::{borrow::Cow, mem::size_of};
pub(crate) const RAW_BINDING: u32 = 19;
// One additional layout entry plus simultaneous current/candidate ordinary,
// caster-fallback and private-probe bind descriptors. The image is NOT new.
pub(crate) const RETAINED_CPU_BYTES: usize = 6 * size_of::<wgpu::BindGroupEntry<'static>>();
pub(crate) const CPU_BYTES: usize = size_of::<[wgpu::BindGroupLayoutEntry; 20]>()
    + size_of::<[wgpu::BindGroupLayoutEntry; 19]>()
    + 6 * size_of::<wgpu::BindGroupEntry<'static>>()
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
    for stage in [wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT] {
        let mut c = Census {
            images: OTHER_IMAGES,
            samplers: OTHER_SAMPLERS,
            uniforms: OTHER_UNIFORMS,
        };
        for entry in &entries {
            if !entry.visibility.contains(stage) {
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
    census(&source, device_limits)?;
    Ok(source)
}
