//! Four genuine Source designs sharing the already-qualified lamp matrices.
crate::antialiasing::visit::fields!(Banners; pipeline);
use super::*;
use sop_world::models::lamp_banners as source;
pub const BANNER_CAPACITY: usize = source::CAPACITY;
pub const BANNER_GPU_BYTES: u64 =
    3*4_094_732 + source::GEOMETRY_BYTES as u64 + (BANNER_CAPACITY * 4) as u64;
// Whole level0 Queue staging, largest gather reference upload, and the cold
// mip helper's temporary no-flip uniform. This is separate from the lamp kit.
pub const BANNER_GPU_ALLOWANCE_BYTES: u64 = BANNER_GPU_BYTES
    + 3*(source::WIDTH * source::HEIGHT * 4) as u64
    + (BANNER_CAPACITY * 4) as u64
    + 3*4;
pub use source::Banner;
pub(super) struct Banners {
    source: Arc<source::Prepared>,
    geometry: wgpu::Buffer,
    references: wgpu::Buffer,
    bind: [wgpu::BindGroup;3],
    pub(super) phase:std::sync::atomic::AtomicUsize,
    pipeline: crate::antialiasing::Pipeline,
    shadow_pipeline:wgpu::RenderPipeline,
    _texture: [wgpu::Texture;3],
    _sampler: wgpu::Sampler,
    indices: Vec<u32>,
    ranges: [Range<u32>; 4],
    gather: Option<u64>,
}
pub const BANNER_CPU_BYTES: usize = std::mem::size_of::<Banners>() + BANNER_CAPACITY * 4 + 4096;
pub(super) fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let at = s
        .find("struct Camera")
        .context("banner shared Source atmosphere prefix")?;
    Ok(format!("{}\n{}", &s[..at], include_str!("banners.wgsl")))
}
impl Banners {
    pub(super) fn stage_filtering(&self,d:&wgpu::Device,q:crate::texture_filtering::Filtering,models:&wgpu::Buffer)->([wgpu::BindGroup;3],wgpu::Sampler){
        let sampler=d.create_sampler(&q.sampler(wgpu::SamplerDescriptor{mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,mipmap_filter:wgpu::MipmapFilterMode::Linear,anisotropy_clamp:8,..Default::default()}));
        let bind=self._texture.each_ref().map(|t|{let view=t.create_view(&Default::default());
        d.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source banner filtering candidate"),layout:&self.pipeline.get_bind_group_layout(1),entries:&[
            wgpu::BindGroupEntry{binding:0,resource:models.as_entire_binding()},
            wgpu::BindGroupEntry{binding:1,resource:self.references.as_entire_binding()},
            wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::TextureView(&view)},
            wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::Sampler(&sampler)}]})});(bind,sampler)
    }
    pub(super) fn publish_filtering(&mut self,(bind,sampler):([wgpu::BindGroup;3],wgpu::Sampler)){self.bind=bind;self._sampler=sampler;}

    pub fn prepare(
        r: &Renderer,
        models: &wgpu::Buffer,
        shared: &wgpu::BindGroupLayout,
        source: Arc<source::Prepared>,
        samples: u32,
    ) -> Result<Self> {
        ensure!(
            source.vertices().len() == 1632
                && source::texture_bytes() == 4_094_732
                && BANNER_GPU_ALLOWANCE_BYTES <= 24 * 1024 * 1024,
            "complete Source banner fixed GPU allowance"
        );
        let mut indices = Vec::new();
        indices.try_reserve_exact(BANNER_CAPACITY)?;
        ensure!(indices.capacity()==BANNER_CAPACITY,"banner exact reference capacity");
        let geometry = r
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source complete four banner cloth/bracket models"),
                contents: bytemuck::cast_slice(source.vertices()),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let references = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source banner references into existing lamp matrices"),
            size: (BANNER_CAPACITY * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = r
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Source whole banner atlas mips"),
            });
        let texture = source.prints().map(|rgba|crate::formed_sedan::upload_mips_levels(
            r,
            &mut encoder,
            rgba,
            source::WIDTH,
            source::HEIGHT,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            11,
        ));
        let sampler = r.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source banner Canvas SRGB linear anisotropy8"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: r.texture_filtering.authored(8),
            ..Default::default()
        });
        let layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source banner matrix references and artwork"),
                entries: &[
                    entry(0, true, 64, wgpu::ShaderStages::VERTEX),
                    entry(1, true, 4, wgpu::ShaderStages::VERTEX),
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let bind = texture.each_ref().map(|t|{let view=t.create_view(&Default::default());r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source banner existing model ownership"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: models.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: references.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        })});
        let empty = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("banner empty2"),
                entries: &[],
            });
        let pl = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source banner same camera and atmosphere"),
                bind_group_layouts: &[
                    Some(&r.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
            label: Some("Source unworn lamp-lit Canvas banner"),
            source: wgpu::ShaderSource::Wgsl(shader()?.into()),
        },r.shadow_quality());
        const ATTR: [wgpu::VertexAttribute; 4] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        let pipeline = pipeline(
            r,
            &module,
            &pl,
            "vs_banner",
            "fs_banner",
            44,
            &ATTR,
            0,
            samples,
        );
        let shadow_pipeline=crate::sun_shadows::vertex_pipeline(&r.device,&module,&[Some(&r.camera_layout),Some(&layout),Some(&empty),Some(shared)],"vs_banner",&[Some(wgpu::VertexBufferLayout{array_stride:44,step_mode:wgpu::VertexStepMode::Vertex,attributes:&ATTR})],Some(wgpu::Face::Back),None);
        r.queue.submit([encoder.finish()]);
        Ok(Self {
            source,
            geometry,
            references,
            bind,
            pipeline,shadow_pipeline,
            _texture: texture,phase:Default::default(),
            _sampler: sampler,
            indices,
            ranges: std::array::from_fn(|_| 0..0),
            gather: None,
        })
    }
    pub fn validate(
        &self,
        refs: &[Banner],
        source: &Prepared,
        counts: [u32; sop_world::models::street_lamps::CLOSE_PARTS.len()],
        models: usize,
    ) -> Result<()> {
        ensure!(
            refs.len() <= BANNER_CAPACITY,
            "complete Source banner family capacity"
        );
        let mut start = 0u32;
        let ranges: [Range<u32>; sop_world::models::street_lamps::CLOSE_PARTS.len()] = counts.map(|n| {
            let a = start;
            start += n;
            a..start
        });
        for row in refs {
            ensure!(
                row.design < 4
                    && (row.part as usize) < ranges.len()
                    && matches!(source.meshes()[row.part as usize].info.model, 0 | 7)
                    && (row.matrix as usize) < models
                    && ranges[row.part as usize].contains(&row.matrix),
                "Source banner exact arm model matrix ownership"
            );
        }
        Ok(())
    }
    pub fn update(&mut self, queue: &wgpu::Queue, refs: &[Banner], gather: u64) {
        if self.gather == Some(gather) {
            return;
        }
        self.indices.clear();
        for (design, range) in self.ranges.iter_mut().enumerate() {
            let start = self.indices.len() as u32;
            self.indices.extend(
                refs.iter()
                    .filter(|r| r.design as usize == design)
                    .map(|r| r.matrix),
            );
            *range = start..self.indices.len() as u32;
        }
        if !self.indices.is_empty() {
            queue.write_buffer(&self.references, 0, bytemuck::cast_slice(&self.indices));
        }
        self.gather = Some(gather);
    }
    pub fn draw<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        if self.indices.is_empty() {
            return;
        }
        p.set_pipeline(&self.pipeline);
        p.set_bind_group(1, &self.bind[self.phase.load(std::sync::atomic::Ordering::Relaxed)], &[]);
        p.set_vertex_buffer(0, self.geometry.slice(..));
        for (design, range) in self.ranges.iter().enumerate() {
            if range.is_empty() {
                continue;
            }
            p.draw(
                design as u32 * 408..(design as u32 + 1) * 408,
                range.clone(),
            );
            stats.street_banner_draws += 1;
            stats.street_banner_instances += u64::from(range.end - range.start);
            stats.triangles += 136 * u64::from(range.end - range.start);
        }
    }
    pub fn draw_sun_shadow<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        if self.indices.is_empty() {
            return;
        }
        p.set_pipeline(&self.shadow_pipeline);
        p.set_bind_group(1, &self.bind[self.phase.load(std::sync::atomic::Ordering::Relaxed)], &[]);
        p.set_vertex_buffer(0, self.geometry.slice(..));
        for (design, range) in self.ranges.iter().enumerate() {
            if range.is_empty() {
                continue;
            }
            p.draw(
                design as u32 * 408..(design as u32 + 1) * 408,
                range.clone(),
            );
            stats.street_banner_draws += 1;
            stats.street_banner_instances += u64::from(range.end - range.start);
            stats.triangles += 136 * u64::from(range.end - range.start);
        }
    }
    pub fn status(&self) -> BannerStatus {
        BannerStatus {
            instances: self.indices.len(),
            counts: self.ranges.each_ref().map(|r| r.end - r.start),
            gpu_bytes: BANNER_GPU_BYTES,
            gpu_allowance_bytes: BANNER_GPU_ALLOWANCE_BYTES,
            cpu_metadata_bytes: BANNER_CPU_BYTES,
            asset_bytes: self.source.retained_bytes(),
            asset_sha256: source::Prepared::encoded_sha256(),
            dynamic_shadows: false,
        }
    }
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct BannerStatus {
    pub instances: usize,
    pub counts: [u32; 4],
    pub gpu_bytes: u64,
    pub gpu_allowance_bytes: u64,
    pub cpu_metadata_bytes: usize,
    pub asset_bytes: usize,
    pub asset_sha256: &'static str,
    pub dynamic_shadows: bool,
}
