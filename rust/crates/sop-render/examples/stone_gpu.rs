//! PRIVATE isolated source comparison; never installs or hides coarse geometry.
//! CPU --plan; device access requires root serialized lease --gpu-authorized.
#[allow(dead_code)] // Same cold acknowledgement used by the included mip producer.
#[path = "../src/gpu_ready.rs"]
mod gpu_ready;
#[path = "support/stone_backend.rs"]
mod backend;
#[path = "../src/building_plaster_base.rs"]
mod building_plaster_base;
#[path = "../src/building_plaster_mips.rs"]
mod building_plaster_mips;
#[path = "../src/building_stone_frame.rs"]
mod building_stone_frame;
#[path = "../src/building_stone_material.rs"]
#[allow(dead_code)]
mod building_stone_material;
#[path = "../../sop-world/src/building_stone.rs"]
#[allow(dead_code)]
mod building_stone_world;
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[path = "support/stone_compare.rs"]
mod compare;
#[allow(dead_code)] // include-only example exercises a subset of device-loss helpers
#[path = "../src/device_loss.rs"]
mod device_loss;
#[path = "support/stone_frame.rs"]
mod frame;
#[path = "../src/building_stone_gpu.rs"]
mod gpu;
#[path = "support/stone_reference.rs"]
mod reference;
#[path = "support/stone_sampler_run.rs"]
mod sampler;
#[path = "support/stone_sampler_reference.rs"]
mod sampler_reference;
use anyhow::{Context, Result, ensure};
use reference::hex;
use serde_json::{Value, json};
use sop_render::{
    capabilities::{Capabilities, Profile},
    sky_admission::CanonicalSkyTextures,
    sky_textures,
};
use sop_world::Vertex;
use std::{
    fs::{self, File, OpenOptions},
    future::Future,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    task::{Context as TaskContext, Poll, Wake, Waker},
    time::{Duration, Instant},
};
use wgpu::util::DeviceExt;
const PIXELS: usize = 128 * 128;
const MIP_READBACK_CAP: u64 = 3 * 1024 * 1024;
// Conservatively overlap both complete devices, targets, cold mip readback and
// mip uniform even though their exact lifetimes do not all overlap. Depth's
// backend-specific physical storage and driver allocations are not logical bytes.
const PROBE_LOGICAL_CAP: u64 = 2 * (4_755_432 + 17_907_008) + 720_944 + MIP_READBACK_CAP + 4;
const _: () = assert!(PROBE_LOGICAL_CAP < 64 * 1024 * 1024);
const OUTPUT_WGSL: &str = include_str!("support/stone_output.wgsl");
fn candidate_hashes() -> Value {
    json!({"backend_guard":hex(&canonical_hash::sha256(include_bytes!("support/stone_backend.rs"))),"native_runner":hex(&canonical_hash::sha256(include_bytes!("stone_gpu.rs"))),"stone_shader":hex(&canonical_hash::sha256(gpu::WGSL.as_bytes())),"kit":hex(&canonical_hash::sha256(include_bytes!("../src/building_stone_gpu.rs"))),"transforms":hex(&canonical_hash::sha256(include_bytes!("../src/building_stone_frame.rs"))),"reference_reader":hex(&canonical_hash::sha256(include_bytes!("support/stone_reference.rs"))),"frame_adapter":hex(&canonical_hash::sha256(include_bytes!("support/stone_frame.rs"))),"comparator":hex(&canonical_hash::sha256(include_bytes!("support/stone_compare.rs"))),"output_adapter":hex(&canonical_hash::sha256(OUTPUT_WGSL.as_bytes())),"grade":hex(&canonical_hash::sha256(sop_render::grade::WGSL.as_bytes()))})
}
struct ThreadWake(std::thread::Thread);
impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}
fn block_on<F: Future>(future: F) -> Result<F::Output> {
    let end = Instant::now() + Duration::from_secs(40);
    let w = Waker::from(Arc::new(ThreadWake(std::thread::current())));
    let mut cx = TaskContext::from_waker(&w);
    let mut f = Box::pin(future);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return Ok(v);
        }
        ensure!(Instant::now() < end, "bounded GPU future timeout");
        std::thread::park_timeout(Duration::from_millis(1));
    }
}
fn bounded(path: &Path, len: usize) -> Result<Vec<u8>> {
    ensure!(
        fs::metadata(path)?.len() == len as u64,
        "canonical file length {}",
        path.display()
    );
    let mut b = Vec::new();
    File::open(path)?.take(len as u64 + 1).read_to_end(&mut b)?;
    ensure!(b.len() == len, "file changed during read");
    Ok(b)
}
fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?
        .write_all(bytes)?;
    Ok(())
}
struct Device {
    device: wgpu::Device,
    queue: wgpu::Queue,
    owner: Arc<()>,
    loss: device_loss::DeviceLossState,
    errors: Arc<Mutex<Vec<String>>>,
}
impl Device {
    fn request(adapter: &wgpu::Adapter, profile: Profile) -> Result<Self> {
        let caps = Capabilities::inspect(adapter, profile);
        let (device, queue) = block_on(adapter.request_device(&caps.device_descriptor()))
            .context("bounded explicit-backend device request")?
            .with_context(|| {
                format!(
                    "request {:?} device with default cached compiler settings; no alternate backend",
                    adapter.get_info().backend
                )
            })?;
        let owner = Arc::new(());
        let loss = device_loss::DeviceLossState::install_at_creation(&device, &owner);
        let errors = Arc::new(Mutex::new(Vec::new()));
        let errors2 = errors.clone();
        device.on_uncaptured_error(Arc::new(move |e| {
            let mut e2 = errors2.lock().unwrap();
            if e2.len() < 16 {
                e2.push(e.to_string().chars().take(1024).collect());
            }
        }));
        Ok(Self {
            device,
            queue,
            owner,
            loss,
            errors,
        })
    }
    fn clean(&self) -> Result<()> {
        let errors = self.errors.lock().unwrap();
        ensure!(
            errors.is_empty(),
            "actual uncaptured GPU errors: {:?}",
            *errors
        );
        drop(errors);
        self.loss.poll_and_check(&self.device, &self.owner)
    }
    fn wait(&self, submission: wgpu::SubmissionIndex) -> Result<()> {
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(gpu::WAIT),
        })?;
        self.clean()
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        self.device.destroy();
    }
}
fn mapped(d: &Device, b: &wgpu::Buffer, size: u64) -> Result<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    b.map_async(wgpu::MapMode::Read, 0..size, move |x| {
        let _ = tx.send(x);
    });
    d.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(gpu::WAIT),
    })?;
    rx.recv_timeout(gpu::WAIT)
        .context("bounded readback callback")??;
    let view = b.get_mapped_range(0..size)?;
    let data = view.to_vec();
    drop(view);
    b.unmap();
    d.clean()?;
    Ok(data)
}
fn texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("isolated source128 target exact descriptor"),
        size: wgpu::Extent3d {
            width: 128,
            height: 128,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: gpu::TARGET_USAGES,
        view_formats: &[],
    })
}
fn readcopy(
    e: &mut wgpu::CommandEncoder,
    t: &wgpu::Texture,
    b: &wgpu::Buffer,
    bytes_per_pixel: u32,
) {
    e.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: t,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(128 * bytes_per_pixel),
                rows_per_image: Some(128),
            },
        },
        wgpu::Extent3d {
            width: 128,
            height: 128,
            depth_or_array_layers: 1,
        },
    );
}
/// Targets/output pipeline/readback all exist before first candidate draw.
struct Targets {
    hdr: wgpu::Texture,
    diag: wgpu::Texture,
    encoded: wgpu::Texture,
    _depth: wgpu::Texture,
    views: [wgpu::TextureView; 4],
    read: wgpu::Buffer,
    grade: wgpu::Buffer,
    output: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
}
impl Targets {
    fn prepare(d: &Device, grade: &sop_render::grade::GradeUniform) -> Result<Self> {
        let hdr = texture(&d.device, wgpu::TextureFormat::Rgba16Float);
        let diag = texture(&d.device, wgpu::TextureFormat::Rgba32Float);
        let encoded = texture(&d.device, wgpu::TextureFormat::Rgba8Unorm);
        let depth = texture(&d.device, gpu::DEPTH);
        let read = d.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("retained max262144B raw readback"),
            size: (PIXELS * 16) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let grade = d
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("actual current source grade48"),
                contents: grade.bytes(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let layout = d
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("isolated linear HDR before single OETF"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(48),
                        },
                        count: None,
                    },
                ],
            });
        let views = [
            hdr.create_view(&Default::default()),
            diag.create_view(&Default::default()),
            encoded.create_view(&Default::default()),
            depth.create_view(&Default::default()),
        ];
        let bind = d.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: grade.as_entire_binding(),
                },
            ],
        });
        let code = format!("{}\n{}", sop_render::grade::WGSL, OUTPUT_WGSL);
        let module = d.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("independent source output adapter"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let pl = d
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
        let output = d
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("encoded UNORM one OETF, no blending"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_output"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_output"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        d.wait(d.queue.submit([]))?;
        Ok(Self {
            hdr,
            diag,
            encoded,
            _depth: depth,
            views,
            read,
            grade,
            output,
            bind,
        })
    }
    fn draw(
        &self,
        d: &Device,
        kit: &gpu::ReadyStone,
        shared: &gpu::ReadyShared,
        index: usize,
        kind: usize,
    ) -> Result<Vec<u8>> {
        kit.check(&d.owner, shared)?;
        let hdr = kind == 0;
        let target = if hdr { &self.hdr } else { &self.diag };
        let color = &self.views[if hdr { 0 } else { 1 }];
        let depth = &self.views[3];
        let mut e = d.device.create_command_encoder(&Default::default());
        {
            let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("source isolated stone exact draw"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            kit.draw(&mut pass, &d.owner, shared, index, kind)?;
        }
        readcopy(&mut e, target, &self.read, if hdr { 8 } else { 16 });
        d.wait(d.queue.submit([e.finish()]))?;
        mapped(d, &self.read, (PIXELS * if hdr { 8 } else { 16 }) as u64)
    }
    fn encoded(&self, d: &Device, grade: &sop_render::grade::GradeUniform) -> Result<Vec<u8>> {
        d.clean()?;
        d.queue.write_buffer(&self.grade, 0, grade.bytes());
        let color = &self.views[2];
        let mut e = d.device.create_command_encoder(&Default::default());
        {
            let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("single OETF after whole HDR"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.output);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        readcopy(&mut e, &self.encoded, &self.read, 4);
        d.wait(d.queue.submit([e.finish()]))?;
        mapped(d, &self.read, (PIXELS * 4) as u64)
    }
}
fn mips(d: &Device, plaster: &building_plaster_mips::ReadyPlaster) -> Result<Value> {
    ensure!(
        plaster.mip_count() == 10
            && plaster.source_version() == building_plaster_base::SOURCE_VERSION
            && plaster.plan() == building_plaster_mips::PLAN,
        "complete canonical prepared plaster identity"
    );
    let expected: Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/plaster-gpu-reference.json"
    ))?;
    let mut offset = 0;
    let mut width = 640u32;
    let plans: Vec<_> = (0..10)
        .map(|level| {
            let row = width * 4;
            let padded = row.div_ceil(256) * 256;
            let x = (level, width, row, padded, offset);
            offset += u64::from(padded) * u64::from(width);
            width = (width / 2).max(1);
            x
        })
        .collect();
    ensure!(
        offset <= MIP_READBACK_CAP,
        "cold mip readback cap before GPU allocation"
    );
    let read = d.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cold all10 exact mip qualification"),
        size: offset,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = d.device.create_command_encoder(&Default::default());
    for &(level, w, _, padded, offset) in &plans {
        e.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: plaster.texture(),
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(w),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: w,
                depth_or_array_layers: 1,
            },
        );
    }
    d.wait(d.queue.submit([e.finish()]))?;
    let raw = mapped(d, &read, offset)?;
    let mut result = Vec::new();
    for &(level, w, row, padded, offset) in &plans {
        let mut b = Vec::with_capacity((row * w) as usize);
        for y in 0..w {
            let a = (offset + u64::from(y) * u64::from(padded)) as usize;
            b.extend_from_slice(&raw[a..a + row as usize]);
        }
        let sha = hex(&canonical_hash::sha256(&b));
        ensure!(
            expected["levels"][level as usize]["sha256"] == sha,
            "source plaster mip{level} differs; no material Ready admitted"
        );
        result.push(json!({"level":level,"width":w,"sha256":sha}));
    }
    Ok(json!({"all10_exact":true,"levels":result,"temporary_readback_bytes":offset}))
}
fn shared(
    adapter: &wgpu::Adapter,
    d: &Device,
    bank: &CanonicalSkyTextures,
    f: &frame::Frame,
) -> Result<gpu::ReadyShared> {
    block_on(gpu::ReadyShared::prepare(
        adapter, &d.device, &d.queue, &d.owner, &d.loss, bank, &f.shared,
    ))?
}
fn kit(
    adapter: &wgpu::Adapter,
    d: &Device,
    s: &gpu::ReadyShared,
    base: &building_plaster_base::CanonicalPlasterBase,
    r: &reference::Reference,
    geometry: &Path,
) -> Result<(gpu::ReadyStone, Value)> {
    let p = block_on(building_plaster_mips::prepare(
        &d.device,
        &d.queue,
        &d.owner,
        &d.loss,
        base,
        adapter.get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm),
        adapter.get_downlevel_capabilities().flags,
    ))??;
    let proof = mips(d, &p)?;
    let walls = r.geometry(geometry)?;
    let plan = gpu::geometry_plan(&walls, &d.device.limits())?;
    ensure!(
        plan.gpu == 2_570_560 && plan.cpu == 16_543_552 && plan.empty == 2 && plan.buffers == 114,
        "complete all40/17-kind source reservation changed: {plan:?}"
    );
    let job = &r.jobs()?[0];
    let f = frame::frame(r, job)?;
    let transforms = r.transforms(job)?;
    let ready = block_on(gpu::ReadyStone::prepare(
        adapter,
        &d.device,
        &d.queue,
        &d.owner,
        &d.loss,
        s,
        p,
        walls,
        &transforms,
        &f.stone,
    ))??;
    ensure!(ready.payload_bytes() == 4_755_432, "kit payload accounting");
    let mut complete_vertices = 0;
    for i in 0..40 {
        complete_vertices += ready.source(i)?.complete().positions().len();
    }
    ensure!(
        complete_vertices == 181_014,
        "all17 complete CPU family packet owner must remain retained"
    );
    Ok((ready, proof))
}
fn run_jobs(
    d: &Device,
    r: &reference::Reference,
    k: &gpu::ReadyStone,
    s: &gpu::ReadyShared,
    out: &Path,
    label: &str,
    end: Instant,
) -> Result<Value> {
    let first = frame::frame(r, &r.jobs()?[0])?;
    let targets = Targets::prepare(d, &first.grade)?;
    let mut rows = Vec::new();
    let mut all = true;
    let mut readback = 0usize;
    for j in r.jobs()? {
        ensure!(
            Instant::now() < end,
            "whole-session native CPU/GPU deadline"
        );
        let name = j["name"].as_str().context("job name")?;
        let kind = j["capture"]["kind"].as_str().context("kind")?;
        let pipeline = gpu::ENTRIES
            .iter()
            .position(|entry| entry.strip_prefix("fs_") == Some(kind))
            .context("native exact diagnostic")?;
        let index = r.wall_index(j)?;
        let f = frame::frame(r, j)?;
        let transforms = r.transforms(j)?;
        s.upload(&d.queue, &d.owner, &f.shared)?;
        k.upload(&d.queue, &d.owner, s, &transforms, &f.stone)?;
        let actual = targets.draw(d, k, s, index, pipeline)?;
        // Same actual uploads, then same actual draw/readback; exact repeat is a gate.
        s.upload(&d.queue, &d.owner, &f.shared)?;
        k.upload(&d.queue, &d.owner, s, &transforms, &f.stone)?;
        let again = targets.draw(d, k, s, index, pipeline)?;
        let repeat = actual == again;
        readback += actual.len() + again.len();
        let source = r.raw(j)?;
        let diff = compare::raw(kind, &source, &actual, &r.data["gates"])?;
        all &= repeat && diff["pass"] == true;
        save(&out.join(format!("{label}-{name}.raw")), &actual)?;
        let mut encoded = Value::Null;
        if kind == "hdr" {
            let bytes = targets.encoded(d, &f.grade)?;
            let expected = reference::base64(
                j["encoded_base64"].as_str().context("source CPU grade")?,
                65536,
            )?;
            encoded = compare::encoded(&expected, &bytes, &r.data["gates"])?;
            all &= encoded["pass"] == true;
            readback += bytes.len();
            save(&out.join(format!("{label}-{name}.rgba")), &bytes)?;
        }
        let row = json!({"name":name,"raw_sha256":hex(&canonical_hash::sha256(&actual)),"source_raw_sha256":j["raw_sha256"],"raw":diff,"encoded":encoded,"repeat_exact":repeat,"repeat_uniform_write_payloads_exact":true,"shared_upload_sha256":f.shared.upload_payloads().map(|b|hex(&canonical_hash::sha256(b))),"transforms320_sha256":hex(&canonical_hash::sha256(transforms.bytes())),"hot160_sha256":hex(&canonical_hash::sha256(transforms.hot_bytes())),"material32_sha256":hex(&canonical_hash::sha256(bytemuck::bytes_of(&f.stone)))});
        save(
            &out.join(format!("{label}-{name}.json")),
            &serde_json::to_vec_pretty(&row)?,
        )?;
        rows.push(row);
    }
    ensure!(rows.len() == 130, "all130 jobs required");
    Ok(
        json!({"label":label,"all_frozen_pixel_gates_pass":all,"jobs":rows,"readback_bytes":readback,"retained_targets":{"rgba16float":131072,"rgba32float":262144,"rgba8unorm":65536,"depth24plus":{"texels":16384,"usage":23,"physical_bytes":"opaque >=24bit mapping; no cross-backend precision assertion"},"readback":262144,"grade48":48},"draw_hot_geometry_resources_created":0,"additional_stone_upload_bytes_per_frame":192,"shared_upload_bytes_per_frame":512}),
    )
}
fn actual(
    adapter: &wgpu::Adapter,
    r: &reference::Reference,
    geometry: &Path,
    base: &building_plaster_base::CanonicalPlasterBase,
    bank: &CanonicalSkyTextures,
    out: &Path,
) -> Result<Value> {
    let end = Instant::now() + Duration::from_secs(300);
    let f = frame::frame(r, &r.jobs()?[0])?;
    let d = Device::request(adapter, Profile::Native)?;
    let s = shared(adapter, &d, bank, &f)?;
    let (k, proof) = kit(adapter, &d, &s, base, r, geometry)?;
    let native = run_jobs(&d, r, &k, &s, out, "native", end)?;
    let foreign = Arc::new(());
    ensure!(
        k.check(&foreign, &s).is_err() && s.check(&foreign).is_err(),
        "foreign owner accepted"
    );
    let replacement = shared(adapter, &d, bank, &f)?;
    ensure!(
        k.check(&d.owner, &replacement).is_err(),
        "stale shared generation accepted"
    );
    drop(replacement);
    let p = Device::request(adapter, Profile::Portable)?;
    ensure!(
        gpu::validate_limits(&p.device.limits()).is_err(),
        "expected explicit Portable canonical2760>2048 refusal"
    );
    ensure!(
        block_on(gpu::ReadyShared::prepare(
            adapter, &p.device, &p.queue, &p.owner, &p.loss, bank, &f.shared
        ))?
        .is_err(),
        "Portable resources falsely ready"
    );
    ensure!(
        k.check(&p.owner, &s).is_err(),
        "cross-device owner accepted"
    );
    drop(p);
    let c = Device::request(adapter, Profile::Native)?;
    ensure!(
        k.check(&c.owner, &s).is_err(),
        "old Ready admitted after new device"
    );
    let cs = shared(adapter, &c, bank, &f)?;
    let (ck, reproof) = kit(adapter, &c, &cs, base, r, geometry)?;
    let recreate = run_jobs(&c, r, &ck, &cs, out, "recreated", end)?;
    drop(ck);
    drop(cs);
    drop(c);
    // Terminal genuine failure. No timing or new scenes follow device.destroy.
    d.device.destroy();
    let destroyed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        shared(adapter, &d, bank, &f)
    }));
    let failure = match destroyed {
        Ok(Err(e)) => {
            let snap = d.loss.snapshot();
            let actual = d.loss.is_lost()
                && snap
                    .as_ref()
                    .is_some_and(|v| v.reason == wgpu::DeviceLostReason::Destroyed);
            json!({"actual_destroyed_callback":actual,"callback":snap.map(|v|json!({"reason":format!("{:?}",v.reason),"message":v.message})),"result_error":format!("{e:#}"),"old_ready_rejected":k.check(&d.owner,&s).is_err()})
        }
        Ok(Ok(_)) => json!({"unexpected_ready":true}),
        Err(_) => json!({"panic":true}),
    };
    let pass = native["all_frozen_pixel_gates_pass"] == true
        && recreate["all_frozen_pixel_gates_pass"] == true
        && failure["actual_destroyed_callback"] == true
        && failure["old_ready_rejected"] == true;
    Ok(
        json!({"version":1,"adapter":format!("{:?}",adapter.get_info()),"bundle_decoded_sha256":std::str::from_utf8(reference::BUNDLE_SHA)?,"source_capture":r.data["source_capture"],"source_report_sha256":r.data["source_report_sha256"],"gates":r.data["gates"],"candidate_source_hashes":candidate_hashes(),"probe_lifecycle_gpu_payload_overlap_bound_excluding_opaque_depth":PROBE_LOGICAL_CAP,"native":native,"recreated":recreate,"plaster_mips":proof,"recreated_plaster_mips":reproof,"destroyed_device":failure,"foreign_owner_rejected":true,"stale_shared_generation_rejected":true,"portable_2048_refused":true,"geometry":{"gpu_bytes":k.plan().gpu,"cpu_reserved_bytes":k.plan().cpu,"buffers":k.plan().buffers,"explicit_empty_packets":k.plan().empty},"kit_gpu_payload_bytes":k.payload_bytes(),"shared_gpu_payload_bytes_counted_once":gpu::ReadyShared::payload_bytes(),"all_device_gates_pass":pass,"native_qualified":false,"qualification":"Private isolated scope, frozen everypixel gates; no renderer installation, whole-wall/coarse hiding, browser, host Depth32Float, full materials, weather/lights/shadows, or performance qualification."}),
    )
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut backend_name = None;
    let (mut plan, mut authorized, mut assets, mut geometry, mut out, mut sampler_source) =
        (false, false, None, None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--plan" => plan = true,
            "--gpu-authorized" => authorized = true,
            "--assets" => assets = Some(PathBuf::from(args.next().context("--assets")?)),
            "--geometry" => geometry = Some(PathBuf::from(args.next().context("--geometry")?)),
            "--out" => out = Some(PathBuf::from(args.next().context("--out")?)),
            "--sampler-source" => {
                sampler_source = Some(PathBuf::from(args.next().context("--sampler-source")?))
            }
            "--backend" => {
                ensure!(backend_name.is_none(), "duplicate --backend");
                backend_name = Some(args.next().context("--backend value")?);
            }
            _ => anyhow::bail!("unknown argument {a}"),
        }
    }
    ensure!(
        plan ^ authorized,
        "choose CPU --plan OR root lease --gpu-authorized"
    );
    let backend = backend::ProbeBackend::parse(backend_name.as_deref())?;
    let assets = assets.context("explicit --assets public directory")?;
    let geometry = geometry.context("explicit --geometry canonical CPU export directory")?;
    let r = reference::Reference::load()?;
    ensure!(
        canonical_hash::sha256(sky_textures::NOISE_R8)
            == canonical_hash::digest(
                b"9d0e2c6d0549dc4b2adce364288b8580e5513bb76e1bcdd2756517b5ce2dc805"
            ),
        "actual source canonical NOISE bytes"
    );
    ensure!(
        canonical_hash::sha256(sop_render::shared_lighting::CLOUD_R8)
            == canonical_hash::digest(
                b"2c1846a1f8f0a7ab19aedb4d8160615d152166dbd2bb8701fd1395d7ab7fb396"
            ),
        "actual source canonical CLOUD bytes"
    );
    let walls = r.geometry(&geometry)?;
    let gp = gpu::geometry_plan(&walls, &wgpu::Limits::downlevel_webgl2_defaults())?;
    ensure!(
        gp.gpu == 2_570_560 && gp.cpu == 16_543_552 && gp.empty == 2 && gp.buffers == 114,
        "all40 geometry input accounting"
    );
    drop(walls);
    for j in r.jobs()? {
        frame::frame(&r, j)?;
        r.transforms(j)?;
    }
    let encoded = bounded(
        &assets.join("street-plaster.webp"),
        building_plaster_base::ENCODED_BYTES,
    )?;
    let base = building_plaster_base::CanonicalPlasterBase::decode(&encoded, 8192)?;
    let encoded_bank = bounded(&assets.join("cloud-bank.webp"), 1_368_848)?;
    let bank = CanonicalSkyTextures::decode(&encoded_bank, 8192)?;
    let sampler_input = sampler_source
        .as_deref()
        .map(|p| sampler_reference::Input::load(p, &r))
        .transpose()?;
    if plan {
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({"gpu_executed":false,"native_qualified":false,"requested_backend":backend.name(),"actual_backend":null,"candidate_source_hashes":candidate_hashes(),"jobs":130,"bundle_decoded_sha256":std::str::from_utf8(reference::BUNDLE_SHA)?,"geometry_gpu_bytes":gp.gpu,"geometry_cpu_reserved_bytes":gp.cpu,"geometry_buffers":gp.buffers,"empty_stone_packets":gp.empty,"kit_payload_bytes":4_755_432,"shared_payload_bytes_counted_once":gpu::ReadyShared::payload_bytes(),"canonical_bank_cpu_bytes":bank.retained_cpu_bytes(),"canonical_plaster_cpu_bytes":base.retained_cpu_bytes(),"canonical_plaster_source_version":base.source_version(),"canonical_plaster_decode_regression_budget":building_plaster_base::CANONICAL_DECODE_REGRESSION_BUDGET,"encoded_input_overlap_bytes":encoded.len()+encoded_bank.len(),"fixture_decoded_bytes":45_014_762,"fixture_decoded_cap":67_108_864,"fixture_json_heap":"reference tool separately allocated, no general64MiB JSON heap assertion","depth":"source Depth24Plus; host Depth32Float unqualified","portable":"canonical2760 exceeds2048 profile; no browser inference"})
            )?
        );
        if let Some(input) = &sampler_input {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &json!({"sampler_probe_source_preflight":true,"source_report_sha256":input.report_sha,"source_jobs":input.records.len(),"gpu_executed":false,"substitution_qualified":false})
                )?
            );
        }
        return Ok(());
    }
    let out = out.context("fresh --out")?;
    ensure!(!out.exists(), "preserve existing evidence");
    fs::create_dir_all(&out)?;
    let mut actual_backend = None;
    let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Value> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: backend.backends(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .context("bounded explicit-backend adapter request")?
        .with_context(|| {
            format!(
                "request explicit {} adapter; no backend fallback",
                backend.name()
            )
        })?;
        actual_backend = Some(adapter.get_info().backend);
        backend.require_actual(adapter.get_info().backend)?;
        ensure!(
            adapter.get_info().device_type != wgpu::DeviceType::Cpu,
            "actual hardware required"
        );
        if let Some(input) = &sampler_input {
            sampler::actual(&adapter, &r, &geometry, &base, &bank, &out, input)
        } else {
            actual(&adapter, &r, &geometry, &base, &bank, &out)
        }
    }));
    let mut report = match attempt {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            json!({"all_device_gates_pass":false,"native_qualified":false,"incomplete":true,"error":format!("{e:#}")})
        }
        Err(payload) => {
            json!({"all_device_gates_pass":false,"native_qualified":false,"incomplete":true,"panic":true,"panic_message":backend::panic_message(payload.as_ref())})
        }
    };
    report["requested_backend"] = json!(backend.name());
    report["actual_backend"] = json!(actual_backend.map(|b| format!("{b:?}")));
    report["backend_qualification_scope"] = backend.scope(actual_backend, sampler_input.is_some());
    report["dx12_compiler_requested"] = json!(if backend == backend::ProbeBackend::Dx12 {
        Some(format!(
            "{:?}",
            wgpu::Dx12BackendOptions::default().shader_compiler
        ))
    } else {
        None
    });
    report["dx12_compiler_note"] = json!(
        "wgpu default Auto may choose cached DXC or FXC; this report does not identify an unexposed actual compiler selection"
    );
    save(
        &out.join(if sampler_input.is_some() {
            "native-stone-sampler.json"
        } else {
            "native-stone-gpu.json"
        }),
        &serde_json::to_vec_pretty(&report)?,
    )?;
    println!("report {}", out.display());
    ensure!(
        if sampler_input.is_some() {
            report["sampler_protocol_complete"] == true
        } else {
            report["all_device_gates_pass"] == true
        },
        "frozen source stone device gates failed; evidence preserved"
    );
    Ok(())
}
