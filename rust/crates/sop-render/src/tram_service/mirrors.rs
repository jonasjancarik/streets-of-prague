//! One rear camera for each 15T exterior mirror. Both use the current
//! scene poses and their own uniforms; no CPU readback or recursive views.
use crate::{
    Renderer,
    source_mirror::{MirrorFrame, ReadyMirror},
    source_scene::{OutputFormat, SCENE_FORMAT, SourceExtent},
};
use anyhow::Result;
mod monitors;
mod optics;
pub(super) use monitors::camera_mask;
pub(crate) use monitors::{Display, SCREEN_BYTES, Strip};
use std::sync::{Mutex, MutexGuard};

pub(super) const W: u32 = 184;
pub(super) const H: u32 = 336;
// A pair of sequential passes. Share depth (cleared and discarded every
// pass), but keep both colour attachments so the eight-way CCTV mode can
// preserve the other three rows on each side between frames.
const fn extent(samples: u32) -> [u32; 2] {
    if samples == 1 { [240, 448] } else { [W, H] }
}
const fn target_bytes(samples: u32) -> u64 {
    let [w, h] = extent(samples);
    let resolve = if samples > 1 { 2 * 8 } else { 0 };
    w as u64 * h as u64 * ((2 * 8 + 4) * samples as u64 + resolve)
}
// Reserve for the most expensive supported AA setting across quality changes.
pub(super) const TARGET_BYTES: u64 = target_bytes(4);
const _: () = assert!(target_bytes(1) <= TARGET_BYTES && TARGET_BYTES <= 2 * 176 * 304 * 56);
pub(crate) struct Side {
    pub colour: wgpu::TextureView,
    pub resolve: Option<wgpu::TextureView>,
    bind: wgpu::BindGroup,
}
pub(crate) struct Views {
    pub sides: [Side; 2],
    pub depth: wgpu::TextureView,
    pub extent: [u32; 2],
    car: u64,
    display: Display,
    next: u32,
    valid: u32,
    samples: u32,
}
pub(crate) struct Mirrors {
    // Each projection needs its own camera/facade/signal uniforms
    // until the common command buffer is submitted. The third slot
    // primes the LCD on a mode change without a third colour target.
    pub cameras: [ReadyMirror; 3],
    pub screens: wgpu::Buffer,
    pipeline: [wgpu::RenderPipeline; 2],
    views: Mutex<Option<Views>>,
}
impl Mirrors {
    pub async fn prepare(r: &Renderer, samples: u32) -> Result<Self> {
        let cameras = [
            r.prepare_source_mirror(samples).await?,
            r.prepare_source_mirror(samples).await?,
            r.prepare_source_mirror(samples).await?,
        ];
        let device = &r.device;
        let screens = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("15T projected camera screens"),
            size: SCREEN_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("15T rear views"),
            source: wgpu::ShaderSource::Wgsl(include_str!("mirrors.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("15T mirror image"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("15T mirror overlay"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = [OutputFormat::Bgra8Unorm, OutputFormat::Rgba8Unorm].map(|format| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("15T exterior mirror"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<monitors::Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Uint32,2=>Float32x4,3=>Float32x2,4=>Float32x3],
                    })],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    targets: &[Some(format.format().into())],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        Ok(Self {
            cameras,
            screens,
            pipeline,
            views: Mutex::default(),
        })
    }
    pub fn targets(&self, device: &wgpu::Device, samples: u32) -> MutexGuard<'_, Option<Views>> {
        let mut views = self.views.lock().unwrap();
        if views.as_ref().is_none_or(|v| v.samples != samples) {
            let [width, height] = extent(samples);
            let make = |format, count| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("15T rear view"),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: count,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | if count == 1 && format == SCENE_FORMAT {
                                wgpu::TextureUsages::TEXTURE_BINDING
                            } else {
                                wgpu::TextureUsages::empty()
                            },
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            let sides = std::array::from_fn(|_| {
                let image = make(SCENE_FORMAT, 1);
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("15T glass"),
                    layout: &self.pipeline[0].get_bind_group_layout(0),
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&image),
                    }],
                });
                let (colour, resolve) = if samples > 1 {
                    (make(SCENE_FORMAT, samples), Some(image))
                } else {
                    (image, None)
                };
                Side {
                    colour,
                    resolve,
                    bind,
                }
            });
            *views = Some(Views {
                sides,
                depth: make(wgpu::TextureFormat::Depth32Float, samples),
                extent: [width, height],
                samples,
                car: 0,
                display: Display::Mirrors,
                next: 0,
                valid: 0,
            });
        }
        views
    }
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        extent: SourceExtent,
        index: usize,
    ) {
        let w = extent.width() as f32;
        let h = extent.height() as f32;
        pass.set_pipeline(&self.pipeline[index]);
        pass.set_vertex_buffer(0, self.screens.slice(..));
        if matches!(views.display, Display::RoadPreview(_)) && views.valid >= 2 {
            // The central LCD uses the lower half of the first image.
            // Draw it on the actual desk before switching to inset viewports.
            pass.set_bind_group(0, &views.sides[0].bind, &[]);
            pass.draw(8..12, 0..1);
        }
        for (i, s) in views.sides[..views.count()].iter().enumerate() {
            if views.display.insets() {
                let [x, y, width, height] = super::cab::glance::inset([w, h], i);
                pass.set_viewport(x, y, width, height, 0., 1.);
            }
            pass.set_bind_group(0, &s.bind, &[]);
            let start = 4 * i as u32;
            pass.draw(start..start + 4, 0..1);
        }
        pass.set_viewport(0., 0., w, h, 0., 1.);
    }
}
