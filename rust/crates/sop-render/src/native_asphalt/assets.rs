//! Canonical Source scan decode on existing Render image dependency, cold worker only.
use crate::canonical_hash::sha256;
use anyhow::{Result, ensure};
use image::{ColorType, ImageDecoder, codecs::webp::WebPDecoder};
pub use sop_world::models::ground_asphalt::{
    GPU_BYTES, GRIT_SHA256, LEVELS, PREPARATION_BYTES, PRODUCER_SHA256, SCAN_BYTES,
    SCAN_ENCODED_BYTES, SCAN_SHA256, SOURCE_SHA256, WIDTH,
};
use std::{io::Cursor, mem::size_of};
/// Every channel of the second sheet is in use.
pub const GRIT_BYTES: usize = SCAN_BYTES;
/// A lawn from above (assets/ground/lawn.py), in the channels the road leaves free.
const TURF: &[u8] = include_bytes!("../../../../assets/lawn-turf.webp");
const PLANTS: &[u8] = include_bytes!("../../../../assets/lawn-plants.webp");
const COVER: &[u8] = include_bytes!("../../../../assets/lawn-cover.webp");
/// The scan with the turf as its alpha; the grit with the lawn's plants and where they are.
pub struct Prepared {
    scan: Vec<u8>,
    grit: Vec<u8>,
}
fn picture(bytes: &[u8]) -> Result<Vec<u8>> {
    let decoder = WebPDecoder::new(Cursor::new(bytes))?;
    ensure!(
        !decoder.has_animation()
            && decoder.dimensions() == (WIDTH, WIDTH)
            && decoder.color_type() == ColorType::Rgb8,
        "asphalt scan RGB profile"
    );
    let mut rgb = vec![0; WIDTH as usize * WIDTH as usize * 3];
    decoder.read_image(&mut rgb)?;
    Ok(rgb)
}
/// A grey picture into one channel.
fn lay(sheet: &mut [u8], channel: usize, bytes: &[u8]) -> Result<()> {
    let grey = picture(bytes)?;
    for (p, g) in sheet.as_chunks_mut::<4>().0.iter_mut().zip(grey.as_chunks::<3>().0) {
        p[channel] = g[1];
    }
    Ok(())
}
impl Prepared {
    pub fn validate_encoded(bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() == SCAN_ENCODED_BYTES && sha256(bytes) == SCAN_SHA256,
            "canonical asphalt scan length/SHA"
        );
        Ok(())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        Self::validate_encoded(bytes)?;
        let grit = sop_world::models::ground_asphalt::Prepared::embedded()?;
        let rgb = picture(bytes)?;
        let mut scan = Vec::new();
        scan.try_reserve_exact(SCAN_BYTES)?;
        // TextureLoader flipY=true; GRIT DataTexture flipY=false; no color conversion.
        for row in rgb.as_chunks::<{ WIDTH as usize * 3 }>().0.iter().rev() {
            for p in row.as_chunks::<3>().0 {
                scan.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        drop(rgb);
        lay(&mut scan, 3, TURF)?;
        let mut both = Vec::new();
        both.try_reserve_exact(GRIT_BYTES)?;
        both.extend(grit.grit().as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[1], 0, 0]));
        drop(grit);
        lay(&mut both, 2, PLANTS)?;
        lay(&mut both, 3, COVER)?;
        Ok(Self { scan, grit: both })
    }
    pub fn scan(&self) -> &[u8] {
        &self.scan
    }
    pub fn grit(&self) -> &[u8] {
        &self.grit
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.scan.capacity() + self.grit.capacity()
    }
}
