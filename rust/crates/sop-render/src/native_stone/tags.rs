//! One array for all close street materials: graffiti, and the scanned substances of
//! wall_materials.wgsl. Made by assets/wall-materials/pack.py.
use super::*;

pub const SHADER: &str = concat!(
    include_str!("../../../../shaders/street_tags.wgsl"),
    "\n",
    include_str!("../../../../shaders/wall_materials.wgsl"),
    "\n",
    include_str!("../../../../shaders/block_surface.wgsl"),
    "\n",
    include_str!("../../../../shaders/native_relief.wgsl")
);
/// The boxes of the façade blocks, for native_relief.wgsl.
pub const RELIEF_BYTES: u64 = sop_world::building_close::RELIEF_ENTRIES as u64 * 16;
#[cfg(not(target_arch = "wasm32"))]
const BLOCKS: &[u8] = include_bytes!("../../../../assets/wall-materials.bc7");
/// The same layers at half the size, for cards without block compression and the web.
const PLAIN: &[u8] = include_bytes!("../../../../assets/wall-materials.webp");
const LAYERS: u32 = 14;
const SIDE: u32 = 1024;
/// Every level of `side` square layers, in 16-byte blocks of four by four or as RGBA.
const fn chain(side: u32, compressed: bool) -> u64 {
    let (mut n, mut side) = (0, side as u64);
    loop {
        n += if compressed {
            side.div_ceil(4) * side.div_ceil(4) * 16
        } else {
            side * side * 4
        };
        if side == 1 {
            break n * LAYERS as u64;
        }
        side /= 2;
    }
}
/// The larger of the two forms; they differ by a few hundred bytes.
pub const BYTES: u64 = {
    let (a, b) = (chain(SIDE, true), chain(SIDE / 2, false));
    if a > b { a } else { b }
};

pub(crate) fn layout(
    mut entries: Vec<wgpu::BindGroupLayoutEntry>,
) -> Vec<wgpu::BindGroupLayoutEntry> {
    let [_, mut image, mut sampler, _] = material_layout_entries();
    image.binding = 14;
    if let wgpu::BindingType::Texture { view_dimension, .. } = &mut image.ty {
        *view_dimension = wgpu::TextureViewDimension::D2Array;
    }
    sampler.binding = 15;
    let mut relief = material_layout_entries()[0];
    relief.binding = 16;
    relief.ty = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: wgpu::BufferSize::new(RELIEF_BYTES),
    };
    relief.visibility = wgpu::ShaderStages::FRAGMENT;
    entries.extend([image, sampler, relief]);
    entries
}

pub(crate) struct Tags {
    pub(super) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    relief: wgpu::Buffer,
}
pub(crate) enum Pixels {
    #[cfg(not(target_arch = "wasm32"))]
    Blocks(&'static [u8]),
    Plain(image::RgbaImage),
}
impl Pixels {
    fn side(&self) -> u32 {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Blocks(_) => SIDE,
            Self::Plain(p) => p.width(),
        }
    }
    /// What one level of one layer takes, and the bytes in a row of its texels or blocks.
    fn level(&self, level: u32) -> (usize, u32) {
        let side = self.side() >> level;
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Blocks(_) => (
                (side.div_ceil(4) * side.div_ceil(4) * 16) as usize,
                side.div_ceil(4) * 16,
            ),
            Self::Plain(_) => ((side * side * 4) as usize, side * 4),
        }
    }
}
/// The mean of every four texels of a square picture.
fn smaller(rgba: &[u8], side: usize) -> Vec<u8> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        for x in 0..half {
            for c in 0..4 {
                let at = |x: usize, y: usize| u32::from(rgba[(y * side + x) * 4 + c]);
                let sum = at(2 * x, 2 * y)
                    + at(2 * x + 1, 2 * y)
                    + at(2 * x, 2 * y + 1)
                    + at(2 * x + 1, 2 * y + 1);
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    out
}
impl Tags {
    pub(super) fn decode(features: wgpu::Features) -> Result<Pixels> {
        #[cfg(not(target_arch = "wasm32"))]
        if features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
            && std::env::var_os("SOP_PLAIN_TEXTURES").is_none()
        {
            ensure!(
                BLOCKS.len() as u64 == chain(SIDE, true),
                "wall material blocks: {} bytes",
                BLOCKS.len()
            );
            return Ok(Pixels::Blocks(BLOCKS));
        }
        let _ = features;
        let pixels =
            image::load_from_memory_with_format(PLAIN, image::ImageFormat::WebP)?.into_rgba8();
        ensure!(
            pixels.dimensions() == (SIDE / 2, SIDE / 2 * LAYERS),
            "wall material layers {:?}",
            pixels.dimensions()
        );
        Ok(Pixels::Plain(pixels))
    }
    pub(super) fn upload(d: &wgpu::Device, q: &wgpu::Queue, pixels: Pixels) -> Self {
        let side = pixels.side();
        let levels = side.ilog2() + 1;
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("graffiti and scanned wall materials"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: LAYERS,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: match pixels {
                #[cfg(not(target_arch = "wasm32"))]
                Pixels::Blocks(_) => wgpu::TextureFormat::Bc7RgbaUnorm,
                Pixels::Plain(_) => wgpu::TextureFormat::Rgba8Unorm,
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let write = |layer: u32, level: u32, data: &[u8]| {
            // Levels under four texels still fill a whole block.
            let size = match pixels {
                #[cfg(not(target_arch = "wasm32"))]
                Pixels::Blocks(_) => (side >> level).next_multiple_of(4),
                Pixels::Plain(_) => side >> level,
            };
            q.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pixels.level(level).1),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
            );
        };
        match &pixels {
            #[cfg(not(target_arch = "wasm32"))]
            Pixels::Blocks(data) => {
                let mut from = 0;
                for layer in 0..LAYERS {
                    for level in 0..levels {
                        let to = from + pixels.level(level).0;
                        write(layer, level, &data[from..to]);
                        from = to;
                    }
                }
            }
            Pixels::Plain(all) => {
                let whole = (side * side * 4) as usize;
                for (layer, first) in all.as_raw().chunks_exact(whole).enumerate() {
                    let mut data = first.to_vec();
                    for level in 0..levels {
                        write(layer as u32, level, &data);
                        data = smaller(&data, (side >> level) as usize);
                    }
                }
            }
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let relief = wgpu::util::DeviceExt::create_buffer_init(
            d,
            &wgpu::util::BufferInitDescriptor {
                label: Some("façade block shade boxes"),
                contents: bytemuck::cast_slice(sop_world::building_close::relief_table()),
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        Self {
            texture,
            view,
            relief,
        }
    }
    /// What the image really takes, in whichever form it was uploaded.
    pub(crate) fn bytes(&self) -> u64 {
        chain(self.texture.width(), self.texture.format().is_compressed())
    }
    pub(crate) fn relief(&self) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding: 16,
            resource: self.relief.as_entire_binding(),
        }
    }
    pub(crate) fn image(&self) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding: 14,
            resource: wgpu::BindingResource::TextureView(&self.view),
        }
    }
}
pub(crate) fn sampler(d: &wgpu::Device, q: crate::texture_filtering::Filtering) -> wgpu::Sampler {
    d.create_sampler(&q.sampler(wgpu::SamplerDescriptor {
        label: Some("graffiti and scanned wall materials, repeating"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        ..crate::native_masonry::mask_sampler()
    }))
}
pub(crate) fn binding(s: &wgpu::Sampler) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding: 15,
        resource: wgpu::BindingResource::Sampler(s),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_forms_of_the_wall_materials_fill_their_levels() {
        assert_eq!(BLOCKS.len() as u64, chain(SIDE, true));
        let Pixels::Plain(plain) = Tags::decode(wgpu::Features::empty()).unwrap() else {
            panic!("no card feature, no blocks")
        };
        assert_eq!(plain.dimensions(), (SIDE / 2, SIDE / 2 * LAYERS));
        for (form, compressed) in [
            (Pixels::Plain(plain), false),
            (Pixels::Blocks(BLOCKS), true),
        ] {
            let all: usize = (0..=form.side().ilog2()).map(|l| form.level(l).0).sum();
            assert_eq!(
                all as u64 * u64::from(LAYERS),
                chain(form.side(), compressed)
            );
        }
        assert!(BYTES >= chain(SIDE, true) && BYTES >= chain(SIDE / 2, false));
        assert_eq!(
            smaller(&[0, 4, 8, 255, 2, 4, 8, 255, 4, 4, 8, 255, 6, 4, 8, 255], 2),
            [3, 4, 8, 255]
        );
    }
}
