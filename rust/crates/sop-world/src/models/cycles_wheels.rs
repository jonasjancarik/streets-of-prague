//! Semantic wheel indices over the unchanged authenticated source frame arrays.
use super::{Detail, Error, Mesh, sha256};
use flate2::read::GzDecoder;
use std::io::Read;
#[path = "cycles_wheels_descriptor.rs"]
mod descriptor;
const ENCODED: &[u8] = include_bytes!("../../../../assets/bike-wheels-v1.bin.gz");
pub(super) struct Wheels {
    indices: [[Vec<u32>; 3]; 2],
}
impl Wheels {
    pub fn prepare(meshes: &[Mesh], cancel: &mut impl FnMut() -> bool) -> Result<Self, Error> {
        if descriptor::DECODED_BYTES > 16 * 1024 || sha256(ENCODED) != descriptor::ENCODED_SHA256 {
            return Err(Error::Provenance);
        }
        let mut raw = Vec::with_capacity(descriptor::DECODED_BYTES + 1);
        GzDecoder::new(ENCODED)
            .take((descriptor::DECODED_BYTES + 1) as u64)
            .read_to_end(&mut raw)
            .map_err(|_| Error::Invalid("wheel gzip"))?;
        if raw.len() != descriptor::DECODED_BYTES
            || sha256(&raw) != descriptor::DECODED_SHA256
            || &raw[..8] != b"SOPCYW01"
        {
            return Err(Error::Provenance);
        }
        let mut at = 8;
        let mut result = Self {
            indices: std::array::from_fn(|_| std::array::from_fn(|_| Vec::new())),
        };
        for (detail, m) in meshes.iter().take(2).enumerate() {
            if cancel() {
                return Err(Error::Cancelled);
            }
            let n = super::u32_at(&raw, at)? as usize;
            at += 4;
            if sha256(bytemuck::cast_slice(&m.vertices))!=descriptor::GEOMETRY_SHA256[detail][0]||sha256(bytemuck::cast_slice(&m.indices))!=descriptor::GEOMETRY_SHA256[detail][1]{return Err(Error::Provenance);}
            if n != m.vertices.len() {
                return Err(Error::Provenance);
            }
            let tags = raw.get(at..at + n).ok_or(Error::Invalid("wheel tags"))?;
            at += n;
            let mut count = [0; 3];
            for t in m.indices.as_chunks::<3>().0 {
                let tag = tags[t[0] as usize];
                if tag > 2 || t.iter().any(|&i| tags[i as usize] != tag) {
                    return Err(Error::Invalid("wheel semantic triangle"));
                }
                count[tag as usize] += 3;
            }
            if count.contains(&0) {
                return Err(Error::Invalid("wheel part absent"));
            }
            for (p, &n) in result.indices[detail].iter_mut().zip(&count) {
                *p = Vec::with_capacity(n);
            }
            for t in m.indices.as_chunks::<3>().0 {
                result.indices[detail][tags[t[0] as usize] as usize].extend_from_slice(t);
            }
        }
        if at != raw.len() {
            return Err(Error::Invalid("wheel trailing"));
        }
        Ok(result)
    }
    pub fn indices(&self, detail: Detail, part: usize) -> &[u32] {
        &self.indices[usize::from(detail == Detail::Fitted)][part]
    }
    pub fn bytes(&self) -> usize {
        self.indices
            .iter()
            .flatten()
            .map(|v| v.capacity() * 4)
            .sum()
    }
}
