use anyhow::{Result, ensure};
use dlss_wgpu::neural_rendering as nr;
use std::{fs::File, io::BufReader, path::Path};
use wgpu::*;
mod live;
#[path = "../../../../crates/sop-render/src/nr_share.rs"]
#[allow(dead_code, reason = "only the game exports the Win32 handle")]
mod nr_share;
mod timing;
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args_os().collect();
    if a.get(1).is_some_and(|s| s == "--live") {
        return live::run(&a);
    }
    ensure!(
        a.len() == 4,
        "expected driver path, input PNG and output PNG"
    );
    let mut reader = png::Decoder::new(BufReader::new(File::open(&a[2])?)).read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels)?;
    let (w, h) = (info.width, info.height);
    ensure!(
        info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight,
        "RGBA8 required"
    );
    let mut desc = InstanceDescriptor::new_without_display_handle();
    desc.backends = Backends::VULKAN;
    let instance = Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: PowerPreference::HighPerformance,
        ..Default::default()
    }))?;
    eprintln!(
        "{} {:?} {w}x{h}",
        adapter.get_info().name,
        adapter.get_info().backend
    );
    let data = std::env::current_dir()?.join(Path::new(&a[3]).parent().unwrap());
    let (device, queue) = unsafe { nr::probe_device(&adapter, Path::new(&a[1]), &data, w, h)? };
    let size = Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let fp: Vec<u8> = pixels
        .iter()
        .flat_map(|&x| half::f16::from_f32(x as f32 / 255.).to_le_bytes())
        .collect();
    let views = textures(&device, &queue, w, h, &fp);
    unsafe {
        nr::evaluate(&adapter, &device, &queue, &views, w, h)?;
    }
    let stride = (w * 8).next_multiple_of(256);
    let buf = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(stride) * u64::from(h),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        views[3].texture().as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buf,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    device.poll(PollType::wait_indefinitely())?;
    let mut out: Vec<u8> = buf
        .slice(..)
        .get_mapped_range()?
        .chunks_exact(stride as usize)
        .flat_map(|row| {
            row[..(8 * w) as usize]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| (half::f16::from_le_bytes([p[0], p[1]]).to_f32() * 255.).round() as u8)
        })
        .collect();
    unsafe {
        nr::close()?;
    }
    for p in out.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
    let mae = out
        .as_chunks::<4>()
        .0
        .iter()
        .zip(pixels.as_chunks::<4>().0.iter())
        .map(|(x, y)| (0..3).map(|k| u64::from(x[k].abs_diff(y[k]))).sum::<u64>())
        .sum::<u64>() as f64
        / (3. * w as f64 * h as f64);
    eprintln!("RGB MAE {mae:.3}/255");
    let diff = out.iter().zip(&pixels).filter(|(x, y)| x != y).count();
    eprintln!("changed bytes {diff}");
    ensure!(
        mae > 0. && out.as_chunks::<4>().0.iter().any(|p| p[..3] != out[..3]),
        "empty or unchanged output"
    );
    let mut png = png::Encoder::new(File::create(&a[3])?, w, h);
    png.set_color(png::ColorType::Rgba);
    png.write_header()?.write_image_data(&out)?;
    Ok(())
}

fn textures(device: &Device, queue: &Queue, w: u32, h: u32, fp: &[u8]) -> Vec<TextureView> {
    let size = Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let formats = [
        TextureFormat::Rgba16Float,
        TextureFormat::R32Float,
        TextureFormat::Rg16Float,
        TextureFormat::Rgba16Float,
    ];
    let mut views = Vec::new();
    for (i, format) in formats.into_iter().enumerate() {
        let tex = device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: if i == 0 {
                TextureUsages::STORAGE_BINDING
                    | TextureUsages::COPY_DST
                    | TextureUsages::TEXTURE_BINDING
            } else if i == 3 {
                TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST
            } else {
                TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST
            },
            view_formats: &[],
        });
        // Initialize explicitly so wgpu cannot clear an external write on first readback.
        if i == 3 {
            queue.write_texture(
                tex.as_image_copy(),
                fp,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 8),
                    rows_per_image: None,
                },
                size,
            );
        }
        if i < 3 {
            let flat;
            let bytes = if i == 0 {
                fp
            } else {
                flat = if i == 1 {
                    0.5f32.to_le_bytes().repeat((w * h) as usize)
                } else {
                    vec![0; (w * h * 4) as usize]
                };
                &flat
            };
            queue.write_texture(
                tex.as_image_copy(),
                bytes,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * if i == 0 { 8 } else { 4 }),
                    rows_per_image: None,
                },
                size,
            );
        }
        views.push(tex.create_view(&Default::default()));
    }
    views
}
