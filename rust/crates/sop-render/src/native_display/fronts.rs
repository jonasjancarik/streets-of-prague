//! The shop art sheet (assets/facades/shop-art.mjs): fascias, posters and notices for
//! native_shop_signs.wgsl. Alpha holds the cut-out below one half and the glow above it.
use std::io::Cursor;

const SIDE: u32 = 2048;
const LEVELS: u32 = 7;
/// Seven levels of RGBA8, the same as the shop prints this sheet replaced.
pub const GPU_BYTES: u64 = {
    let (mut bytes, mut i) = (0, 0);
    while i < LEVELS {
        bytes += (SIDE as u64 >> i) * (SIDE as u64 >> i) * 4;
        i += 1;
    }
    bytes
};
static SHEET: &[u8] = include_bytes!("../../../../assets/shop-art-v1.png");

fn halve(source: &[u8], side: usize, light: &[f32; 256]) -> Vec<u8> {
    let half = side / 2;
    let mut out = vec![0; half * half * 4];
    for (i, texel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % half * 2, i / half * 2);
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| ((y + b) * side + x + a) * 4);
        for k in 0..3 {
            let mean = four.iter().map(|&p| light[source[p + k] as usize]).sum::<f32>() * 0.25;
            let value = if mean <= 0.003_130_8 { mean * 12.92 } else { 1.055 * mean.powf(1. / 2.4) - 0.055 };
            texel[k] = (value * 255. + 0.5) as u8;
        }
        texel[3] = (four.iter().map(|&p| u32::from(source[p + 3])).sum::<u32>() / 4) as u8;
    }
    out
}
pub(super) fn create(d: &wgpu::Device, q: &wgpu::Queue) -> wgpu::Texture {
    let t = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("shop art sheet"),
        size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let light = std::array::from_fn(|i| {
        let v = i as f32 / 255.;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let mut pixels = image::ImageReader::with_format(Cursor::new(SHEET), image::ImageFormat::Png)
        .decode()
        .expect("embedded shop art sheet")
        .into_rgba8()
        .into_raw();
    for mip_level in 0..LEVELS {
        let side = SIDE >> mip_level;
        if mip_level > 0 {
            pixels = halve(&pixels, side as usize * 2, &light);
        }
        q.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &t, mip_level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: None },
            wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        );
    }
    t
}
#[test]
fn sheet_decodes_and_keeps_its_budget() {
    let sheet = image::load_from_memory(SHEET).unwrap();
    assert_eq!((sheet.width(), sheet.height()), (SIDE, SIDE));
    assert_eq!(GPU_BYTES, 64 * 349_504);
}
