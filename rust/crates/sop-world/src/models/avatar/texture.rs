//! Bounded source Basis/KTX2 mip decoding. No generated/replacement textures.
use anyhow::{Context, Result, ensure};
use std::ops::Range;
pub const MAX_TEXTURE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_AVATAR_TEXTURE_BYTES: usize = 48 * 1024 * 1024;
pub const MAX_ENCODED_TEXTURE_BYTES: usize = 2 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureSpace {
    Srgb,
    LinearNormal,
}
#[derive(Clone, Copy, Debug)]
pub struct TextureInfo {
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    pub space: TextureSpace,
    pub rgba_bytes: usize,
}
pub struct Mip {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
pub struct Texture {
    pub space: TextureSpace,
    pub levels: Vec<Mip>,
}
fn u32_at(b: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        b.get(at..at + 4).context("short KTX2 header")?.try_into()?,
    ))
}
fn u64_at(b: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(
        b.get(at..at + 8)
            .context("short KTX2 level index")?
            .try_into()?,
    ))
}
fn range(at: u64, len: u64, limit: usize) -> Result<Range<usize>> {
    let at = usize::try_from(at).context("KTX2 offset overflow")?;
    let len = usize::try_from(len).context("KTX2 length overflow")?;
    let end = at.checked_add(len).context("KTX2 range overflow")?;
    ensure!(end <= limit, "KTX2 range out of bounds");
    Ok(at..end)
}
fn source_zstd_frame(bytes: &[u8], want: u64) -> Result<()> {
    ensure!(
        bytes.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]),
        "UASTC mip is not a Zstandard frame"
    );
    let descriptor = *bytes.get(4).context("short UASTC frame header")?;
    // Source encoder emits a single-segment, dictionary-free frame. Its window
    // is exactly the declared content size, bounded before ruzstd initializes.
    ensure!(
        descriptor & 0x20 != 0 && descriptor & 0x1b == 0,
        "unsupported UASTC frame window/dictionary"
    );
    let size = match descriptor >> 6 {
        0 => 1,
        1 => 2,
        2 => 4,
        _ => 8,
    };
    let mut n = 0u64;
    for (i, &v) in bytes
        .get(5..5 + size)
        .context("short UASTC frame size")?
        .iter()
        .enumerate()
    {
        n |= u64::from(v) << (i * 8);
    }
    if size == 2 {
        n += 256;
    }
    ensure!(
        n == want,
        "UASTC frame content size disagrees with bounded mip"
    );
    Ok(())
}
impl TextureInfo {
    /// Validate dimensions, authored chain, container regions, codec family and
    /// decompression dimensions before constructing any Basis codec/codebooks.
    pub fn inspect(bytes: &[u8], space: TextureSpace) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_ENCODED_TEXTURE_BYTES
                && bytes.starts_with(&[
                    0xab, 0x4b, 0x54, 0x58, 0x20, 0x32, 0x30, 0xbb, 0x0d, 0x0a, 0x1a, 0x0a
                ]),
            "invalid/oversized avatar KTX2"
        );
        ensure!(
            u32_at(bytes, 12)? == 0 && u32_at(bytes, 16)? == 1,
            "unsupported avatar KTX2 format/type"
        );
        let (width, height, levels, scheme) = (
            u32_at(bytes, 20)?,
            u32_at(bytes, 24)?,
            u32_at(bytes, 40)?,
            u32_at(bytes, 44)?,
        );
        ensure!(
            width > 0 && height > 0 && width <= 2048 && height <= 2048,
            "avatar texture dimension budget"
        );
        ensure!(
            u32_at(bytes, 28)? == 0 && u32_at(bytes, 32)? == 0 && u32_at(bytes, 36)? == 1,
            "avatar texture must be plain2D"
        );
        ensure!(
            levels == width.max(height).ilog2() + 1 && levels <= 12,
            "avatar texture requires complete authored mip chain"
        );
        let header = range(0, 80 + u64::from(levels) * 24, bytes.len())?;
        let dfd = range(
            u32_at(bytes, 48)? as u64,
            u32_at(bytes, 52)? as u64,
            bytes.len(),
        )?;
        ensure!(
            dfd.len() >= 28 && u32_at(bytes, dfd.start)? as usize == dfd.len(),
            "invalid avatar DFD"
        );
        let model = bytes[dfd.start + 12];
        let transfer = bytes[dfd.start + 14];
        // Texture semantics and Basis compression family are independent.
        // Source M013 has an ETC1S/BasisLZ LINEAR normal and NPOT colour head.
        let etc1s = model == 163 && scheme == 1;
        let uastc = model == 166 && scheme == 2;
        ensure!(
            (etc1s || uastc)
                && transfer
                    == match space {
                        TextureSpace::Srgb => 2,
                        TextureSpace::LinearNormal => 1,
                    },
            "unsupported avatar Basis family/color space"
        );
        let kvd = range(
            u32_at(bytes, 56)? as u64,
            u32_at(bytes, 60)? as u64,
            bytes.len(),
        )?;
        let sgd = range(u64_at(bytes, 64)?, u64_at(bytes, 72)?, bytes.len())?;
        if etc1s {
            ensure!(
                sgd.len() >= 20 + levels as usize * 20,
                "short avatar Basis global data"
            );
            let end = u16::from_le_bytes(bytes[sgd.start..sgd.start + 2].try_into()?);
            let sel = u16::from_le_bytes(bytes[sgd.start + 2..sgd.start + 4].try_into()?);
            ensure!(
                end > 0 && end <= 16384 && sel > 0 && sel <= 16384,
                "avatar Basis codebook budget"
            );
            let mut n = 20 + u64::from(levels) * 20;
            for offset in [4, 8, 12] {
                n = n
                    .checked_add(u64::from(u32_at(bytes, sgd.start + offset)?))
                    .context("Basis global length overflow")?;
            }
            ensure!(
                u32_at(bytes, sgd.start + 16)? == 0 && n == sgd.len() as u64,
                "unsupported avatar Basis global layout"
            );
        } else {
            ensure!(sgd.is_empty(), "unexpected avatar UASTC global data");
        }
        let mut spans: [Range<usize>; 16] = std::array::from_fn(|_| 0..0);
        spans[0] = header;
        spans[1] = dfd;
        spans[2] = kvd;
        spans[3] = sgd;
        let mut rgba_bytes = 0usize;
        for l in 0..levels {
            let at = 80 + l as usize * 24;
            let r = range(u64_at(bytes, at)?, u64_at(bytes, at + 8)?, bytes.len())?;
            ensure!(!r.is_empty(), "empty avatar mip");
            let (w, h) = ((width >> l).max(1), (height >> l).max(1));
            rgba_bytes = rgba_bytes
                .checked_add(w as usize * h as usize * 4)
                .context("avatar mip byte overflow")?;
            let uncompressed = u64_at(bytes, at + 16)?;
            if uastc {
                let want = u64::from(w.div_ceil(4)) * u64::from(h.div_ceil(4)) * 16;
                ensure!(
                    uncompressed == want,
                    "UASTC mip inflation size disagrees with dimensions"
                );
                source_zstd_frame(&bytes[r.clone()], want)?;
            } else {
                ensure!(uncompressed == 0, "unexpected BasisLZ inflation size");
            }
            spans[4 + l as usize] = r;
        }
        spans.sort_unstable_by_key(|r| r.start);
        let mut end = 0;
        for r in spans.iter().filter(|r| !r.is_empty()) {
            ensure!(r.start >= end, "overlapping avatar KTX2 regions");
            end = r.end;
        }
        ensure!(
            rgba_bytes <= MAX_TEXTURE_BYTES,
            "avatar decoded texture budget"
        );
        Ok(Self {
            width,
            height,
            levels,
            space,
            rgba_bytes,
        })
    }
}
impl Texture {
    pub fn decode(bytes: &[u8], space: TextureSpace) -> Result<Self> {
        let info = TextureInfo::inspect(bytes, space)?;
        let codec = basisu::Transcoder::new(bytes)
            .map_err(|e| anyhow::anyhow!("avatar Basis header: {e:?}"))?;
        ensure!(
            codec.level_count() == info.levels,
            "avatar Basis mip count disagrees"
        );
        let mut levels = Vec::with_capacity(info.levels as usize);
        for l in 0..info.levels {
            let (w, h) = ((info.width >> l).max(1), (info.height >> l).max(1));
            let dims = codec
                .image_level_info(l)
                .map_err(|e| anyhow::anyhow!("avatar Basis dimensions: {e:?}"))?;
            ensure!(
                dims.width == w && dims.height == h,
                "avatar Basis mip dimensions disagree"
            );
            let rgba = codec
                .transcode(l, basisu::TargetFormat::Rgba32, basisu::DecodeFlags::NONE)
                .map_err(|e| anyhow::anyhow!("avatar Basis mip: {e:?}"))?;
            ensure!(
                rgba.len() == w as usize * h as usize * 4,
                "avatar Basis RGBA length disagrees"
            );
            levels.push(Mip {
                width: w,
                height: h,
                rgba,
            });
        }
        Ok(Self { space, levels })
    }
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(|l| l.rgba.len()).sum()
    }
}
