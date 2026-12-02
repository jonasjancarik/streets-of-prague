//! Semantic wheel indices over the unchanged authenticated source frame arrays.
use super::{Detail, Error, Mesh, sha256};
use flate2::read::GzDecoder;
use std::io::Read;
#[path = "cycles_wheels_descriptor.rs"]
mod descriptor;
const ENCODED: &[u8] = include_bytes!("../../../../assets/bike-wheels-v1.bin.gz");
pub(super) struct Wheels<const N:usize=2> {
    indices: [[Vec<u32>; 3]; N],
}
impl<const N:usize> Wheels<N> {
    pub fn prepare(meshes: &[Mesh], cancel: &mut impl FnMut() -> bool) -> Result<Self, Error> {
        Self::prepare_authenticated(meshes,cancel,ENCODED,descriptor::DECODED_BYTES,descriptor::ENCODED_SHA256,descriptor::DECODED_SHA256,&descriptor::GEOMETRY_SHA256,b"SOPCYW01",16*1024)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_authenticated(meshes:&[Mesh],cancel:&mut impl FnMut()->bool,encoded:&[u8],decoded_bytes:usize,encoded_hash:[u8;32],decoded_hash:[u8;32],geometry_hash:&[[[u8;32];2]],magic:&[u8;8],decoded_limit:usize)->Result<Self,Error>{
        if decoded_bytes>decoded_limit || geometry_hash.len()!=N || sha256(encoded)!=encoded_hash{return Err(Error::Provenance);}
        let mut raw=Vec::with_capacity(decoded_bytes+1);
        GzDecoder::new(encoded).take((decoded_bytes+1)as u64).read_to_end(&mut raw).map_err(|_|Error::Invalid("wheel gzip"))?;
        if raw.len()!=decoded_bytes ||sha256(&raw)!=decoded_hash ||raw.get(..8)!=Some(magic.as_slice()){return Err(Error::Provenance);}
        let mut at = 8;
        let mut result = Self {
            indices: std::array::from_fn(|_| std::array::from_fn(|_| Vec::new())),
        };
        for (detail, m) in meshes.iter().take(N).enumerate() {
            if cancel() {
                return Err(Error::Cancelled);
            }
            let n = super::u32_at(&raw, at)? as usize;
            at += 4;
            if sha256(bytemuck::cast_slice(&m.vertices))!=geometry_hash[detail][0]||sha256(bytemuck::cast_slice(&m.indices))!=geometry_hash[detail][1]{return Err(Error::Provenance);}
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
    pub(super) fn slot_indices(&self,slot:usize,part:usize)->&[u32]{&self.indices[slot][part]}
    pub fn bytes(&self) -> usize {
        self.indices
            .iter()
            .flatten()
            .map(|v| v.capacity() * 4)
            .sum()
    }
}
