//! Retained native street-map view. Coordinates are map metres, never terrain.
mod poster;
use crate::minimap::{Layer, Segment};
use anyhow::{Result, ensure};
use poster::{LAYERS, LIMITS, MARKS};
use sop_world::geo::poster_sheet::{Sheet, View as PosterView};
use std::sync::{Arc, Weak};
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
pub fn rect(width: u32, height: u32, dpr: f32) -> Result<Rect> {
    ensure!(
        width >= 320 && height >= 240 && dpr.is_finite() && (0.5..=2.).contains(&dpr),
        "map output extent"
    );
    let dpr = dpr.min((height as f32 / 320.).max(0.5));
    Ok(Rect {
        x: 20. * dpr,
        y: 150. * dpr,
        width: width as f32 - 40. * dpr,
        height: height as f32 - 170. * dpr,
    })
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Frame {
    pub owner: u64,
    pub width: u32,
    pub height: u32,
    pub dpr: f32,
    pub centre: [f64; 2],
    pub half_height: f64,
    /// Actual backing-road-layer centre, in the same local coordinate domain.
    pub road_centre: [f64; 2],
    pub me: [f64; 2],
    pub heading: f64,
    pub selected: Option<[f64; 2]>,
}
impl Frame {
    pub fn poster_view(self) -> Result<PosterView> {
        let r = rect(self.width, self.height, self.dpr)?;
        Ok(PosterView {
            size: [r.width.round() as u32, r.height.round() as u32],
            centre: self.centre,
            dpr: f64::from(self.dpr),
            pixels_per_metre: f64::from(r.height) / (2. * self.half_height),
        })
    }
    pub fn validate(self) -> Result<Self> {
        rect(self.width, self.height, self.dpr)?;
        ensure!(
            self.centre
                .into_iter()
                .chain(self.road_centre)
                .chain(self.me)
                .chain(self.selected.into_iter().flatten())
                .all(|v| v.is_finite() && v.abs() <= 1e7)
                && self.heading.is_finite()
                && (1. ..=1_000_000.).contains(&self.half_height),
            "map coordinates"
        );
        Ok(self)
    }
    pub fn point(self, pixel: [f64; 2]) -> Result<Option<[f64; 2]>> {
        self.validate()?;
        ensure!(pixel.into_iter().all(f64::is_finite), "map pointer");
        let r = rect(self.width, self.height, self.dpr)?;
        let [x, y] = pixel;
        if x < f64::from(r.x)
            || y < f64::from(r.y)
            || x > f64::from(r.x + r.width)
            || y > f64::from(r.y + r.height)
        {
            return Ok(None);
        }
        let scale = self.half_height * 2. / f64::from(r.height);
        Ok(Some([
            self.centre[0] + (x - f64::from(r.x + r.width / 2.)) * scale,
            self.centre[1] - (y - f64::from(r.y + r.height / 2.)) * scale,
        ]))
    }
    pub fn pixel(self, point: [f64; 2]) -> Result<[f64; 2]> {
        self.validate()?;
        ensure!(
            point.into_iter().all(|v| v.is_finite() && v.abs() <= 1e7),
            "map point"
        );
        let r = rect(self.width, self.height, self.dpr)?;
        let k = f64::from(r.height) / (self.half_height * 2.);
        Ok([
            f64::from(r.x + r.width / 2.) + (point[0] - self.centre[0]) * k,
            f64::from(r.y + r.height / 2.) - (point[1] - self.centre[1]) * k,
        ])
    }
}
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub frame: Frame,
    pub roads: Layer<'a>,
    pub outline: &'a [Segment],
    pub outside: &'a [[f32; 2]],
    pub latitude: f64,
    pub sheet: Option<&'a Arc<Sheet>>,
    pub show_actor: bool,
}

const MAX_OUTLINE: usize = 4096;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    extent: [f32; 4],
    rect: [f32; 4],
    view: [f32; 4],
    actor: [f32; 4],
    pin: [f32; 4],
    colour: [f32; 4],
    settings: [f32; 4],
}
pub(crate) struct Gpu {
    layout: wgpu::BindGroupLayout,
    poster: wgpu::Texture,
    credit: Option<sop_world::streaming::TemporaryGpu>,
    sheet: Weak<Sheet>,
    ready: bool,
    show_actor: bool,
    roads: wgpu::Buffer,
    outline: wgpu::Buffer,
    uniforms: [wgpu::Buffer; LAYERS],
    binds: [wgpu::BindGroup; LAYERS],
    pipelines: [[wgpu::RenderPipeline; 4]; 3],
    format: wgpu::TextureFormat,
    frame: Option<Frame>,
    ends: [u32; 3],
    outline_count: u32,
    outside_count: u32,
    latitude: f64,
    uploaded: Option<(u64, u64)>,
    outline_owner: Option<u64>,
    uploads: u64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub visible: bool,
    pub roads: u32,
    pub outline: u32,
    pub outside_triangles: u32,
    pub buffer_bytes: u64,
    pub texture_bytes: u64,
    pub vector_ready: bool,
    pub uploads: u64,
    pub frame: Option<Frame>,
}
fn surface(device: &wgpu::Device, size: [u32; 2]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("OpenFreeMap poster"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms: &[wgpu::Buffer; LAYERS],
    poster: &wgpu::Texture,
) -> [wgpu::BindGroup; LAYERS] {
    let view = poster.create_view(&Default::default());
    std::array::from_fn(|i| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map view"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms[i].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        })
    })
}
impl Gpu {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let roads = buffer(
            "retained navigation map roads",
            (crate::minimap::MAX_SEGMENTS * std::mem::size_of::<Segment>()) as u64,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        let outline = buffer(
            "source Prague boundary",
            (MAX_OUTLINE * std::mem::size_of::<Segment>()) as u64,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        let uniforms = std::array::from_fn(|_| {
            buffer(
                "map view/style",
                std::mem::size_of::<Uniform>() as u64,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            )
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map view"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let poster = surface(device, [1, 1]);
        let binds = bind(device, &layout, &uniforms, &poster);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("native street-map view"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../../shaders/navigation_map.wgsl").into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("navigation map"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = [
            format,
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ]
        .map(|format| {
            std::array::from_fn(|kind| {
                let buffers = [Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Segment>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2],
                })];
                let mask = [Some(wgpu::VertexBufferLayout {
                    array_stride: 8,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x2],
                })];
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("navigation map"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(match kind {
                            1 => "line",
                            3 => "boundary",
                            _ => "background",
                        }),
                        compilation_options: Default::default(),
                        buffers: match kind {
                            1 => &buffers,
                            3 => &mask,
                            _ => &[],
                        },
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(["paper", "stroke", "markers", "shade"][kind]),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: &[("srgb_output", if format.is_srgb() { 1. } else { 0. })],
                            ..Default::default()
                        },
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: if kind == 3 {
                            wgpu::PrimitiveTopology::TriangleList
                        } else {
                            wgpu::PrimitiveTopology::TriangleStrip
                        },
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
            })
        });
        Self {
            layout,
            poster,
            credit: None,
            sheet: Weak::new(),
            ready: false,
            show_actor: false,
            roads,
            outline,
            uniforms,
            binds,
            pipelines,
            format,
            frame: None,
            ends: [0; 3],
            outline_count: 0,
            outside_count: 0,
            latitude: 0.,
            uploaded: None,
            outline_owner: None,
            uploads: 0,
        }
    }
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        picture: Option<Picture<'_>>,
        cache: &sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
    ) -> Result<(u64, u64)> {
        let Some(p) = picture else {
            if self.poster.width() != 1 {
                self.poster = surface(device, [1, 1]);
                self.binds = bind(device, &self.layout, &self.uniforms, &self.poster);
            }
            self.credit = None;
            self.sheet = Weak::new();
            self.ready = false;
            self.frame = None;
            return Ok((0, 0));
        };
        p.frame.validate()?;
        ensure!(p.latitude.abs() < 90., "map latitude");
        let view = p.frame.poster_view()?;
        let zoom = poster::zoom(view.pixels_per_metre / view.dpr, p.latitude);
        ensure!((9. ..=18.5).contains(&zoom), "Source map zoom range");
        let roads_changed = self.uploaded != Some((p.frame.owner, p.roads.revision));
        let outline_changed = self.outline_owner != Some(p.frame.owner);
        if roads_changed {
            p.roads.validate()?;
        }
        if outline_changed {
            ensure!(
                p.outline.len() <= MAX_OUTLINE
                    && p.outside.len().is_multiple_of(3)
                    && p.outside.len() <= 2 * (MAX_OUTLINE - p.outline.len())
                    && p.outside
                        .iter()
                        .flatten()
                        .all(|v| v.is_finite() && v.abs() <= 1e7)
                    && p.outline.iter().all(|s| s
                        .a
                        .into_iter()
                        .chain(s.b)
                        .all(|v| v.is_finite() && v.abs() <= 1e7)),
                "map boundary geometry"
            );
        }
        let (mut bytes, mut calls) = (0, 0);
        if self.uploaded != Some((p.frame.owner, p.roads.revision)) {
            if !p.roads.segments.is_empty() {
                let raw = bytemuck::cast_slice(p.roads.segments);
                queue.write_buffer(&self.roads, 0, raw);
                bytes += raw.len() as u64;
                calls += 1;
            }
            self.ends = p.roads.ends;
            self.uploaded = Some((p.frame.owner, p.roads.revision));
            self.uploads += 1;
        }
        if self.outline_owner != Some(p.frame.owner) {
            if !p.outline.is_empty() {
                let raw = bytemuck::cast_slice(p.outline);
                queue.write_buffer(&self.outline, 0, raw);
                bytes += raw.len() as u64;
                calls += 1;
            }
            // The immutable outline and its exterior share one allocation and owner.
            if !p.outside.is_empty() {
                let raw = bytemuck::cast_slice(p.outside);
                queue.write_buffer(&self.outline, size_of_val(p.outline) as u64, raw);
                bytes += raw.len() as u64;
                calls += 1;
            }
            self.outside_count = p.outside.len() as u32;
            self.outline_count = p.outline.len() as u32;
            self.outline_owner = Some(p.frame.owner);
        }
        self.ready = false;
        self.show_actor = p.show_actor;
        if let Some(sheet) = p.sheet {
            let [w, h] = view.size;
            ensure!(
                sheet.view == view
                    && w.max(h) <= device.limits().max_texture_dimension_2d
                    && u64::from(w) * u64::from(h) * 4 == sheet.rgba.len() as u64,
                "poster exact frame"
            );
            let current = self
                .credit
                .as_ref()
                .is_some_and(|c| cache.owns_temporary_gpu(c));
            if !current || !self.sheet.ptr_eq(&Arc::downgrade(sheet)) {
                if !current || (self.poster.width(), self.poster.height()) != (w, h) {
                    let Some(charge) = cache.reserve_temporary_gpu(sheet.rgba.len()) else {
                        self.latitude = p.latitude;
                        self.frame = Some(p.frame);
                        return Ok((bytes, calls));
                    };
                    self.poster = surface(device, [w, h]);
                    self.binds = bind(device, &self.layout, &self.uniforms, &self.poster);
                    self.credit = Some(charge);
                }
                queue.write_texture(
                    self.poster.as_image_copy(),
                    &sheet.rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: None,
                    },
                    self.poster.size(),
                );
                self.sheet = Arc::downgrade(sheet);
                bytes += sheet.rgba.len() as u64;
                calls += 1;
            }
            self.ready = true;
        }
        self.latitude = p.latitude;
        self.frame = Some(p.frame);
        Ok((bytes, calls))
    }
    pub fn extent(&self, queue: &wgpu::Queue, width: u32, height: u32) -> Result<(u64, u64)> {
        let Some(mut f) = self.frame else {
            return Ok((0, 0));
        };
        f.width = width;
        f.height = height;
        f.validate()?;
        let r = rect(width, height, f.dpr)?;
        let css_per_metre = f64::from(r.height) / (2. * f.half_height * f64::from(f.dpr));
        let styles = poster::styles(poster::zoom(css_per_metre, self.latitude));
        for (i, uniform) in self.uniforms.iter().enumerate() {
            let (width_css, colour) = styles[i];
            let u = Uniform {
                extent: [
                    width as f32,
                    height as f32,
                    f.dpr,
                    r.height / (2. * f.half_height as f32),
                ],
                rect: [r.x, r.y, r.width, r.height],
                view: [
                    f.centre[0] as f32,
                    f.centre[1] as f32,
                    f.road_centre[0] as f32,
                    f.road_centre[1] as f32,
                ],
                actor: [
                    f.me[0] as f32,
                    f.me[1] as f32,
                    f32::from(self.show_actor),
                    0.,
                ],
                pin: f
                    .selected
                    .map_or([0.; 4], |p| [p[0] as f32, p[1] as f32, 1., 0.]),
                colour,
                settings: [
                    width_css,
                    if i == LIMITS { 1. } else { 0. },
                    f32::from(self.ready),
                    0.,
                ],
            };
            queue.write_buffer(uniform, 0, bytemuck::bytes_of(&u));
        }
        Ok(((LAYERS * size_of::<Uniform>()) as u64, LAYERS as u64))
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, format: wgpu::TextureFormat) -> u64 {
        if self.frame.is_none() {
            return 0;
        }
        let i = if format == self.format {
            0
        } else if format == wgpu::TextureFormat::Bgra8Unorm {
            1
        } else if format == wgpu::TextureFormat::Rgba8Unorm {
            2
        } else {
            return 0;
        };
        pass.set_pipeline(&self.pipelines[i][0]);
        pass.set_bind_group(0, &self.binds[0], &[]);
        pass.draw(0..4, 0..1);
        let mut draws = 1;
        pass.set_pipeline(&self.pipelines[i][1]);
        pass.set_vertex_buffer(0, self.roads.slice(..));
        let mut start = 0;
        for group in 0..if self.ready { 0 } else { 3 } {
            let end = self.ends[group];
            if end > start {
                for style in &self.binds[2 * group..2 * group + 2] {
                    pass.set_bind_group(0, style, &[]);
                    pass.draw(0..4, start..end);
                    draws += 1;
                }
            }
            start = end;
        }
        if self.outside_count > 0 {
            let offset = u64::from(self.outline_count) * size_of::<Segment>() as u64;
            pass.set_pipeline(&self.pipelines[i][3]);
            pass.set_bind_group(0, &self.binds[LIMITS], &[]);
            pass.set_vertex_buffer(0, self.outline.slice(offset..));
            pass.draw(0..self.outside_count, 0..1);
            draws += 1;
        }
        if self.outline_count > 0 {
            pass.set_pipeline(&self.pipelines[i][1]);
            pass.set_bind_group(0, &self.binds[LIMITS], &[]);
            pass.set_vertex_buffer(0, self.outline.slice(..));
            pass.draw(0..4, 0..self.outline_count);
            draws += 1;
        }
        pass.set_pipeline(&self.pipelines[i][2]);
        pass.set_bind_group(0, &self.binds[MARKS], &[]);
        pass.draw(0..4, 0..1);
        draws + 1
    }
    pub fn status(&self) -> Status {
        Status {
            visible: self.frame.is_some(),
            vector_ready: self.ready,
            texture_bytes: u64::from(self.poster.width()) * u64::from(self.poster.height()) * 4,
            roads: self.ends[2],
            outline: self.outline_count,
            outside_triangles: self.outside_count / 3,
            buffer_bytes: self.roads.size()
                + self.outline.size()
                + self.uniforms.iter().map(wgpu::Buffer::size).sum::<u64>(),
            uploads: self.uploads,
            frame: self.frame,
        }
    }
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_compiles_real_map_for_display_and_capture() {
    // Naga accepts terminating discard. FXC can still reject the translated
    // entry point with X3507, invalidating every command buffer using it.
    fn ready<F: std::future::Future>(f: F) -> F::Output {
        use std::{
            task::{Context, Poll, Waker},
            time::{Duration, Instant},
        };
        let mut f = std::pin::pin!(f);
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Poll::Ready(value) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                return value;
            }
            assert!(Instant::now() < deadline, "DX12 map device timeout");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12;
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = ready(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .unwrap();
    assert_eq!(adapter.get_info().backend, wgpu::Backend::Dx12);
    assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    let (device, queue) =
        ready(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut map = Gpu::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb);
    if let Some(path) = std::env::var_os("SOP_TEST_POSTER_RGBA") {
        use sop_world::streaming::{Budget, Cache};
        let cache = Cache::<sop_world::tile_job::PreparedTile>::new(Budget::default()).unwrap();
        let initial = cache.gpu_limit();
        let frame = Frame {
            owner: 1,
            width: 808,
            height: 938,
            dpr: 1.,
            centre: [0., 0.],
            road_centre: [0., 0.],
            me: [0., 0.],
            heading: 0.,
            selected: Some([220., 110.]),
            half_height: 384. / 0.55,
        };
        let sheet = Arc::new(Sheet {
            view: frame.poster_view().unwrap(),
            rgba: std::fs::read(path).unwrap(),
            features: 0,
            tiles: 1,
            labels: 0,
            names: Default::default(),
        });
        let picture = Picture {
            frame,
            show_actor: true,
            roads: Layer {
                revision: 1,
                segments: &[],
                ends: [0; 3],
            },
            outline: &[],
            outside: &[],
            latitude: 50.,
            sheet: Some(&sheet),
        };
        assert_eq!(
            map.update(&device, &queue, Some(picture), &cache).unwrap(),
            (768 * 768 * 4, 1)
        );
        assert!(map.status().vector_ready);
        assert_eq!(initial - cache.gpu_limit(), 768 * 768 * 4);
        assert_eq!(
            map.update(&device, &queue, Some(picture), &cache).unwrap(),
            (0, 0)
        );
        map.extent(&queue, frame.width, frame.height).unwrap();
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("DX12 poster capture"),
                size: wgpu::Extent3d {
                    width: frame.width,
                    height: frame.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("poster display validation"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            assert!(map.draw(&mut pass, wgpu::TextureFormat::Rgba8Unorm) >= 2);
        }
        queue.submit([encoder.finish()]);
        map.update(&device, &queue, None, &cache).unwrap();
        assert_eq!(cache.gpu_limit(), initial);
    }
    if let Some(error) = ready(errors.pop()) {
        panic!("DX12 street map pipelines failed: {error}");
    }
}
