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

fn batch(r: &crate::Renderer, pixels: &[u8]) -> (Duration, Vec<u8>) {
    let errors = r.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let started = Instant::now();
    let mut images = Vec::new();
    for _ in 0..12 {
        for format in [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ] {
            images.push(prepare_image(r, pixels, 63, 45, format, 4));
        }
    }
    ready(r.wait_source_preparation()).unwrap();
    let duration = started.elapsed();
    let size = images
        .iter()
        .map(|t| {
            (0..t.mip_level_count())
                .map(|level| u64::from((t.height() >> level).max(1)) * 256)
                .sum::<u64>()
        })
        .sum();
    let buffer = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    let mut offset = 0;
    for texture in &images {
        for level in 0..texture.mip_level_count() {
            let width = (texture.width() >> level).max(1);
            let height = (texture.height() >> level).max(1);
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset,
                        bytes_per_row: Some(256),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            offset += u64::from(height) * 256;
        }
    }
    let submission = r.queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    r.device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    assert!(ready(errors.pop()).is_none());
    let data = buffer.slice(..).get_mapped_range().unwrap().to_vec();
    buffer.unmap();
    assert_eq!(&data[0..252], &pixels[0..252]);
    assert!(data[45 * 256..46 * 256].iter().any(|v| *v != 0));
    (duration, data)
}

#[test]
#[ignore = "requires a Windows DX12 GPU and FXC"]
fn dx12_material_mips_match_every_level() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::DX12;
    descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(descriptor);
    let mut r = ready(crate::Renderer::new(
        &instance,
        None,
        &sop_world::Mesh::default(),
        crate::Profile::Native,
    ))
    .unwrap();
    assert_ne!(r.adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    let pixels = (0..63 * 45 * 4)
        .map(|i| (i * 37 + i / 51) as u8)
        .collect::<Vec<_>>();
    let (before, reference) = batch(&r, &pixels);
    let start = Instant::now();
    ready(r.prepare_material_mips()).unwrap();
    let compile = start.elapsed();
    let (after, candidate) = batch(&r, &pixels);
    assert!(reference == candidate);
    assert_eq!(r.picture_status().shared_mip_uploads, 24);
    let programs = r.image_state.mips.take().unwrap();
    assert!(programs.for_format(wgpu::TextureFormat::Rg8Unorm).is_none());
    let (again, check) = batch(&r, &pixels);
    assert!(reference == check);
    eprintln!(
        "DX12 24 NPOT mip chains, {} bytes identical, private {before:?}, shared {compile:?} + {after:?}, private repeat {again:?}",
        reference.len()
    );
}
