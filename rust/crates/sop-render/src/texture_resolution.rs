//! Frozen Source TextureLoader image policy. Model/bitmap/KTX2/generated data
//! never enters this path. Canonical full CPU pixels remain authenticated/owned.
use crate::Renderer;
use anyhow::{Context, Result, ensure};
use sop_world::streaming::{Cache, TemporaryCpu};
use std::sync::Mutex;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum ImageQuality {
    #[default]
    Full,
    Half,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    TextureLoader,
    ImageBitmap,
    Ktx2,
    Data,
    Canvas,
    ImageLoader,
}
#[derive(Clone, Copy, Debug)]
pub struct Quote {
    pub size: [u32; 2],
    pub levels: u32,
    pub texture_bytes: u64,
    pub queue_bytes: u64,
}
impl ImageQuality {
    pub const fn from_half(half: bool) -> Self {
        if half { Self::Half } else { Self::Full }
    }
    pub const fn half(self) -> bool {
        matches!(self, Self::Half)
    }
    pub fn dimensions(self, source: [u32; 2], origin: Origin) -> Result<[u32; 2]> {
        ensure!(source.into_iter().all(|v| v > 0), "Source image dimensions");
        Ok(
            if self.half() && origin == Origin::TextureLoader && source[0] > 256 && source[1] > 1 {
                source.map(|n| n / 2 + n % 2)
            } else {
                source
            },
        )
    }
    pub fn quote(self, source: [u32; 2], origin: Origin, mips: bool) -> Result<Quote> {
        let size = self.dimensions(source, origin)?;
        let levels = if mips {
            32 - size[0].max(size[1]).leading_zeros()
        } else {
            1
        };
        let queue_bytes = u64::from(size[0])
            .checked_mul(u64::from(size[1]))
            .and_then(|n| n.checked_mul(4))
            .context("Source image upload size overflow")?;
        let mut texture_bytes = 0u64;
        for level in 0..levels {
            let n = u64::from((size[0] >> level).max(1)) * u64::from((size[1] >> level).max(1)) * 4;
            texture_bytes = texture_bytes
                .checked_add(n)
                .context("Source image mip size overflow")?;
        }
        Ok(Quote {
            size,
            levels,
            texture_bytes,
            queue_bytes,
        })
    }
}
/// Largest actual TextureLoader source in the qualified Native census is
/// cloud-bank2760 wide. Its half row1380*4 is5520B; this is not an image cap.
/// A future wider eligible source needs a paid census/row-owner update first.
pub const ROW_BYTES: usize = (crate::sky_textures::BANK_WIDTH as usize).div_ceil(2) * 4;
const _: () = assert!(ROW_BYTES == 5520);
// Two renderer owners and their simultaneous checked cold plans; the App's
// captured byte also prepays its enclosing Native alignment (at most eight).
pub const POLICY_CPU_BYTES: usize =
    2 * std::mem::size_of::<ImageState>() + 8 + 4 * std::mem::size_of::<Picture<'static>>();
#[derive(Default)]
pub(crate) struct ImageState {
    pub(super) mips: Option<crate::native_asphalt::image::Programs>,
    pub(super) quality: ImageQuality,
    pub(super) rows: Option<Rows>,
    pub(super) configured: bool,
    pub(super) uploads_started: std::sync::atomic::AtomicBool,
}
pub struct Rows {
    data: Mutex<Vec<u8>>,
    _credit: TemporaryCpu,
}
impl Rows {
    pub fn reserve<T>(cache: &Cache<T>) -> Result<Self> {
        let credit = cache
            .reserve_temporary_cpu(ROW_BYTES)
            .context("same-cache Source image row CPU credit")?;
        let mut data = Vec::new();
        data.try_reserve_exact(ROW_BYTES)?;
        ensure!(data.capacity() == ROW_BYTES, "Source image row capacity");
        data.resize(ROW_BYTES, 0);
        Ok(Self {
            data: Mutex::new(data),
            _credit: credit,
        })
    }
    fn check(&self, width: u32) -> Result<()> {
        ensure!(
            (width as usize)
                .checked_mul(4)
                .is_some_and(|n| n <= ROW_BYTES),
            "eligible Source image exceeds actual5520B row census; no allocation/write accepted"
        );
        Ok(())
    }
    fn upload(
        &self,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        source: &[u8],
        size: [u32; 2],
    ) -> Result<()> {
        self.check(texture.width())?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| anyhow::anyhow!("Source image row owner poisoned"))?;
        for y in 0..texture.height() {
            let row = &mut data[..texture.width() as usize * 4];
            half_row(source, size, [texture.width(), texture.height()], y, row)?;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                row,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: texture.width(),
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
        }
        Ok(())
    }
}
/// Canvas2D's linear image resize works on encoded premultiplied RGBA. Source
/// TextureLoader then uploads the unpremultiplied picture with its own colour
/// space. Do this before existing GPU mip generation, including data-map alpha.
fn half_row(source: &[u8], size: [u32; 2], out: [u32; 2], y: u32, row: &mut [u8]) -> Result<()> {
    ensure!(
        y < out[1]
            && row.len() == out[0] as usize * 4
            && source.len() == size[0] as usize * size[1] as usize * 4,
        "Source image row domain"
    );
    let axis = |p: u32, n: u32, d: u32| {
        let at = (f64::from(p) + 0.5) * f64::from(n) / f64::from(d) - 0.5;
        let lo = at.floor();
        (
            (lo as i64).clamp(0, i64::from(n) - 1) as usize,
            ((lo as i64) + 1).clamp(0, i64::from(n) - 1) as usize,
            at - lo,
        )
    };
    let (ay, by, wy) = axis(y, size[1], out[1]);
    for x in 0..out[0] {
        let (ax, bx, wx) = axis(x, size[0], out[0]);
        let points = [
            (ax, ay, (1. - wx) * (1. - wy)),
            (bx, ay, wx * (1. - wy)),
            (ax, by, (1. - wx) * wy),
            (bx, by, wx * wy),
        ];
        let mut alpha = 0.;
        let mut rgb = [0.; 3];
        for (sx, sy, w) in points {
            let p = &source[(sy * size[0] as usize + sx) * 4..][..4];
            let a = f64::from(p[3]) * w;
            alpha += a;
            for (sum, value) in rgb.iter_mut().zip(p.iter()) {
                *sum += f64::from(*value) * a;
            }
        }
        let dest = &mut row[x as usize * 4..][..4];
        for (out, value) in dest[..3].iter_mut().zip(rgb) {
            *out = if alpha > 0. {
                (value / alpha).round().clamp(0., 255.) as u8
            } else {
                0
            };
        }
        dest[3] = alpha.round().clamp(0., 255.) as u8;
    }
    Ok(())
}
/// Checked before any GPU error scope/allocation. The borrow seals the exact
/// renderer policy until this synchronous upload finishes; no guard crosses await.
pub(crate) struct Picture<'a> {
    renderer: &'a Renderer,
    pixels: &'a [u8],
    source: [u32; 2],
    pub quote: Quote,
}
impl Picture<'_> {
    /// Consumes the same checked plan when the unchanged authored CPU mip chain
    /// supplies the upload. No policy can change between this check and upload.
    pub(crate) fn full_chain(self) {
        assert_eq!(self.quote.size, self.source, "unchanged Source image chain");
        self.renderer
            .image_state
            .uploads_started
            .store(true, std::sync::atomic::Ordering::Release);
    }
    pub(crate) fn prepare_base(self, format: wgpu::TextureFormat) -> wgpu::Texture {
        let [width, height] = self.quote.size;
        let texture = self
            .renderer
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Source TextureLoader actual active image"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
        self.upload(&texture);
        texture
    }

    pub(crate) fn prepare_mips(self, format: wgpu::TextureFormat) -> wgpu::Texture {
        let [w, h] = self.quote.size;
        crate::native_asphalt::image::prepare_with_upload(
            self.renderer,
            w,
            h,
            format,
            |texture| self.upload(texture),
        )
    }
    pub(crate) fn upload(self, texture: &wgpu::Texture) {
        self.renderer
            .upload_picture(texture, self.pixels, self.source)
            .expect("sealed canonical Source image upload preflight");
    }
}
impl Renderer {
    pub fn image_quality(&self) -> ImageQuality {
        self.image_state.quality
    }
    pub fn picture_status(&self) -> PictureStatus {
        PictureStatus {
            active: self.image_state.quality,
            shared_mip_uploads: self.image_state.mips.as_ref().map_or(0, |p| p.uses()),
            paid_row_bytes: self.image_state.rows.as_ref().map_or(0, |_| ROW_BYTES),
            cloud_size: self
                .shared_atmosphere
                .as_ref()
                .map(|a| [a._textures[0].width(), a._textures[0].height()]),
        }
    }
    /// Cold once per renderer; active quality never follows newly written prefs.
    pub fn configure_image_quality(
        &mut self,
        quality: ImageQuality,
        rows: Option<Rows>,
    ) -> Result<()> {
        use std::sync::atomic::Ordering;
        ensure!(
            !self.image_state.configured
                && !self.image_state.uploads_started.load(Ordering::Acquire),
            "Source image quality is frozen after cold publication/preparation"
        );
        ensure!(
            quality.half() || rows.is_none(),
            "Full Source images need no half-row allocation"
        );
        self.image_state.quality = quality;
        self.image_state.rows = rows;
        self.image_state.configured = true;
        Ok(())
    }
    pub(crate) fn picture<'a>(
        &'a self,
        pixels: &'a [u8],
        size: [u32; 2],
        mips: bool,
    ) -> Result<Picture<'a>> {
        let quote = self.check_picture(pixels, size, mips)?;
        if let Some(rows) = &self.image_state.rows {
            ensure!(!rows.data.is_poisoned(), "Source image row owner poisoned");
        }
        Ok(Picture {
            renderer: self,
            pixels,
            source: size,
            quote,
        })
    }
    pub(crate) fn picture_quote(&self, size: [u32; 2], mips: bool) -> Result<Quote> {
        self.image_state
            .quality
            .quote(size, Origin::TextureLoader, mips)
    }
    pub(crate) fn check_picture(&self, pixels: &[u8], size: [u32; 2], mips: bool) -> Result<Quote> {
        let expected = (size[0] as usize)
            .checked_mul(size[1] as usize)
            .and_then(|n| n.checked_mul(4))
            .context("Source canonical image size overflow")?;
        ensure!(pixels.len() == expected, "Source canonical full RGBA image");
        let q = self.picture_quote(size, mips)?;
        ensure!(
            q.size
                .into_iter()
                .all(|v| v <= self.device.limits().max_texture_dimension_2d),
            "Source actual image texture dimensions unsupported"
        );
        if q.size != size {
            self.image_state
                .rows
                .as_ref()
                .context("Half Source image needs its prepaid row owner")?
                .check(q.size[0])?;
        }
        Ok(q)
    }
    pub(crate) fn upload_picture(
        &self,
        texture: &wgpu::Texture,
        pixels: &[u8],
        size: [u32; 2],
    ) -> Result<()> {
        use std::sync::atomic::Ordering;
        let q = self.check_picture(pixels, size, texture.mip_level_count() > 1)?;
        ensure!(
            [texture.width(), texture.height()] == q.size,
            "Source image active policy/texture identity"
        );
        self.image_state
            .uploads_started
            .store(true, Ordering::Release);
        if q.size == size {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size[0] * 4),
                    rows_per_image: Some(size[1]),
                },
                wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
            );
            Ok(())
        } else {
            self.image_state
                .rows
                .as_ref()
                .context("Source half image row owner")?
                .upload(&self.queue, texture, pixels, size)
        }
    }
}
#[derive(Debug, serde::Serialize)]
pub struct PictureStatus {
    pub shared_mip_uploads: usize,
    pub active: ImageQuality,
    pub paid_row_bytes: usize,
    pub cloud_size: Option<[u32; 2]>,
}
pub(crate) fn rgba_texture_bytes(texture: &wgpu::Texture) -> u64 {
    (0..texture.mip_level_count())
        .map(|l| {
            u64::from((texture.width() >> l).max(1))
                * u64::from((texture.height() >> l).max(1))
                * u64::from(texture.depth_or_array_layers())
                * 4
        })
        .sum()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_texture_loader_threshold_and_exemptions() {
        let q = ImageQuality::Half;
        assert_eq!(
            q.dimensions([256, 512], Origin::TextureLoader).unwrap(),
            [256, 512]
        );
        assert_eq!(
            q.dimensions([257, 1], Origin::TextureLoader).unwrap(),
            [257, 1]
        );
        assert_eq!(
            q.dimensions([257, 3], Origin::TextureLoader).unwrap(),
            [129, 2]
        );
        for origin in [
            Origin::ImageBitmap,
            Origin::Ktx2,
            Origin::Data,
            Origin::Canvas,
            Origin::ImageLoader,
        ] {
            assert_eq!(q.dimensions([1536, 12288], origin).unwrap(), [1536, 12288]);
        }
        assert_eq!(
            q.quote([2760, 1610], Origin::TextureLoader, false)
                .unwrap()
                .queue_bytes,
            1380 * 805 * 4
        );
    }
    #[test]
    fn canvas_resize_keeps_premultiplied_edges_and_one_row_budget() {
        let mut full = vec![0; 258 * 2 * 4];
        for p in full.as_chunks_mut::<4>().0 {
            p.copy_from_slice(&[200, 30, 10, 255]);
        }
        full[..4].copy_from_slice(&[0, 255, 255, 0]);
        let mut row = vec![0; 129 * 4];
        half_row(&full, [258, 2], [129, 1], 0, &mut row).unwrap();
        assert_eq!(&row[..4], &[200, 30, 10, 191]);
        assert_eq!(&row[4..8], &[200, 30, 10, 255]);
        assert!(row.len() <= ROW_BYTES);
    }
}
