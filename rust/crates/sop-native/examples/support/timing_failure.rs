//! Actual fresh-device failure probe. Never run by CPU checks or a cost benchmark.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use sop_render::{
    Renderer, capabilities::Profile, diagnostics::GpuTimer, source_scene::SourceProfile,
};

pub async fn callback_error(instance: &wgpu::Instance) -> Result<Value> {
    let r = Renderer::new(
        instance,
        None,
        &sop_world::Mesh::default(),
        Profile::NativeTimed,
    )
    .await?;
    let Some(mut timer) = GpuTimer::new(&r.device, &r.queue) else {
        r.device.destroy();
        return Ok(json!({"available":false,"mapping_failure_qualified":false}));
    };
    let (send, recv) = std::sync::mpsc::channel();
    r.device.set_device_lost_callback(move |reason, message| {
        let _ = send.send((format!("{reason:?}"), message));
    });
    let slot = timer.acquire_source().expect("fresh ring");
    let texture = r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("terminal map failure clear target"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = r.device.create_command_encoder(&Default::default());
    for second in [false, true] {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("real query boundary before deliberate device destruction"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: Some(timer.writes(slot, second)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    timer.resolve(slot, &mut encoder, true);
    r.queue.submit([encoder.finish()]);
    // Unlike a pending map at destruction, this enters actual native map_async
    // validation on an invalid device. wgpu invokes the real callback with Err
    // and routes DeviceLost via its dedicated callback, not validation panic.
    r.device.destroy();
    timer.map_source(slot, 9001, SourceProfile::BaseLightingAtmosphereNoPost);
    let pending = timer.source_status();
    ensure!(
        pending.pending == 1 && pending.errors == 0,
        "failed callback was not left for the real collector"
    );
    let poll = r.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(20)),
    });
    let samples = timer.collect_source();
    let failed = timer.source_status();
    ensure!(
        samples.is_empty()
            && failed.pending == 0
            && failed.sampled == 0
            && failed.errors == 1
            && failed.mapping_errors == 1
            && failed.unreadable_errors == 0
            && failed.retired_slots == 1,
        "actual map callback error was not retired/counted without a sample"
    );
    ensure!(
        timer.acquire_source().is_some_and(|next| next != slot),
        "failed query slot was reused"
    );
    ensure!(
        timer.collect_source().is_empty() && timer.source_status() == failed,
        "failed callback collected twice"
    );
    let loss = recv.recv_timeout(std::time::Duration::from_secs(1))?;
    ensure!(loss.0 == "Destroyed", "unexpected device loss reason");
    Ok(
        json!({"available":true,"adapter":format!("{:?}",r.adapter.get_info()),"frame":9001,
        "sequence":"submit -> device.destroy -> real map_source -> poll -> collect",
        "device_loss":loss,"poll":format!("{poll:?}"),"before_collect":pending,"after_collect":failed,
        "actual_callback_error_observed":true,"mapping_failure_qualified":false,"performance_qualified":false}),
    )
}
