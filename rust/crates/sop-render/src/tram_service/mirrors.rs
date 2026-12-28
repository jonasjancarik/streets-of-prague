//! One rear camera for each 15T exterior mirror. Both use the current
//! scene poses and their own uniforms; no CPU readback or recursive views.
use crate::{
    Renderer,
    source_mirror::{MirrorFrame, ReadyMirror},
    source_scene::{OutputFormat, SCENE_FORMAT, SourceExtent},
};
use anyhow::Result;
use glam::{DMat4, DVec3, dvec3};
use std::sync::{Mutex, MutexGuard};

const W: u32 = 176;
const H: u32 = 304;
// Reserve for both sides at the highest supported MSAA even if AA changes
// while driving. Four HDR/depth samples plus one resolved HDR pixel.
pub(super) const TARGET_BYTES: u64 = 2 * W as u64 * H as u64 * (4 * (8 + 4) + 8);
pub(crate) struct Side {
    pub colour: wgpu::TextureView,
    pub resolve: Option<wgpu::TextureView>,
    pub depth: wgpu::TextureView,
    bind: wgpu::BindGroup,
}
pub(crate) struct Views {
    pub sides: [Side; 2],
    samples: u32,
}
pub(crate) struct Mirrors {
    pub cameras: [ReadyMirror; 2],
    pipeline: [wgpu::RenderPipeline; 2],
    views: Mutex<Option<Views>>,
}
impl Mirrors {
    pub async fn prepare(r: &Renderer, samples: u32) -> Result<Self> {
        let cameras = [
            r.prepare_source_mirror(samples).await?,
            r.prepare_source_mirror(samples).await?,
        ];
        let device = &r.device;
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
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    targets: &[Some(format.format().into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        Ok(Self {
            cameras,
            pipeline,
            views: Mutex::default(),
        })
    }
    pub fn targets(&self, device: &wgpu::Device, samples: u32) -> MutexGuard<'_, Option<Views>> {
        let mut views = self.views.lock().unwrap();
        if views.as_ref().is_none_or(|v| v.samples != samples) {
            let make = |format, count| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("15T rear view"),
                        size: wgpu::Extent3d {
                            width: W,
                            height: H,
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
                    depth: make(wgpu::TextureFormat::Depth32Float, samples),
                    bind,
                }
            });
            *views = Some(Views { sides, samples });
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
        let height = (h * 0.272).min(w * 0.30);
        let width = height * W as f32 / H as f32;
        pass.set_pipeline(&self.pipeline[index]);
        for (i, s) in views.sides.iter().enumerate() {
            let x = if i == 0 { w * 0.012 } else { w * 0.988 - width };
            pass.set_viewport(x, h * 0.26, width, height, 0., 1.);
            pass.set_bind_group(0, &s.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_viewport(0., 0., w, h, 0., 1.);
    }
}
/// Driver sits 34 cm left of centre. Aim down the body with a slight
/// outward cant so the side panels occupy the inboard edge of each image.
pub(crate) fn camera(cab: DMat4, origin: [f64; 3], side: f64, (trim,mode):([f64;2],u32)) -> MirrorFrame {
    let eye = cab.transform_point3(dvec3(1.05, 0.68, 0.34 + side * 1.72));
    // Wide road view, first platform edge or the rear of the consist.
    // Moving the hand control keeps its fine adjustment across presets.
    let (fall,cant,fov) = match mode {
        1 => (-0.65,0.22,1.24),
        2 => (-0.17,0.115,0.74),
        _ => (-0.31,0.185,1.13),
    };
    let direction = cab.transform_vector3(dvec3(-1.,fall+trim[1],side*cant+trim[0]));
    let view = DMat4::look_to_rh(eye, direction, DVec3::Y);
    let projection = DMat4::perspective_rh(fov, W as f64 / H as f64, 0.09, 115.);
    let vp = projection * view;
    MirrorFrame {
        view_projection: vp.as_mat4().to_cols_array_2d(),
        eye: eye.extend(1.).as_vec4().to_array(),
        projection: projection.as_mat4().to_cols_array_2d(),
        view: view.as_mat4().to_cols_array_2d(),
        origin,
        relative: (vp * DMat4::from_translation(origin.into()))
            .as_mat4()
            .to_cols_array_2d(),
        extent: [W, H],
        plane: 0.,
        texture: glam::Mat4::IDENTITY.to_cols_array_2d(),
    }
}
