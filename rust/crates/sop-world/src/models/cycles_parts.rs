//! Actual source dropped courier box meshes and CycleCranks unit box.
use super::{BagColour, Error, Limits, Vertex};
use crate::asset_hash::sha256;
use sop_core::driving::CourierColour;
use std::sync::Arc;
#[path = "cycles_parts_descriptor.rs"]
mod descriptor;
#[path = "cycles_bags.rs"]
mod pictures;
pub use pictures::BagPose;
pub(super) const PARCEL_COLOUR_ENCODED_BYTES:usize=pictures::ENCODED.len();
const ENCODED: &[u8] = include_bytes!("../../../../assets/cycle-parts-v1.bin");
pub struct BagMesh {
    vertices: [Vertex; 48],
    indices: [u32; 72],
}
impl BagMesh {
    pub fn vertices(&self) -> &[Vertex; 48] {
        &self.vertices
    }
    pub fn indices(&self) -> &[u32; 72] {
        &self.indices
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CrankVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}
struct Parts {
    bags: [BagMesh; 3],
    pictures: [BagMesh; 5],
    crank: [CrankVertex; 24],
    indices: [u32; 36],
    colours: [[f32; 3]; 2],
}
/// Immutable geometry/colour resource ownership only. Bags use their own source
/// Lambert material and baked SCALE1.35; no FIGURE_SIZE scaling or collider.
#[derive(Clone)]
pub struct PreparedParts(Arc<Parts>);
impl PreparedParts {
    pub fn prepare() -> Result<Self, Error> {
        Self::prepare_with(Limits::default(), &mut || false)
    }
    pub fn prepare_with(limits: Limits, cancel: &mut impl FnMut() -> bool) -> Result<Self, Error> {
        prepare(ENCODED, limits, cancel)
    }
    pub fn bag(&self, colour: CourierColour) -> &BagMesh {
        &self.0.bags[match colour {
            CourierColour::Pink => 0,
            CourierColour::Green => 1,
            CourierColour::Blue => 2,
        }]
    }
    /// Actual Source ground/foot picture; geometry already contains SCALE1.35.
    /// Existing ground courier meshes share the legacy bag() allocation.
    pub fn bag_picture(&self, colour: BagColour, pose: BagPose) -> &BagMesh {
        match (colour, pose) {
            (BagColour::Courier(colour), BagPose::Ground) => self.bag(colour),
            (BagColour::Courier(CourierColour::Pink), BagPose::Foot) => &self.0.pictures[0],
            (BagColour::Courier(CourierColour::Green), BagPose::Foot) => &self.0.pictures[1],
            (BagColour::Courier(CourierColour::Blue), BagPose::Foot) => &self.0.pictures[2],
            (BagColour::Parcel, BagPose::Ground) => &self.0.pictures[3],
            (BagColour::Parcel, BagPose::Foot) => &self.0.pictures[4],
        }
    }
    pub fn crank_vertices(&self) -> &[CrankVertex; 24] {
        &self.0.crank
    }
    pub fn crank_indices(&self) -> &[u32; 36] {
        &self.0.indices
    }
    /// Actual source InstancedBufferAttribute Float32 colours, metal then rubber.
    pub fn crank_colours(&self) -> &[[f32; 3]; 2] {
        &self.0.colours
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Parts>() + 64
    }
}
pub(super) fn parcel_colours(cancel:&mut impl FnMut()->bool)->Result<[[f32;3];48],Error>{pictures::parcel_colours(cancel)}
fn prepare(
    bytes: &[u8],
    limits: Limits,
    cancel: &mut impl FnMut() -> bool,
) -> Result<PreparedParts, Error> {
    if cancel() {
        return Err(Error::Cancelled);
    }
    // Both immutable encoded banks, final Arc and conservative stack/copy
    // overlap during decoding; no runtime JS or extra picture owner.
    let peak = ENCODED.len()
        + pictures::ENCODED.len()
        + 4 * std::mem::size_of::<Parts>()
        + std::mem::size_of::<BagMesh>()
        + 512;
    if bytes.len() + pictures::ENCODED.len() > limits.encoded_bytes
        || peak > limits.bytes
        || 408 > limits.vertices
        || 612 > limits.indices
        || (bytes.len() + pictures::ENCODED.len()) * 3 + 408 * 20 + 612 * 2 > limits.work
    {
        return Err(Error::Limit("cycle parts"));
    }
    if sha256(bytes) != descriptor::HASH {
        return Err(Error::Provenance);
    }
    if bytes.get(..8) != Some(b"SOPCYP01")
        || super::u32_at(bytes, 8)? != 4
        || super::u32_at(bytes, 12)? != 4
    {
        return Err(Error::Invalid("cycle parts header"));
    }
    let mut at = 16 + 4 * 32;
    let mut bags = std::array::from_fn(|_| BagMesh {
        vertices: [bytemuck::Zeroable::zeroed(); 48],
        indices: [0; 72],
    });
    let mut crank = [bytemuck::Zeroable::zeroed(); 24];
    let mut indices = [0; 36];
    // The fourth file record has a different layout and belongs to the crank
    // arrays, not bags[3]. Keep the source schema order explicit.
    #[allow(clippy::needless_range_loop)]
    for slot in 0..4 {
        if cancel() {
            return Err(Error::Cancelled);
        }
        let (vc, ic, stride) = if slot == 3 {
            (24, 36, 24)
        } else {
            (48, 72, 40)
        };
        if [
            super::u32_at(bytes, at)?,
            super::u32_at(bytes, at + 4)?,
            super::u32_at(bytes, at + 8)?,
            super::u32_at(bytes, at + 12)?,
        ] != [slot as u32, vc as u32, ic as u32, stride as u32]
        {
            return Err(Error::Invalid("cycle part layout"));
        }
        at += 16;
        for i in 0..vc {
            let mut a = [0.; 10];
            for (j, v) in a[..stride / 4].iter_mut().enumerate() {
                *v = f32::from_bits(super::u32_at(bytes, at + j * 4)?);
            }
            if !a.into_iter().all(f32::is_finite) {
                return Err(Error::Invalid("cycle part nonfinite"));
            }
            at += stride;
            if slot == 3 {
                crank[i] = CrankVertex {
                    position: a[..3].try_into().unwrap(),
                    normal: a[3..6].try_into().unwrap(),
                };
            } else {
                bags[slot].vertices[i] = Vertex {
                    position: a[..3].try_into().unwrap(),
                    normal: a[3..6].try_into().unwrap(),
                    color: a[6..9].try_into().unwrap(),
                    painted: a[9],
                };
            }
        }
        for i in 0..ic {
            let index = super::u32_at(bytes, at)?;
            at += 4;
            if index as usize >= vc {
                return Err(Error::Invalid("cycle part index"));
            }
            if slot == 3 {
                indices[i] = index;
            } else {
                bags[slot].indices[i] = index;
            }
        }
    }
    let mut colours = [[0.; 3]; 2];
    for c in colours.iter_mut().flatten() {
        *c = f32::from_bits(super::u32_at(bytes, at)?);
        at += 4;
        if !c.is_finite() {
            return Err(Error::Invalid("cycle crank colour"));
        }
    }
    if at + 32 != bytes.len() || sha256(&bytes[..at]) != bytes[at..] {
        return Err(Error::Provenance);
    }
    if cancel() {
        return Err(Error::Cancelled);
    }
    let pictures = pictures::prepare(pictures::ENCODED, &bags, cancel)?;
    Ok(PreparedParts(Arc::new(Parts {
        bags,
        pictures,
        crank,
        indices,
        colours,
    })))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_source_ground_bag_and_crank_attributes() {
        let p = PreparedParts::prepare().unwrap();
        let m: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../assets/cycle-parts-v1.json"))
                .unwrap();
        for (slot, colour) in [
            CourierColour::Pink,
            CourierColour::Green,
            CourierColour::Blue,
        ]
        .into_iter()
        .enumerate()
        {
            let g = p.bag(colour);
            let mut bytes = Vec::new();
            for v in g.vertices() {
                for a in [
                    v.position.as_slice(),
                    v.normal.as_slice(),
                    v.color.as_slice(),
                    &[v.painted],
                ] {
                    for n in a {
                        bytes.extend_from_slice(&n.to_le_bytes());
                    }
                }
            }
            for i in g.indices() {
                bytes.extend_from_slice(&i.to_le_bytes());
            }
            assert_eq!(
                sha256(&bytes).map(|v| format!("{v:02x}")).concat(),
                m["records"][slot]["sha256"].as_str().unwrap()
            );
        }
        let mut bytes = Vec::new();
        for v in p.crank_vertices() {
            for a in [v.position, v.normal] {
                for n in a {
                    bytes.extend_from_slice(&n.to_le_bytes());
                }
            }
        }
        for i in p.crank_indices() {
            bytes.extend_from_slice(&i.to_le_bytes());
        }
        assert_eq!(
            sha256(&bytes).map(|v| format!("{v:02x}")).concat(),
            m["records"][3]["sha256"].as_str().unwrap()
        );
        for (a, b) in p
            .crank_colours()
            .iter()
            .flatten()
            .zip(m["crankColours"].as_array().unwrap())
        {
            assert_eq!(f64::from(*a), b.as_f64().unwrap());
        }
        let q = p.clone();
        assert!(std::ptr::eq(
            p.bag(CourierColour::Pink),
            q.bag(CourierColour::Pink)
        ));
        drop(p);
        assert_eq!(q.crank_indices().len(), 36);
    }
    #[test]
    fn parts_caps_cancel_and_corrupt_input_do_not_publish() {
        for limits in [
            Limits {
                bytes: 1,
                ..Limits::default()
            },
            Limits {
                work: 1,
                ..Limits::default()
            },
            Limits {
                vertices: 167,
                ..Limits::default()
            },
            Limits {
                indices: 251,
                ..Limits::default()
            },
        ] {
            assert!(matches!(
                PreparedParts::prepare_with(limits, &mut || false),
                Err(Error::Limit(_))
            ));
        }
        for stop in 0..6 {
            let mut n = 0;
            assert!(matches!(
                PreparedParts::prepare_with(Limits::default(), &mut || {
                    n += 1;
                    n > stop
                }),
                Err(Error::Cancelled)
            ));
        }
        let mut b = ENCODED.to_vec();
        b[150] ^= 1;
        assert!(matches!(
            prepare(&b, Limits::default(), &mut || false),
            Err(Error::Provenance)
        ));
    }
}
