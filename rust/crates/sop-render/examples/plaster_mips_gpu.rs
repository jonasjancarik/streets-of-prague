//! Root-serialized correctness only. --plan is CPU-only; GPU needs explicit lease.
//! Test/example includes qualify the proposed modules before any shared export.
#[allow(dead_code)] // Same cold acknowledgement used by the included mip producer.
#[path = "../src/gpu_ready.rs"]
mod gpu_ready;
#[path = "../src/building_plaster_base.rs"]
mod building_plaster_base;
#[path = "../src/building_plaster_mips.rs"]
mod building_plaster_mips;
#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[allow(dead_code)] // example includes only the device-loss subset it exercises
#[path = "../src/device_loss.rs"]
mod device_loss;
use anyhow::{Context, Result, ensure};
use building_plaster_base::{
    BASE_BYTES, CANONICAL_DECODE_REGRESSION_BUDGET, CanonicalPlasterBase, ENCODED_BYTES, LEVELS,
    WIDTH,
};
use building_plaster_mips as m;
use serde_json::{Value, json};
use sop_render::capabilities::{Capabilities, Profile};
use std::{
    fs::{self, File, OpenOptions},
    future::Future,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    task::{Context as TaskContext, Poll, Wake, Waker},
    time::{Duration, Instant},
};
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn bounded(path: &Path, bytes: usize) -> Result<Vec<u8>> {
    ensure!(
        fs::metadata(path)?.len() == bytes as u64,
        "reference/input length differs: {}",
        path.display()
    );
    let mut out = Vec::new();
    File::open(path)?
        .take(bytes as u64 + 1)
        .read_to_end(&mut out)?;
    ensure!(out.len() == bytes, "reference/input changed length");
    Ok(out)
}
fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = OpenOptions::new().create_new(true).write(true).open(path)?;
    f.write_all(bytes)?;
    Ok(())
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
    let until = Instant::now() + Duration::from_secs(40);
    let waker = Waker::from(Arc::new(ThreadWake(std::thread::current())));
    let mut context = TaskContext::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        if let Poll::Ready(v) = future.as_mut().poll(&mut context) {
            return Ok(v);
        }
        ensure!(
            Instant::now() < until,
            "bounded GPU request/preparation future timeout"
        );
        std::thread::park_timeout(Duration::from_millis(1));
    }
}
#[derive(Clone, Copy)]
struct Mip {
    level: u32,
    width: u32,
    height: u32,
    bytes: usize,
    row: u32,
    padded: u32,
    offset: u64,
}
fn plan() -> [Mip; 10] {
    let (mut width, mut height, mut offset) = (WIDTH, WIDTH, 0);
    std::array::from_fn(|i| {
        let row = width * 4;
        let padded = row.div_ceil(256) * 256;
        let p = Mip {
            level: i as u32,
            width,
            height,
            bytes: (row * height) as usize,
            row,
            padded,
            offset,
        };
        offset += u64::from(padded) * u64::from(height);
        width = (width / 2).max(1);
        height = (height / 2).max(1);
        p
    })
}
struct Device {
    device: wgpu::Device,
    queue: wgpu::Queue,
    owner: Arc<()>,
    loss: device_loss::DeviceLossState,
    profile: Profile,
}
fn request(adapter: &wgpu::Adapter, profile: Profile) -> Result<Device> {
    let caps = Capabilities::inspect(adapter, profile);
    let (device, queue) = block_on(adapter.request_device(&caps.device_descriptor()))??;
    let owner = Arc::new(());
    let loss = device_loss::DeviceLossState::install_at_creation(&device, &owner);
    Ok(Device {
        device,
        queue,
        owner,
        loss,
        profile,
    })
}
fn prepared(
    adapter: &wgpu::Adapter,
    d: &Device,
    base: &CanonicalPlasterBase,
) -> Result<m::ReadyPlaster> {
    block_on(m::prepare(
        &d.device,
        &d.queue,
        &d.owner,
        &d.loss,
        base,
        adapter.get_texture_format_features(m::FORMAT),
        adapter.get_downlevel_capabilities().flags,
    ))?
}
fn readback(d: &Device, ready: &m::ReadyPlaster) -> Result<Vec<Vec<u8>>> {
    ready.check_owner(&d.owner)?;
    ensure!(
        ready.source_version() == base_version() && ready.plan() == m::PLAN,
        "source resource identity"
    );
    ensure!(
        ready.mip_count() == LEVELS,
        "all10 prepared GPU mips required"
    );
    let p = plan();
    let total = p
        .iter()
        .map(|p| u64::from(p.padded) * u64::from(p.height))
        .sum::<u64>();
    ensure!(d.device.limits().max_buffer_size >= total, "readback cap");
    let buffer = d.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("exact native source mip readback"),
        size: total,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = d.device.create_command_encoder(&Default::default());
    for p in p {
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: ready.texture(),
                mip_level: p.level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: p.offset,
                    bytes_per_row: Some(p.padded),
                    rows_per_image: Some(p.height),
                },
            },
            wgpu::Extent3d {
                width: p.width,
                height: p.height,
                depth_or_array_layers: 1,
            },
        );
    }
    let submission = d.queue.submit([encoder.finish()]);
    let (tx, rx) = mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |v| {
        let _ = tx.send(v);
    });
    d.device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(m::PREPARATION_WAIT),
    })?;
    rx.try_recv()
        .context("map callback missing after bounded wait")??;
    let mapped = buffer.get_mapped_range(..)?;
    let out = plan()
        .map(|p| {
            let mut v = vec![0; p.bytes];
            for y in 0..p.height as usize {
                let from = p.offset as usize + y * p.padded as usize;
                v[y * p.row as usize..(y + 1) * p.row as usize]
                    .copy_from_slice(&mapped[from..from + p.row as usize]);
            }
            v
        })
        .into_iter()
        .collect();
    drop(mapped);
    buffer.unmap();
    Ok(out)
}
fn base_version() -> &'static str {
    building_plaster_base::SOURCE_VERSION
}
fn device_details(d: &Device) -> Value {
    let l = d.device.limits();
    json!({"profile":format!("{:?}",d.profile),"max_texture_dimension_2d":l.max_texture_dimension_2d,"max_texture_array_layers":l.max_texture_array_layers,"max_bind_groups":l.max_bind_groups,"max_bindings_per_bind_group":l.max_bindings_per_bind_group,"max_uniform_buffer_binding_size":l.max_uniform_buffer_binding_size,"max_color_attachment_bytes_per_sample":l.max_color_attachment_bytes_per_sample})
}
fn compare(actual: &[Vec<u8>], expected: &[Vec<u8>], label: &str, out: &Path) -> Result<Value> {
    ensure!(
        actual.len() == LEVELS as usize && expected.len() == LEVELS as usize,
        "all10 levels required"
    );
    let mut all = true;
    let mut rows = Vec::new();
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        ensure!(a.len() == b.len(), "comparison byte count");
        let (mut changed, mut max) = ([0usize; 4], [0u8; 4]);
        for (k, (a, b)) in a.iter().zip(b).enumerate() {
            if a != b {
                changed[k % 4] += 1;
            }
            max[k % 4] = max[k % 4].max(a.abs_diff(*b));
        }
        all &= changed == [0; 4];
        save(&out.join(format!("{label}-mip-{i:02}.rgba")), a)?;
        rows.push(json!({"level":i,"sha256":hex(&canonical_hash::sha256(a)),"expected_sha256":hex(&canonical_hash::sha256(b)),"changed":changed,"max":max}));
    }
    Ok(json!({"label":label,"all10_exact":all,"levels":rows}))
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let (mut gpu, mut cpu, mut asset, mut source, mut out) = (false, false, None, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--gpu-authorized" => gpu = true,
            "--plan" => cpu = true,
            "--asset" => asset = Some(PathBuf::from(args.next().context("--asset path")?)),
            "--source-dir" => {
                source = Some(PathBuf::from(args.next().context("--source-dir path")?))
            }
            "--out" => out = Some(PathBuf::from(args.next().context("--out path")?)),
            _ => anyhow::bail!("unknown argument"),
        }
    }
    ensure!(
        cpu || gpu,
        "GPU requires root serialized lease --gpu-authorized; --plan is CPU-only"
    );
    let asset = asset.context("--asset required")?;
    let encoded = bounded(&asset, ENCODED_BYTES)?;
    let base = CanonicalPlasterBase::decode(&encoded, 2048)?;
    let reference: Value = serde_json::from_slice(include_bytes!(
        "../../../tests/fixtures/plaster-gpu-reference.json"
    ))?;
    ensure!(
        reference["levels"]
            .as_array()
            .context("source reference mip array")?
            .len()
            == LEVELS as usize,
        "all10 source levels required"
    );
    if cpu {
        ensure!(
            canonical_hash::sha256(base.rgba_upload()) == building_plaster_base::UPLOAD_SHA256,
            "canonical upload hash"
        );
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({"gpu_executed":false,"gpu_qualified":false,"base_sha256":hex(&canonical_hash::sha256(base.rgba_upload())),"base_bytes":BASE_BYTES,"cpu_retained_bytes":base.retained_cpu_bytes(),"source_version":base.source_version(),"mip_levels":LEVELS,"retained_gpu_texture_bytes":m::PLAN.retained_texture_bytes,"preparation_uniform_bytes":m::PLAN.temporary_uniform_bytes,"passes":m::PLAN.passes,"temporary_bundles":m::PLAN.temporary_bundles,"source_report_sha256":reference["source_report_sha256"],"decode_regression_budget":CANONICAL_DECODE_REGRESSION_BUDGET})
            )?
        );
        return Ok(());
    }
    let source = source.context("--source-dir actual raw reference required")?;
    let out = out.context("--out fresh evidence directory required")?;
    ensure!(!out.exists(), "output exists; preserve evidence");
    let report_path = source.join("source-plaster-upload.json");
    let report_bytes = fs::metadata(&report_path)?.len();
    ensure!(report_bytes <= 2 * 1024 * 1024, "source report cap");
    let report = bounded(&report_path, report_bytes as usize)?;
    ensure!(
        hex(&canonical_hash::sha256(&report))
            == reference["source_report_sha256"].as_str().unwrap(),
        "actual source report fingerprint differs"
    );
    let mut expected = Vec::new();
    for (p, r) in plan().iter().zip(reference["levels"].as_array().unwrap()) {
        ensure!(
            p.level == r["level"].as_u64().unwrap() as u32
                && p.width == r["width"].as_u64().unwrap() as u32,
            "reference dimensions"
        );
        let file = r["file"].as_str().unwrap();
        ensure!(!file.contains(['/', '\\']), "reference filename");
        let b = bounded(&source.join(file), p.bytes)?;
        ensure!(
            hex(&canonical_hash::sha256(&b)) == r["sha256"].as_str().unwrap(),
            "source raw mip differs"
        );
        expected.push(b);
    }
    fs::create_dir_all(&out)?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        ..Default::default()
    }))??;
    let info = adapter.get_info();
    ensure!(
        info.device_type != wgpu::DeviceType::Cpu && info.backend == wgpu::Backend::Vulkan,
        "real native Vulkan device required"
    );
    let a = request(&adapter, Profile::Native)?;
    let native_device = device_details(&a);
    let ready = prepared(&adapter, &a, &base)?;
    let native = compare(&readback(&a, &ready)?, &expected, "native", &out)?;
    let b = request(&adapter, Profile::Portable)?;
    ensure!(
        block_on(m::prepare(
            &b.device,
            &b.queue,
            &a.owner,
            &a.loss,
            &base,
            adapter.get_texture_format_features(m::FORMAT),
            adapter.get_downlevel_capabilities().flags
        ))?
        .is_err(),
        "foreign device loss token accepted"
    );
    let portable_device = device_details(&b);
    let portable_ready = prepared(&adapter, &b, &base)?;
    ensure!(
        ready.check_owner(&b.owner).is_err() && portable_ready.check_owner(&a.owner).is_err(),
        "foreign renderer owner accepted"
    );
    let portable = compare(&readback(&b, &portable_ready)?, &expected, "portable", &out)?;
    drop(portable_ready);
    b.device.destroy();
    drop(b);
    a.device.destroy();
    let c = request(&adapter, Profile::Native)?;
    let recreated_device = device_details(&c);
    ensure!(
        ready.check_owner(&c.owner).is_err(),
        "stale resource accepted after recreation"
    );
    let recreated = prepared(&adapter, &c, &base)?;
    let recreation = compare(&readback(&c, &recreated)?, &expected, "recreated", &out)?;
    drop(recreated);
    c.device.destroy();
    drop(c);
    // Last GPU operation: real destroyed-device failure, never synthetic map results.
    let destroyed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        prepared(&adapter, &a, &base)
    }));
    let failure = match destroyed {
        Ok(Err(e)) => {
            let observed = a.loss.snapshot();
            let actual = a.loss.is_lost()
                && observed
                    .as_ref()
                    .is_some_and(|v| v.reason == wgpu::DeviceLostReason::Destroyed);
            json!({"actual_destroyed_device_error":actual,"actual_loss_callback":observed.as_ref().map(|v|json!({"reason":format!("{:?}",v.reason),"message":v.message})),"lost_ready_rejected":ready.check_owner(&a.owner).is_err(),"error":format!("{e:#}")})
        }
        Ok(Ok(_)) => json!({"actual_destroyed_device_error":false,"unexpected_ready":true}),
        Err(_) => json!({"actual_destroyed_device_error":false,"panic":true}),
    };
    let exact = native["all10_exact"] == true
        && portable["all10_exact"] == true
        && recreation["all10_exact"] == true
        && failure["actual_destroyed_device_error"] == true
        && failure["lost_ready_rejected"] == true;
    let result = json!({"adapter":format!("{info:?}"),"devices":[native_device,portable_device,recreated_device],"preparation_resources":{"retained_texture_bytes":m::PLAN.retained_texture_bytes,"temporary_uniform_bytes":m::PLAN.temporary_uniform_bytes,"temporary_bundles":m::PLAN.temporary_bundles,"passes":m::PLAN.passes,"device_loss_message_cap":device_loss::MAX_RETAINED_MESSAGE_BYTES},"source_reference":reference,"native":native,"portable":portable,"recreation":recreation,"foreign_owner_rejected":true,"stale_owner_rejected":true,"destroyed_device":failure,"all_device_gates_pass":exact,"gpu_qualified":false,"qualification":"Exact all10 source hashes required; no tolerance/CPU rounding fallback. Ready resources are not installed into any material/native scene. Root review still required."});
    save(
        &out.join("native-plaster-mips.json"),
        &serde_json::to_vec_pretty(&result)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    ensure!(
        exact,
        "native source mip qualification gate failed; complete evidence preserved"
    );
    Ok(())
}
