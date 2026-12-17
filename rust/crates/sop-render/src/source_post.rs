//! Source High/Ultra postprocessing on the retained linear HDR scene:
//! motion blur -> [Custom ambient shading: GTAO at half size + inline denoise]
//! -> bloom -> one grade/OETF -> vignette on the encoded picture ->
//! display-space HUD.
//! Pipelines are prepared once for the scene's sample count; bloom (and, when
//! the ambient capability is prepared, GTAO) targets are owned by the scene
//! target, so resize/recovery/capture re-prepare them atomically.
use crate::pipeline_builds::PipelineBuild as _;
mod frame;
pub use frame::*;

use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Three RedFormat + UnsignedByteType (GTAONode's target, the denoise noise's red).
const AO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
const OUTPUT_FORMATS: [wgpu::TextureFormat; 2] =
    [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];

/// Source GTAO + denoise pipelines (Custom ambient shading). Built only when
/// asked for, as Source rebuilds its pipeline when POST.ao changes; the
/// default path never carries this code.
struct ReadyAmbient {
    colour_layout: wgpu::BindGroupLayout,
    gtao_layout: wgpu::BindGroupLayout,
    gtao: wgpu::RenderPipeline,
    high: wgpu::RenderPipeline,
    output: [wgpu::RenderPipeline; 2],
    uniform: wgpu::Buffer,
    _noise: wgpu::Texture,
    noise: wgpu::TextureView,
}
pub struct ReadyPost {
    owner: Arc<()>,
    token: Arc<()>,
    samples: u32,
    motion_blur: bool,
    colour_layout: wgpu::BindGroupLayout,
    blur_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    high: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    output: [wgpu::RenderPipeline; 2],
    uniform: wgpu::Buffer,
    ambient: Option<ReadyAmbient>,
    settings: std::sync::Mutex<Option<PostSettings>>,
}
/// The GTAO target of one scene extent and its two bindings.
struct AmbientTargets {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    gtao: wgpu::BindGroup,
    colour: wgpu::BindGroup,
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
    ambient: Option<AmbientTargets>,
}
#[cfg(not(target_arch="wasm32"))]
impl PostTargets{
    pub(crate) fn capture_textures(&self)->Result<([u32;2],[&wgpu::Texture;2])>{
        let extent=bloom_extents(self.extent)[0];
        let textures=[self._textures.first().context("HDR capture bright owner")?,self._textures.get(1).context("HDR capture completed glow owner")?];
        ensure!(textures.iter().all(|t|t.format()==HDR&&t.sample_count()==1&&[t.width(),t.height()]==extent&&t.usage().contains(wgpu::TextureUsages::COPY_SRC)),"HDR capture bloom texture identity/usage");
        Ok((extent,textures))
    }
}
/// Exact bounded owned records for one renderer and old/new target metadata.
/// Pixel targets and mapped/Queue data have separate CPU/GPU charges.
pub const GLOW_CPU_RETAINED_BYTES:usize=std::mem::size_of::<ReadyPost>()+2*std::mem::size_of::<usize>()
    +2*(std::mem::size_of::<PostTargets>()
        +(1+2*BLOOM_MIPS)*std::mem::size_of::<wgpu::Texture>()
        +2*BLOOM_MIPS*std::mem::size_of::<wgpu::TextureView>()
        +BLUR_PASSES*std::mem::size_of::<wgpu::BindGroup>());
/// Target construction's mapped aligned data, kernel array and genuine
/// Gaussian Vec current/growth overlap. No queued texture pixels are involved.
pub const GLOW_TARGET_CPU_COLD_BYTES:usize=BLUR_BUFFER_BYTES as usize
    +std::mem::size_of::<[BlurUniform;BLUR_PASSES]>()+(22+2*(8+16))*std::mem::size_of::<f64>()
    +4*std::mem::size_of::<Vec<f64>>()
    +25*std::mem::size_of::<wgpu::BindGroupEntry<'static>>() +std::mem::size_of::<Vec<wgpu::BindGroupEntry<'static>>>();
pub const GLOW_CPU_COLD_BYTES:usize=4*(SHADER.len()+crate::grade::WGSL.len())
    +4*std::mem::size_of::<String>()+GLOW_TARGET_CPU_COLD_BYTES
    // A runtime AA candidate can rebuild the post kit outside cold startup.
    +crate::antialiasing::STREET_SCRATCH;
/// Actual Source AO retained kit and once-only noise Queue peak. The recurring
/// frame writes only the208B matrix/control prefix; its constants stay mapped.
pub const AMBIENT_GPU_BYTES:u64=AMBIENT_BYTES+DENOISE_NOISE_BYTES;
pub const AMBIENT_QUEUE_BYTES:u64=AMBIENT_FRAME_BYTES;
pub const AMBIENT_COLD_QUEUE_BYTES:u64=DENOISE_NOISE_BYTES;
/// Three more shader sources, deterministic noise/permutations and mapped
/// constants/layout entries. Current+candidate ReadyPost headers are explicit.
pub const AMBIENT_CPU_COLD_BYTES:usize=GLOW_CPU_COLD_BYTES
    +3*(SHADER.len()+crate::grade::WGSL.len())+3*std::mem::size_of::<String>()
    +DENOISE_NOISE_BYTES as usize+768*std::mem::size_of::<usize>()
    +3*std::mem::size_of::<Vec<usize>>()+2*AMBIENT_BYTES as usize
    +18*std::mem::size_of::<wgpu::BindGroupEntry<'static>>()
    +std::mem::size_of::<Vec<wgpu::BindGroupEntry<'static>>>()
    +std::mem::size_of::<ReadyPost>()+2*std::mem::size_of::<usize>();
/// Current frame uniform and its one actual rendered-frame Queue image.
pub const GLOW_GPU_BYTES:u64=UNIFORM_BYTES;
pub const GLOW_QUEUE_BYTES:u64=UNIFORM_BYTES;

impl PostTargets {
    /// Bloom chain plus the GTAO target when present (one explicit cap).
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }
    pub const fn extent(&self) -> [u32; 2] {
        self.extent
    }
    pub const fn ambient_ready(&self) -> bool {
        self.ambient.is_some()
    }
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct AmbientStatus {
    pub uniform_bytes: u64,
    pub frame_upload_bytes: u64,
    pub noise_texture_bytes: u64,
    pub resolution_scale: f64,
    pub radius: f64,
    pub thickness: f64,
    pub exponent: f64,
    pub samples: usize,
    pub denoise_samples: usize,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Status {
    pub samples: u32,
    pub motion_blur: bool,
    pub uniform_bytes: u64,
    pub blur_uniform_bytes: u64,
    pub settings: Option<PostSettings>,
    pub ambient_shading: &'static str,
    pub ambient: Option<AmbientStatus>,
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
fn depth_entry(binding: u32, samples: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: samples > 1,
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
/// Scene/depth/sampler/frame/glow/grade: the plain colour bindings 0..5.
fn colour_entries(samples: u32) -> [wgpu::BindGroupLayoutEntry; 6] {
    [
        texture_entry(0, true),
        depth_entry(1, samples),
        sampler_entry(2),
        uniform_entry(3, UNIFORM_BYTES),
        texture_entry(4, true),
        uniform_entry(5, 48),
    ]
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
    device.build_pipeline(&wgpu::RenderPipelineDescriptor {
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
    clear: wgpu::Color,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
fn ambient_status() -> AmbientStatus {
    AmbientStatus {
        uniform_bytes: AMBIENT_BYTES,
        frame_upload_bytes: AMBIENT_FRAME_BYTES,
        noise_texture_bytes: DENOISE_NOISE_BYTES,
        resolution_scale: AO_RESOLUTION_SCALE,
        radius: AO_RADIUS,
        thickness: AO_THICKNESS,
        exponent: AO_EXPONENT,
        samples: AO_SAMPLES,
        denoise_samples: DENOISE_SAMPLES,
    }
}

impl ReadyPost {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn aa_key(&self)->&Arc<()>{&self.token}
    pub const fn sample_count(&self) -> u32 {
        self.samples
    }
    /// Whether Source GTAO + denoise pipelines are prepared (Custom ambient shading).
    pub const fn ambient_ready(&self) -> bool {
        self.ambient.is_some()
    }
    pub(crate) fn check(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(Arc::ptr_eq(&self.owner, owner), "post belongs to another renderer");
        Ok(())
    }
    pub(crate) fn check_targets(&self, t: &PostTargets, extent: [u32; 2]) -> Result<()> {
        ensure!(Arc::ptr_eq(&self.token, &t.post), "post targets belong to another post owner");
        ensure!(t.extent == extent, "post targets/scene extent mismatch");
        ensure!(
            t.ambient.is_some() == self.ambient.is_some(),
            "post targets/ambient capability mismatch"
        );
        Ok(())
    }
    /// A frame that asks for ambient shading needs the prepared pipelines and
    /// this target's GTAO texture; it is refused before any GPU work otherwise.
    pub(crate) fn check_frame(&self, t: &PostTargets, frame: &PostFrame) -> Result<()> {
        ensure!(self.motion_blur||(!frame.settings.motion_blur&&frame.uniform.travel[..3].iter().all(|v|*v==0.)),"Source motion blur requested without prepared dependency");
        if frame.ambient.is_some() {
            ensure!(self.ambient.is_some(), "Source ambient shading requested without prepared GTAO pipelines");
            ensure!(t.ambient.is_some(), "Source ambient shading requested but this target has no GTAO texture");
        }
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
        readback: bool,
    ) -> Result<PostTargets> {
        let bytes = post_target_bytes(extent, self.ambient.is_some())?;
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
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | if cfg!(not(target_arch="wasm32"))&&readback{wgpu::TextureUsages::COPY_SRC}else{wgpu::TextureUsages::empty()},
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
        let blur_uniforms = crate::buffer_upload::create(device,"Source bloom blur kernels",&data,wgpu::BufferUsages::UNIFORM)?;
        let plain_entries = || {
            [
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(scene) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&horizontal[0]) },
                wgpu::BindGroupEntry { binding: 5, resource: grade.as_entire_binding() },
            ]
        };
        let colour = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source post scene/depth/glow/grade"),
            layout: &self.colour_layout,
            entries: &plain_entries(),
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
        let ambient = self.ambient.as_ref().map(|a| {
            let [w, h] = ao_extent(extent);
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Source GTAO (half size)"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: AO_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let gtao = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source GTAO depth/frame"),
                layout: &a.gtao_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(depth) },
                    wgpu::BindGroupEntry { binding: 1, resource: a.uniform.as_entire_binding() },
                ],
            });
            let [e0, e1, e2, e3, e4, e5] = plain_entries();
            let colour = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source post colour with ambient shading"),
                layout: &a.colour_layout,
                entries: &[
                    e0,
                    e1,
                    e2,
                    e3,
                    e4,
                    e5,
                    wgpu::BindGroupEntry { binding: 6, resource: a.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&a.noise) },
                ],
            });
            AmbientTargets { _texture: texture, view, gtao, colour }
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
            ambient,
        })
    }
    pub(crate) fn upload(&self, queue: &wgpu::Queue, frame: &PostFrame) -> u64 {
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&frame.uniform));
        *self.settings.lock().unwrap() = Some(frame.settings);
        let mut bytes = UNIFORM_BYTES;
        if let (Some(a), Some(u)) = (&self.ambient, &frame.ambient) {
            queue.write_buffer(&a.uniform, 0, u.frame_bytes());
            bytes += AMBIENT_FRAME_BYTES;
        }
        bytes
    }
    /// Three GTAONode.updateBefore: cleared white (the sky stays unshaded),
    /// then the half-size pass over the scene's final depth.
    pub(crate) fn encode_ambient(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        t: &PostTargets,
        stats: &mut DrawStats,
    ) -> Result<()> {
        let a = self.ambient.as_ref().context("ambient shading pipelines absent")?;
        let at = t.ambient.as_ref().context("ambient shading target absent")?;
        let mut p = pass(encoder, "Source GTAO (half size, scene depth)", &at.view, wgpu::Color::WHITE);
        p.set_pipeline(&a.gtao);
        p.set_bind_group(0, &at.gtao, &[]);
        p.draw(0..3, 0..1);
        stats.post_passes += 1;
        stats.post_ambient = 1;
        Ok(())
    }
    /// Three BloomNode.updateBefore: high pass, five separable mips, composite.
    /// `ambient`: the high pass reads the shaded colour, as Source's bloom does.
    pub(crate) fn encode_bloom(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        t: &PostTargets,
        ambient: bool,
        stats: &mut DrawStats,
    ) -> Result<()> {
        {
            let mut p = pass(encoder, "Source bloom high pass (motion-blurred HDR)", &t.bright, wgpu::Color::TRANSPARENT);
            if ambient {
                let a = self.ambient.as_ref().context("ambient shading pipelines absent")?;
                p.set_pipeline(&a.high);
                p.set_bind_group(0, &t.ambient.as_ref().context("ambient shading target absent")?.colour, &[]);
            } else {
                p.set_pipeline(&self.high);
                p.set_bind_group(0, &t.colour, &[]);
            }
            p.draw(0..3, 0..1);
        }
        for i in 0..BLUR_PASSES {
            let target = if i % 2 == 0 { &t.horizontal[i / 2] } else { &t.vertical[i / 2] };
            let mut p = pass(encoder, "Source bloom separable blur", target, wgpu::Color::TRANSPARENT);
            p.set_pipeline(&self.blur);
            p.set_bind_group(0, &t.blur[i], &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = pass(encoder, "Source bloom composite", &t.horizontal[0], wgpu::Color::TRANSPARENT);
            p.set_pipeline(&self.composite);
            p.set_bind_group(0, &t.composite, &[]);
            p.draw(0..3, 0..1);
        }
        stats.post_passes += 2 + BLUR_PASSES as u64;
        Ok(())
    }
    /// Replaces the plain grade draw inside the existing display pass. The
    /// caller then draws minimap/HUD/fade in display space exactly as before.
    pub(crate) fn draw_output(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        t: &PostTargets,
        index: usize,
        ambient: bool,
    ) -> Result<()> {
        if ambient {
            let a = self.ambient.as_ref().context("ambient shading pipelines absent")?;
            pass.set_pipeline(&a.output[index]);
            pass.set_bind_group(0, &t.ambient.as_ref().context("ambient shading target absent")?.colour, &[]);
        } else {
            pass.set_pipeline(&self.output[index]);
            pass.set_bind_group(0, &t.colour, &[]);
        }
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

impl Renderer {
    /// Prepare before the source target so resize/recovery targets include
    /// bloom (and GTAO) resources. `samples` must equal the actual scene sample
    /// count. `ambient`: also prepare Source GTAO + denoise (Custom level > 0).
    pub async fn prepare_source_post(&self, samples: u32, ambient: bool) -> Result<ReadyPost> {
        self.prepare_source_post_dependencies(samples,ambient,true).await
    }
    /// Source bloom/grade/vignette only: motion and ambient remain unrequested.
    /// Native's existing full preparation path and shader modules are unchanged.
    pub async fn prepare_source_glow(&self,samples:u32)->Result<ReadyPost>{
        self.prepare_source_post_dependencies(samples,false,false).await
    }
    /// Source glow + driving motion only. No GTAO, denoise or AO resources.
    pub async fn prepare_source_motion(&self,samples:u32)->Result<ReadyPost>{
        self.prepare_source_post_dependencies(samples,false,true).await
    }
    pub(crate) async fn prepare_source_post_dependencies(&self,samples:u32,ambient:bool,motion_blur:bool)->Result<ReadyPost>{
        self.prepare_post_samples(samples,ambient,motion_blur,false).await
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) async fn prepare_post_quality(&self,samples:u32,post:bool,ambient:bool)->Result<Option<ReadyPost>>{
        let old=self.source_post.as_ref();
        if old.is_none()&&!post&&!ambient{return Ok(None);}
        let ready=self.prepare_post_samples(samples,ambient||old.is_some_and(|p|p.ambient.is_some()),old.is_none_or(|p|p.motion_blur),true).await?;
        if let Some(old)=old{*ready.settings.lock().map_err(|_|anyhow::anyhow!("AA post settings poisoned"))?= *old.settings.lock().map_err(|_|anyhow::anyhow!("AA current post settings poisoned"))?;}
        Ok(Some(ready))
    }
    async fn prepare_post_samples(&self,samples:u32,ambient:bool,motion_blur:bool,aa:bool)->Result<ReadyPost>{
        if let Some(scene)=&self.source_scene{ensure!(aa||scene.sample_count()==samples,"post/scene sample count mismatch");}
        Preparation::new(self)?.prepare(samples,ambient,motion_blur).await
    }
}
/// Finite same-owner post inputs for an unpaused quality worker. The existing
/// shader/texture builder below is shared with cold/manual preparation.
pub(crate) struct Preparation {
    device:wgpu::Device,queue:wgpu::Queue,adapter:wgpu::Adapter,
    #[cfg(target_arch="wasm32")]
    device_loss:crate::device_loss::DeviceLossState,
    lighting_owner:Arc<()>,
    #[cfg(not(target_arch="wasm32"))]
    previous:Option<(bool,bool,Option<PostSettings>)>,
}
impl Preparation {
    pub(crate) fn new(r:&Renderer)->Result<Self>{
        #[cfg(not(target_arch="wasm32"))]
        let previous=r.source_post.as_ref().map(|p|Ok::<_,anyhow::Error>((p.ambient.is_some(),p.motion_blur,*p.settings.lock().map_err(|_|anyhow::anyhow!("post settings poisoned"))?))).transpose()?;
        Ok(Self{device:r.device.clone(),queue:r.queue.clone(),adapter:r.adapter.clone(),#[cfg(target_arch="wasm32")]device_loss:r.device_loss.clone(),lighting_owner:r.lighting_owner.clone(),#[cfg(not(target_arch="wasm32"))]previous})
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) async fn quality(&self,samples:u32,post:bool,ambient:bool)->Result<Option<ReadyPost>>{
        if self.previous.is_none()&&!post&&!ambient{return Ok(None);}
        let ready=self.prepare(samples,ambient||self.previous.is_some_and(|p|p.0),self.previous.is_none_or(|p|p.1)).await?;
        if let Some(previous)=self.previous{*ready.settings.lock().map_err(|_|anyhow::anyhow!("post settings poisoned"))?=previous.2;}
        Ok(Some(ready))
    }
    async fn prepare(&self,samples:u32,ambient:bool,motion_blur:bool)->Result<ReadyPost>{
        let limits=self.device.limits();
        ensure!(limits.max_sampled_textures_per_shader_stage>=5&&limits.max_samplers_per_shader_stage>=1
            &&limits.max_uniform_buffers_per_shader_stage>=if ambient{3}else{2}&&limits.max_uniform_buffer_binding_size>=if ambient{AMBIENT_BYTES}else{UNIFORM_BYTES},
            "Source post hardware limits");
        if ambient{let features=self.adapter.get_texture_format_features(AO_FORMAT);ensure!(features.allowed_usages.contains(wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::COPY_DST)&&features.flags.contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),"Source AO R8 render/filter/noise capability");}
        let d = &self.device;
        let sources = [if motion_blur{Module::High}else{Module::HighGlow}, if motion_blur{Module::Output}else{Module::OutputGlow}, Module::Blur, Module::Composite]
            .map(|m| module_source(m, samples, crate::grade::WGSL));
        let [high_s, output_s, blur_s, composite_s] = sources;
        let (high_s, output_s, blur_s, composite_s) = (high_s?, output_s?, blur_s?, composite_s?);
        let ambient_s = if ambient {
            let [h, o, g] = [Module::HighAmbient, Module::OutputAmbient, Module::Gtao]
                .map(|m| module_source(m, samples, crate::grade::WGSL));
            Some((h?, o?, g?))
        } else {
            None
        };
        let noise = ambient.then(|| denoise_noise(DENOISE_SEED));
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
            entries: &colour_entries(samples),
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
        use crate::antialiasing::street_variants;
        let ([high, blur, composite, bgra, rgba], workers) = street_variants::prepare_on(
            &self.adapter, d, |slot| match slot {
                0 => fullscreen(d, "Source bloom high pass", &high_m, &colour_layout, "fs_high", HDR),
                1 => fullscreen(d, "Source bloom blur", &blur_m, &blur_layout, "fs_blur", HDR),
                2 => fullscreen(d, "Source bloom composite", &composite_m, &composite_layout, "fs_composite", HDR),
                _ => fullscreen(d, "Source post grade/OETF/vignette", &output_m, &colour_layout, "fs_post", OUTPUT_FORMATS[slot-3]),
            }, street_variants::pop,
        );
        let output = [bgra, rgba];
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source post frame"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut ambient_workers = Vec::new();
        let ambient = ambient_s.zip(noise).map(|((high_s, output_s, gtao_s), noise)| {
            let high_m = module(high_s, "Source post high pass with ambient shading");
            let output_m = module(output_s, "Source post output with ambient shading");
            let gtao_m = module(gtao_s, "Source GTAO");
            let mut entries = colour_entries(samples).to_vec();
            entries.extend([uniform_entry(6, AMBIENT_BYTES), texture_entry(7, true), texture_entry(8, true)]);
            let colour_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source post colour with ambient shading"),
                entries: &entries,
            });
            let gtao_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source GTAO depth/frame"),
                entries: &[depth_entry(0, samples), uniform_entry(1, AMBIENT_BYTES)],
            });
            let ([gtao, high, bgra, rgba], checks) = street_variants::prepare_on(
                &self.adapter, d, |slot| match slot {
                    0 => fullscreen(d, "Source GTAO", &gtao_m, &gtao_layout, "fs_gtao", AO_FORMAT),
                    1 => fullscreen(d, "Source bloom high pass with ambient shading", &high_m, &colour_layout, "fs_high", HDR),
                    _ => fullscreen(d, "Source post output with ambient shading", &output_m, &colour_layout, "fs_post", OUTPUT_FORMATS[slot-2]),
                }, street_variants::pop,
            );
            ambient_workers = checks;
            let output = [bgra, rgba];
            // Noise and kernel are constant: written once with the buffer.
            let uniform = crate::buffer_upload::create(d,"Source GTAO/denoise frame",bytemuck::bytes_of(&AmbientUniform::constants()),wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST)?;
            let size = wgpu::Extent3d { width: DENOISE_NOISE, height: DENOISE_NOISE, depth_or_array_layers: 1 };
            let texture = d.create_texture(&wgpu::TextureDescriptor {
                label: Some("Source denoise noise (red)"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: AO_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &noise,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(DENOISE_NOISE),
                    rows_per_image: Some(DENOISE_NOISE),
                },
                size,
            );
            let noise = texture.create_view(&Default::default());
            Ok::<_,anyhow::Error>(ReadyAmbient { colour_layout, gtao_layout, gtao, high, output, uniform, _noise: texture, noise })
        }).transpose();
        // Pop both (the guards are !Send) before awaiting either.
        #[cfg(target_arch="wasm32")]
        let submission=self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        #[cfg(target_arch="wasm32")]
        let waited=crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.device_loss,&self.lighting_owner,
            std::time::Duration::from_secs(30),"Source post preparation acknowledgement").await;
        #[cfg(target_arch="wasm32")]
        if let Err(error)=waited {
            // Both scopes are already popped LIFO. Retire this real device
            // before releasing any cold owner; no pending acknowledgement is
            // forced into a success or kept alive behind a returned loan.
            self.device.destroy();drop(validation);drop(oom);return Err(error);
        }
        let validation = validation.await;
        let oom = oom.await;
        for errors in workers.into_iter().chain(ambient_workers) { errors.await?; }
        ensure!(validation.is_none() && oom.is_none(), "Source post preparation failed: {validation:?} {oom:?}");
        Ok(ReadyPost {
            owner: Arc::clone(&self.lighting_owner),
            token: Arc::new(()),
            samples,
            motion_blur,
            colour_layout,
            blur_layout,
            composite_layout,
            sampler,
            high,
            blur,
            composite,
            output,
            uniform,
            ambient:ambient?,
            settings: Default::default(),
        })
    }
}
impl Renderer {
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
    /// As install, returning the previous owner so a caller whose follow-up
    /// target preparation fails can put it back (see restore_source_post).
    pub fn replace_source_post(&mut self, ready: ReadyPost) -> Result<Option<ReadyPost>> {
        ready.check(&self.lighting_owner)?;
        if let Some(scene) = &self.source_scene {
            ensure!(scene.sample_count() == ready.samples, "post/scene sample count mismatch");
        }
        Ok(self.source_post.replace(ready))
    }
    pub fn restore_source_post(&mut self, previous: Option<ReadyPost>) {
        self.source_post = previous;
    }
    pub fn deactivate_source_post(&mut self) {
        self.source_post = None;
    }
    pub fn source_post_ready(&self) -> bool {
        self.source_post.is_some()
    }
    /// Actual installed Source raw-depth motion dependency, separate from glow.
    pub fn source_post_motion_ready(&self)->bool{self.source_post.as_ref().is_some_and(|p|p.motion_blur)}
    /// The installed post owner also owns Source GTAO + denoise pipelines.
    pub fn source_post_ambient_ready(&self) -> bool {
        self.source_post.as_ref().is_some_and(ReadyPost::ambient_ready)
    }
    pub fn source_post_status(&self) -> Option<Status> {
        self.source_post.as_ref().map(|p| Status {
            samples: p.samples,
            motion_blur:p.motion_blur,
            uniform_bytes: UNIFORM_BYTES,
            blur_uniform_bytes: BLUR_BUFFER_BYTES,
            settings: *p.settings.lock().unwrap(),
            ambient_shading: if p.ambient.is_some() {
                "prepared: Source GTAO (half size) + denoise, Custom levels 1..3"
            } else {
                "not prepared (Source default: off); prepare with ambient for Custom levels"
            },
            ambient: p.ambient.as_ref().map(|_| ambient_status()),
        })
    }
    pub(crate) fn retained_source_post_buffer_bytes(&self) -> u64 {
        // Frame uniforms only; per-extent blur kernels are counted with the targets.
        self.source_post
            .as_ref()
            .map_or(0, |p| UNIFORM_BYTES + if p.ambient.is_some() { AMBIENT_BYTES } else { 0 })
    }
    pub(crate) fn retained_source_post_texture_bytes(&self) -> u64 {
        if self.source_post_ambient_ready() { DENOISE_NOISE_BYTES } else { 0 }
    }
}
