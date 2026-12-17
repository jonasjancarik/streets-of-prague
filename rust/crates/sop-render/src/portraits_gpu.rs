//! GPU residency for the Source picker portraits (see `portraits`). Created only
//! while the native start screen holds; dropped with it. Nothing here reads
//! files or decides what is shown.
//!
//! One bank (atlas, large slot, instance buffer, bind group) is drawn by
//! whichever pass presents the frame: a pipeline per target format
//! (`portraits::pipeline_formats`), all made at preparation. Draw counters
//! advance only once the frame holding the draw is submitted.
use crate::pipeline_builds::PipelineBuild as _;
use crate::portraits::{
    ATLAS, ATLAS_LEVELS, GPU_BYTES, HEAD, INSTANCE_BYTES, Instance, Kind, LARGE_HEIGHT,
    LARGE_WIDTH, Output, Quad, Rgba, SLOTS, Status, format_name, pack, pipeline_formats,
    srgb_output_constant,
};
use anyhow::{Result, ensure};
use std::sync::atomic::{AtomicU64, Ordering};

#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct PosterRow { quad:Instance, look:crate::start_poster::Look }
const _:()=assert!(5*std::mem::size_of::<PosterRow>()<=INSTANCE_BYTES as usize);

const POSTER_ATTR:&[wgpu::VertexAttribute]=&wgpu::vertex_attr_array![
                                0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32, 4 => Float32, 5 => Float32, 6 => Uint32,
                                7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4
                            ];
const PORTRAIT_ATTR:&[wgpu::VertexAttribute]=&wgpu::vertex_attr_array![
                                0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32, 4 => Float32, 5 => Float32
                            ];
pub struct Gpu {
    atlas: wgpu::Texture,
    large: wgpu::Texture,
    instances: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// (target format, pipeline): the renderer's own, then the Source outputs.
    pipelines: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    /// Submitted frames that drew portraits: [HUD pass, Source display pass].
    drawn: [AtomicU64; 2],
    refused_format: AtomicU64,
    /// Index into `pipelines` + 1 of the last submitted draw (0 = none).
    last_format: AtomicU64,
    count: u32,
    /// Last published quads and extent: unchanged frames upload nothing.
    quads: Vec<Quad>,
    extent: (u32, u32),
    staging: Vec<Instance>,
    heads: u16,
    large_resident: Option<u8>,
    uploads: u64,
    upload_bytes: u64,
    rebuilds: u64,
}
fn texture(
    device: &wgpu::Device,
    label: &'static str,
    (width, height): (u32, u32),
    levels: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
pub(crate) fn write(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    level: u32,
    origin: (u32, u32),
    width: u32,
    height: u32,
    pixels: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d {
                x: origin.0,
                y: origin.1,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}
impl Gpu {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Result<Self> {
        Self::new_bank(device, format, (ATLAS, ATLAS), (LARGE_WIDTH,LARGE_HEIGHT), GPU_BYTES)
    }
    pub(crate) fn new_mission(device:&wgpu::Device,format:wgpu::TextureFormat)->Result<Self>{
        Self::new_bank(device,format,crate::mission_portraits::SKY_EXTENT,crate::mission_portraits::PORTRAIT_EXTENT,crate::mission_portraits::GPU_BYTES)
    }
    fn new_bank(device:&wgpu::Device,format:wgpu::TextureFormat,first:(u32,u32),second:(u32,u32),invoice:u64)->Result<Self>{
        Self::with_shader(device,format,first,second,invoice,None)
    }
    pub(crate) fn with_shader(device:&wgpu::Device,format:wgpu::TextureFormat,first:(u32,u32),second:(u32,u32),invoice:u64,poster_shader:Option<&'static str>)->Result<Self>{
        ensure!(
            device.limits().max_texture_dimension_2d >= first.0.max(first.1).max(second.0).max(second.1),
            "portrait atlas needs {ATLAS} texture dimension"
        );
        let atlas = texture(device, "Source picker heads", first, ATLAS_LEVELS);
        let large = texture(
            device,
            "Source picker large portrait",
            second,
            1,
        );
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source picker portrait quads"),
            size: INSTANCE_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source picker portraits"),
            entries: &[
                entry(0),
                entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // One level: minification is the shader's footprint taps.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source picker portraits"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (atlas_view, large_view) = (
            atlas.create_view(&Default::default()),
            large.create_view(&Default::default()),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source picker portraits"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&large_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let poster=poster_shader.is_some();
        let shader=poster_shader.unwrap_or(WGSL);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Source picker portraits"),
            source: wgpu::ShaderSource::Wgsl(shader.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Source picker portraits"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // sRGB targets encode on write; the Source UNORM outputs get the
        // shader's own OETF, so each target sees exactly one encode. On UNORM
        // the blend happens on encoded values, as the browser composites.
        let pipelines = pipeline_formats(format)
            .into_iter()
            .map(|format| {
                let pipeline = device.build_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Source picker portraits"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[Some(if poster {wgpu::VertexBufferLayout{
                            array_stride: std::mem::size_of::<PosterRow>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: POSTER_ATTR,
                        }}else{wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<Instance>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: PORTRAIT_ATTR,
                        }})],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some("fs_main"),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: &[("srgb_output", srgb_output_constant(format))],
                            ..Default::default()
                        },
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleStrip,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                });
                (format, pipeline)
            })
            .collect();
        let gpu=Self {
            atlas,
            large,
            instances,
            bind,
            pipelines,
            drawn: Default::default(),
            refused_format: AtomicU64::new(0),
            last_format: AtomicU64::new(0),
            count: 0,
            quads: Vec::with_capacity(crate::portraits::MAX_QUADS),
            extent: (0, 0),
            staging: Vec::with_capacity(crate::portraits::MAX_QUADS),
            heads: 0,
            large_resident: None,
            uploads: 0,
            upload_bytes: 0,
            rebuilds: 0,
        };
        ensure!(gpu.texture_bytes()+gpu.instances.size()==invoice,"portrait bank actual resource invoice");
        Ok(gpu)
    }
    /// AVATARS head `n` into its atlas slot. Returns bytes.
    pub fn upload_head(&mut self, queue: &wgpu::Queue, n: u8, head: &Rgba) -> Result<u64> {
        ensure!(n < SLOTS, "portrait head {n} is not in the cast");
        let [l] = head.levels.as_slice() else {
            anyhow::bail!("portrait head has one level");
        };
        ensure!(
            head.kind == Kind::Head
                && (l.width, l.height) == (HEAD, HEAD)
                && l.pixels.len() == crate::portraits::HEAD_CPU_BYTES,
            "portrait head extent"
        );
        let origin = (u32::from(n % 4) * HEAD, u32::from(n / 4) * HEAD);
        write(queue, &self.atlas, 0, origin, HEAD, HEAD, &l.pixels);
        self.heads |= 1 << n;
        self.uploads += 1;
        self.upload_bytes += l.pixels.len() as u64;
        Ok(l.pixels.len() as u64)
    }
    /// The one in view, replacing the previous large portrait in place.
    pub fn upload_large(&mut self, queue: &wgpu::Queue, n: u8, large: &Rgba) -> Result<u64> {
        ensure!(n < SLOTS, "portrait {n} is not in the cast");
        let [l] = large.levels.as_slice() else {
            anyhow::bail!("large portrait has one level");
        };
        ensure!(
            large.kind == Kind::Large
                && (l.width, l.height) == (LARGE_WIDTH, LARGE_HEIGHT)
                && l.pixels.len() == crate::portraits::LARGE_CPU_BYTES,
            "large portrait extent"
        );
        write(queue, &self.large, 0, (0, 0), l.width, l.height, &l.pixels);
        self.large_resident = Some(n);
        self.uploads += 1;
        self.upload_bytes += l.pixels.len() as u64;
        Ok(l.pixels.len() as u64)
    }
    /// Publish the host's quads. A picture that is not resident is refused
    /// atomically (the previous quads stay); unchanged input uploads nothing.
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        quads: &[Quad],
        width: u32,
        height: u32,
    ) -> Result<u64> {
        if self.extent == (width, height) && self.quads == quads {
            return Ok(0);
        }
        for q in quads {
            match q.fill {
                crate::portraits::Fill::Head(n) => ensure!(
                    n < SLOTS && self.heads & (1 << n) != 0,
                    "portrait head {n} is not resident"
                ),
                crate::portraits::Fill::Large => {
                    ensure!(
                        self.large_resident.is_some(),
                        "no large portrait is resident"
                    )
                }
                crate::portraits::Fill::Solid => {}
            }
        }
        pack(quads, width, height, &mut self.staging)?;
        if !self.staging.is_empty() {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.staging));
        }
        self.count = self.staging.len() as u32;
        self.quads.clear();
        self.quads.extend_from_slice(quads);
        self.extent = (width, height);
        self.rebuilds += 1;
        let bytes = std::mem::size_of_val(self.staging.as_slice()) as u64;
        self.upload_bytes += bytes;
        Ok(bytes)
    }
    fn mission_bank(&self)->bool{(self.atlas.width(),self.atlas.height())==crate::mission_portraits::SKY_EXTENT&&(self.large.width(),self.large.height())==crate::mission_portraits::PORTRAIT_EXTENT}
    pub(crate) fn upload_mission(&mut self,queue:&wgpu::Queue,image:&crate::mission_portraits::Decoded)->Result<()> {
        ensure!(self.mission_bank(),"separate mission texture bank");
        let d=image.image.descriptor();
        ensure!((image.level.width,image.level.height)==(d.width,d.height)&&image.level.pixels.len()==image.image.rgba_bytes(),"mission image extent");
        let target=match image.image {crate::mission_portraits::Image::Skyline=>&self.atlas,crate::mission_portraits::Image::Portrait(_)=>&self.large};
        write(queue,target,0,(0,0),d.width,d.height,&image.level.pixels);
        self.uploads+=1;self.upload_bytes+=image.image.upload_bytes() as u64;Ok(())
    }
    pub(crate) fn mission_instances(&mut self,queue:&wgpu::Queue,rows:&[Instance])->Result<u64> {
        ensure!(self.mission_bank()&&rows.len()<=crate::portraits::MAX_QUADS,"mission quad bank bound");
        ensure!(rows.iter().all(|i|i.rect.iter().chain(&i.uv).chain(&i.color).all(|v|v.is_finite())&&i.slope.is_finite()&&i.shear.is_finite()&&i.mode<=2&&i.uv.iter().all(|v|(0.0..=1.0).contains(v))),"mission finite/source texture instances");
        if self.staging==rows{self.show();return Ok(0);}
        self.staging.clear();self.staging.extend_from_slice(rows);
        if !rows.is_empty(){queue.write_buffer(&self.instances,0,bytemuck::cast_slice(rows));}
        self.count=rows.len() as u32;self.rebuilds+=1;let bytes=std::mem::size_of_val(rows) as u64;self.upload_bytes+=bytes;Ok(bytes)
    }
    pub(crate) fn hide(&mut self){self.count=0;}
    pub(crate) fn poster_rows(&mut self, queue: &wgpu::Queue, rows: &[Instance; 5], look:crate::start_poster::Look) {
        self.staging.clear();
        self.staging.extend_from_slice(rows);
        let packed=rows.map(|quad|PosterRow{quad,look});
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&packed));
        self.upload_bytes += std::mem::size_of_val(&packed) as u64;
        self.rebuilds += 1;
        self.show();
    }
    pub(crate) fn poster_texture(&self, sky: bool) -> &wgpu::Texture {
        if sky { &self.atlas } else { &self.large }
    }
    pub(crate) fn note_poster_upload(&mut self, bytes: usize) {
        self.uploads += 1;
        self.upload_bytes += bytes as u64;
    }
    pub(crate) fn show(&mut self){self.count=self.staging.len() as u32;}
    pub(crate) fn cpu_bytes(&self)->usize {std::mem::size_of::<Self>()+self.quads.capacity()*std::mem::size_of::<Quad>()+self.staging.capacity()*std::mem::size_of::<Instance>()+self.pipelines.capacity()*std::mem::size_of::<(wgpu::TextureFormat,wgpu::RenderPipeline)>()}
    pub fn visible(&self) -> bool {
        self.count > 0
    }
    /// Encode this frame's quads into `pass`, whose colour attachment is
    /// `format`. Returns the record to hand to `submitted` once the encoder
    /// holding the pass is submitted; None if nothing was encoded (no quads,
    /// or no pipeline for that format, which is counted and drawn nowhere).
    #[must_use]
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        format: wgpu::TextureFormat,
        output: Output,
    ) -> Option<Drawn> {
        if self.count == 0 {
            return None;
        }
        let Some(index) = self.pipelines.iter().position(|(f, _)| *f == format) else {
            self.refused_format.fetch_add(1, Ordering::Relaxed);
            return None;
        };
        pass.set_pipeline(&self.pipelines[index].1);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..4, 0..self.count);
        Some(Drawn { output, index })
    }
    /// The frame holding `drawn` reached the queue.
    pub fn submitted(&self, drawn: Drawn) {
        let i = match drawn.output {
            Output::Hud => 0,
            Output::Source => 1,
        };
        self.drawn[i].fetch_add(1, Ordering::Relaxed);
        self.last_format
            .store(drawn.index as u64 + 1, Ordering::Relaxed);
    }
    pub fn status(&self) -> Status {
        let last = self.last_format.load(Ordering::Relaxed) as usize;
        Status {
            heads: self.heads,
            large: self.large_resident,
            quads: self.count,
            uploads: self.uploads,
            upload_bytes: self.upload_bytes,
            rebuilds: self.rebuilds,
            texture_bytes: self.texture_bytes(),
            buffer_bytes: self.instances.size(),
            pipelines: self.pipelines.len() as u32,
            drawn_hud: self.drawn[0].load(Ordering::Relaxed),
            drawn_source: self.drawn[1].load(Ordering::Relaxed),
            refused_format: self.refused_format.load(Ordering::Relaxed),
            last_format: last
                .checked_sub(1)
                .and_then(|i| self.pipelines.get(i))
                .map(|(f, _)| format_name(*f)),
        }
    }
    /// From the live descriptors (one level, four bytes per texel each), so
    /// the invoice can never drift from what was created.
    pub fn texture_bytes(&self) -> u64 {
        let bytes = |t: &wgpu::Texture| {
            debug_assert_eq!(t.mip_level_count(), ATLAS_LEVELS);
            u64::from(t.width()) * u64::from(t.height()) * 4
        };
        let total = bytes(&self.atlas) + bytes(&self.large);
        let expected = match ((self.atlas.width(), self.atlas.height()), (self.large.width(), self.large.height())) {
            ((2560, 1440), (1800, 1000)) => crate::start_poster::RESIDENT as u64,
            _ if self.mission_bank() => crate::mission_portraits::GPU_BYTES,
            _ => GPU_BYTES,
        };
        debug_assert_eq!(total + self.instances.size(), expected);
        total
    }
}
/// An encoded, not yet submitted, portrait draw.
#[must_use]
pub struct Drawn {
    output: Output,
    index: usize,
}
pub const WGSL: &str = include_str!("../../../shaders/portraits.wgsl");
