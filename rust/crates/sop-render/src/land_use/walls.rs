//! The Source wallTextures.ts canvas is also sampled by Charles Bridge.
use anyhow::{Result, ensure};
const STONE: &[u8] = include_bytes!("../../../../assets/quay-sandstone-v1.bin.gz");
const CONCRETE: &[u8] = include_bytes!("../../../../../public/retaining-concrete.webp");
pub(super) const MIPS: usize = 9786704;
pub(crate) fn sandstone() -> Result<Vec<u8>> {
    let stone = sop_world::countryside::archive::gunzip_limited(STONE, 5 * 1024 * 1024)?;
    ensure!(
        stone.len() == 1024 * 1024 * 4
            && sop_world::asset_hash::sha256(&stone)
                == [
                    0xac, 0x49, 0x23, 0x59, 0x8b, 0x20, 0x9b, 0x0a, 0xcb, 0xa3, 0xce, 0x58, 0xbd,
                    0x73, 0xd6, 0x32, 0x6a, 0x36, 0xae, 0x35, 0x84, 0xb5, 0xd1, 0x0f, 0x45, 0xbe,
                    0xac, 0x5a, 0xde, 0xb6, 0xbc, 0xc8
                ],
        "quay sandstone canvas"
    );
    Ok(stone)
}
pub(super) fn pixels() -> Result<[Vec<u8>; 2]> {
    let stone = sandstone()?;
    ensure!(
        sop_world::asset_hash::sha256(CONCRETE)
            == [
                0x4b, 0x5d, 0x54, 0x60, 0x5c, 0x4b, 0xd1, 0x2f, 0x90, 0x2c, 0xe6, 0x56, 0x65, 0xb4,
                0x35, 0x32, 0x02, 0x34, 0xee, 0x3d, 0x25, 0x92, 0xee, 0xde, 0xcd, 0x05, 0xfe, 0x24,
                0x5f, 0x65, 0x24, 0x1f
            ],
        "retaining concrete source"
    );
    let concrete =
        image::load_from_memory_with_format(CONCRETE, image::ImageFormat::WebP)?.into_rgba8();
    ensure!(
        concrete.dimensions() == (1024, 768),
        "retaining concrete dimensions"
    );
    Ok([stone, concrete.into_raw()])
}
pub(super) fn upload(
    renderer: &crate::Renderer,
    encoder: &mut wgpu::CommandEncoder,
    images: [Vec<u8>; 2],
) -> [wgpu::TextureView; 2] {
    images.map(|image| {
        let height = (image.len() / 4096) as u32;
        crate::formed_sedan::upload_mips_levels(
            renderer,
            encoder,
            &image,
            1024,
            height,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            11,
        )
        .create_view(&Default::default())
    })
}
#[test]
fn wall_mips_match_source_maps() -> Result<()> {
    let images = pixels()?;
    let mut total = 0;
    for pixels in &images {
        let h = pixels.len() / 4096;
        for i in 0..11 {
            total += (1024 >> i) * (h >> i).max(1) * 4;
        }
    }
    assert_eq!(total, MIPS);
    Ok(())
}

pub(super) fn sampler(d: &wgpu::Device, q: crate::texture_filtering::Filtering) -> wgpu::Sampler {
    d.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: q.authored(4),
        ..Default::default()
    })
}
