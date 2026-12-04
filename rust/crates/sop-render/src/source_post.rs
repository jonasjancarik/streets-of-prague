//! Source High/Ultra postprocessing on the retained linear HDR scene:
//! motion blur -> [ambient shading: separate capability, refused] -> bloom ->
//! one grade/OETF -> vignette on the encoded picture -> display-space HUD.
//! Pipelines are prepared once for the scene's sample count; bloom targets are
//! owned by the scene target, so resize/recovery re-prepare them atomically.
mod frame;
pub use frame::*;

use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Result, ensure};
use std::sync::Arc;
use wgpu::util::DeviceExt;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OUTPUT_FORMATS: [wgpu::TextureFormat; 2] =
    [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];

pub struct ReadyPost {
    owner: Arc<()>,
    token: Arc<()>,
    samples: u32,
    colour_layout: wgpu::BindGroupLayout,
    blur_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    high: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    output: [wgpu::RenderPipeline; 2],
    uniform: wgpu::Buffer,
    settings: std::sync::Mutex<Option<PostSettings>>,
}
pub struct PostTargets {
    post: Arc<()>,
    extent: [u32; 2],
    bytes: u64,
    _textures: Vec<wgpu::Texture>,
    bright: wgpu::TextureView,
    horizontal: Vec<wgpu::TextureView>,
    vertical: Vec<wgpu::TextureView>,
    _blur_uniforms: wgpu::Buffer,
    colour: wgpu::BindGroup,
    blur: Vec<wgpu::BindGroup>,
    composite: wgpu::BindGroup,
}
impl PostTargets {
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }
    pub const fn extent(&self) -> [u32; 2] {
        self.extent
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Status {
    pub samples: u32,
    pub uniform_bytes: u64,
    pub blur_uniform_bytes: u64,
    pub settings: Option<PostSettings>,
    pub ambient_shading: &'static str,
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}
fn uniform_entry(binding: u32, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(size),
        },
        count: None,
    }
}
fn fullscreen(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    fs: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    view: &'a wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

impl ReadyPost {
    pub const fn sample_count(&self) -> u32 {
        self.samples
    }
    pub(crate) fn check(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(Arc::ptr_eq(&self.owner, owner), "post belongs to another renderer");
        Ok(())
    }
    pub(crate) fn check_targets(&self, t: &PostTargets, extent: [u32; 2]) -> Result<()> {
        ensure!(Arc::ptr_eq(&self.token, &t.post), "post targets belong to another post owner");
        ensure!(t.extent == extent, "post targets/scene extent mismatch");
        Ok(())
    }
    /// Called inside Renderer::prepare_source_target with the actual resolved
    /// single-sample HDR view, the stored (possibly multisampled) depth and grade.
    pub(crate) fn prepare_targets(
        &self,
        device: &wgpu::Device,
        extent: [u32; 2],
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        grade: &wgpu::Buffer,
    ) -> Result<PostTargets> {
        let bytes = target_bytes(extent)?;
        let mips = bloom_extents(extent);
        let mut textures = Vec::with_capacity(1 + 2 * BLOOM_MIPS);
        let mut make = |label: &str, [w, h]: [u32; 2]| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let v = t.create_view(&Default::default());
            textures.push(t);
            v
        };
        let bright = make("Source bloom bright", mips[0]);
        let horizontal: Vec<_> = (0..BLOOM_MIPS).map(|i| make("Source bloom horizontal", mips[i])).collect();
        let vertical: Vec<_> = (0..BLOOM_MIPS).map(|i| make("Source bloom vertical", mips[i])).collect();
        let slots = blur_uniforms(extent);
        let mut data = vec![0u8; BLUR_BUFFER_BYTES as usize];
        for (i, u) in slots.iter().enumerate() {
            let at = i * BLUR_SLOT as usize;
            data[at..at + 128].copy_from_slice(bytemuck::bytes_of(u));
        }
        let blur_uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Source bloom blur kernels"),
            contents: &data,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let colour = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source post scene/depth/glow/grade"),
            layout: &self.colour_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(scene) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&horizontal[0]) },
                wgpu::BindGroupEntry { binding: 5, resource: grade.as_entire_binding() },
            ],
        });
        // Pass 2i reads bright (i=0) or the previous mip's vertical result;
        // pass 2i+1 reads this mip's horizontal result.
        let blur = (0..BLUR_PASSES)
            .map(|pass| {
                let mip = pass / 2;
                let input = if pass % 2 == 1 {
                    &horizontal[mip]
                } else if mip == 0 {
                    &bright
                } else {
                    &vertical[mip - 1]
                };
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Source bloom blur pass"),
                    layout: &self.blur_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(input) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &blur_uniforms,
                                offset: pass as u64 * BLUR_SLOT,
                                size: wgpu::BufferSize::new(128),
                            }),
                        },
                    ],
                })
            })
            .collect();
        let mut entries: Vec<_> = vertical
            .iter()
            .enumerate()
            .map(|(i, v)| wgpu::BindGroupEntry { binding: i as u32, resource: wgpu::BindingResource::TextureView(v) })
            .collect();
        entries.push(wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.sampler) });
        entries.push(wgpu::BindGroupEntry { binding: 6, resource: self.uniform.as_entire_binding() });
        let composite = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source bloom composite"),
            layout: &self.composite_layout,
            entries: &entries,
        });
        Ok(PostTargets {
            post: Arc::clone(&self.token),
            extent,
            bytes,
            _textures: textures,
            bright,
            horizontal,
            vertical,
            _blur_uniforms: blur_uniforms,
            colour,
            blur,
            composite,
        })
    }
    pub(crate) fn upload(&self, queue: &wgpu::Queue, frame: &PostFrame) -> u64 {
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&frame.uniform));
        *self.settings.lock().unwrap() = Some(frame.settings);
        UNIFORM_BYTES
    }
    /// Three BloomNode.updateBefore: high pass, five separable mips, composite.
    pub(crate) fn encode_bloom(&self, encoder: &mut wgpu::CommandEncoder, t: &PostTargets, stats: &mut DrawStats) {
        {
            let mut p = pass(encoder, "Source bloom high pass (motion-blurred HDR)", &t.bright);
            p.set_pipeline(&self.high);
            p.set_bind_group(0, &t.colour, &[]);
            p.draw(0..3, 0..1);
        }
        for i in 0..BLUR_PASSES {
            let target = if i % 2 == 0 { &t.horizontal[i / 2] } else { &t.vertical[i / 2] };
            let mut p = pass(encoder, "Source bloom separable blur", target);
            p.set_pipeline(&self.blur);
            p.set_bind_group(0, &t.blur[i], &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = pass(encoder, "Source bloom composite", &t.horizontal[0]);
            p.set_pipeline(&self.composite);
            p.set_bind_group(0, &t.composite, &[]);
            p.draw(0..3, 0..1);
        }
        stats.post_passes += 2 + BLUR_PASSES as u64;
    }
    /// Replaces the plain grade draw inside the existing display pass. The
    /// caller then draws minimap/HUD/fade in display space exactly as before.
    pub(crate) fn draw_output(&self, pass: &mut wgpu::RenderPass<'_>, t: &PostTargets, index: usize) {
        pass.set_pipeline(&self.output[index]);
        pass.set_bind_group(0, &t.colour, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Renderer {
    /// Prepare before the source target so resize/recovery targets include
    /// bloom resources. `samples` must equal the actual scene sample count.
    pub async fn prepare_source_post(&self, samples: u32) -> Result<ReadyPost> {
        let d = &self.device;
        if let Some(scene) = &self.source_scene {
            ensure!(scene.sample_count() == samples, "post/scene sample count mismatch");
        }
        let sources = [Module::High, Module::Output, Module::Blur, Module::Composite]
            .map(|m| module_source(m, samples, crate::grade::WGSL));
        let [high_s, output_s, blur_s, composite_s] = sources;
        let (high_s, output_s, blur_s, composite_s) = (high_s?, output_s?, blur_s?, composite_s?);
        let oom = d.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = |source: String, label: &str| {
            d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let high_m = module(high_s, "Source post high pass");
        let output_m = module(output_s, "Source post output");
        let blur_m = module(blur_s, "Source bloom blur");
        let composite_m = module(composite_s, "Source bloom composite");
        let colour_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source post scene/depth/glow/grade"),
            entries: &[
                texture_entry(0, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: samples > 1,
                    },
                    count: None,
                },
                sampler_entry(2),
                uniform_entry(3, UNIFORM_BYTES),
                texture_entry(4, true),
                uniform_entry(5, 48),
            ],
        });
        let blur_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source bloom blur"),
            entries: &[texture_entry(0, true), sampler_entry(1), uniform_entry(2, 128)],
        });
        let composite_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source bloom composite"),
            entries: &[
                texture_entry(0, true),
                texture_entry(1, true),
                texture_entry(2, true),
                texture_entry(3, true),
                texture_entry(4, true),
                sampler_entry(5),
                uniform_entry(6, UNIFORM_BYTES),
            ],
        });
        // Three's render-target textures: linear filtering, clamped edges.
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source post linear clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let high = fullscreen(d, "Source bloom high pass", &high_m, &colour_layout, "fs_high", HDR);
        let blur = fullscreen(d, "Source bloom blur", &blur_m, &blur_layout, "fs_blur", HDR);
        let composite = fullscreen(d, "Source bloom composite", &composite_m, &composite_layout, "fs_composite", HDR);
        let output = OUTPUT_FORMATS
            .map(|f| fullscreen(d, "Source post grade/OETF/vignette", &output_m, &colour_layout, "fs_post", f));
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source post frame"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Pop both (the guards are !Send) before awaiting either.
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(validation.is_none() && oom.is_none(), "Source post preparation failed: {validation:?} {oom:?}");
        Ok(ReadyPost {
            owner: Arc::clone(&self.lighting_owner),
            token: Arc::new(()),
            samples,
            colour_layout,
            blur_layout,
            composite_layout,
            sampler,
            high,
            blur,
            composite,
            output,
            uniform,
            settings: Default::default(),
        })
    }
    /// Existing targets built without this owner keep drawing plainly until the
    /// next target preparation; frames asking for post then fail explicitly.
    pub fn install_source_post(&mut self, ready: ReadyPost) -> Result<()> {
        ready.check(&self.lighting_owner)?;
        if let Some(scene) = &self.source_scene {
            ensure!(scene.sample_count() == ready.samples, "post/scene sample count mismatch");
        }
        self.source_post = Some(ready);
        Ok(())
    }
    pub fn deactivate_source_post(&mut self) {
        self.source_post = None;
    }
    pub fn source_post_ready(&self) -> bool {
        self.source_post.is_some()
    }
    pub fn source_post_status(&self) -> Option<Status> {
        self.source_post.as_ref().map(|p| Status {
            samples: p.samples,
            uniform_bytes: UNIFORM_BYTES,
            blur_uniform_bytes: BLUR_BUFFER_BYTES,
            settings: *p.settings.lock().unwrap(),
            ambient_shading: "unavailable: Source GTAO/denoise is a separate required capability",
        })
    }
    pub(crate) fn retained_source_post_buffer_bytes(&self) -> u64 {
        // Frame uniform only; per-extent blur kernels are counted with the targets.
        self.source_post.as_ref().map_or(0, |_| UNIFORM_BYTES)
    }
}
