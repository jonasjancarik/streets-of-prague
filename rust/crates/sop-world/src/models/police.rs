//! Actual Source prepareStreetCar pre-formed police pages, all four livery/RAM
//! branches. This bank does not claim formed-car finishes, beacon or render ready.
use super::{
    ModelIdentity,
    near_traffic::{Body, PreparedNearTraffic},
};
use anyhow::{Result, ensure};
use sop_core::police::BodyKey;
use std::io::Read;
const ENCODED: &[u8] = include_bytes!("../../../../assets/police-near-v1.bin.gz");
const DECODED: usize = 4_495_273;
pub struct PreparedPolice {
    near: PreparedNearTraffic,
}
impl PreparedPolice {
    pub fn prepare(cars_glb: &[u8]) -> Result<Self> {
        let mut decoded = Vec::new();
        decoded.try_reserve_exact(DECODED)?;
        flate2::read::GzDecoder::new(ENCODED)
            .take(DECODED as u64 + 1)
            .read_to_end(&mut decoded)?;
        ensure!(
            decoded.len() == DECODED,
            "source Police bank decoded length"
        );
        let near = PreparedNearTraffic::decode_police(&decoded, cars_glb)?;
        ensure!(near.bodies().len() == 4, "source Police catalogue");
        Ok(Self { near })
    }
    pub fn get(&self, key: BodyKey) -> &Body {
        &self.near.bodies()[key.slot()]
    }
    pub fn bodies(&self)->&[Body] {self.near.bodies()}
    pub fn bytes(&self)->usize {self.near.bodies().iter().map(Body::bytes).sum()}
    pub fn identity(&self) -> ModelIdentity {
        self.near.identity()
    }
    pub fn owns(&self, id: &ModelIdentity) -> bool {
        self.near.owns(id)
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() - std::mem::size_of::<PreparedNearTraffic>()
            + self.near.retained_bytes()
    }
    pub fn encoded_bytes() -> usize {
        ENCODED.len()
    }
    pub fn staging_bound() -> usize {
        2 * DECODED + super::near_traffic::MAX_RETAINED_BYTES
    }
}
