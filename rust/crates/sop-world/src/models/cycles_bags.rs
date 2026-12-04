//! Separate authentic Source boxGeometry bank. No placement or simulation.
use super::{BagMesh, Error};
use crate::{asset_hash::sha256, models::cycles::u32_at};
#[path = "cycles_bags_descriptor.rs"]
mod descriptor;
pub(super) const ENCODED: &[u8] = include_bytes!("../../../../assets/bag-pictures-v1.bin");
const BYTES: usize = 18_068;
const SOURCES: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagPose {
    Ground,
    Foot,
}

pub(super) fn prepare(
    bytes: &[u8],
    legacy: &[BagMesh; 3],
    cancel: &mut impl FnMut() -> bool,
) -> Result<[BagMesh; 5], Error> {
    if cancel() {
        return Err(Error::Cancelled);
    }
    if bytes.len() != BYTES || sha256(bytes) != descriptor::HASH {
        return Err(Error::Provenance);
    }
    if bytes.get(..8) != Some(b"SOPBAG01")
        || u32_at(bytes, 8)? != 1
        || u32_at(bytes, 12)? != 8
        || u32_at(bytes, 16)? != SOURCES as u32
    {
        return Err(Error::Invalid("bag picture header"));
    }
    let mut at = 20;
    for source in descriptor::SOURCES {
        if bytes.get(at..at + 32) != Some(source.as_slice()) {
            return Err(Error::Provenance);
        }
        at += 32;
    }
    let mut pictures = std::array::from_fn(|_| BagMesh {
        vertices: [bytemuck::Zeroable::zeroed(); 48],
        indices: [0; 72],
    });
    for slot in 0..8 {
        if cancel() {
            return Err(Error::Cancelled);
        }
        if [
            u32_at(bytes, at)?,
            u32_at(bytes, at + 4)?,
            u32_at(bytes, at + 8)?,
            u32_at(bytes, at + 12)?,
        ] != [slot as u32, 48, 72, 40]
        {
            return Err(Error::Invalid("bag picture layout"));
        }
        at += 16;
        let mut mesh = BagMesh {
            vertices: [bytemuck::Zeroable::zeroed(); 48],
            indices: [0; 72],
        };
        for vertex in &mut mesh.vertices {
            let mut values = [0.; 10];
            for value in &mut values {
                *value = f32::from_bits(u32_at(bytes, at)?);
                at += 4;
            }
            if !values.into_iter().all(f32::is_finite)
                || values[9] != 0.
                || !values[6..9].iter().all(|v| (0. ..=1.).contains(v))
            {
                return Err(Error::Invalid("bag picture attributes"));
            }
            *vertex = super::Vertex {
                position: values[..3].try_into().unwrap(),
                normal: values[3..6].try_into().unwrap(),
                color: values[6..9].try_into().unwrap(),
                painted: values[9],
            };
        }
        for index in &mut mesh.indices {
            *index = u32_at(bytes, at)?;
            at += 4;
            if *index >= 48 {
                return Err(Error::Invalid("bag picture index"));
            }
        }
        if slot < 6 && slot % 2 == 0 {
            let old = &legacy[slot / 2];
            if bytemuck::cast_slice::<_, u8>(&mesh.vertices)
                != bytemuck::cast_slice::<_, u8>(&old.vertices)
                || mesh.indices != old.indices
            {
                return Err(Error::Provenance);
            }
        } else {
            let target = if slot < 6 { slot / 2 } else { slot - 3 };
            pictures[target] = mesh;
        }
    }
    if at + 32 != bytes.len() || sha256(&bytes[..at]) != bytes[at..] {
        return Err(Error::Provenance);
    }
    if cancel() {
        return Err(Error::Cancelled);
    }
    Ok(pictures)
}

// The bank is static and authenticated in full before reading the Orange Foot
// colours. Source boxGeometry changes only its anchor/lean between these poses;
// the canonical Pink cycle page already supplies those exact fitted positions.
pub(super) fn parcel_colours(cancel:&mut impl FnMut()->bool)->Result<[[f32;3];48],Error>{
    if cancel(){return Err(Error::Cancelled)}
    let bytes=ENCODED;
    if bytes.len()!=BYTES||sha256(bytes)!=descriptor::HASH{return Err(Error::Provenance)}
    if bytes.get(..8)!=Some(b"SOPBAG01")||u32_at(bytes,8)?!=1||u32_at(bytes,12)?!=8||u32_at(bytes,16)?!=SOURCES as u32{return Err(Error::Invalid("parcel bank"))}
    for (i,source) in descriptor::SOURCES.iter().enumerate(){if bytes.get(20+i*32..52+i*32)!=Some(source.as_slice()){return Err(Error::Provenance)}}
    if sha256(&bytes[..bytes.len()-32])!=bytes[bytes.len()-32..]{return Err(Error::Provenance)}
    let at=20+SOURCES*32+7*(16+48*40+72*4);
    if [u32_at(bytes,at)?,u32_at(bytes,at+4)?,u32_at(bytes,at+8)?,u32_at(bytes,at+12)?]!=[7,48,72,40]{return Err(Error::Invalid("parcel picture"))}
    let mut colours=[[0.;3];48];
    for (i,colour) in colours.iter_mut().enumerate(){for (j,value) in colour.iter_mut().enumerate(){*value=f32::from_bits(u32_at(bytes,at+16+i*40+24+j*4)?);if !value.is_finite()||!(0. ..=1.).contains(value){return Err(Error::Invalid("parcel colour"))}}}
    if cancel(){return Err(Error::Cancelled)}Ok(colours)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::cycles::{BagColour, Limits, PreparedParts};
    use sop_core::driving::CourierColour;

    #[test]
    fn all_eight_source_pictures_and_legacy_storage_are_authentic() {
        let parts = PreparedParts::prepare().unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../assets/bag-pictures-v1.json"))
                .unwrap();
        let colours = [
            BagColour::Courier(CourierColour::Pink),
            BagColour::Courier(CourierColour::Green),
            BagColour::Courier(CourierColour::Blue),
            BagColour::Parcel,
        ];
        for (c, colour) in colours.into_iter().enumerate() {
            for (p, pose) in [BagPose::Ground, BagPose::Foot].into_iter().enumerate() {
                let mesh = parts.bag_picture(colour, pose);
                let record = &manifest["records"][c * 2 + p];
                assert_eq!(record["colour"], colour.as_str());
                let mut bytes = Vec::new();
                let mut lo = [f32::INFINITY; 3];
                let mut hi = [f32::NEG_INFINITY; 3];
                for v in mesh.vertices() {
                    for axis in 0..3 {
                        lo[axis] = lo[axis].min(v.position[axis]);
                        hi[axis] = hi[axis].max(v.position[axis]);
                    }
                    assert!((v.normal.into_iter().map(|n| n * n).sum::<f32>() - 1.).abs() < 1e-6);
                    assert_eq!(v.painted, 0.);
                    for x in v
                        .position
                        .into_iter()
                        .chain(v.normal)
                        .chain(v.color)
                        .chain([v.painted])
                    {
                        bytes.extend_from_slice(&x.to_le_bytes());
                    }
                }
                for ix in mesh.indices() {
                    bytes.extend_from_slice(&ix.to_le_bytes());
                }
                assert_eq!(
                    sha256(&bytes).map(|v| format!("{v:02x}")).concat(),
                    record["sha256"].as_str().unwrap()
                );
                for (i, bound) in [lo, hi].into_iter().enumerate() {
                    for (axis, x) in bound.into_iter().enumerate() {
                        assert_eq!(f64::from(x), record["bounds"][i][axis].as_f64().unwrap());
                    }
                }
                for &[a, b, c] in mesh.indices().as_chunks::<3>().0 {
                    let a = glam::Vec3::from_array(mesh.vertices()[a as usize].position);
                    let b = glam::Vec3::from_array(mesh.vertices()[b as usize].position);
                    let c = glam::Vec3::from_array(mesh.vertices()[c as usize].position);
                    assert!((b - a).cross(c - a).length_squared() > 1e-8);
                }
            }
        }
        for colour in [
            CourierColour::Pink,
            CourierColour::Green,
            CourierColour::Blue,
        ] {
            assert!(std::ptr::eq(
                parts.bag(colour),
                parts.bag_picture(colour.into(), BagPose::Ground)
            ));
        }
        let clone = parts.clone();
        assert!(std::ptr::eq(
            parts.bag_picture(BagColour::Parcel, BagPose::Foot),
            clone.bag_picture(BagColour::Parcel, BagPose::Foot)
        ));
        drop(parts);
        assert_eq!(
            clone
                .bag_picture(BagColour::Parcel, BagPose::Foot)
                .vertices()
                .len(),
            48
        );
        eprintln!(
            "complete source parts retained bytes={} (8 unique bag meshes +crank)",
            clone.retained_bytes()
        );
    }

    #[test]
    fn added_asset_caps_cancellation_and_corruption_never_publish() {
        for limits in [
            Limits {
                vertices: 407,
                ..Limits::default()
            },
            Limits {
                indices: 611,
                ..Limits::default()
            },
            Limits {
                encoded_bytes: ENCODED.len() + super::super::ENCODED.len() - 1,
                ..Limits::default()
            },
        ] {
            assert!(matches!(
                PreparedParts::prepare_with(limits, &mut || false),
                Err(Error::Limit(_))
            ));
        }
        let parts = PreparedParts::prepare().unwrap();
        for stop in 0..10 {
            let mut calls = 0;
            assert!(matches!(
                prepare(ENCODED, &parts.0.bags, &mut || {
                    calls += 1;
                    calls > stop
                }),
                Err(Error::Cancelled)
            ));
        }
        let mut bad = ENCODED.to_vec();
        bad[500] ^= 1;
        assert!(matches!(
            prepare(&bad, &parts.0.bags, &mut || false),
            Err(Error::Provenance)
        ));
        assert!(matches!(
            prepare(&ENCODED[..ENCODED.len() - 1], &parts.0.bags, &mut || false),
            Err(Error::Provenance)
        ));
    }
}
