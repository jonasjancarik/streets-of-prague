//! Cold partitions over all sixteen unchanged authentic Bike/Moto frame/box arrays.
use super::*;
#[path = "cycles_ridden_wheels_v3_descriptor.rs"]
mod descriptor;
const ENCODED: &[u8] = include_bytes!("../../../../assets/cycle-wheels-v3.bin.gz");
pub struct RiddenWheels {
    source: PreparedCycles,
    parts: wheels::Wheels<16>,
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
            b"SOPCYW03",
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
        (part < 3).then(|| self.parts.slot_indices(if key.courier==Some(BagColour::Parcel){2+usize::from(key.kind==Kind::Moto)*8+usize::from(key.detail==Detail::Fitted)}else{key.slot()}, part))
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.parts.bytes()
    }
}

pub(super) fn geometry(kind:Kind)->[f64;3]{descriptor::WHEEL_GEOMETRY[usize::from(kind==Kind::Moto)]}
