//! Retained shared ordinary source traffic bodies. Gameplay/identity/pose/paint
//! selection belongs to the host. No per-car GPU bindings or geometry rewrites.
use crate::pipeline_builds::PipelineBuild as _;
use crate::{CameraUniform, Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, vehicle::FourWheelClass};
use sop_world::models::traffic::{CLASSES, PreparedTrafficBodies};
use std::{mem::size_of, ops::Range};
use wgpu::util::DeviceExt;
pub const MAX_INSTANCES: usize = 1024;
pub mod fleet;
pub mod near;
pub mod capacity;
pub mod kit;
pub(crate) mod impacts;
pub const FAR_IMPACT_BYTES:usize=impacts::bytes(MAX_INSTANCES);
pub const MAX_CANDIDATES: usize = 16384;
pub const INSTANCE_BYTES: usize = 80;
pub const VERTEX_WGSL: &str = include_str!("../../../shaders/traffic_vertex.wgsl");
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub class: FourWheelClass,
    pub model: [[f32; 4]; 4],
    /// Linear RGB. w=1 ordinary, 2 charred, 2048 + area/char/lamp bits on far pages.
    pub paint: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    paint: [f32; 4],
}
const _: () = assert!(size_of::<Packed>() == INSTANCE_BYTES);
#[derive(Clone, Copy)]
struct Tagged {
    class: usize,
    visible:bool,
    part:u8,
    packed: Packed,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub candidates: usize,
    pub visible: usize,
    pub culled: usize,
    pub class_counts: [usize; CLASSES.len()],
}
/// Additional bounded offscreen-tag padding and eight depth-only ranges.
pub(crate) const SHADOW_CPU_BYTES:usize=MAX_INSTANCES*(size_of::<Tagged>()-size_of::<usize>()-size_of::<Packed>())+size_of::<Runs>();
/// Rows of each class that wear each of its `traffic::Body::parts`.
type Runs = [[Range<u32>; PARTS]; CLASSES.len()];
const PARTS: usize = 4;
/// Metres of car to half the height of the view, beyond which it wears its smaller body:
/// 4.6 m are then about 75 of 1080 lines.
const SMALL: f32 = 34.;
struct Staged {
    camera: CameraUniform,
    status: Status,
    ranges: Runs,
    shadow: Runs,
}
struct Frame {
    scratch: Vec<Tagged>,
    packed: Vec<Packed>,
    ranges: Runs,
    shadow_ranges:Runs,
    camera: Option<CameraUniform>,
    status: Status,
}
fn class_index(class: FourWheelClass) -> Result<usize> {
    CLASSES
        .iter()
        .position(|c| *c == class)
        .context("unsupported city car class")
}
fn validate_instance(i: Instance) -> Result<glam::Mat4> {
    ensure!(
        i.model
            .iter()
            .flatten()
            .chain(i.paint.iter())
            .all(|v| v.is_finite()),
        "nonfinite city car instance"
    );
    ensure!(
        i.model[0][3] == 0. && i.model[1][3] == 0. && i.model[2][3] == 0. && i.model[3][3] == 1.,
        "city car model must be affine"
    );
    ensure!(
        i.paint[..3].iter().all(|v| (0. ..=1.).contains(v)) && matches!(i.paint[3],1.|2.),
        "city car paint requires linear RGB/alpha1"
    );
    let m = glam::Mat4::from_cols_array_2d(&i.model);
    let determinant = m.determinant();
    ensure!(
        determinant.is_finite() && determinant > 1e-12,
        "singular/mirrored city car model"
    );
    Ok(m)
}
pub(crate) use sop_world::chunks::bounds_visible as visible;
/// Keep the accepted buffer and its instance indices intact. A car can be
/// behind the main camera yet in the directional light's projection. Clip
/// only against that pass, coalescing surviving runs in original draw order.
fn caster_runs(
    packed: &[Packed],
    range: Range<u32>,
    bounds: [[f32; 3]; 2],
    light: glam::Mat4,
    mut emit: impl FnMut(Range<u32>),
) {
    let mut start = range.start;
    for i in range.clone() {
        let model = glam::Mat4::from_cols_array_2d(&packed[i as usize].model);
        if !visible(bounds, light * model) {
            if start < i { emit(start..i); }
            start = i + 1;
        }
    }
    if start < range.end { emit(start..range.end); }
}
impl Frame {
    fn new() -> Self {
        Self {
            scratch: Vec::with_capacity(MAX_INSTANCES),
            packed: Vec::with_capacity(MAX_INSTANCES),
            ranges: std::array::from_fn(|_| std::array::from_fn(|_| 0..0)),
            shadow_ranges:std::array::from_fn(|_|std::array::from_fn(|_| 0..0)),
            camera: None,
            status: Status::default(),
        }
    }
    #[cfg(test)]
    fn prepare(
        &mut self,
        camera: Camera,
        aspect: f32,
        bounds: &[[[f32; 3]; 2]; CLASSES.len()],
        instances: impl IntoIterator<Item = Instance>,
    ) -> Result<(CameraUniform, Status, Runs)> {
        let staged = self.stage(camera,aspect,bounds,instances)?;
        self.pack(&staged);
        Ok((staged.camera,staged.status,staged.ranges))
    }
    fn stage(
        &mut self,
        camera: Camera,
        aspect: f32,
        bounds: &[[[f32; 3]; 2]; CLASSES.len()],
        instances: impl IntoIterator<Item = Instance>,
    ) -> Result<Staged> {
        ensure!(aspect.is_finite() && aspect > 0., "city car aspect");
        let camera = CameraUniform::new(camera, aspect);
        let vp = glam::Mat4::from_cols_array_2d(&camera.view_projection);
        ensure!(
            vp.is_finite() && vp.determinant().is_finite() && vp.determinant() != 0.,
            "city car camera"
        );
        // Half the view's height at one metre, whichever way the camera points.
        let tall = glam::Vec3::from(vp.row(1).truncate()).length();
        self.scratch.clear();
        let mut totals = [[[0u32; PARTS]; 2]; CLASSES.len()];
        let mut status = Status::default();
        for i in instances {
            ensure!(
                status.candidates < MAX_CANDIDATES,
                "city car candidate work budget"
            );
            status.candidates += 1;
            let class = class_index(i.class)?;
            // Keep the near input's paint validation strict. Far traffic
            // can additionally carry an integer lamp word, never a row index.
            let mut plain = i;
            let mut old = false;
            let tag = i.paint[3];
            if (2048. ..4096.).contains(&tag) && tag.fract() == 0. {
                plain.paint[3] = 1.;
                plain.paint[2] = kit::far_colour(i.paint[2]);
                ensure!((0. ..2. * kit::FAR_OLD).contains(&i.paint[2]), "city car kit word");
                old = i.paint[2] >= kit::FAR_OLD;
            }
            let model = validate_instance(plain)?;
            let clip = vp * model;
            ensure!(clip.is_finite(), "city car clip transform overflow");
            let visible=visible(bounds[class],clip);if !visible{status.culled+=1;}
            ensure!(
                self.scratch.len() < self.scratch.capacity(),
                "city car visible instance budget"
            );
            // The size on screen, so that a long lens and a camera high above count alike.
            let part = usize::from(old) + 2 * usize::from(clip.w_axis.w > SMALL * tall);
            self.scratch.push(Tagged {
                class,visible,part:part as u8,
                packed: Packed {
                    model: i.model,
                    paint: i.paint,
                },
            });
            totals[class][usize::from(!visible)][part]+=1;
            status.class_counts[class] += usize::from(visible);
        }
        status.visible = status.class_counts.iter().sum();
        let mut offset = 0u32;
        // For each class the visible rows, then those that only cast shadows; within both,
        // the body's parts in their own order.
        let mut shadow = std::array::from_fn(|_|std::array::from_fn(|_| 0..0));
        let ranges = std::array::from_fn(|class| {
            let [seen, hidden] = totals[class].map(|n| n.map(|n| {
                let start = offset;
                offset += n;
                start..offset
            }));
            shadow[class] = hidden;
            seen
        });
        ensure!(self.packed.capacity() >= self.scratch.len(), "city car packing capacity");
        Ok(Staged { camera, status, ranges, shadow })
    }

    // Only after every bank succeeds. Counting offsets keep the original
    // order within each colour and shadow-only range in one stable pass.
    fn pack(&mut self, staged: &Staged) -> Range<usize> {
        let mut next = [&staged.ranges, &staged.shadow].map(|runs| runs.each_ref().map(|r| r.each_ref().map(|r| r.start)));
        let old = self.packed.len();
        self.packed.resize(self.scratch.len(), Packed { model:[[0.;4];4], paint:[0.;4] });
        let mut first = self.packed.len();
        let mut end = 0;
        for row in &self.scratch {
            let index = &mut next[usize::from(!row.visible)][row.class][usize::from(row.part)];
            let slot = *index as usize;
            *index += 1;
            // GPU buffers retain the accepted prefix across shorter draws.
            // Compare exact payloads, including signed zeros and paint changes.
            if slot >= old || bytemuck::bytes_of(&self.packed[slot]) != bytemuck::bytes_of(&row.packed) {
                first = first.min(slot);
                end = end.max(slot+1);
                self.packed[slot] = row.packed;
            }
        }
        self.shadow_ranges.clone_from(&staged.shadow);
        first.min(end)..end
    }

    fn upload(&mut self, staged: &Staged, queue: &wgpu::Queue, buffer:&wgpu::Buffer) -> u64 {
        let dirty = self.pack(staged);
        if dirty.is_empty(){return 0;}
        let offset = (dirty.start * INSTANCE_BYTES) as u64;
        let bytes = bytemuck::cast_slice(&self.packed[dirty]);
        queue.write_buffer(buffer,offset,bytes);
        bytes.len() as u64
    }
    fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.scratch.capacity() * size_of::<Tagged>()
            + self.packed.capacity() * INSTANCE_BYTES
    }
}
pub fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const BODY: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32];
    const INSTANCE: [wgpu::VertexAttribute; 5] =
        wgpu::vertex_attr_array![4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4];
    [
        wgpu::VertexBufferLayout {
            array_stride: 40,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &BODY,
        },
        wgpu::VertexBufferLayout {
            array_stride: 80,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INSTANCE,
        },
    ]
}
pub fn legacy_shader() -> String {
    format!(
        "struct Camera{{view_projection:mat4x4<f32>,eye:vec4<f32>}};@group(0) @binding(0) var<uniform> camera:Camera;struct Output{{@builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) color:vec3<f32>,@location(2) world:vec3<f32>}};\n{VERTEX_WGSL}\n@fragment fn fs_traffic(in:Output)->@location(0) vec4<f32>{{let sun=normalize(vec3(-.4,.8,.3));return vec4(in.color*(.48+.52*max(dot(normalize(in.normal),sun),0.)),1.);}}"
    )
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<()> {
    ensure!(
        l.max_vertex_buffers >= 2
            && l.max_vertex_attributes >= 9
            && l.max_vertex_buffer_array_stride >= 80
            && l.max_bind_groups_plus_vertex_buffers >= 6
            && l.max_buffer_size >= (MAX_INSTANCES * INSTANCE_BYTES) as u64,
        "city car instanced stream limits"
    );
    Ok(())
}
struct Body {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    parts: [Range<u32>; PARTS],
}
pub(crate) struct CityCars {
    pub(crate) impacts:impacts::Bank,
    bodies: Vec<Body>,
    bounds: [[[f32; 3]; 2]; CLASSES.len()],
    instances: wgpu::Buffer,
    pub(super) legacy: wgpu::RenderPipeline,
    frame: Frame,
}
impl CityCars {
    /// Maximum one publication's mutable Queue payload; geometry/images are immutable.
    pub(crate) fn queue_bytes(&self)->u64{self.instances.size()+self.impacts.bytes() as u64}
    fn bytes(&self) -> u64 {
        self.instances.size()
            + self
                .bodies
                .iter()
                .map(|b| b.vertices.size() + b.indices.size())
                .sum::<u64>()
    }
    pub(crate) fn check_camera(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(expected) = self.frame.camera {
            ensure!(
                bytemuck::bytes_of(&expected) == bytemuck::bytes_of(camera),
                "city car culling/draw camera mismatch"
            );
        }
        Ok(())
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pipeline: &'a wgpu::RenderPipeline,
        stats: &mut DrawStats,
    ) {
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for (i, b) in self.bodies.iter().enumerate() {
            for (range, part) in self.frame.ranges[i].iter().zip(&b.parts) {
                if range.is_empty() {
                    continue;
                }
                pass.set_vertex_buffer(0, b.vertices.slice(..));
                pass.set_index_buffer(b.indices.slice(..), wgpu::IndexFormat::Uint32);
                stats.city_car_draws += 1;
                stats.city_car_instances += u64::from(range.end - range.start);
                stats.triangles += part.len() as u64 / 3 * u64::from(range.end - range.start);
                pass.draw_indexed(part.clone(), 0, range.clone());
            }
        }
    }
    pub(crate) fn draw_secondary<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pipeline: &'a wgpu::RenderPipeline,
        stats: &mut DrawStats,
        matrix: [[f32; 4]; 4],
    ) {
        let light = glam::Mat4::from_cols_array_2d(&matrix);
        pass.set_bind_group(1,&self.impacts.bind,&[]);
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for (i, b) in self.bodies.iter().enumerate() {
            let (seen, hidden) = (&self.frame.ranges[i], &self.frame.shadow_ranges[i]);
            if seen.iter().chain(hidden).all(Range::is_empty) {
                continue;
            }
            pass.set_vertex_buffer(0, b.vertices.slice(..));
            pass.set_index_buffer(b.indices.slice(..), wgpu::IndexFormat::Uint32);
            for (k, part) in b.parts.iter().enumerate() {
                // Where the two runs meet, one draw covers both.
                let runs = if seen[k].end == hidden[k].start {
                    [seen[k].start..hidden[k].end, 0..0]
                } else {
                    [seen[k].clone(), hidden[k].clone()]
                };
                for rows in runs {
                    caster_runs(&self.frame.packed, rows, self.bounds[i], light, |run| {
                        let n = u64::from(run.end - run.start);
                        stats.city_car_draws += 1;
                        stats.city_car_instances += n;
                        stats.triangles += part.len() as u64 / 3 * n;
                        pass.draw_indexed(part.clone(), 0, run);
                    });
                }
            }
        }
    }
}
impl Renderer {
    pub async fn prepare_city_cars(&mut self, source: &PreparedTrafficBodies) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(self.city_cars.is_none(), "city cars already prepared");
        validate_limits(&self.device.limits())?;
        self.poll_device_loss()?;
        let mut bytes = 0;
        for class in CLASSES {
            let b = source.get(class).context("missing traffic body")?;
            ensure!(
                !b.vertices.is_empty()
                    && !b.indices.is_empty()
                    && b.indices.len().is_multiple_of(3)
                    && b.indices.len() <= u32::MAX as usize
                    && b.indices.iter().all(|i| (*i as usize) < b.vertices.len()),
                "invalid traffic body indices"
            );
            ensure!(
                b.bounds.iter().flatten().all(|x| x.is_finite())
                    && (0..3).all(|a| b.bounds[0][a] <= b.bounds[1][a]),
                "traffic body bounds"
            );
            ensure!(
                bytemuck::cast_slice::<_, f32>(&b.vertices)
                    .iter()
                    .all(|v| v.is_finite())
                    && b.vertices.iter().all(|v| matches!(v.painted, 0. | 1. | 2. | 4. | 6. | 8.)
                        || (v.painted % 16. == 0. && v.painted <= 96.)),
                "traffic body attributes"
            );
            for n in [b.vertices.len() * 40, b.indices.len() * 4] {
                ensure!(
                    n as u64 <= self.device.limits().max_buffer_size,
                    "traffic body buffer limit"
                );
                bytes += n;
            }
        }
        ensure!(
            bytes <= sop_world::MAX_ASSET_BYTES,
            "traffic GPU geometry byte cap"
        );
        let rows=impacts::Bank::allocate(MAX_INSTANCES)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let impacts=impacts::Bank::new(&self.device,rows,None);
        let bodies = CLASSES
            .into_iter()
            .map(|class| {
                let b = source.get(class).unwrap();
                Body {
                    vertices: self
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("shared source traffic body40"),
                            contents: bytemuck::cast_slice(&b.vertices),
                            usage: wgpu::BufferUsages::VERTEX,
                        }),
                    indices: self
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("shared source traffic indices"),
                            contents: bytemuck::cast_slice(&b.indices),
                            usage: wgpu::BufferUsages::INDEX,
                        }),
                    parts: b.parts.clone(),
                }
            })
            .collect();
        let instances = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained city model+paint80 x1024"),
            size: (MAX_INSTANCES * INSTANCE_BYTES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("legacy instanced city Lambert"),
                source: wgpu::ShaderSource::Wgsl(legacy_shader().into()),
            },self.shadow_quality());
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shared city camera80"),
                bind_group_layouts: &[Some(&self.camera_layout)],
                immediate_size: 0,
            });
        let legacy = self
            .device
            .build_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("legacy shared city cars"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_traffic"),
                    compilation_options: Default::default(),
                    buffers: &vertex_layouts().map(Some),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_traffic"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(&self.device, &self.queue, submission,
            &self.device_loss, &self.lighting_owner, std::time::Duration::from_secs(30),
            "Source complete traffic bank acknowledgement").await?;
        let validation = validation.await;
        let oom = oom.await;
        self.poll_device_loss()?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "city car preparation failed: {validation:?} {oom:?}"
        );
        self.city_cars = Some(CityCars {
            impacts,bodies,
            bounds: std::array::from_fn(|i| source.get(CLASSES[i]).unwrap().bounds),
            instances,
            legacy,
            frame: Frame::new(),
        });
        self.source_generation = generation;
        Ok(())
    }
    pub fn city_cars_ready(&self) -> bool {
        self.city_cars.is_some()
    }
    pub fn retained_city_car_buffer_bytes(&self) -> u64 {
        self.city_cars.as_ref().map_or(0, CityCars::bytes)
    }
    pub fn retained_city_car_texture_bytes(&self)->u64{
        self.city_cars.as_ref().map_or(0,|c|c.impacts.bytes() as u64)
    }
    pub fn retained_city_car_cpu_bytes(&self) -> usize {
        self.city_cars.as_ref().map_or(0, |c| {
            size_of::<CityCars>() - size_of::<Frame>()
                + c.frame.cpu_bytes() + c.impacts.bytes()
                + c.bodies.capacity() * size_of::<Body>()
        })
    }
    pub fn city_car_status(&self) -> Option<Status> {
        self.city_cars.as_ref().map(|c| c.frame.status)
    }
    pub fn update_city_cars(
        &mut self,
        camera: Camera,
        aspect: f32,
        instances: impl IntoIterator<Item = Instance>,
    ) -> Result<()> {
        self.device_loss.check_owner(&self.lighting_owner)?;
        let cars = self.city_cars.as_mut().context("city cars not prepared")?;
        let staged=cars.frame.stage(camera,aspect,&cars.bounds,instances)?;
        let bytes=cars.frame.upload(&staged,&self.queue,&cars.instances);
        if self.profiling && bytes>0 {
            let mut u = self.uploads.lock().unwrap();
            u.0 += bytes;
            u.1 += 1;
        }
        cars.frame.camera = Some(staged.camera);
        cars.frame.status = staged.status;
        cars.frame.ranges = staged.ranges;
        // The original API is the complete all-far fallback. Retire any prior
        // near publication only AFTER this full replacement packs successfully.
        if let Some(near) = &mut self.near_city_cars {
            near.clear_draws();
        }
        if let Some(drivers) = &mut self.near_city_drivers {
            drivers.clear_draws();
        }
        self.clear_formed_sedan_draws();
        self.clear_formed_coupe_draws();
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
    };
    thread_local! {pub(crate) static ALLOCS:Cell<Option<usize>>=const{Cell::new(None)};}
    struct Alloc;
    fn allocated() {
        let _ = ALLOCS.try_with(|c| {
            if let Some(n) = c.get() {
                c.set(Some(n + 1));
            }
        });
    }
    unsafe impl GlobalAlloc for Alloc {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            allocated();
            unsafe { System.alloc(l) }
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            allocated();
            unsafe { System.alloc_zeroed(l) }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            allocated();
            unsafe { System.realloc(p, l, n) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            unsafe { System.dealloc(p, l) }
        }
    }
    #[global_allocator]
    static ALLOC: Alloc = Alloc;
    fn camera() -> Camera {
        Camera {
            eye: [0., 2., 8.],
            target: [0., 1., 0.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        }
    }
    fn bounds() -> [[[f32; 3]; 2]; CLASSES.len()] {
        [[[-1., 0., -2.], [1., 1.5, 2.]]; CLASSES.len()]
    }
    fn instance(class: FourWheelClass, x: f32) -> Instance {
        Instance {
            class,
            model: glam::Mat4::from_translation(glam::vec3(x, 0., 0.)).to_cols_array_2d(),
            paint: [0.2, 0.4, 0.6, 1.],
        }
    }
    fn reference(bounds: [[f32; 3]; 2], matrix: glam::Mat4) -> bool {
        let mut outside = [true; 6];
        for k in 0..CLASSES.len() {
            let p = matrix
                * glam::Vec4::new(
                    bounds[k & 1][0],
                    bounds[(k >> 1) & 1][1],
                    bounds[(k >> 2) & 1][2],
                    1.,
                );
            if !p.is_finite() {
                return true;
            }
            for (a, d) in
                outside
                    .iter_mut()
                    .zip([p.x + p.w, p.w - p.x, p.y + p.w, p.w - p.y, p.z, p.w - p.z])
            {
                *a &= d < -0.0001 * (1. + p.w.abs());
            }
        }
        !outside.into_iter().any(|x| x)
    }

    #[test]
    fn simd_matches_eight_corner_visibility() {
        use glam::{Mat4,Vec3,Vec4};
        let mut random=654738295u32;
        let mut draw=|| {random=random.wrapping_mul(1664525).wrapping_add(1013904223); (random as f32/u32::MAX as f32)*2.-1.};
        let bounds=[[-1.88,-0.05,-0.89],[2.5,1.56,0.89]];
        for k in 0..40000 {
            let scale=if k%2==0{10.}else{1700.};
            let m=Mat4::perspective_rh(1.2,1.8,0.18,1900.)*Mat4::from_rotation_translation(glam::Quat::from_rotation_y(draw()*3.),Vec3::new(draw(),draw(),draw())*scale);
            assert_eq!(visible(bounds,m),reference(bounds,m));
        }
        for value in [-1.0002f32,1.0002,-0.0002,f32::INFINITY,f32::NAN,f32::MAX]{
            for offset in [value.next_down(),value,value.next_up()]{
                let m=Mat4::from_cols(Vec4::X,Vec4::Y,Vec4::Z,Vec4::new(offset,0.,0.,1.));
                assert_eq!(visible([[0.;3];2],m),reference([[0.;3];2],m));
            }
        }
    }
    #[test]
    fn dirty_upload_tracks_changes_without_exposing_rejected_staging() {
        let mut frame=Frame::new();
        let mut rows=[0.,0.5,1.].map(|x|instance(CLASSES[0],x));
        let stage=frame.stage(camera(),1.,&bounds(),rows).unwrap();
        assert_eq!(frame.pack(&stage),0..3);
        let stage=frame.stage(camera(),1.,&bounds(),rows).unwrap();
        assert!(frame.pack(&stage).is_empty());
        rows[1].paint[0]=0.99;
        let stage=frame.stage(camera(),1.,&bounds(),rows).unwrap();
        assert_ne!(frame.packed[1].paint,rows[1].paint);
        assert_eq!(frame.pack(&stage),1..2);
        let stage=frame.stage(camera(),1.,&bounds(),[rows[0]]).unwrap();
        assert!(frame.pack(&stage).is_empty());
        let stage=frame.stage(camera(),1.,&bounds(),rows).unwrap();
        assert_eq!(frame.pack(&stage),1..3);
    }
    #[test]
    fn mixed_classes_cull_color_ranges_and_retain_separate_shadow_ranges() {
        let mut f = Frame::new();
        let (c, s, r) = f
            .prepare(
                camera(),
                1.5,
                &bounds(),
                [
                    instance(CLASSES[7], 0.),
                    instance(CLASSES[0], 0.),
                    instance(CLASSES[7], 1.),
                    instance(CLASSES[1], 100000.),
                ],
            )
            .unwrap();
        assert_eq!((s.candidates, s.visible, s.culled), (4, 3, 1));
        assert_eq!(all(&r[0]), 0..1);
        // Offscreen source bodies remain available to the independent shadow
        // pass, so colour ranges skip their retained slots within each class.
        assert_eq!(all(&r[1]), 1..1);
        assert_eq!(all(&f.shadow_ranges[1]), 1..2);
        assert_eq!(f.packed[1].model[3][0], 100000.);
        assert_eq!(all(&r[7]), 2..4);
        assert_eq!(all(&f.shadow_ranges[7]), 4..4);
        assert_eq!(f.packed.len(), 4);
        assert_eq!(f.packed[3].model[3][0], 1.);
        assert_eq!(c.view_projection, camera().matrix(1.5));
    }
    fn all(rows: &[Range<u32>; PARTS]) -> Range<u32> {
        assert!(rows.windows(2).all(|pair| pair[0].end == pair[1].start));
        rows[0].start..rows[PARTS - 1].end
    }
    #[test]
    fn small_on_screen_means_the_smaller_body_at_any_lens() {
        let mut f = Frame::new();
        let mut part = |fov: f32, away: f32| {
            let mut view = camera();
            (view.eye, view.fov) = ([0., 1., away], fov);
            let (_, _, r) = f.prepare(view, 1.5, &bounds(), [instance(CLASSES[2], 0.)]).unwrap();
            r[2].iter().position(|rows| !rows.is_empty()).unwrap()
        };
        assert_eq!([part(60., 50.), part(60., 85.), part(20., 85.), part(20., 260.)], [0, 2, 0, 2]);
    }
    #[test]
    fn older_bodies_are_one_run_of_their_class_on_screen_and_off() {
        let mut f = Frame::new();
        let row = |x, old| {
            let mut i = instance(CLASSES[0], x);
            i.paint[2] = 0.25 + if old { kit::FAR_OLD } else { 0. };
            i.paint[3] = 2048.;
            i
        };
        let rows = [
            row(100000., true),
            row(0., true),
            row(1., false),
            row(100000., false),
            row(0.5, true),
            instance(CLASSES[1], 0.),
        ];
        let (_, s, r) = f.prepare(camera(), 1.5, &bounds(), rows).unwrap();
        assert_eq!((s.visible, s.culled), (4, 2));
        assert_eq!(r[0], [0..1, 1..3, 3..3, 3..3]);
        assert_eq!(f.shadow_ranges[0], [3..4, 4..5, 5..5, 5..5]);
        assert_eq!(r[1], [5..6, 6..6, 6..6, 6..6]);
        let x: Vec<_> = f.packed.iter().map(|p| p.model[3][0]).collect();
        assert_eq!(x, [1., 0., 0.5, 100000., 100000., 0.]);
    }
    #[test]
    fn directional_culling_preserves_offscreen_casters_and_touching_bounds() {
        let packed = [0., 9., 8., 10., 14., 12., 0., 10.].map(|x| Packed {
            model: instance(CLASSES[0], x).model, paint: [1.; 4],
        });
        let light = glam::Mat4::from_translation(glam::vec3(-10., 0., 0.));
        let mut runs = Vec::new();
        caster_runs(&packed, 1..8, bounds()[0], light, |r| runs.push(r));
        assert_eq!(runs, [1..4, 5..6, 7..8]);
        runs.clear();
        caster_runs(&packed, 1..8, bounds()[0], glam::Mat4::IDENTITY, |r| runs.push(r));
        assert_eq!(runs, [6..7]);
    }
    #[test]
    fn repeated_full_capacity_packing_retains_storage_without_allocations() {
        let mut f = Frame::new();
        let cap = f.cpu_bytes();
        let geometry = bounds();
        ALLOCS.set(Some(0));
        for step in 0..64 {
            let (_, s, _) = f
                .prepare(
                    camera(),
                    1.5,
                    &geometry,
                    (0..MAX_INSTANCES).map(|i| instance(CLASSES[(i + step) % CLASSES.len()], 0.)),
                )
                .unwrap();
            assert_eq!(s.visible, MAX_INSTANCES);
        }
        let n = ALLOCS.replace(None).unwrap();
        assert_eq!(n, 0);
        assert_eq!(f.cpu_bytes(), cap);
    }
    #[test]
    fn rejection_preserves_previous_drawable_ranges_and_payload() {
        let mut f = Frame::new();
        let (c, s, r) = f
            .prepare(camera(), 1.5, &bounds(), [instance(CLASSES[0], 0.)])
            .unwrap();
        f.camera = Some(c);
        f.status = s;
        f.ranges = r;
        let bytes = bytemuck::cast_slice::<Packed, u8>(&f.packed).to_vec();
        let cap = f.cpu_bytes();
        assert!(
            f.prepare(
                camera(),
                1.5,
                &bounds(),
                std::iter::repeat_n(instance(CLASSES[0], 0.), MAX_INSTANCES + 1)
            )
            .is_err()
        );
        let mut bad = instance(CLASSES[0], 0.);
        bad.paint[3] = 0.5;
        assert!(f.prepare(camera(), 1.5, &bounds(), [bad]).is_err());
        assert!(
            f.prepare(
                camera(),
                1.5,
                &bounds(),
                [instance(FourWheelClass::Police, 0.)]
            )
            .is_err()
        );
        assert!(
            f.prepare(
                camera(),
                1.5,
                &bounds(),
                std::iter::repeat_n(instance(CLASSES[0], 100000.), MAX_CANDIDATES + 1)
            )
            .is_err()
        );
        assert_eq!(f.status.visible, 1);
        assert_eq!(all(&f.ranges[0]), 0..1);
        assert_eq!(bytemuck::cast_slice::<Packed, u8>(&f.packed), bytes);
        assert_eq!(f.cpu_bytes(), cap);
        let (_, empty, r) = f.prepare(camera(), 1.5, &bounds(), []).unwrap();
        assert_eq!(empty.visible, 0);
        assert!(r.iter().flatten().all(Range::is_empty));
        assert!(f.packed.is_empty());
    }
    #[test]
    fn complete_source_body_classes_dispatch_before_ordinary_packing() {
        use FourWheelClass::{Police,Bus,Minibus,Ambulance,Fire,Truck,Artic,Garbage};
        let dedicated=[Police,Bus,Minibus,Ambulance,Fire,Truck,Artic,Garbage];
        let mut frame=Frame::new();
        for class in dedicated {
            assert!(!class.ordinary());
            let error=frame.prepare(camera(),1.5,&bounds(),[instance(class,0.)]).err().expect("dedicated body must be dispatched before ordinary packing");
            assert_eq!(error.to_string(),"unsupported city car class","specialized bodies must not become an ordinary fallback: {class:?}");
        }
        // Actual R224 full-product first Source frame contains the Refuse
        // Garbage37:g1 in Traffic. Its real specialized bank already owns this
        // geometry; neither body nor civilian-driver extraction may claim it.
        let heavy=sop_world::models::heavy_road::PreparedHeavyRoad::prepare().unwrap();
        for class in [Truck,Artic,Garbage] {
            assert!(class.heavy_road());
            assert!(heavy.body(class).is_some(),"complete genuine specialized body {class:?}");
        }
        let (_,status,ranges)=frame.prepare(camera(),1.5,&bounds(),CLASSES.into_iter().chain(dedicated).filter(|class|class.ordinary()).map(|class|instance(class,0.))).unwrap();
        assert_eq!(status.candidates,CLASSES.len());
        assert_eq!(status.class_counts,[1; CLASSES.len()]);
        assert!(ranges.iter().all(|range|all(range).len()==1));
        assert!(CLASSES.into_iter().all(|class|class.ordinary()&&!class.heavy_road()));
    }
    #[test]
    fn transform_paint_and_shader_contracts_are_explicit() {
        for edit in 0..4 {
            let mut i = instance(CLASSES[0], 0.);
            match edit {
                0 => i.model[0][0] = f32::NAN,
                1 => i.model[0][0] = 0.,
                2 => i.model[0][0] = -1.,
                _ => i.paint[0] = -1.,
            };
            assert!(validate_instance(i).is_err());
        }
        let mut frame=Frame::new();
        for word in [2047.,2048.5,4096.,8192.,f32::from_bits(0x47ff_ffff)] {
            let mut bad=instance(CLASSES[0],0.);
            bad.paint[3]=word;
            assert!(frame.prepare(camera(),1.,&bounds(),[bad]).is_err());
        }
        let code = legacy_shader();
        let m = wgpu::naga::front::wgsl::parse_str(&code).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&m)
        .unwrap();
        let l = vertex_layouts();
        assert_eq!((l[0].array_stride, l[1].array_stride), (40, 80));
        assert_eq!(l[1].attributes[4].offset, 64);
        assert_eq!(l[1].attributes[4].shader_location, 8);
        validate_limits(&wgpu::Limits::default()).unwrap();
        let bad = wgpu::Limits {
            max_vertex_attributes: 8,
            ..Default::default()
        };
        assert!(validate_limits(&bad).is_err());
    }
}
