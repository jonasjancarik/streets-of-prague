//! Actual device correctness only; execute through the exclusive-lease wrapper.
#[path = "support/timing_failure.rs"]
mod timing_failure;
use anyhow::{Result, ensure};
use glam::{DMat4, Mat4, Vec3};
use serde_json::{Value, json};
use sop_core::{
    Camera,
    play::{Game, Ground},
};
use sop_render::{
    CameraUniform, Renderer,
    atmosphere::{SourceAtmosphereInput, SourceSkyFrame, source_sky},
    capabilities::Profile,
    hatch::{HatchAppearance, HatchMotion, HatchPose},
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
    shared_atmosphere::AtmosphereView,
    shared_lighting::{CLOUD_R8, LightingUniform},
    sky_admission::CanonicalSkyTextures,
    sky_composition::{SkyRay, SkySamplePlan, SkySamples, compose_sky},
    sky_textures::{BANK_HEIGHT, BANK_WIDTH, NOISE_R8, sample_linear},
    source_scene::{
        OutputAttachment, OutputFormat, ReadySourceTarget, SourceExtent, SourceFramePacket,
        SourceProfile,
    },
};
use sop_world::{
    MaterialFamily, Mesh, Vertex,
    chunks::Chunk,
    models::{
        Model, PreparedHatch,
        avatar::{AvatarAppearance, AvatarChoice, PreparedAvatar},
    },
    streaming::{Ticket, TileId},
};
const PROFILE: SourceProfile = SourceProfile::BaseLightingAtmosphereNoPost;
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn camera() -> Camera {
    let mut c = Game::default().camera(&Flat, 0.);
    c.eye = [0.; 3];
    c.target = [0., 0., -1.];
    c.up = [0., 1., 0.];
    c.fov = 55.;
    c
}
fn matrices(c: Camera, e: SourceExtent) -> (CameraUniform, [[f64; 4]; 4]) {
    let u = CameraUniform::new(c, e.width() as f32 / e.height() as f32);
    // Explicit identity-view fixture: invert the exact uploaded GPU projection.
    // No duplication of gameplay FOV/near/far/view policy.
    let projection = Mat4::from_cols_array_2d(&u.view_projection).as_dmat4();
    (u, projection.inverse().to_cols_array_2d())
}
fn packet(f: &SourceSkyFrame, c: Camera, e: SourceExtent) -> Result<SourceFramePacket> {
    let (u, inv) = matrices(c, e);
    SourceFramePacket::from_sky_frame(
        f,
        true,
        AtmosphereView::new(u, inv, DMat4::IDENTITY.to_cols_array_2d(), e)?,
    )
}
fn sky(seconds: f64, dome: bool, cloud: f64) -> Result<SourceSkyFrame> {
    source_sky(
        SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: seconds,
                day_of_year: 172.,
                weather: LightingWeather {
                    cloud,
                    mist: 0.,
                    cover: 0.,
                    flash: 0.,
                },
                street: true,
                real_seconds: 1234.,
                curve: true,
            },
            rain: 0.,
            storm: 0.,
            snow: 0.,
            sky_height: 300.,
            eye_reach: 350.,
            mist_haze: 0.5,
            show_dome: dome,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
}
fn oracle(f: &SourceSkyFrame) -> Value {
    let d = f.atmosphere.dome;
    let l = f.lighting;
    json!({"cloud":l.cloud,"output":{"dome":{"zenith":d.zenith,"horizon":d.horizon,
        "cloudLit":d.cloud_lit,"cloudBase":d.cloud_base,"disc":d.disc,"glow":d.glow,"dusk":d.dusk,
        "sun":d.sun,"shade":d.shade,"air":d.air}},
        "grade":{"exposure":l.exposure,"look":{"shadow":l.look.shadow,"light":l.look.light,
        "sat":l.look.sat,"contrast":l.look.contrast},"look_enabled":true}})
}
fn asset(path: &str) -> Result<Vec<u8>> {
    Ok(std::fs::read(format!("public/{path}"))?)
}
struct Assets {
    simple: Model,
    hatch: PreparedHatch,
    avatar: PreparedAvatar,
    wall: Vec<u8>,
    soffit: Vec<u8>,
    sky: CanonicalSkyTextures,
}
impl Assets {
    fn new() -> Result<Self> {
        let mut simple = Model::decode(&asset("figures.glb")?, true)?;
        simple.prepare_actions()?;
        let hatch = Model::prepare_formed_hatch(&asset("cars.glb")?, &asset("hatch-street.glb")?)?;
        let choice = AvatarChoice::new(0)?;
        let avatar = PreparedAvatar::prepare(
            choice,
            &asset(&format!("rocketbox/{}.glb", choice.id()))?,
            &asset("rocketbox/clips.bin")?,
            &asset("rocketbox/actions.bin")?,
            AvatarAppearance {
                look: None,
                outfit: 0,
            },
        )?;
        Ok(Self {
            simple,
            hatch,
            avatar,
            wall: asset("tunnel-wall.webp")?,
            soffit: asset("tunnel-soffit.webp")?,
            sky: CanonicalSkyTextures::decode(&asset("cloud-bank.webp")?, 8192)?,
        })
    }
    async fn families(&self, r: &mut Renderer) -> Result<()> {
        r.prepare_streaming().await?;
        r.prepare_foreground(&self.simple, &self.hatch.model)
            .await?;
        r.avatar_visible(false);
        r.prepare_canopy().await?;
        r.prepare_tunnel_finishes(&self.wall, &self.soffit).await?;
        let controller = self.avatar.controller(0, 0)?;
        let pose = self.avatar.pose(&controller)?;
        let ready = r.prepare_avatar(&self.avatar).await?;
        r.install_avatar(ready, &self.avatar.source, &pose)?;
        r.detailed_avatar_visible(false)?;
        let mut motion = HatchMotion::new(&self.hatch.fittings, [0.; 2])?;
        let pose = HatchPose::new(
            Mat4::from_translation(Vec3::new(0., -1000., 0.)).to_cols_array_2d(),
            HatchAppearance::from_hex("#385878", 0)?,
            [0.; 4],
            motion.update([0.; 2], 0., 0., [0.; 4])?,
        )?;
        let ready = r.prepare_hatch(&self.hatch).await?;
        r.install_hatch(ready, &self.hatch.model, &pose)?;
        Ok(())
    }
}
async fn lighting(r: &mut Renderer, f: &SourceSkyFrame) -> Result<()> {
    let ready = r
        .prepare_lighting(&LightingUniform::from_snapshot(&f.lighting)?)
        .await?;
    r.install_lighting(ready)
}
fn output(r: &Renderer, e: SourceExtent, f: OutputFormat) -> wgpu::Texture {
    r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("atmosphere correctness output"),
        size: wgpu::Extent3d {
            width: e.width(),
            height: e.height(),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: f.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
fn read_buffer(r: &Renderer, b: &wgpu::Buffer) -> Result<Vec<u8>> {
    let (send, recv) = std::sync::mpsc::channel();
    b.slice(..).map_async(wgpu::MapMode::Read, move |v| {
        let _ = send.send(v);
    });
    r.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(20)),
    })?;
    recv.recv()??;
    let mapped = b.slice(..).get_mapped_range()?;
    let bytes = mapped.to_vec();
    drop(mapped);
    b.unmap();
    Ok(bytes)
}
fn read(r: &Renderer, t: &wgpu::Texture, e: SourceExtent, f: OutputFormat) -> Result<Vec<[u8; 4]>> {
    let row = (e.width() * 4).div_ceil(256) * 256;
    let b = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("atmosphere readback"),
        size: u64::from(row * e.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: t,
            mip_level: 0,
            origin: Default::default(),
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(e.height()),
            },
        },
        wgpu::Extent3d {
            width: e.width(),
            height: e.height(),
            depth_or_array_layers: 1,
        },
    );
    r.queue.submit([encoder.finish()]);
    let bytes = read_buffer(r, &b)?;
    let mut pixels = Vec::new();
    for y in 0..e.height() {
        for x in 0..e.width() {
            let i = (y * row + x * 4) as usize;
            let mut p: [u8; 4] = bytes[i..i + 4].try_into()?;
            if f == OutputFormat::Bgra8Unorm {
                p.swap(0, 2);
            }
            pixels.push(p);
        }
    }
    Ok(pixels)
}
fn samples(a: &Assets, plan: &SkySamplePlan) -> Result<SkySamples> {
    let mut result = SkySamples {
        deck_noise: [0.; 4],
        bank: [[0.; 4]; 4],
        cloud: [0.; 3],
        bank_ready: true,
    };
    for i in 0..4 {
        result.deck_noise[i] =
            sample_linear::<1>(NOISE_R8, [256, 256], plan.deck_noise_uv[i], true)?[0];
        result.bank[i] = sample_linear(
            a.sky.bank_rgba(),
            [BANK_WIDTH, BANK_HEIGHT],
            plan.bank_uv[i],
            false,
        )?;
    }
    for i in 0..3 {
        result.cloud[i] = sample_linear::<1>(CLOUD_R8, [256, 256], plan.cloud_uv[i], true)?[0];
    }
    Ok(result)
}
fn plane(depth: f32, family: MaterialFamily) -> Chunk {
    let q = depth * 2.;
    let vertices = [
        [-q, -q, -depth],
        [q, -q, -depth],
        [q, q, -depth],
        [-q, q, -depth],
    ]
    .map(|p| Vertex {
        position: p,
        normal: [0., 0., 1.],
        color: [0.2, 0.3, 0.4],
        uv: [0.5, 0.5],
    });
    Chunk {
        vertices: vertices.to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        bounds: [[-q, -q, -depth], [q, q, -depth]],
        double_sided: true,
        visibility: Default::default(),
        material: family,
    }
}
#[allow(clippy::too_many_arguments)] // Independently vary attachment and packet contracts.
fn draw(
    r: &Renderer,
    t: &ReadySourceTarget,
    out: &wgpu::Texture,
    e: SourceExtent,
    f: OutputFormat,
    c: Camera,
    p: &SourceFramePacket,
) -> Result<sop_render::diagnostics::DrawStats> {
    r.draw_source_frame(
        t,
        OutputAttachment {
            view: &out.create_view(&Default::default()),
            extent: e,
            format: f,
        },
        c,
        p,
    )
}
// Star hashes have their own exact-bit/classification report, outside RGB tolerance.
fn stars(r: &Renderer) -> Result<Vec<Value>> {
    let fixture: Value = serde_json::from_slice(&sop_world::unpack(include_bytes!(
        "../../../tests/fixtures/sky-composition.json.gz"
    ))?)?;
    let cases = fixture["hash_cases"].as_array().unwrap()[..256].to_vec();
    let input: Vec<u8> = cases
        .iter()
        .flat_map(|c| {
            [
                c["p"][0].as_f64().unwrap() as f32,
                c["p"][1].as_f64().unwrap() as f32,
            ]
        })
        .flat_map(f32::to_le_bytes)
        .collect();
    use wgpu::util::DeviceExt;
    let input = r
        .device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("source star hash inputs"),
            contents: &input,
            usage: wgpu::BufferUsages::STORAGE,
        });
    let storage = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("source star hash outputs"),
        size: 1024,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let read = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("source star hash readback"),
        size: 1024,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let shader = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("source sky hash precision probe"),
        source: wgpu::ShaderSource::Wgsl(
            format!(
                "{}\n{}\n{}",
                sop_render::sky_textures::WGSL,
                sop_render::sky_composition::WGSL,
                include_str!("../../../shaders/sky_hash_probe.wgsl")
            )
            .into(),
        ),
    });
    let pipeline = r
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("source star precision only"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
    let group = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: storage.as_entire_binding(),
            },
        ],
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(4, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&storage, 0, &read, 0, 1024);
    r.queue.submit([encoder.finish()]);
    let bytes = read_buffer(r, &read)?;
    Ok(cases
        .into_iter()
        .zip(bytes.as_chunks::<4>().0)
        .map(|(mut c, b)| {
            c["gpu"] = json!(f32::from_le_bytes(*b));
            c
        })
        .collect())
}
fn timing_checks(
    r: &Renderer,
    target: &ReadySourceTarget,
    c: Camera,
    p: &SourceFramePacket,
) -> Result<Value> {
    let before = r.source_gpu_status();
    let extent = target.extent();
    let format = OutputFormat::Rgba8Unorm;
    let texture = output(r, extent, format);
    let view = texture.create_view(&Default::default());
    let attachment = || OutputAttachment {
        view: &view,
        extent,
        format,
    };
    let mut bad = c;
    bad.fov += 1.;
    ensure!(
        r.draw_source_frame_profiled(target, attachment(), bad, p, 999)
            .is_err(),
        "invalid profiled camera admitted"
    );
    ensure!(
        r.source_gpu_status() == before,
        "invalid profiled call mutated query state"
    );
    if !before.available {
        r.draw_source_frame_profiled(target, attachment(), c, p, 1000)?;
        ensure!(
            r.source_gpu_samples().is_empty() && r.source_gpu_status() == before,
            "unavailable timing fabricated a sample"
        );
        return Ok(json!({"available":false,"gpu_timing_qualified":false}));
    }
    for frame in 1000..1017 {
        r.draw_source_frame_profiled(target, attachment(), c, p, frame)?;
    }
    let full = r.source_gpu_status();
    ensure!(
        full.pending == 16 && full.skipped == 1 && full.sampled == 0 && full.errors == 0,
        "source async ring saturation contract"
    );
    ensure!(
        r.gpu_samples().is_empty() && r.source_gpu_status().pending == 16,
        "legacy collector consumed source timing"
    );
    r.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(20)),
    })?;
    let mut samples = r.source_gpu_samples();
    samples.sort_by_key(|s| s.frame);
    ensure!(samples.len() == 16, "source async drain lost samples");
    for (index, sample) in samples.iter().enumerate() {
        ensure!(
            sample.frame == 1000 + index as u64 && sample.profile == PROFILE,
            "source sample identity/profile changed"
        );
        ensure!(
            [
                sample.hdr_scene_ms,
                sample.output_hud_ms,
                sample.readback_latency_ms
            ]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.),
            "invalid source timing duration"
        );
    }
    let drained = r.source_gpu_status();
    ensure!(
        drained.pending == 0
            && drained.sampled == 16
            && drained.skipped == 1
            && drained.errors == 0
            && drained.mapping_errors == 0
            && drained.unreadable_errors == 0
            && drained.retired_slots == 0,
        "source drain counters changed"
    );
    ensure!(
        r.source_gpu_samples().is_empty(),
        "source samples collected twice"
    );
    r.draw_source_frame_profiled(target, attachment(), c, p, 2000)?;
    r.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(20)),
    })?;
    let reused = r.source_gpu_samples();
    ensure!(
        reused.len() == 1
            && reused[0].frame == 2000
            && r.source_gpu_status().sampled == 17
            && r.source_gpu_status().retired_slots == 0,
        "successful timestamp slots were not reusable"
    );
    Ok(
        json!({"available":true,"saturated":full,"drained":drained,"samples":samples,"reuse_samples":reused,
        "mapping_failure_qualified":false,"gpu_timing_qualified":false}),
    )
}
async fn run(instance: &wgpu::Instance, a: &Assets, cycle: u8, timing: bool) -> Result<Value> {
    let frame = sky(43200., true, 0.4)?;
    let c = camera();
    let extent = SourceExtent::new(64, 32)?;
    let p = packet(&frame, c, extent)?;
    let mut r = Renderer::new(
        instance,
        None,
        &Mesh::default(),
        if timing {
            Profile::NativeTimed
        } else {
            Profile::Native
        },
    )
    .await?;
    if timing {
        r.set_profiling(true, 1);
    }
    let mut foreign = Renderer::new(instance, None, &Mesh::default(), Profile::Native).await?;
    foreign.set_profiling(true, 1);
    ensure!(
        !foreign.source_gpu_status().available && foreign.source_gpu_samples().is_empty(),
        "ordinary Native advertised timestamps"
    );
    ensure!(
        r.prepare_atmosphere(&a.sky, &p).await.is_err(),
        "atmosphere admitted without lighting"
    );
    lighting(&mut r, &frame).await?;
    ensure!(
        r.prepare_source_scene(PROFILE, &p).await.is_err(),
        "missing atmosphere admitted"
    );
    lighting(&mut foreign, &frame).await?;
    let ready = r.prepare_atmosphere(&a.sky, &p).await?;
    ensure!(
        foreign.install_atmosphere(ready).is_err(),
        "foreign atmosphere admitted"
    );
    let ready = r.prepare_atmosphere(&a.sky, &p).await?;
    r.install_atmosphere(ready)?;
    ensure!(
        r.retained_atmosphere_bytes() == 17_840_240,
        "atmosphere byte accounting"
    );
    ensure!(
        r.prepare_source_scene(PROFILE, &p).await.is_err(),
        "missing foreground kit admitted"
    );
    a.families(&mut r).await?;
    let base = SourceFramePacket::from_snapshot(&frame.lighting, true, [0.2; 3])?;
    ensure!(
        r.prepare_source_scene(PROFILE, &base).await.is_err(),
        "base packet admitted to atmosphere"
    );
    ensure!(
        r.prepare_source_scene(SourceProfile::BaseLightingNoPost, &p)
            .await
            .is_err(),
        "atmosphere packet admitted to base"
    );
    let scene = r.prepare_source_scene(PROFILE, &p).await?;
    ensure!(
        foreign.prepare_source_target(&scene, extent).await.is_err(),
        "foreign target prep admitted"
    );
    ensure!(
        foreign.install_source_scene(scene).is_err(),
        "foreign scene admitted"
    );
    let scene = r.prepare_source_scene(PROFILE, &p).await?;
    let old = r.prepare_source_target(&scene, extent).await?;
    r.install_source_scene(scene)?;
    let out = output(&r, extent, OutputFormat::Rgba8Unorm);
    let scene = r.prepare_source_scene(PROFILE, &p).await?;
    let target = r.prepare_source_target(&scene, extent).await?;
    r.install_source_scene(scene)?;
    ensure!(
        draw(&r, &old, &out, extent, OutputFormat::Rgba8Unorm, c, &p).is_err(),
        "stale target token admitted"
    );
    ensure!(
        draw(
            &r,
            &target,
            &out,
            extent,
            OutputFormat::Rgba8Unorm,
            c,
            &base
        )
        .is_err(),
        "wrong packet admitted"
    );
    let mut bad = c;
    bad.fov += 1.;
    ensure!(
        draw(&r, &target, &out, extent, OutputFormat::Rgba8Unorm, bad, &p).is_err(),
        "camera mismatch admitted"
    );
    ensure!(
        draw(
            &r,
            &target,
            &out,
            SourceExtent::new(32, 64)?,
            OutputFormat::Rgba8Unorm,
            c,
            &p
        )
        .is_err(),
        "extent mismatch admitted"
    );
    ensure!(
        draw(&r, &target, &out, extent, OutputFormat::Bgra8Unorm, c, &p).is_err(),
        "format mismatch admitted"
    );
    let generation = r.source_scene().unwrap().generation();
    r.begin_streaming();
    r.world_view(true, false);
    let ticket = Ticket {
        tile: TileId(0, 0),
        generation: 1,
    };
    let chunk = plane(200., MaterialFamily::FlatLit);
    r.upload_chunk(ticket, &chunk);
    r.commit_tile(ticket);
    r.retire_tile(ticket);
    ensure!(
        r.source_scene().unwrap().generation() == generation,
        "page arrival changed source family generation"
    );
    let bytes = (r.retained_buffer_bytes(), r.retained_texture_bytes());
    ensure!(
        lighting(&mut r, &frame).await.is_err(),
        "active lighting replacement admitted"
    );
    ensure!(
        bytes == (r.retained_buffer_bytes(), r.retained_texture_bytes()),
        "failed replacement changed residency"
    );
    let timing_report = if timing {
        timing_checks(&r, &target, c, &p)?
    } else {
        json!({"requested":false,"gpu_timing_qualified":false})
    };
    let mut records = Vec::new();
    for (seconds, dome, cloud) in [
        (43200., true, 0.4),
        (50400., true, 0.7),
        (43200., false, 0.),
        (43200., false, 1.),
    ] {
        let f = sky(seconds, dome, cloud)?;
        ensure!(
            !dome || f.atmosphere.dome.air[2] == 0.,
            "continuous daytime RGB fixture contains stars"
        );
        let p = packet(&f, c, extent)?;
        for format in [OutputFormat::Rgba8Unorm, OutputFormat::Bgra8Unorm] {
            let out = output(&r, extent, format);
            let stats = draw(&r, &target, &out, extent, format, c, &p)?;
            ensure!(stats.background_draws == u64::from(dome), "dome draw count");
            let pixels = read(&r, &out, extent, format)?;
            for xy in [[1, 1], [16, 4], [31, 12], [48, 8], [62, 30]] {
                let (_, inv) = matrices(c, extent);
                let ray = SkyRay::perspective(
                    inv,
                    DMat4::IDENTITY.to_cols_array_2d(),
                    xy.map(|n| f64::from(n) + 0.5),
                    [64, 32],
                )?;
                let plan = SkySamplePlan::new(&f, ray, true)?;
                let s = samples(a, &plan)?;
                let hdr = if dome {
                    compose_sky(&f, ray, s)?
                } else {
                    let b = f.atmosphere.plain_background;
                    [b[0], b[1], b[2], 1.]
                };
                records.push(json!({"kind":if dome{"dome"}else{"plain"},"format":format!("{format:?}"),"frame":oracle(&f),
                    "pixel":xy,"rgba":pixels[(xy[1]*64+xy[0])as usize],"hdr":hdr,"ray":{"direction":ray.direction,"over":ray.over},
                    "samples":{"deck_noise":s.deck_noise,"bank":s.bank,"cloud":s.cloud,"bank_ready":true}}));
            }
        }
    }
    // Full fog independently erases both Lambert and unlit material outputs.
    let f = sky(43200., false, 1.)?;
    ensure!(f.atmosphere.fog.enabled, "fog fixture disabled");
    for family in [
        MaterialFamily::FlatLit,
        MaterialFamily::TunnelWall,
        MaterialFamily::TunnelSoffit,
    ] {
        let depth = f.atmosphere.fog.far as f32 + 1.;
        ensure!(depth < 3900., "fog fixture beyond camera");
        let chunk = plane(depth, family);
        r.upload_chunk(ticket, &chunk);
        r.commit_tile(ticket);
        let p = packet(&f, c, extent)?;
        let out = output(&r, extent, OutputFormat::Rgba8Unorm);
        let stats = draw(&r, &target, &out, extent, OutputFormat::Rgba8Unorm, c, &p)?;
        ensure!(stats.world_draws == 1, "fog family not drawn");
        let pixels = read(&r, &out, extent, OutputFormat::Rgba8Unorm)?;
        let fog = f.atmosphere.fog.color;
        records.push(json!({"kind":"fog","family":format!("{family:?}"),"frame":oracle(&f),"rgba":pixels[16*64+32],"hdr":[fog[0],fog[1],fog[2],1.]}));
        r.retire_tile(ticket);
    }
    let tall = SourceExtent::new(32, 64)?;
    let independent = r
        .prepare_source_target(r.source_scene().unwrap(), tall)
        .await?;
    let out = output(&r, tall, OutputFormat::Rgba8Unorm);
    ensure!(
        draw(
            &r,
            &independent,
            &out,
            tall,
            OutputFormat::Rgba8Unorm,
            c,
            &p
        )
        .is_err(),
        "independent extent accepted stale packet"
    );
    draw(
        &r,
        &independent,
        &out,
        tall,
        OutputFormat::Rgba8Unorm,
        c,
        &packet(&frame, c, tall)?,
    )?;
    let star = stars(&r)?;
    r.deactivate_source_scene();
    let stale = r.prepare_source_scene(PROFILE, &p).await?;
    let pending = r.prepare_atmosphere(&a.sky, &p).await?;
    lighting(&mut r, &frame).await?;
    ensure!(
        r.retained_atmosphere_bytes() == 0,
        "lighting replacement retained stale atmosphere"
    );
    ensure!(
        r.install_atmosphere(pending).is_err(),
        "stale lighting token accepted"
    );
    ensure!(
        r.install_source_scene(stale).is_err(),
        "stale scene generation accepted"
    );
    ensure!(
        r.prepare_source_scene(PROFILE, &p).await.is_err(),
        "replacement lighting omitted atmosphere readiness"
    );
    let ready = r.prepare_atmosphere(&a.sky, &p).await?;
    r.install_atmosphere(ready)?;
    let scene = r.prepare_source_scene(PROFILE, &p).await?;
    let rebuilt = r.prepare_source_target(&scene, extent).await?;
    r.install_source_scene(scene)?;
    draw(
        &r,
        &rebuilt,
        &output(&r, extent, OutputFormat::Rgba8Unorm),
        extent,
        OutputFormat::Rgba8Unorm,
        c,
        &p,
    )?;
    Ok(
        json!({"cycle":cycle,"adapter":format!("{:?}",r.adapter.get_info()),"records":records,"stars":star,"timing":timing_report,
        "contracts_passed":true,"atmosphere_gpu_bytes":r.retained_atmosphere_bytes(),"independent_target_bytes":independent.texture_bytes()}),
    )
}
async fn source_destroy_failure(instance: &wgpu::Instance, a: &Assets) -> Result<Value> {
    let mut r = Renderer::new(instance, None, &Mesh::default(), Profile::NativeTimed).await?;
    r.set_profiling(true, 1);
    if !r.source_gpu_status().available {
        r.device.destroy();
        return Ok(json!({"available":false,"unreadable_failure_qualified":false}));
    }
    let (send, recv) = std::sync::mpsc::channel();
    r.device.set_device_lost_callback(move |reason, message| {
        let _ = send.send((format!("{reason:?}"), message));
    });
    let extent = SourceExtent::new(64, 32)?;
    let c = camera();
    let frame = sky(43200., true, 0.4)?;
    let p = packet(&frame, c, extent)?;
    lighting(&mut r, &frame).await?;
    a.families(&mut r).await?;
    let ready = r.prepare_atmosphere(&a.sky, &p).await?;
    r.install_atmosphere(ready)?;
    let scene = r.prepare_source_scene(PROFILE, &p).await?;
    let target = r.prepare_source_target(&scene, extent).await?;
    r.install_source_scene(scene)?;
    let out = output(&r, extent, OutputFormat::Rgba8Unorm);
    let view = out.create_view(&Default::default());
    r.draw_source_frame_profiled(
        &target,
        OutputAttachment {
            view: &view,
            extent,
            format: OutputFormat::Rgba8Unorm,
        },
        c,
        &p,
        9002,
    )?;
    let pending = r.source_gpu_status();
    ensure!(
        pending.pending == 1,
        "source destruction probe did not submit a pending frame"
    );
    r.device.destroy();
    let poll = r.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(20)),
    });
    let samples = r.source_gpu_samples();
    let after = r.source_gpu_status();
    ensure!(
        r.source_gpu_samples().is_empty() && r.source_gpu_status() == after,
        "destroyed source failure counted twice"
    );
    let outcome = if after.unreadable_errors == 1
        && after.retired_slots == 1
        && after.pending == 0
        && samples.is_empty()
    {
        "actual_unreadable_mapped_range"
    } else if after.mapping_errors == 1
        && after.retired_slots == 1
        && after.pending == 0
        && samples.is_empty()
    {
        "actual_map_callback_error"
    } else if after.pending == 0
        && after.errors == 0
        && samples.len() == 1
        && samples[0].frame == 9002
    {
        "mapping_completed_before_destruction"
    } else {
        "unresolved_device_loss_outcome"
    };
    let loss = recv.try_recv().ok();
    Ok(
        json!({"available":true,"adapter":format!("{:?}",r.adapter.get_info()),"frame":9002,
        "sequence":"actual source profiled draw/map -> device.destroy -> poll -> collect",
        "outcome":outcome,"before_destroy":pending,"after_collect":after,"samples":samples,
        "device_loss":loss,"poll":format!("{poll:?}"),"unreadable_failure_qualified":false,"performance_qualified":false}),
    )
}
#[tokio::main]
async fn main() -> Result<()> {
    ensure!(
        std::env::args().any(|a| a == "--gpu-authorized"),
        "GPU execution requires explicit serialized wrapper authorization"
    );
    let assets = Assets::new()?;
    let instance = wgpu::Instance::default();
    let mut cycles = Vec::new();
    let timing = std::env::args().any(|arg| arg == "--timing");
    let mapping_failure = std::env::args().any(|arg| arg == "--mapping-failure");
    ensure!(
        !mapping_failure || timing,
        "--mapping-failure requires the separate --timing correctness run"
    );
    for n in 0..2 {
        cycles.push(run(&instance, &assets, n, timing).await?);
    }
    let portable = Renderer::new(&instance, None, &Mesh::default(), Profile::Portable).await?;
    ensure!(
        portable.device.limits().max_texture_dimension_2d == 2048,
        "Portable diagnostic cap changed"
    );
    let frame = sky(43200., true, 0.4)?;
    let p = packet(&frame, camera(), SourceExtent::new(64, 32)?)?;
    let error = portable
        .prepare_atmosphere(&assets.sky, &p)
        .await
        .err()
        .ok_or_else(|| anyhow::anyhow!("Portable2048 atmosphere unexpectedly admitted"))?;
    drop(portable);
    // Deliberate loss is terminal on each fresh device. No later draw or cost
    // measurement is performed on a destroyed renderer.
    let failures = if mapping_failure {
        json!({"callback":timing_failure::callback_error(&instance).await?,
        "source_pending":source_destroy_failure(&instance,&assets).await?})
    } else {
        json!({"requested":false})
    };
    println!(
        "{}",
        json!({"profile":"BaseLightingAtmosphereNoPost","cycles":cycles,"portable2048_rejected":error.to_string(),"timing_requested":timing,"mapping_failure_requested":mapping_failure,"mapping_failures":failures,"gpu_timing_qualified":false,
        "performance_qualified":false,"full_scene_qualified":false,"star_precision_qualified":false,
        "gates":["star/sphere interpolation needs separate analysis","no glazing hardware fog readback","no native view/lifecycle/performance acceptance"]})
    );
    Ok(())
}
