//! Source characters.ts portraits on the native HUD: the cast's authored heads
//! (`portraits/avatars/<id>-head.webp`, 256x256) on the picker's tiles and the
//! one in view large (`portraits/avatars/<id>.webp`, 600x900). Only these
//! existing images; no other UI picture, font or widget lives here.
//!
//! CPU side (this file): framing/dimension/alpha-checked WebP decode, colour
//! bleed under fully clear texels (so filtering never pulls in a foreign
//! colour at the cut-out's edge), and the host's screen-space quads packed for
//! the GPU. GPU side (`portraits_gpu`): one single-level head atlas, one large
//! slot and a bounded instance buffer, shared by every output: the legacy HUD
//! pass (the surface's own format) and the Source HDR display pass (a base
//! UNORM view, window or capture). Each target format has its own pipeline
//! over the same bank (`pipeline_formats`), and the shader applies the one
//! OETF itself exactly when that target does not (`srgb_output`). Small tiles
//! are filtered by the shader's footprint taps, not a mip chain, so the GPU
//! invoice stays the agreed 6,362,496 bytes.
use anyhow::{Result, bail, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::io::Cursor;

/// Source AVATARS: one head slot each.
pub const SLOTS: u8 = 14;
pub const HEAD: u32 = 256;
pub const LARGE_WIDTH: u32 = 600;
pub const LARGE_HEIGHT: u32 = 900;
/// 4x4 slots of 256 (14 used), one level.
pub const ATLAS: u32 = 1024;
pub const ATLAS_LEVELS: u32 = 1;
/// Encoded byte limits per file (largest actual head 28,162, large 127,760).
pub const HEAD_ENCODED_LIMIT: usize = 64 * 1024;
pub const LARGE_ENCODED_LIMIT: usize = 256 * 1024;
/// One decoded head, 256x256 RGBA.
pub const HEAD_CPU_BYTES: usize = (HEAD * HEAD * 4) as usize;
pub const LARGE_CPU_BYTES: usize = (LARGE_WIDTH * LARGE_HEIGHT * 4) as usize;
/// The head atlas and the large slot, both Rgba8UnormSrgb, one level each.
pub const ATLAS_TEXTURE_BYTES: u64 = 4_194_304;
pub const LARGE_TEXTURE_BYTES: u64 = 2_160_000;
pub const MAX_QUADS: usize = 128;
pub const INSTANCE_BYTES: u64 = (MAX_QUADS * std::mem::size_of::<Instance>()) as u64;
/// The complete GPU invoice while prepared (one set at a time: the large
/// portrait is replaced in place, never beside an old one).
pub const GPU_BYTES: u64 = ATLAS_TEXTURE_BYTES + LARGE_TEXTURE_BYTES + INSTANCE_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Head,
    Large,
}
impl Kind {
    pub fn encoded_limit(self) -> usize {
        match self {
            Self::Head => HEAD_ENCODED_LIMIT,
            Self::Large => LARGE_ENCODED_LIMIT,
        }
    }
    fn extent(self) -> (u32, u32) {
        match self {
            Self::Head => (HEAD, HEAD),
            Self::Large => (LARGE_WIDTH, LARGE_HEIGHT),
        }
    }
    /// The decoded picture a worker keeps until it is uploaded.
    pub const fn decoded_bytes(self) -> usize {
        match self {
            Self::Head => HEAD_CPU_BYTES,
            Self::Large => LARGE_CPU_BYTES,
        }
    }
    /// Transient while one file decodes: its encoded bytes (at most the limit)
    /// and the bleed mask (one byte per texel).
    pub const fn decode_scratch_bytes(self) -> usize {
        match self {
            Self::Head => HEAD_ENCODED_LIMIT + (HEAD * HEAD) as usize,
            Self::Large => LARGE_ENCODED_LIMIT + (LARGE_WIDTH * LARGE_HEIGHT) as usize,
        }
    }
}
/// Rings of colour bled under clear texels: one covers a bilinear tap, the
/// second the shader's footprint offsets at the slot's clamp.
pub const BLEED_RINGS: usize = 2;

/// One decoded portrait: straight-alpha sRGB RGBA, rows top first, one level.
#[derive(Clone, Debug)]
pub struct Rgba {
    pub kind: Kind,
    pub levels: Vec<Level>,
}
#[derive(Clone, Debug)]
pub struct Level {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
impl Rgba {
    pub fn retained_bytes(&self) -> usize {
        self.levels.iter().map(|l| l.pixels.capacity()).sum()
    }
}

/// Decode one actual Source portrait. Exact Source dimensions, still RGBA
/// (VP8X with alpha), within its encoded limit; anything else is refused.
pub fn decode(kind: Kind, bytes: &[u8]) -> Result<Rgba> {
    let (w, h) = kind.extent();
    let level = decode_picture(bytes, (w, h), kind.encoded_limit(), true)?;
    Ok(Rgba { kind, levels: vec![level] })
}
/// Same Source UI pixel path, also used by the authored mission illustrations.
/// Opaque skyline RGB expands backwards INSIDE an already reserved RGBA Vec.
/// The caller's cold loan covers the complete decoder, output and bleed peak.
pub(crate) fn decode_picture(bytes: &[u8], (w,h):(u32,u32), encoded_limit:usize, alpha:bool) -> Result<Level> {
    ensure!(
        bytes.len() <= encoded_limit,
        "portrait exceeds its encoded byte limit"
    );
    ensure!(
        bytes.len() >= 30
            && &bytes[..4] == b"RIFF"
            && &bytes[8..12] == b"WEBP"
            && u32::from_le_bytes(bytes[4..8].try_into()?) as usize + 8 == bytes.len(),
        "portrait RIFF/WEBP framing"
    );
    let decoder = WebPDecoder::new(Cursor::new(bytes))?;
    ensure!(
        !decoder.has_animation() && decoder.dimensions() == (w, h),
        "portrait dimensions {:?}, expected {w}x{h}",
        decoder.dimensions()
    );
    ensure!(
        decoder.color_type() == if alpha { ColorType::Rgba8 } else { ColorType::Rgb8 },
        "Source picture channel contract"
    );
    let len = w as usize * h as usize * 4;
    let mut base = Vec::new();
    base.try_reserve_exact(len)?;
    ensure!(base.capacity()==len,"Source picture exact RGBA capacity");
    // Reserve all four channels BEFORE decoding the three-channel source.
    // read_image consumes its decoder; RGB/YUV scratch is gone before expansion.
    base.resize(if alpha { len } else { len/4*3 }, 0);
    decoder.read_image(&mut base)?;
    if !alpha {
        base.resize(len,255);
        for i in (0..len/4).rev() {
            let rgb=[base[3*i],base[3*i+1],base[3*i+2]];
            base[4*i..4*i+3].copy_from_slice(&rgb);
            base[4*i+3]=255;
        }
    }
    let mut level = Level {
        width: w,
        height: h,
        pixels: base,
    };
    if alpha {bleed(&mut level)?;}
    Ok(level)
}
/// Give fully clear texels next to the cut-out the mean colour of their
/// coloured neighbours (alpha untouched), BLEED_RINGS deep, in place. Straight
/// alpha is filtered by the GPU; without this a half-covered texel would mix
/// the file's arbitrary clear colour into the head's edge.
fn bleed(l: &mut Level) -> Result<()> {
    let (w, h) = (l.width as usize, l.height as usize);
    ensure!(l.pixels.len() == w * h * 4, "portrait level extent");
    // 0 clear, 1 coloured, 2 coloured in this ring.
    let mut mask = Vec::new();
    mask.try_reserve_exact(w * h)?;
    mask.extend(
        l.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u8::from(p[3] != 0)),
    );
    for _ in 0..BLEED_RINGS {
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if mask[i] != 0 {
                    continue;
                }
                let (mut sum, mut n) = ([0u32; 3], 0u32);
                for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let j = ny * w + nx;
                        if mask[j] == 1 {
                            for (c, s) in sum.iter_mut().enumerate() {
                                *s += u32::from(l.pixels[j * 4 + c]);
                            }
                            n += 1;
                        }
                    }
                }
                for (c, s) in sum.iter().enumerate() {
                    if let Some(mean) = (s + n / 2).checked_div(n) {
                        l.pixels[i * 4 + c] = mean as u8;
                        mask[i] = 2;
                    }
                }
            }
        }
        for m in &mut mask {
            if *m == 2 {
                *m = 1;
            }
        }
    }
    Ok(())
}

/// What a quad shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    /// `color` itself (sRGB, straight alpha).
    Solid,
    /// AVATARS head `n` from the atlas, multiplied by `color`.
    Head(u8),
    /// The resident large portrait, multiplied by `color`.
    Large,
}
/// One screen rectangle in physical pixels (top-left origin), as the HUD's
/// own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// x0, y0, x1, y1.
    pub rect: [f32; 4],
    pub fill: Fill,
    /// sRGB straight RGBA; a tint for pictures.
    pub color: [f32; 4],
    /// Pixels down per pixel right (Source's rotated stripe and band).
    pub slope: f32,
    /// Pixels right per pixel down (Source's slanted wedge edge).
    pub shear: f32,
    /// Source `.cp-tile img` filter: saturate(0.55) brightness(0.8).
    pub dim: bool,
    /// Source `.cp-big` clip-path: corners cut from 22% height down.
    pub taper: bool,
}
impl Quad {
    pub const fn solid(rect: [f32; 4], color: [f32; 4]) -> Self {
        Self {
            rect,
            fill: Fill::Solid,
            color,
            slope: 0.,
            shear: 0.,
            dim: false,
            taper: false,
        }
    }
}

const MODE_HEAD: u32 = 1;
const MODE_LARGE: u32 = 2;
const MODE_DIM: u32 = 4;
const MODE_TAPER: u32 = 8;
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    /// NDC x0, y0, x1, y1.
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    pub mode: u32,
    /// NDC y per NDC x.
    pub slope: f32,
    /// NDC x per NDC y.
    pub shear: f32,
    pub pad: u32,
}
/// Head slot `n`'s texel rectangle at level 0, inset half a texel.
pub fn head_uv(n: u8) -> [f32; 4] {
    let (x, y) = (f32::from(n % 4) * 256., f32::from(n / 4) * 256.);
    let a = ATLAS as f32;
    [
        (x + 0.5) / a,
        (y + 0.5) / a,
        (x + 255.5) / a,
        (y + 255.5) / a,
    ]
}
/// Pack quads for the GPU; refuses (keeping nothing) anything unbounded,
/// non-finite or naming a head outside the cast.
pub fn pack(quads: &[Quad], width: u32, height: u32, out: &mut Vec<Instance>) -> Result<()> {
    ensure!(width > 0 && height > 0, "portrait extent");
    ensure!(quads.len() <= MAX_QUADS, "portrait quad budget");
    out.clear();
    let (w, h) = (width as f32, height as f32);
    for q in quads {
        ensure!(
            q.rect.iter().chain(&q.color).all(|v| v.is_finite())
                && q.slope.is_finite()
                && q.shear.is_finite(),
            "portrait quad is not finite"
        );
        let (uv, mut mode) = match q.fill {
            Fill::Solid => ([0.; 4], 0),
            Fill::Head(n) if n < SLOTS => (head_uv(n), MODE_HEAD),
            Fill::Head(n) => bail!("portrait head {n} is not in the cast"),
            Fill::Large => ([0., 0., 1., 1.], MODE_LARGE),
        };
        if q.dim {
            mode |= MODE_DIM;
        }
        if q.taper {
            mode |= MODE_TAPER;
        }
        let x = |p: f32| 2. * p / w - 1.;
        let y = |p: f32| 1. - 2. * p / h;
        out.push(Instance {
            rect: [x(q.rect[0]), y(q.rect[1]), x(q.rect[2]), y(q.rect[3])],
            uv,
            color: q.color,
            mode,
            slope: -q.slope * w / h,
            shear: -q.shear * h / w,
            pad: 0,
        });
    }
    Ok(())
}

/// The Source HDR display pass's outputs (source_scene::OutputFormat): the
/// window's base UNORM view and the capture's Rgba8Unorm.
pub const SOURCE_OUTPUT_FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Bgra8Unorm,
    wgpu::TextureFormat::Rgba8Unorm,
];
/// Every format the one portrait bank is drawn into: the renderer's own
/// (legacy HUD pass) and the Source outputs, each once. Pipelines are made for
/// exactly these when the bank is prepared, never per frame.
pub fn pipeline_formats(renderer: wgpu::TextureFormat) -> Vec<wgpu::TextureFormat> {
    let mut formats = vec![renderer];
    for f in SOURCE_OUTPUT_FORMATS {
        if !formats.contains(&f) {
            formats.push(f);
        }
    }
    formats
}
/// The shader's `srgb_output` override: 1 where the target encodes on write,
/// 0 where the shader must apply the sRGB OETF itself. One encode either way.
pub fn srgb_output_constant(format: wgpu::TextureFormat) -> f64 {
    f64::from(u8::from(format.is_srgb()))
}
/// Where a frame's portraits were drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// Renderer::draw_projected_frame's HUD pass.
    Hud,
    /// The Source HDR scene's display pass, after the one grade/OETF.
    Source,
}
/// Status name of a target format (the formats this bank can draw into).
pub fn format_name(format: wgpu::TextureFormat) -> &'static str {
    match format {
        wgpu::TextureFormat::Bgra8Unorm => "Bgra8Unorm",
        wgpu::TextureFormat::Bgra8UnormSrgb => "Bgra8UnormSrgb",
        wgpu::TextureFormat::Rgba8Unorm => "Rgba8Unorm",
        wgpu::TextureFormat::Rgba8UnormSrgb => "Rgba8UnormSrgb",
        wgpu::TextureFormat::Rgba16Float => "Rgba16Float",
        wgpu::TextureFormat::Rgb10a2Unorm => "Rgb10a2Unorm",
        _ => "other",
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct Status {
    /// Heads resident in the atlas, bit n = AVATARS n.
    pub heads: u16,
    /// The AVATARS index whose large portrait is resident.
    pub large: Option<u8>,
    pub quads: u32,
    pub uploads: u64,
    /// Bytes handed to the queue (pictures and quads), cumulative: each write
    /// is a transient staging copy freed by wgpu once submitted.
    pub upload_bytes: u64,
    pub rebuilds: u64,
    pub texture_bytes: u64,
    pub buffer_bytes: u64,
    /// Pipelines over the one bank (pipeline_formats), made at preparation.
    pub pipelines: u32,
    /// Frames whose portrait draw was SUBMITTED to the queue, by pass. An
    /// upload alone never counts: these are what was actually put on screen.
    pub drawn_hud: u64,
    pub drawn_source: u64,
    /// Draws skipped because no pipeline matched the attachment (must stay 0).
    pub refused_format: u64,
    /// Target format of the last submitted portrait draw.
    pub last_format: Option<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invoice_is_exact() {
        assert_eq!(ATLAS_LEVELS, 1);
        assert_eq!(u64::from(ATLAS).pow(2) * 4, ATLAS_TEXTURE_BYTES);
        assert_eq!(
            u64::from(LARGE_WIDTH * LARGE_HEIGHT) * 4,
            LARGE_TEXTURE_BYTES
        );
        assert_eq!(HEAD_CPU_BYTES, 262_144);
        assert_eq!(std::mem::size_of::<Instance>(), 64);
        assert_eq!(INSTANCE_BYTES, 8_192);
        // The agreed plan: 4,194,304 + 2,160,000 + 8,192.
        assert_eq!(GPU_BYTES, 6_362_496);
        // Fourteen slots fit the 4x4 atlas.
        assert!(u32::from(SLOTS) <= (ATLAS / HEAD).pow(2));
        assert_eq!(Kind::Head.decode_scratch_bytes(), 65_536 + 65_536);
        assert_eq!(Kind::Large.decode_scratch_bytes(), 262_144 + 540_000);
    }
    #[test]
    fn packing_is_bounded_and_rejects_strangers() {
        let mut out = Vec::new();
        let q = Quad::solid([0., 0., 100., 50.], [1.; 4]);
        pack(&[q], 200, 100, &mut out).unwrap();
        assert_eq!(out[0].rect, [-1., 1., 0., 0.]);
        let head = Quad {
            fill: Fill::Head(SLOTS),
            ..q
        };
        assert!(pack(&[head], 200, 100, &mut out).is_err());
        assert!(pack(&vec![q; MAX_QUADS + 1], 200, 100, &mut out).is_err());
        let bad = Quad {
            slope: f32::NAN,
            ..q
        };
        assert!(pack(&[bad], 200, 100, &mut out).is_err());
        assert_eq!(head_uv(13)[0], (256. + 0.5) / 1024.);
    }
    #[test]
    fn bleed_colours_clear_edges_only() {
        // 4x1: coloured, clear, clear, clear.
        let mut l = Level {
            width: 4,
            height: 1,
            pixels: vec![200, 100, 50, 255, 9, 9, 9, 0, 9, 9, 9, 0, 9, 9, 9, 0],
        };
        bleed(&mut l).unwrap();
        assert_eq!(
            l.pixels,
            vec![
                200, 100, 50, 255, 200, 100, 50, 0, 200, 100, 50, 0, 9, 9, 9, 0
            ],
            "two rings, alpha untouched, the rest left alone"
        );
        // Partly covered texels keep their own colour.
        let mut l = Level {
            width: 2,
            height: 1,
            pixels: vec![200, 0, 0, 255, 10, 20, 30, 1],
        };
        bleed(&mut l).unwrap();
        assert_eq!(l.pixels, vec![200, 0, 0, 255, 10, 20, 30, 1]);
    }
    #[test]
    fn one_bank_has_a_pipeline_for_every_output_with_one_oetf() {
        use wgpu::TextureFormat as F;
        // Native sRGB surface: its own pipeline (hardware encodes) plus both
        // Source UNORM outputs (the shader encodes once).
        let native = pipeline_formats(F::Bgra8UnormSrgb);
        assert_eq!(native, [F::Bgra8UnormSrgb, F::Bgra8Unorm, F::Rgba8Unorm]);
        assert_eq!(srgb_output_constant(F::Bgra8UnormSrgb), 1.);
        for f in SOURCE_OUTPUT_FORMATS {
            assert!(!f.is_srgb() && f.remove_srgb_suffix() == f);
            assert_eq!(srgb_output_constant(f), 0., "{f:?} needs the shader's OETF");
        }
        // A UNORM renderer format is not duplicated.
        assert_eq!(
            pipeline_formats(F::Rgba8Unorm),
            [F::Rgba8Unorm, F::Bgra8Unorm]
        );
        assert_eq!(
            pipeline_formats(F::Bgra8Unorm),
            [F::Bgra8Unorm, F::Rgba8Unorm]
        );
        // Every Source output is covered whatever the renderer's format.
        for r in [
            F::Bgra8UnormSrgb,
            F::Rgba8UnormSrgb,
            F::Bgra8Unorm,
            F::Rgba16Float,
        ] {
            let formats = pipeline_formats(r);
            assert!(SOURCE_OUTPUT_FORMATS.iter().all(|f| formats.contains(f)));
            assert!(formats.len() <= 3);
        }
        assert_eq!(format_name(F::Bgra8Unorm), "Bgra8Unorm");
    }
    #[test]
    fn framing_is_checked_before_decode() {
        assert!(decode(Kind::Head, b"not a webp").is_err());
        assert!(decode(Kind::Head, &vec![0; HEAD_ENCODED_LIMIT + 1]).is_err());
    }
}
