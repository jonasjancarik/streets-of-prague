//! The native leaf atlas and bark, written by assets/trees/leaves.py: red light, green and
//! blue the surface's tilt, alpha the leaf (on bark, a plane tree's smooth bark). Rows are
//! turned so that v runs up, as in the older pictures.
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
use std::io::Cursor;
pub const GPU_BYTES: u64 = 12_582_912;
/// Width and height of the two pictures.
pub const LEAVES: [u32; 2] = [2048, 1024];
pub const BARK: [u32; 2] = [512, 512];
const LEAF_FILE: &[u8] = include_bytes!("../../../../assets/tree-leaves.webp");
const BARK_FILE: &[u8] = include_bytes!("../../../../assets/tree-bark.webp");
pub struct Prepared {
    pub leaves: Vec<u8>,
    pub bark: Vec<u8>,
}
fn decode(raw: &[u8], size: [u32; 2]) -> Result<Vec<u8>> {
    let size = (size[0], size[1]);
    let d = WebPDecoder::new(Cursor::new(raw))?;
    ensure!(
        !d.has_animation()
            && d.dimensions() == size
            && matches!(d.color_type(), ColorType::Rgb8 | ColorType::Rgba8),
        "standing image profile"
    );
    let channels = if d.color_type() == ColorType::Rgb8 {
        3
    } else {
        4
    };
    let mut source = vec![0; size.0 as usize * size.1 as usize * channels];
    d.read_image(&mut source)?;
    let mut result = Vec::new();
    result.try_reserve_exact(size.0 as usize * size.1 as usize * 4)?;
    for row in source.chunks_exact(size.0 as usize * channels).rev() {
        for p in row.chunks_exact(channels) {
            result.extend_from_slice(&[p[0], p[1], p[2], if channels == 4 { p[3] } else { 255 }]);
        }
    }
    Ok(result)
}
impl Prepared {
    pub fn decode() -> Result<Self> {
        Ok(Self {
            leaves: decode(LEAF_FILE, LEAVES)?,
            bark: decode(BARK_FILE, BARK)?,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.leaves.capacity() + self.bark.capacity()
    }
}
