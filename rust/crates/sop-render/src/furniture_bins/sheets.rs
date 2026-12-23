//! The furniture's sheets of print, scans and relief, as assets/street-props/compress.py
//! packs them. A card that reads blocks takes them as they are, in a quarter of the memory;
//! others and the web get the pictures themselves, the large ones at half their size.
use super::*;
use wgpu::TextureFormat::*;

#[cfg(not(target_arch = "wasm32"))]
const BLOCKS: &[u8] = include_bytes!("../../../../assets/furniture-sheets.bc");
struct Sheet {
    side: u32,
    /// Whole squares below each other.
    squares: u32,
    /// Stored upside down, as the older furniture reads its finishes.
    flip: bool,
    plain: wgpu::TextureFormat,
    blocks: wgpu::TextureFormat,
    picture: &'static [u8],
}
const fn sheet(side: u32, flip: bool, plain: wgpu::TextureFormat, blocks: wgpu::TextureFormat, picture: &'static [u8]) -> Sheet {
    Sheet { side, squares: 1, flip, plain, blocks, picture }
}
/// In the order of the file. The first four are the street props', the rest the older furniture's.
const SHEETS: [Sheet; 7] = [
    sheet(2048, false, Rgba8UnormSrgb, Bc7RgbaUnormSrgb, include_bytes!("../../../../assets/street-ads-a.webp")),
    // The lower squares hold the cells of assets/street-ads/details.py, plants.py and graves.py.
    Sheet { squares: 4, ..sheet(2048, false, Rgba8UnormSrgb, Bc7RgbaUnormSrgb, include_bytes!("../../../../assets/street-ads-b.webp")) },
    sheet(2048, false, Rgba8Unorm, Bc7RgbaUnorm, include_bytes!("../../../../assets/street-materials-a.webp")),
    sheet(2048, false, Rgba8Unorm, Bc5RgUnorm, include_bytes!("../../../../assets/street-materials-b.webp")),
    sheet(1024, true, Rgba8Unorm, Bc7RgbaUnorm, include_bytes!("../../../../../public/furniture-normal.webp")),
    sheet(512, true, Rgba8Unorm, Bc7RgbaUnorm, include_bytes!("../../../../../public/painted-steel.webp")),
    sheet(512, true, Rgba8Unorm, Bc7RgbaUnorm, include_bytes!("../../../../../public/plastic-scuffs.webp")),
];
/// Every level of a sheet in 16-byte blocks of four by four, down to one texel across.
const fn chain(mut side: u32, squares: u32) -> u64 {
    let mut n = 0;
    loop {
        n += side.div_ceil(4) as u64 * (side * squares).div_ceil(4) as u64 * 16;
        if side == 1 {
            break n;
        }
        side /= 2;
    }
}
const fn chains(from: usize, to: usize) -> u64 {
    let (mut n, mut i) = (0, from);
    while i < to {
        n += chain(SHEETS[i].side, SHEETS[i].squares);
        i += 1;
    }
    n
}
/// The most that the props' four and the older three take: as blocks, four large sheets are
/// a little over their halved pictures; the three small ones are less than theirs.
pub(super) const PROPS: u64 = chains(0, 4);
pub(super) const FINISHES: u64 = 5_592_404 + 2 * 1_398_100;
#[cfg(not(target_arch = "wasm32"))]
const _: () = assert!(BLOCKS.len() as u64 == chains(0, 7));

pub(super) fn upload(renderer: &Renderer, i: usize) -> Result<wgpu::Texture> {
    let sheet = &SHEETS[i];
    #[cfg(not(target_arch = "wasm32"))]
    if renderer.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) && std::env::var_os("SOP_PLAIN_TEXTURES").is_none() {
        let from = chains(0, i) as usize;
        return Ok(blocks(renderer, sheet, &BLOCKS[from..from + chain(sheet.side, sheet.squares) as usize]));
    }
    let mut pixels = image::load_from_memory_with_format(sheet.picture, image::ImageFormat::WebP)?.into_rgba8();
    ensure!(pixels.dimensions() == (sheet.side, sheet.side * sheet.squares), "furniture sheet dimensions");
    if sheet.flip {
        image::imageops::flip_vertical_in_place(&mut pixels);
    }
    let mut side = sheet.side;
    if side == 2048 {
        side /= 2;
        pixels = image::imageops::resize(&pixels, side, side * sheet.squares, image::imageops::FilterType::Triangle);
    }
    Ok(renderer.picture(pixels.as_raw(), [side, side * sheet.squares], true)?.prepare_mips(sheet.plain))
}
#[cfg(not(target_arch = "wasm32"))]
fn blocks(renderer: &Renderer, sheet: &Sheet, mut data: &[u8]) -> wgpu::Texture {
    let levels = sheet.side.ilog2() + 1;
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("furniture sheet, compressed"),
        size: wgpu::Extent3d { width: sheet.side, height: sheet.side * sheet.squares, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: sheet.blocks,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for level in 0..levels {
        // Levels under four texels still fill a whole block.
        let side = (sheet.side >> level).next_multiple_of(4);
        let high = (sheet.side * sheet.squares >> level).next_multiple_of(4);
        let row = side / 4 * 16;
        let (now, rest) = data.split_at((row * (high / 4)) as usize);
        renderer.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            now,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            wgpu::Extent3d { width: side, height: high, depth_or_array_layers: 1 },
        );
        data = rest;
    }
    texture
}
/// What a sheet really takes, in whichever form it was uploaded.
pub(super) fn bytes(texture: &wgpu::Texture) -> u64 {
    if texture.format().is_compressed() { chain(texture.width(), texture.height() / texture.width()) } else { crate::texture_resolution::rgba_texture_bytes(texture) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sheet_has_its_blocks_and_a_picture_of_the_same_size() {
        assert_eq!(chain(8, 1), 4 * 16 + 16 + 16 + 16);
        assert_eq!(chain(8, 2), 8 * 16 + 2 * 16 + 16 + 16);
        assert_eq!(chain(8, 3), 12 * 16 + 3 * 16 + 2 * 16 + 16);
        assert_eq!(PROPS, 3 * chain(2048, 1) + chain(2048, 4));
        assert!(PROPS >= 4 * 5_592_404 && FINISHES >= chains(4, 7));
        for sheet in &SHEETS {
            let size = image::ImageReader::with_format(std::io::Cursor::new(sheet.picture), image::ImageFormat::WebP).into_dimensions().unwrap();
            assert_eq!(size, (sheet.side, sheet.side * sheet.squares));
            assert_eq!(sheet.plain.is_srgb(), sheet.blocks.is_srgb());
        }
    }
}
