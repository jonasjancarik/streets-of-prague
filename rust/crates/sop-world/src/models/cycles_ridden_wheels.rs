//! Cold partitions over all eight unchanged authentic Bike frame/box arrays.
use super::*;
#[path = "cycles_ridden_wheels_descriptor.rs"]
mod descriptor;
const ENCODED: &[u8] = include_bytes!("../../../../assets/bike-wheels-v2.bin.gz");
pub struct RiddenWheels {
    source: PreparedCycles,
    parts: wheels::Wheels<8>,
}
impl RiddenWheels {
    pub fn prepare(source: &PreparedCycles) -> Result<Self, Error> {
        let parts = wheels::Wheels::prepare_authenticated(
            source.meshes(),
            &mut || false,
            ENCODED,
            descriptor::DECODED_BYTES,
            descriptor::ENCODED_SHA256,
            descriptor::DECODED_SHA256,
            &descriptor::GEOMETRY_SHA256,
            b"SOPCYW02",
            64 * 1024,
        )?;
        Ok(Self {
            source: source.clone(),
            parts,
        })
    }
    pub fn owns(&self, source: &PreparedCycles) -> bool {
        Arc::ptr_eq(&self.source.0, &source.0)
    }
    pub fn indices(&self, key: Key, part: usize) -> Option<&[u32]> {
        (key.kind == Kind::Bike && part < 3).then(|| self.parts.slot_indices(key.slot(), part))
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.parts.bytes()
    }
}
