//! Actual source bin geometry for street and normal overhead views. CPU only.
use super::ModelIdentity;
use crate::{Vertex, asset_hash::sha256};
use anyhow::{Result, ensure};
use flate2::read::GzDecoder;
use std::{io::Read, mem::size_of, sync::Arc};
const ENCODED: &[u8] = include_bytes!("../../../../assets/furniture-bins-v1.bin.gz");
const DECODED: usize = 180228;
const HASH: [u8; 32] = [
    0xe0, 0xcd, 0x77, 0xcf, 0x9b, 0xba, 0x5a, 0x64, 0xa7, 0x37, 0x4d, 0x07, 0x67, 0xcc, 0xce, 0x2a,
    0x8c, 0x67, 0x8e, 0x78, 0x09, 0x27, 0xa3, 0x8f, 0xc3, 0xd7, 0x6f, 0x91, 0xc5, 0x8d, 0x1a, 0xb8,
];
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct OverviewVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}
pub struct PreparedBins {
    owner: ModelIdentity,
    street: Vec<Vertex>,
    overview: Vec<OverviewVertex>,
    provenance: serde_json::Value,
}
impl PreparedBins {
    pub fn prepare() -> Result<Self> {
        Self::decode(ENCODED)
    }
    pub fn decode(encoded: &[u8]) -> Result<Self> {
        ensure!(encoded.len() <= 256 * 1024, "bin geometry encoded cap");
        let mut bytes = Vec::with_capacity(DECODED + 1);
        GzDecoder::new(encoded)
            .take((DECODED + 1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() == DECODED && sha256(&bytes) == HASH,
            "bin canonical source geometry identity"
        );
        ensure!(
            &bytes[..8] == b"SOPBINS1" && u32::from_le_bytes(bytes[8..12].try_into()?) == 1,
            "bin geometry version"
        );
        let at = 16 + u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
        ensure!(
            at <= 4096 && at + 3984 * 44 + 108 * 36 == bytes.len(),
            "bin geometry layout"
        );
        let provenance: serde_json::Value = serde_json::from_slice(&bytes[16..at])?;
        ensure!(
            provenance["kind"] == 1 && provenance["three_revision"] == "187",
            "bin source family/version"
        );
        let street = bytes[at..at + 3984 * 44]
            .as_chunks::<44>()
            .0
            .iter()
            .map(|b| bytemuck::pod_read_unaligned::<Vertex>(b))
            .collect();
        let overview = bytes[at + 3984 * 44..]
            .as_chunks::<36>()
            .0
            .iter()
            .map(|b| bytemuck::pod_read_unaligned::<OverviewVertex>(b))
            .collect();
        Ok(Self {
            owner: ModelIdentity(Arc::new(())),
            street,
            overview,
            provenance,
        })
    }
    pub fn identity(&self) -> ModelIdentity {
        self.owner.clone()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.owner.same_asset(id)
    }
    pub fn street(&self) -> &[Vertex] {
        &self.street
    }
    pub fn overview(&self) -> &[OverviewVertex] {
        &self.overview
    }
    pub fn provenance(&self) -> &serde_json::Value {
        &self.provenance
    }
    /// Includes conservative JSON reservation, excludes encoded static executable bytes.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.street.capacity() * 44 + self.overview.capacity() * 36 + 4096 * 8
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn genuine_source_both_lods_and_uv_owner_are_complete() {
        let a = PreparedBins::prepare().unwrap();
        let b = PreparedBins::prepare().unwrap();
        assert_eq!(size_of::<Vertex>(), 44);
        assert_eq!(size_of::<OverviewVertex>(), 36);
        assert_eq!(a.street.len(), 3984);
        assert_eq!(a.overview.len(), 108);
        assert!(a.owns(&a.identity()) && !a.owns(&b.identity()));
        assert!(a.street.iter().all(|v| {
            v.position
                .into_iter()
                .chain(v.normal)
                .chain(v.color)
                .chain(v.uv)
                .all(f32::is_finite)
        }));
        assert_eq!(a.provenance["atlas"]["color_space"], "srgb");
        assert_eq!(a.provenance["atlas"]["encoded_bytes"], 62696);
        assert!(PreparedBins::decode(&ENCODED[..ENCODED.len() - 1]).is_err());
        assert!(PreparedBins::decode(&vec![0; 256 * 1024 + 1]).is_err());
    }
}
