//! One linear coverage atlas for all close street materials.
use super::*;

pub const SHADER: &str = concat!(
    include_str!("../../../../shaders/street_tags.wgsl"),
    "\n",
    include_str!("../../../../shaders/native_relief.wgsl")
);
/// The boxes of the façade blocks, for native_relief.wgsl.
pub const RELIEF_BYTES: u64 = sop_world::building_close::RELIEF_ENTRIES as u64 * 16;
const SOURCE: &[u8] = include_bytes!("../../../../../public/street-tags.webp");
pub const BYTES: u64 = {
    let mut n = 0;
    let (mut w, mut h) = (2048, 1536);
    loop {
        n += w * h * 4;
        if w == 1 && h == 1 {
            break n;
        }
        if w > 1 {
            w /= 2;
        }
        if h > 1 {
            h /= 2;
        }
    }
};

pub(crate) fn layout(
    mut entries: Vec<wgpu::BindGroupLayoutEntry>,
) -> Vec<wgpu::BindGroupLayoutEntry> {
    let [_, mut image, mut sampler, _] = material_layout_entries();
    image.binding = 14;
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
    view: wgpu::TextureView,
    relief: wgpu::Buffer,
}
impl Tags {
    pub(super) fn decode(adapter: &wgpu::Adapter) -> Result<image::RgbaImage> {
        crate::building_plaster_mips::validate_format(
            adapter.get_texture_format_features(crate::native_masonry::MASK_FORMAT),
            adapter.get_downlevel_capabilities().flags,
        )?;
        let pixels =
            image::load_from_memory_with_format(SOURCE, image::ImageFormat::WebP)?.into_rgba8();
        ensure!(
            pixels.dimensions() == (2048, 1536),
            "street tag coverage dimensions"
        );
        Ok(pixels)
    }
    pub(super) fn upload(d: &wgpu::Device, q: &wgpu::Queue, pixels: image::RgbaImage) -> Self {
        let texture =
            crate::native_masonry::prepare_image(d, q, &pixels, pixels.width(), pixels.height());
        let view = texture.create_view(&Default::default());
        let relief = wgpu::util::DeviceExt::create_buffer_init(
            d,
            &wgpu::util::BufferInitDescriptor {
                label: Some("façade block shade boxes"),
                contents: bytemuck::cast_slice(sop_world::building_close::relief_table()),
                usage: wgpu::BufferUsages::UNIFORM,
            },
        );
        Self { texture, view, relief }
    }
    pub(crate) fn relief(&self) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry { binding: 16, resource: self.relief.as_entire_binding() }
    }
    pub(crate) fn image(&self) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding: 14,
            resource: wgpu::BindingResource::TextureView(&self.view),
        }
    }
}
pub(crate) fn sampler(d: &wgpu::Device, q: crate::texture_filtering::Filtering) -> wgpu::Sampler {
    d.create_sampler(&q.sampler(crate::native_masonry::mask_sampler()))
}
pub(crate) fn binding(s: &wgpu::Sampler) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding: 15,
        resource: wgpu::BindingResource::Sampler(s),
    }
}
