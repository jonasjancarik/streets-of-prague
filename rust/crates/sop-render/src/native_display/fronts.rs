use sop_world::building_close::signs::BYTES;
pub const GPU_BYTES: u64 = 64 * BYTES as u64;
const BANNERS: &[u8; 5 * BYTES] = include_bytes!("../../../../assets/shop-banners-v1.bin");
fn upload(q: &wgpu::Queue, t: &wgpu::Texture, slot: u32, mut bytes: &[u8]) {
    for mip_level in 0..7 {
        let width = 512 >> mip_level;
        let height = 128 >> mip_level;
        let (pixels, next) = bytes.split_at((width * height * 4) as usize);
        q.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: t,
                mip_level,
                origin: wgpu::Origin3d {
                    x: slot % 4 * width,
                    y: slot / 4 * height,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        bytes = next;
    }
    debug_assert!(bytes.is_empty());
}
pub(super) fn create(d: &wgpu::Device, q: &wgpu::Queue) -> wgpu::Texture {
    let t = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("Source mapped signs and window films"),
        size: wgpu::Extent3d {
            width: 2048,
            height: 2048,
            depth_or_array_layers: 1,
        },
        mip_level_count: 7,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (i, pixels) in BANNERS.as_chunks::<BYTES>().0.iter().enumerate() {
        upload(q, &t, i as u32 + 1, pixels);
    }
    t
}
#[cfg(not(target_arch = "wasm32"))]
impl crate::Renderer {
    pub fn publish_shop_prints<'a>(
        &self,
        prints: impl Iterator<Item = &'a sop_world::building_close::signs::Print>,
        credit: sop_world::streaming::TemporaryGpu,
        metadata: sop_world::streaming::TemporaryCpu,
    ) {
        let t = &self
            .native_display
            .as_ref()
            .expect("preflighted close materials")
            .fronts;
        for p in prints {
            upload(&self.queue, t, p.slot().into(), p.pixels());
        }
        self.queue.submit([]);
        self.queue
            .on_submitted_work_done(move || drop((credit, metadata)));
    }
}
