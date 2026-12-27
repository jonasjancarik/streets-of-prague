//! What a station is made of: stone, concrete, plaster, paint and metal as one texture array.
//! Made by assets/metro-materials/pack.py; station.wgsl knows the order and the sizes.
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::*;

/// Two layers for each of eleven materials, then two of dirt.
pub const LAYERS: u32 = 24;
const SIDE: u32 = 1024;
const BLOCKS: &[u8] = include_bytes!("../../../assets/metro-materials.bc7");
/// The same at half the size, one under another, for cards without block compression.
const PLAIN: &[u8] = include_bytes!("../../../assets/metro-materials.webp");

/// The mean of every four texels of a square picture.
fn smaller(p: &[u8], side: usize) -> Vec<u8> {
    let half = side / 2;
    (0..half * half * 4).map(|i| {
        let (x, y, c) = (i / 4 % half * 2, i / 4 / half * 2, i % 4);
        let at = |x: usize, y: usize| p[(y * side + x) * 4 + c] as u32;
        ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1) + 2) / 4) as u8
    }).collect()
}
fn plain() -> (u32, Vec<u8>) {
    let all = image::load_from_memory_with_format(PLAIN, image::ImageFormat::WebP).expect("metro materials").into_rgba8();
    let side = all.width();
    let mut out = Vec::new();
    for layer in all.as_raw().chunks_exact((side * side * 4) as usize) {
        let (mut p, mut n) = (layer.to_vec(), side as usize);
        while n > 1 {
            let next = smaller(&p, n);
            out.extend(p);
            p = next;
            n /= 2;
        }
        out.extend(p);
    }
    (side, out)
}
pub fn texture(device: &Device, queue: &Queue) -> TextureView {
    let blocks = device.features().contains(Features::TEXTURE_COMPRESSION_BC) && std::env::var_os("SOP_PLAIN_TEXTURES").is_none();
    let small;
    let (side, format, data) = if blocks { (SIDE, TextureFormat::Bc7RgbaUnorm, BLOCKS) } else { small = plain(); (small.0, TextureFormat::Rgba8Unorm, &small.1[..]) };
    device.create_texture_with_data(queue, &TextureDescriptor {
        label: Some("metro materials"),
        size: Extent3d { width: side, height: side, depth_or_array_layers: LAYERS },
        mip_level_count: side.ilog2() + 1, sample_count: 1, dimension: TextureDimension::D2, format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[],
    }, TextureDataOrder::LayerMajor, data).create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() })
}
pub fn sampler(device: &Device) -> Sampler {
    let l = FilterMode::Linear;
    device.create_sampler(&SamplerDescriptor { label: Some("metro materials"), address_mode_u: AddressMode::Repeat, address_mode_v: AddressMode::Repeat, mag_filter: l, min_filter: l, mipmap_filter: MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default() })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_forms_fill_their_levels() {
        let blocks: u32 = (0..=SIDE.ilog2()).map(|l| (SIDE >> l).div_ceil(4).pow(2) * 16).sum();
        assert_eq!(BLOCKS.len(), (blocks * LAYERS) as usize);
        let (side, all) = plain();
        let texels: u32 = (0..=side.ilog2()).map(|l| (side >> l).pow(2) * 4).sum();
        assert_eq!((side, all.len()), (SIDE / 2, (texels * LAYERS) as usize));
    }
}
