//! Actual source bench geometry for street and normal overhead views. CPU only.
use super::{ModelIdentity, furniture_solids::{self, Family}};
use crate::{Vertex, asset_hash::sha256};
use anyhow::{Result, ensure};
use flate2::read::GzDecoder;
use std::{io::Read, mem::size_of, sync::Arc};
const ENCODED: &[u8] = include_bytes!("../../../../assets/furniture-benches-v1.bin.gz");
const DECODED: usize = 155960;
const HASH:[u8;32]=[0x72,0x99,0x94,0x5d,0x4d,0x7f,0x11,0x6d,0xd8,0x04,0x4a,0xbc,0x98,0x16,0x16,0x0c,0xf1,0x10,0x86,0x8b,0xa3,0x78,0xc3,0x35,0x48,0xac,0x9c,0xf7,0xef,0xe2,0xbd,0xaa];
pub use super::furniture_bins::OverviewVertex;
pub struct PreparedBenches {
    owner: ModelIdentity,
    bounds: furniture_solids::Bounds,
    street: Vec<Vertex>,
    overview: Vec<OverviewVertex>,
    provenance: serde_json::Value,
}
impl PreparedBenches {
    pub fn prepare() -> Result<Self> {
        Self::decode(ENCODED)
    }
    pub fn decode(encoded: &[u8]) -> Result<Self> {
        ensure!(encoded.len() <= 256 * 1024, "bench geometry encoded cap");
        let mut bytes = Vec::with_capacity(DECODED + 1);
        GzDecoder::new(encoded)
            .take((DECODED + 1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() == DECODED && sha256(&bytes) == HASH,
            "bench canonical source geometry identity"
        );
        ensure!(
            &bytes[..8] == b"SOPBNCH1" && u32::from_le_bytes(bytes[8..12].try_into()?) == 1,
            "bench geometry version"
        );
        let at = 16 + u32::from_le_bytes(bytes[12..16].try_into()?) as usize;
        ensure!(
            at <= 4096 && at + 3252 * 44 + 324 * 36 == bytes.len(),
            "bench geometry layout"
        );
        let provenance: serde_json::Value = serde_json::from_slice(&bytes[16..at])?;
        ensure!(
            provenance["kind"] == 0 && provenance["three_revision"] == "187",
            "bench source family/version"
        );
        let street = bytes[at..at + 3252 * 44]
            .as_chunks::<44>()
            .0
            .iter()
            .map(|b| bytemuck::pod_read_unaligned::<Vertex>(b))
            .collect();
        let overview = bytes[at + 3252 * 44..]
            .as_chunks::<36>()
            .0
            .iter()
            .map(|b| bytemuck::pod_read_unaligned::<OverviewVertex>(b))
            .collect();
        let mut model = Self {
            owner: ModelIdentity(Arc::new(())),
            bounds: Default::default(),
            street,
            overview,
            provenance,
        };
        model.bounds = furniture_solids::measure(&model)?;
        Ok(model)
    }
    pub fn bounds(&self, family: Family, street: bool) -> [[f32; 3]; 2] {
        self.bounds[usize::from(!street)][family as usize]
    }
    pub fn rigid_box(&self, family: Family) -> [[f64; 3]; 2] {
        self.bounds(family, true).map(|p| p.map(f64::from))
    }
    /// Same actual model AABB used by looseFurniture.boxOf, before placement.
    pub fn physical_box(&self) -> [[f64; 3]; 2] {
        let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for v in &self.street {
            for k in 0..3 {
                b[0][k] = b[0][k].min(f64::from(v.position[k]));
                b[1][k] = b[1][k].max(f64::from(v.position[k]));
            }
        }
        b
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
        let a = PreparedBenches::prepare().unwrap();
        let b = PreparedBenches::prepare().unwrap();
        assert_eq!(size_of::<Vertex>(), 44);
        assert_eq!(size_of::<OverviewVertex>(), 36);
        assert_eq!(a.street.len(), 3252);
        assert_eq!(a.overview.len(), 324);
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
        assert_eq!(a.provenance["atlas"]["encoded_bytes"], 219260);
        assert!(PreparedBenches::decode(&ENCODED[..ENCODED.len() - 1]).is_err());
        assert!(PreparedBenches::decode(&vec![0; 256 * 1024 + 1]).is_err());
    }
}
