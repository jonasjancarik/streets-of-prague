use std::time::{Duration, Instant};

pub fn ready<F: std::future::Future>(f: F) -> F::Output {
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

pub fn dx12() -> crate::Renderer {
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
    r
}

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_post_variants_keep_their_sample_counts_and_owners() {
    let r = dx12();
    for samples in [1, 4] {
        let start = Instant::now();
        for ambient in [false, true] {
            let post = ready(r.prepare_source_post(samples, ambient)).unwrap();
            assert_eq!(post.sample_count(), samples);
            assert_eq!(post.ambient_ready(), ambient);
            post.check(&r.lighting_owner).unwrap();
        }
        eprintln!(
            "DX12 post preparation for {samples} samples, normal and ambient {:?}",
            start.elapsed()
        );
    }
}
