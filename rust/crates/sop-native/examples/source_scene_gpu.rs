//! Real device contracts and encoded background output; not performance parity.
#[allow(dead_code)]
#[path = "../src/assets.rs"]
mod assets;
#[allow(dead_code)]
#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_player_vehicle.rs"]
mod native_player_vehicle;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code, unused_imports)]
#[path = "../src/presentation.rs"]
mod presentation;
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, play::Game};
use sop_render::{
    Renderer,
    capabilities::Profile,
    lighting::{
        GradeTune, LightTune, LightingWeather, SourceLightingInput, SourceLightingSnapshot,
        source_lighting,
    },
    shared_lighting::LightingUniform,
    source_scene::{
        OutputAttachment, OutputFormat, SourceExtent, SourceFramePacket, SourceProfile,
    },
};
fn snapshot(sec: f64) -> Result<SourceLightingSnapshot> {
    source_lighting(
        SourceLightingInput {
            sec_of_day: sec,
            day_of_year: 172.,
            weather: LightingWeather {
                cloud: 0.,
                mist: 0.,
                cover: 0.,
                flash: 0.,
            },
            street: true,
            real_seconds: 1234.,
            curve: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
}
fn packet(s: &SourceLightingSnapshot) -> Result<SourceFramePacket> {
    SourceFramePacket::from_snapshot(s, true, [0.38, 0.55, 0.72])
}
fn camera() -> Camera {
    Camera {
        eye: [0., 10000., 0.],
        target: [0., 10001., 0.],
        up: [0., 0., 1.],
        fov: 60.,
        near: 0.2,
    }
}
async fn prepare(
    instance: &wgpu::Instance,
    mvp: &sop_app::mvp::Mvp,
    profile: Profile,
    s: &SourceLightingSnapshot,
) -> Result<Renderer> {
    let mut r = Renderer::new(instance, None, &sop_world::Mesh::default(), profile).await?;
    r.prepare_streaming().await?;
    let game = Game::default();
    let poses =
        presentation::ForegroundPoses::new(mvp, presentation::HatchInput::from_game(&game, false))?;
    let ready = r
        .prepare_lighting(&LightingUniform::from_snapshot(s)?)
        .await?;
    r.install_lighting(ready)?;
    r.prepare_foreground(&mvp.avatar, &mvp.car).await?;
    r.prepare_canopy().await?;
    let [wall, soffit] = mvp
        .tunnel_finishes
        .as_ref()
        .context("actual tunnel inputs")?;
    r.prepare_tunnel_finishes(wall, soffit).await?;
    let avatar = mvp
        .detailed_avatar
        .as_ref()
        .context("actual avatar absent")?;
    let ready = r.prepare_avatar(avatar).await?;
    r.install_avatar(
        ready,
        &avatar.source,
        &poses
            .avatar_packet(mvp)?
            .context("actual avatar pose absent")?,
    )?;
    let hatch = mvp.formed_hatch.as_ref().context("actual hatch absent")?;
    let (pose, external) = presentation::initial_hatch_picture(
        mvp,
        presentation::HatchInput::from_game(&game, false),
        sop_core::presentation::extract(&game, mvp.world.as_ref()),
    )?;
    let ready = r.prepare_hatch(hatch).await?;
    r.install_hatch_unposed(ready, &hatch.model)?;
    r.hatch_pose_with_damage(
        &hatch.model,
        &pose,
        external,
        sop_render::near_city_cars::dents::Dents::from_car(&game.car),
    )?;
    Ok(r)
}
fn output(r: &Renderer, format: OutputFormat) -> wgpu::Texture {
    r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("source encoded output probe"),
        size: wgpu::Extent3d {
            width: 64,
            height: 32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: format.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
fn read(r: &Renderer, texture: &wgpu::Texture, format: OutputFormat) -> Result<[u8; 4]> {
    let buffer = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("source output readback"),
        size: 8192,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: Default::default(),
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(32),
            },
        },
        wgpu::Extent3d {
            width: 64,
            height: 32,
            depth_or_array_layers: 1,
        },
    );
    r.queue.submit([encoder.finish()]);
    let (send, recv) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |v| {
        let _ = send.send(v);
    });
    r.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(10)),
    })?;
    recv.recv()??;
    let mapped = buffer.slice(..).get_mapped_range()?;
    let mut pixel: [u8; 4] = mapped[..4].try_into().unwrap();
    ensure!(
        mapped.as_chunks::<4>().0.iter().all(|p| p == &pixel),
        "probe contains geometry/HUD or uneven output"
    );
    if format == OutputFormat::Bgra8Unorm {
        pixel.swap(0, 2);
    }
    drop(mapped);
    buffer.unmap();
    Ok(pixel)
}
#[tokio::main]
async fn main() -> Result<()> {
    let (mvp, _) = sop_app::mvp::load_streamed(
        &assets::Assets::new("public/data/ujezd_now")?,
        &assets::Assets::new("public")?,
        [3.7, -181.],
    )
    .await?;
    let instance = wgpu::Instance::default();
    let noon = snapshot(43200.)?;
    let p = packet(&noon)?;
    let extent = SourceExtent::new(64, 32)?;
    let mut a = prepare(&instance, &mvp, Profile::Native, &noon).await?;
    let mut foreign = Renderer::new(
        &instance,
        None,
        &sop_world::Mesh::default(),
        Profile::Native,
    )
    .await?;
    ensure!(
        foreign
            .prepare_source_scene(SourceProfile::BaseLightingNoPost, &p)
            .await
            .is_err(),
        "incomplete source profile admitted"
    );
    let ready = a
        .prepare_source_scene(SourceProfile::BaseLightingNoPost, &p)
        .await?;
    ensure!(
        foreign.prepare_source_target(&ready, extent).await.is_err(),
        "foreign target preparation admitted"
    );
    ensure!(
        foreign.install_source_scene(ready).is_err(),
        "foreign scene installation admitted"
    );
    let ready = a
        .prepare_source_scene(SourceProfile::BaseLightingNoPost, &p)
        .await?;
    let old = a.prepare_source_target(&ready, extent).await?;
    ensure!(
        old.texture_bytes() == 64 * 32 * 12,
        "target logical bytes changed"
    );
    a.install_source_scene(ready)?;
    let before = a.retained_buffer_bytes();
    ensure!(
        a.retained_source_scene_buffer_bytes() == 48,
        "grade accounting changed"
    );
    ensure!(
        a.prepare_foreground(&mvp.avatar, &mvp.car).await.is_err(),
        "live source family replacement admitted"
    );
    ensure!(
        a.retained_buffer_bytes() == before,
        "rejected family mutation changed residency"
    );
    let texture = output(&a, OutputFormat::Rgba8Unorm);
    let view = texture.create_view(&Default::default());
    ensure!(
        a.draw_source_frame(
            &old,
            OutputAttachment {
                view: &view,
                extent: SourceExtent::new(63, 32)?,
                format: OutputFormat::Rgba8Unorm
            },
            camera(),
            &p
        )
        .is_err(),
        "extent mismatch admitted"
    );
    ensure!(
        a.draw_source_frame(
            &old,
            OutputAttachment {
                view: &view,
                extent,
                format: OutputFormat::Bgra8Unorm
            },
            camera(),
            &p
        )
        .is_err(),
        "format mismatch admitted"
    );
    a.deactivate_source_scene();
    ensure!(
        a.draw_source_frame(
            &old,
            OutputAttachment {
                view: &view,
                extent,
                format: OutputFormat::Rgba8Unorm
            },
            camera(),
            &p
        )
        .is_err(),
        "inactive profile admitted draw"
    );
    let ready = a
        .prepare_source_scene(SourceProfile::BaseLightingNoPost, &p)
        .await?;
    let current = a.prepare_source_target(&ready, extent).await?;
    a.install_source_scene(ready)?;
    ensure!(
        a.draw_source_frame(
            &old,
            OutputAttachment {
                view: &view,
                extent,
                format: OutputFormat::Rgba8Unorm
            },
            camera(),
            &p
        )
        .is_err(),
        "stale scene target admitted"
    );
    a.begin_streaming();
    a.world_view(true, false);
    let mut observations = Vec::new();
    for time in [0., 21600., 43200., 64800., 86399.] {
        let s = snapshot(time)?;
        let p = packet(&s)?;
        for format in [OutputFormat::Rgba8Unorm, OutputFormat::Bgra8Unorm] {
            let texture = output(&a, format);
            let view = texture.create_view(&Default::default());
            a.draw_source_frame(
                &current,
                OutputAttachment {
                    view: &view,
                    extent,
                    format,
                },
                camera(),
                &p,
            )?;
            let pixel = read(&a, &texture, format)?;
            observations.push(serde_json::json!({"time":time,"format":format!("{format:?}"),"pixel":pixel,"input":{"exposure":s.exposure,"look_enabled":true,"look":{"shadow":s.look.shadow,"light":s.look.light,"sat":s.look.sat,"contrast":s.look.contrast}},"background":[0.38,0.55,0.72,1.]}));
        }
    }
    let adapter = format!("{:?}", a.adapter.get_info());
    drop(current);
    drop(old);
    drop(view);
    drop(texture);
    drop(a);
    drop(foreign);
    let mut b = prepare(&instance, &mvp, Profile::Portable, &noon).await?;
    let ready = b
        .prepare_source_scene(SourceProfile::BaseLightingNoPost, &p)
        .await?;
    let target = b.prepare_source_target(&ready, extent).await?;
    b.install_source_scene(ready)?;
    let output = output(&b, OutputFormat::Rgba8Unorm);
    let view = output.create_view(&Default::default());
    b.draw_source_frame(
        &target,
        OutputAttachment {
            view: &view,
            extent,
            format: OutputFormat::Rgba8Unorm,
        },
        camera(),
        &p,
    )?;
    let pixel = read(&b, &output, OutputFormat::Rgba8Unorm)?;
    ensure!(
        pixel
            == observations[4]["pixel"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect::<Vec<_>>()
                .as_slice(),
        "Portable output changed"
    );
    println!(
        "{}",
        serde_json::json!({"passed":true,"adapter":adapter,"profile":"BaseLightingNoPost","foreign_owner_rejected":true,"stale_target_rejected":true,"extent_format_rejected":true,"live_family_replacement_rejected":true,"native_portable_recreated":true,"target_bytes":target.texture_bytes(),"grade_bytes":b.retained_source_scene_buffer_bytes(),"observations":observations,"performance_qualified":false})
    );
    Ok(())
}
