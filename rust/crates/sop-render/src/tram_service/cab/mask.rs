//! One-channel plate artwork and LCD lettering, cold upload only.
use anyhow::{Context, Result, ensure};
use image::ImageDecoder;
use std::io::Cursor;
// Keep paint coordinates in 1536 × 640 design units. The small labels
// get 7:4 coverage without raising the minimum adapter requirement.
pub const WIDTH: u32 = 1536 * 7 / 4;
const HEIGHT: u32 = 640 * 7 / 4;
const _: () = assert!(WIDTH <= crate::sky_textures::BANK_WIDTH);
const LEVELS: u32 = 6;
pub const BYTES: usize = {
    let mut total = 0;
    let mut level = 0;
    while level < LEVELS {
        total += ((WIDTH >> level) * (HEIGHT >> level)) as usize;
        level += 1;
    }
    total
};
pub const ENTRY: wgpu::BindGroupLayoutEntry = wgpu::BindGroupLayoutEntry {
    binding: 3,
    visibility: wgpu::ShaderStages::FRAGMENT,
    ty: wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    },
    count: None,
};

fn pixels() -> Result<Vec<u8>> {
    let bytes = include_bytes!("../../../../../assets/tram-15t-mask.png");
    let decoder = image::codecs::png::PngDecoder::new(Cursor::new(bytes.as_slice()))?;
    ensure!(
        decoder.dimensions() == (WIDTH, HEIGHT) && decoder.color_type() == image::ColorType::L8,
        "15T legend mask dimensions or format"
    );
    let mut buffer = vec![0; (WIDTH * HEIGHT) as usize];
    decoder.read_image(&mut buffer).context("15T legend mask")?;
    Ok(buffer)
}

fn reduce(p: &mut [u8], w: usize, h: usize) {
    // Work in linear coverage. Every output lies behind the read cursor.
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            let at = 2 * (y * w + x);
            let sum = [at, at + 1, at + w, at + w + 1]
                .into_iter()
                .map(|i| u16::from(p[i]))
                .sum::<u16>();
            p[y * w / 2 + x] = ((sum + 2) / 4) as u8;
        }
    }
}

pub fn prepare(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<wgpu::TextureView> {
    let mut p = pixels()?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("15T etched legends and LCD ink"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for mip_level in 0..LEVELS {
        let (w, h) = (WIDTH >> mip_level, HEIGHT >> mip_level);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &p[..(w * h) as usize],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        if mip_level + 1 < LEVELS {
            reduce(&mut p, w as usize, h as usize);
        }
    }
    Ok(texture.create_view(&Default::default()))
}
#[test]
fn art_fits_mip_invoice_and_preserves_coverage() {
    let mut p = pixels().unwrap();
    let mut total = 0;
    for mip in 0..LEVELS {
        let (w, h) = ((WIDTH >> mip) as usize, (HEIGHT >> mip) as usize);
        total += w * h;
        let mean = p[..w * h].iter().map(|&v| u32::from(v)).sum::<u32>() as usize / (w * h);
        assert!((25..100).contains(&mean));
        if mip + 1 < LEVELS {
            assert_eq!((w % 2, h % 2), (0, 0));
            reduce(&mut p, w, h);
        }
    }
    assert_eq!(total, BYTES);
}
