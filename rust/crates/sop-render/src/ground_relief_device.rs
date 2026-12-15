//! Execute the exact ground lookup against an atlas with a wrapped cluster.
use super::*;

use std::time::{Duration, Instant};

fn ready<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Waker};
    let mut f = std::pin::pin!(f);
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Poll::Ready(value) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return value;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_remote_lookup_and_retirement() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12;
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(descriptor);
    let r = ready(crate::Renderer::new(
        &instance,
        None,
        &sop_world::Mesh::default(),
        crate::Profile::Native,
    ))
    .unwrap();
    assert_ne!(r.adapter.get_info().device_type, wgpu::DeviceType::Cpu);

    let mut atlas = Atlas::new(&r.device, &r.queue, MAX_TILES, Some([0., 0., 2.])).unwrap();
    let common = WGSL
        .split_once("// A DataTexture")
        .unwrap()
        .0
        .replace("@group(2)", "@group(0)");
    let body = r#"
@group(0) @binding(0) var<storage,read_write> out_rows:array<i32>;
@compute @workgroup_size(1)
fn check(@builtin(global_invocation_id) id:vec3<u32>){
    let x = f32((i32(id.x) - 24) * 32 - 1);
    out_rows[id.x] = source_relief_tile(vec2(2. * x + 1., -1.));
}
"#;
    let module = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Remote ground directory lookup"),
        source: wgpu::ShaderSource::Wgsl(format!("{common}{body}").into()),
    });
    let pipeline = r
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("check"),
            compilation_options: Default::default(),
            cache: None,
        });
    use wgpu::BufferUsages as U;
    let buffer = |usage| {
        r.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 65 * 4,
            usage,
            mapped_at_creation: false,
        })
    };
    let results = buffer(U::STORAGE | U::COPY_SRC);
    let read = buffer(U::MAP_READ | U::COPY_DST);
    let group = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: BINDING_UNIFORM,
                resource: atlas.uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 0,
                resource: results.as_entire_binding(),
            },
        ],
    });

    let sample = |removed: Option<u32>| {
        let mut encoder = r.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(65, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&results, 0, &read, 0, 65 * 4);
        let submission = r.queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |v| v.unwrap());
        r.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })
            .unwrap();
        {
            let bytes = read.slice(..).get_mapped_range().unwrap();
            for (i, &got) in bytemuck::cast_slice::<u8, i32>(&bytes).iter().enumerate() {
                let miss = i == 64 || Some(i as u32) == removed;
                assert_eq!(got, if miss { -1 } else { i as i32 });
            }
        }
        read.unmap();
    };
    for slot in 0..MAX_TILES {
        let tile = TileId((slot as i32 - 24) * 32 - 1, -1);
        let at = bucket(&atlas.published, tile);
        atlas.published.insert(at, (tile, slot));
        Atlas::write_entry(
            &atlas.uniform,
            &mut atlas.counters,
            &r.queue,
            at,
            entry(tile, slot),
        );
    }
    sample(None);
    remove_bucket(&mut atlas.published, 255, |k, v| {
        Atlas::write_entry(&atlas.uniform, &mut atlas.counters, &r.queue, k, v);
    });
    sample(Some(0));
}
