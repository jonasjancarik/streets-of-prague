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

#[cfg(not(target_arch="wasm32"))]
#[test]
fn native_shader_optimization_preserves_all_validation() {
    use wgpu::InstanceFlags as F;
    let release=crate::native_device_flags(false);
    assert!(release.contains(F::VALIDATION | F::VALIDATION_INDIRECT_CALL));
    assert_eq!(release ^ crate::native_device_flags(true),F::DEBUG);
    assert_eq!(release | F::DEBUG,F::debugging());
}

pub fn dx12() -> crate::Renderer {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    #[cfg(not(target_arch="wasm32"))]
    if let Ok(mode)=std::env::var("SOP_TEST_DX12_SHADERS") {
        assert!(matches!(mode.as_str(),"debug"|"optimized"));
        descriptor.flags=crate::native_device_flags(mode=="debug");
        eprintln!("DX12 FXC {mode} {:?}",descriptor.flags);
    }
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
