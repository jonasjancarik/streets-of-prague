//! Shared source tunnel textures. Decode/mips are readiness work, never draw work.
mod filtering;
use anyhow::{Context, Result, ensure};
use image::{DynamicImage, ImageDecoder, codecs::webp::WebPDecoder};
use std::io::Cursor;

pub const MAX_ENCODED_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_CHAIN_BYTES: usize = 8 * 1024 * 1024;
pub const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct MipLevel {
    pub width: u32,
    pub height: u32,
    /// Top row first; source flipY is applied by the sampling shader.
    pub rgba: Vec<u8>,
}
pub struct TextureChain {
    pub levels: Vec<MipLevel>,
}
impl TextureChain {
    pub fn decode_webp(encoded: &[u8], max_dimension: u32) -> Result<Self> {
        ensure!(
            encoded.len() <= MAX_ENCODED_BYTES,
            "tunnel encoded texture exceeds budget"
        );
        let decoder = WebPDecoder::new(Cursor::new(encoded)).context("tunnel WebP header")?;
        ensure!(
            !decoder.has_animation(),
            "animated tunnel texture unsupported"
        );
        let (width, height) = decoder.dimensions();
        Self::validate_dimensions(width, height, max_dimension)?;
        let rgba = DynamicImage::from_decoder(decoder)
            .context("tunnel WebP pixels")?
            .into_rgba8();
        Self::from_rgba(width, height, rgba.into_raw(), max_dimension)
    }
    pub fn validate_dimensions(width: u32, height: u32, max_dimension: u32) -> Result<usize> {
        ensure!(
            width > 0 && height > 0 && width <= max_dimension && height <= max_dimension,
            "tunnel texture exceeds device dimensions"
        );
        let (mut w, mut h, mut bytes) = (width, height, 0_u64);
        loop {
            let level_bytes = u64::from(w)
                .checked_mul(u64::from(h))
                .and_then(|n| n.checked_mul(4))
                .context("tunnel mip size overflow")?;
            bytes = bytes
                .checked_add(level_bytes)
                .context("tunnel mip size overflow")?;
            ensure!(
                bytes <= MAX_CHAIN_BYTES as u64,
                "tunnel decoded mip chain exceeds budget"
            );
            if w == 1 && h == 1 {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        Ok(bytes as usize)
    }
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>, max_dimension: u32) -> Result<Self> {
        let bytes = Self::validate_dimensions(width, height, max_dimension)?;
        ensure!(
            rgba.len() as u64 == u64::from(width) * u64::from(height) * 4,
            "tunnel RGBA pixel count disagrees with dimensions"
        );
        let mut levels = vec![MipLevel {
            width,
            height,
            rgba,
        }];
        while levels.last().is_some_and(|m| m.width > 1 || m.height > 1) {
            let source = levels.last().unwrap();
            let width = (source.width / 2).max(1);
            let height = (source.height / 2).max(1);
            let mut rgba = vec![0; width as usize * height as usize * 4];
            for y in 0..height {
                for x in 0..width {
                    // Three WebGPUTexturePassUtils generates each mip with a
                    // linear textureSample at destination texel centers. Odd
                    // source dimensions therefore are not area-box resampled.
                    let sx =
                        (f64::from(x) + 0.5) * f64::from(source.width) / f64::from(width) - 0.5;
                    let sy =
                        (f64::from(y) + 0.5) * f64::from(source.height) / f64::from(height) - 0.5;
                    let x0 = sx.floor() as u32;
                    let y0 = sy.floor() as u32;
                    let x1 = (x0 + 1).min(source.width - 1);
                    let y1 = (y0 + 1).min(source.height - 1);
                    let (fx, fy) = (sx.fract(), sy.fract());
                    for channel in 0..4 {
                        let read = |x, y| {
                            let v = f64::from(
                                source.rgba[(y * source.width + x) as usize * 4 + channel],
                            ) / 255.;
                            if channel < 3 { srgb_to_linear(v) } else { v }
                        };
                        let top = read(x0, y0) * (1. - fx) + read(x1, y0) * fx;
                        let bottom = read(x0, y1) * (1. - fx) + read(x1, y1) * fx;
                        let v = top * (1. - fy) + bottom * fy;
                        let v = if channel < 3 { linear_to_srgb(v) } else { v };
                        rgba[(y * width + x) as usize * 4 + channel] =
                            (v * 255.).round().clamp(0., 255.) as u8;
                    }
                }
            }
            levels.push(MipLevel {
                width,
                height,
                rgba,
            });
        }
        let chain = Self { levels };
        debug_assert_eq!(chain.bytes(), bytes);
        Ok(chain)
    }
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(|m| m.rgba.len()).sum()
    }
}
fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}
fn linear_to_srgb(value: f64) -> f64 {
    if value <= 0.0031308 {
        value * 12.92
    } else {
        1.055 * value.powf(1. / 2.4) - 0.055
    }
}

pub fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRIBUTES: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<sop_world::Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}
pub fn validate_capabilities(
    format: wgpu::TextureFormatFeatures,
    downlevel: wgpu::DownlevelFlags,
) -> Result<()> {
    ensure!(
        format
            .allowed_usages
            .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
            && format
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
        "adapter cannot sample/upload filtered sRGB tunnel textures"
    );
    ensure!(
        downlevel.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING),
        "adapter cannot preserve source tunnel anisotropy4"
    );
    Ok(())
}

pub(super) struct TunnelMaterials {
    pub layout: wgpu::BindGroupLayout,
    pub pipelines: [wgpu::RenderPipeline; 2],
    finishes: [Finish; 2],
    _sampler: wgpu::Sampler,
    /// Decoded RGBA mip payload only; no CPU chain remains resident afterwards.
    pub preparation_chain_bytes: u64,
}
struct Finish {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
}
impl TunnelMaterials {
    pub(crate) fn new(device:&wgpu::Device,queue:&wgpu::Queue,camera:&wgpu::BindGroupLayout,format:wgpu::TextureFormat,chains:&[TextureChain;2],filtering:crate::texture_filtering::Filtering,pictures:[crate::texture_resolution::Picture<'_>;2])->Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shared tunnel finish layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&filtering.sampler(sampler_descriptor()));
        let mut pictures=pictures.into_iter();
        let finishes = std::array::from_fn(|i| {
            let picture=pictures.next().expect("two checked Source tunnel pictures");
            let base=&chains[i].levels[0];
            let texture=if picture.quote.size==[base.width,base.height]{
            let chain = &chains[i];
            let base = &chain.levels[0];
            picture.full_chain();
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(if i == 0 {
                    "shared tunnel wall"
                } else {
                    "shared tunnel soffit"
                }),
                size: wgpu::Extent3d {
                    width: base.width,
                    height: base.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: chain.levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TEXTURE_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (level, mip) in chain.levels.iter().enumerate() {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: level as u32,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &mip.rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(mip.width * 4),
                        rows_per_image: Some(mip.height),
                    },
                    wgpu::Extent3d {
                        width: mip.width,
                        height: mip.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
            texture
            }else{picture.prepare_mips(TEXTURE_FORMAT)};
            let view = texture.create_view(&Default::default());
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("retained tunnel finish"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            });
            Finish { texture, bind }
        });
        let pipelines = [false, true]
            .map(|double_sided| pipeline(device, camera, &layout, format, double_sided));
        Self {
            pipelines,
            layout,
            finishes,
            _sampler: sampler,
            preparation_chain_bytes: chains.iter().map(|c| c.bytes() as u64).sum(),
        }
    }
    pub fn bind(&self, family: sop_world::MaterialFamily) -> &wgpu::BindGroup {
        &self.finishes[match family {
            sop_world::MaterialFamily::TunnelWall => 0,
            sop_world::MaterialFamily::TunnelSoffit => 1,
            sop_world::MaterialFamily::KerbStone | sop_world::MaterialFamily::GraniteTread | sop_world::MaterialFamily::CharlesStone | sop_world::MaterialFamily::FlatLit | sop_world::MaterialFamily::Asphalt | sop_world::MaterialFamily::Pavement | sop_world::MaterialFamily::Setts | sop_world::MaterialFamily::AreaAsphalt | sop_world::MaterialFamily::AreaSetts | sop_world::MaterialFamily::ShelteredAsphalt | sop_world::MaterialFamily::AreaFlatLit | sop_world::MaterialFamily::CourtPaint | sop_world::MaterialFamily::ZebraPaint | sop_world::MaterialFamily::TactileStuds | sop_world::MaterialFamily::TactileRibs | sop_world::MaterialFamily::LanePaint | sop_world::MaterialFamily::ParkingPaint | sop_world::MaterialFamily::ArrowPaint |  sop_world::MaterialFamily::Passage(_) => {
                unreachable!("flat material has no finish texture")
            }
        }]
        .bind
    }
    pub fn texture_bytes(&self) -> u64 {
        self.finishes
            .iter()
            .map(|f| {
                let (mut w, mut h, mut bytes) = (f.texture.width(), f.texture.height(), 0_u64);
                for _ in 0..f.texture.mip_level_count() {
                    bytes += u64::from(w) * u64::from(h) * 4;
                    w = (w / 2).max(1);
                    h = (h / 2).max(1);
                }
                bytes
            })
            .sum()
    }
}
fn pipeline(
    device: &wgpu::Device,
    camera: &wgpu::BindGroupLayout,
    material: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    double_sided: bool,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shared source tunnel pipeline"),
        bind_group_layouts: &[Some(camera), Some(material)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("unlit sRGB tunnel finish"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/tunnel.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if double_sided {
            "unlit tunnel double sided"
        } else {
            "unlit tunnel front sided"
        }),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: if double_sided {
                None
            } else {
                Some(wgpu::Face::Back)
            },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub fn sampler_descriptor() -> wgpu::SamplerDescriptor<'static> {
    wgpu::SamplerDescriptor {
        label: Some("source tunnel repeat-U clamp-V anisotropy4"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    }
}
