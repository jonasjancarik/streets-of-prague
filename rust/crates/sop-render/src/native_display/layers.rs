//! The layers behind the modelled shopfronts (assets/facades/shop-layers.py): scanned oil
//! paint, brushed steel, awning cloth, coated metal, marks and dirt, the window goods, and the
//! rooms with their depth in alpha. Stored as BC3 where the card reads it, or half as large.
use std::io::Cursor;

const SIDE: u32 = 1024;
const LAYERS: u32 = 25;
/// As many as leave whole blocks.
const LEVELS: u32 = 9;
const ACROSS: usize = 4;
pub(super) static SHEET: &[u8] = include_bytes!("../../../../assets/shop-layers-v1.webp");

/// One byte a texel in blocks. Four bytes a texel at half the size come to no more.
pub const GPU_BYTES: u64 = {
    let (mut bytes, mut i) = (0, 0);
    while i < LEVELS {
        bytes += (SIDE as u64 >> i) * (SIDE as u64 >> i) * LAYERS as u64;
        i += 1;
    }
    bytes
};
pub(super) fn create(d: &wgpu::Device, q: &wgpu::Queue, packed: Option<&[u8]>) -> wgpu::Texture {
    let blocks = d.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
    let first = u32::from(!blocks);
    let t = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("shopfront layers"),
        size: wgpu::Extent3d { width: SIDE >> first, height: SIDE >> first, depth_or_array_layers: LAYERS },
        mip_level_count: LEVELS - first,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if blocks { wgpu::TextureFormat::Bc3RgbaUnormSrgb } else { wgpu::TextureFormat::Rgba8UnormSrgb },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    mips(blocks, packed, |layer, mip_level, size, bytes| {
        q.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &t,
                mip_level,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            // A row of blocks holds four lines at a byte a texel, the same as one line plain.
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size * 4), rows_per_image: None },
            wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        );
    });
    t
}

pub(super) fn mips(blocks: bool, packed: Option<&[u8]>, mut emit: impl FnMut(u32, u32, u32, &[u8])) {
    if blocks && let Some(mut bytes) = packed {
        for layer in 0..LAYERS {
            for level in 0..LEVELS {
                let size = SIDE >> level;
                emit(layer, level, size, bytes.split_off(..(size * size) as usize).expect("verified shop layers"));
            }
        }
        debug_assert!(bytes.is_empty());
        return;
    }
    let first = u32::from(!blocks);
    let sheet = image::ImageReader::with_format(Cursor::new(SHEET), image::ImageFormat::WebP)
        .decode()
        .expect("embedded shopfront layers")
        .into_rgba8();
    let light = super::fronts::light();
    let (side, line) = (SIDE as usize, sheet.width() as usize * 4);
    for layer in 0..LAYERS {
        let (column, row) = (layer as usize % ACROSS, layer as usize / ACROSS);
        let mut pixels = Vec::with_capacity(side * side * 4);
        for y in 0..side {
            let at = (row * side + y) * line + column * side * 4;
            pixels.extend_from_slice(&sheet.as_raw()[at..at + side * 4]);
        }
        // The layers with relief have half of it in green and other things beside it.
        let weight = if matches!(layer, 1 | 3 | 5 | 7 | 11 | 18 | 22) { [0.35, 1., 0.35] } else { [1.; 3] };
        for level in 0..LEVELS {
            let size = SIDE >> level;
            if level > 0 {
                pixels = super::fronts::halve(&pixels, size as usize * 2, &light);
            }
            if level < first {
                continue;
            }
            let packed = blocks.then(|| crate::block_textures::bc3(&pixels, size, size, weight));
            emit(layer, level - first, size, packed.as_deref().unwrap_or(&pixels));
        }
    }
}
pub(super) fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}
/// Makes the binding of the old stock drawings hold the layers instead.
pub(crate) fn entry(entries: &mut [wgpu::BindGroupLayoutEntry]) {
    let e = entries.iter_mut().find(|e| e.binding == 4).expect("shop stock binding");
    let wgpu::BindingType::Texture { view_dimension, .. } = &mut e.ty else { panic!("shop stock binding") };
    *view_dimension = wgpu::TextureViewDimension::D2Array;
}
/// The same shader source with the layers in that place. What still asks for the drawings
/// takes the first layer; nothing drawn by the pipelines that use this does.
pub(crate) fn arrayed(source: &str) -> String {
    let out = source
        .replace("var shops:texture_2d<f32>", "var shops:texture_2d_array<f32>")
        .replace("textureSampleLevel(shops,shop_sampler,uv,lod)", "textureSampleLevel(shops,shop_sampler,uv,0,lod)")
        .replace("+section)/vec2(2.,10.),lod)", "+section)/vec2(2.,10.),0,lod)");
    assert!(out.contains("var shops:texture_2d_array<f32>"), "shop stock binding");
    out
}
#[test]
fn layers_decode_and_keep_their_budget() {
    let sheet = image::load_from_memory(SHEET).unwrap();
    let rows = LAYERS.div_ceil(ACROSS as u32);
    assert_eq!((sheet.width(), sheet.height()), (SIDE * ACROSS as u32, SIDE * rows));
    let half: u64 = (1..LEVELS).map(|i| u64::from(SIDE >> i).pow(2) * 4 * u64::from(LAYERS)).sum();
    assert!(half <= GPU_BYTES && GPU_BYTES < 36 * 1024 * 1024);
}
