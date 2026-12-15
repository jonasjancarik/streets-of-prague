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
fn pitched_roofs_and_landmarks_use_the_same_source_sun() {
    let ordinary = super::roof_shader().unwrap();
    let landmark = crate::native_landmarks::shader::shader().unwrap();
    for family in [&ordinary, &landmark] {
        assert!(family.contains(super::ROOF_TILES));
        assert_eq!(family.matches("fn lm_relief(").count(), 1);
    }
    assert!(ordinary.contains("lm_seam(seam,rib)"));
    assert!(ordinary.contains("lm_beaver(c,wp,n,w)"));
    assert!(landmark.contains("lm_tiles(c,vec2(world.x,-world.z),n,w,slate)"));
}

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_roof_edges_match_source_near_and_averaged_light() {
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
    let common = super::ROOF_TILES
        .split_once("fn lm_down(")
        .unwrap()
        .1
        .split_once("fn lm_tiles(")
        .unwrap()
        .0;
    let body = r#"
@group(0) @binding(0) var<storage,read_write> out_rows:array<vec4<f32>>;
@compute @workgroup_size(1)
fn check(){
    let n=vec3(0.6,0.8,0.);
    let d=vec2(1.,0.);
    let sun=vec3(0.,1.,0.);
    let side=vec3(1.,0.,0.);
    out_rows[0]=vec4(lm_relief(n,d,0.,0.16,sun),lm_relief(n,d,1.,0.16,side));
    out_rows[1]=vec4(lm_relief(n,d,1.,0.14,sun),lm_relief(n,d,0.,0.14,side));
    out_rows[2]=vec4(lm_seam(0.,1.),lm_seam(1.,1.),lm_seam(0.,-1.),lm_seam(1.,-1.));
    out_rows[3]=vec4(lm_down(vec3(0.,1.,0.)),lm_down(vec3(0.,1.,0.0001)));
}
"#;
    let module = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Source roof slope check"),
        source: wgpu::ShaderSource::Wgsl(format!("fn lm_down({common}{body}").into()),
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
            size: 64,
            usage,
            mapped_at_creation: false,
        })
    };
    let results = buffer(U::STORAGE | U::COPY_SRC);
    let read = buffer(U::MAP_READ | U::COPY_DST);
    let group = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: results.as_entire_binding(),
        }],
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&results, 0, &read, 0, 64);
    let submission = r.queue.submit([encoder.finish()]);
    read.map_async(wgpu::MapMode::Read, .., |v| v.unwrap());
    r.device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    // Source rowRelief/Mean for facing=-0.6, onto=0.8 and facing=0.8, onto=0.6.
    let expected = [
        0.38, 0.94348, 1.24, 1.0132, 1., 0.94852, 0.8, 1.0132, 1.3, 0.72, 0.72, 1.3, 0., 1., 0., 1.,
    ];
    let bytes = read.slice(..).get_mapped_range().unwrap();
    for (got, want) in bytemuck::cast_slice::<u8, f32>(&bytes).iter().zip(expected) {
        assert!((got - want).abs() < 2e-5, "{got} != {want}");
    }
}
