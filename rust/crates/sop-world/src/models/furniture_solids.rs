//! Source looseFurniture.MAKES subset without castors, spills or kicks.
//! The bench keeps its existing compressed geometry. The companion bank
//! shares its atlas, vertex formats and both view pipelines.
use super::furniture_benches::PreparedBenches;
use crate::{asset_hash::sha256, furniture_placement::Kind};
use anyhow::{Result, ensure};

const BYTES: &[u8; 240624] = include_bytes!("../../../../assets/furniture-street-props-v1.bin");
const SHA: [u8; 32] = [
    0xec, 0x5a, 0xc1, 0xfd, 0x2f, 0x35, 0x0a, 0x28, 0xfc, 0x77, 0xe3, 0x2e, 0x7d, 0x21, 0x3c, 0xa6,
    0x0b, 0xdd, 0x80, 0xaa, 0x41, 0x03, 0x13, 0xdd, 0x20, 0xc0, 0xa1, 0xd3, 0x8c, 0x33, 0x7a, 0x3f,
];
pub const GPU_BYTES: u64 = 151584 + BYTES.len() as u64;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[repr(u8)]
pub enum Family {
    Bench,
    Planter,
    BikeStand,
    ParkingMachine,
    Bollard,
    PostBox,
    Cabinet,
    PosterCase,
}
pub const ALL: [Family; 8] = [
    Family::Bench,
    Family::Planter,
    Family::BikeStand,
    Family::ParkingMachine,
    Family::Bollard,
    Family::PostBox,
    Family::Cabinet,
    Family::PosterCase,
];
const COUNTS: [[usize; 8]; 2] = [
    [3180, 840, 1224, 648, 1080, 312, 540, 324],
    [324, 252, 108, 72, 36, 72, 36, 36],
];
const STREET_BYTES: usize = 218592;

impl Family {
    pub fn from_kind(k: Kind) -> Option<Self> {
        ALL.into_iter().find(|f| f.kind() == k)
    }
    pub fn kind(self) -> Kind {
        match self {
            Self::Bench => Kind::Bench,
            Self::Planter => Kind::Planter,
            Self::BikeStand => Kind::BikeStand,
            Self::ParkingMachine => Kind::ParkingMachine,
            Self::Bollard => Kind::Bollard,
            Self::PostBox => Kind::PostBox,
            Self::Cabinet => Kind::Cabinet,
            Self::PosterCase => Kind::PosterCase,
        }
    }
    /// Kilograms, detachment speed in m/s, damage multiplier.
    pub fn policy(self) -> (f64, f64, f64) {
        match self {
            Self::Bench => (90., 5., 0.15),
            Self::Planter => (700., 3., 0.15),
            Self::BikeStand => (25., 7., 0.25),
            Self::ParkingMachine => (140., 7., 0.35),
            Self::Bollard => (60., 6., 0.3),
            Self::PostBox => (110., 7., 0.35),
            Self::Cabinet => (90., 6., 0.3),
            Self::PosterCase => (45., 4., 0.1),
        }
    }
    pub fn vertices(self, street: bool) -> u32 {
        COUNTS[usize::from(!street)][self as usize] as u32
    }
    pub fn bytes(self, model: &PreparedBenches, street: bool) -> &[u8] {
        if self == Self::Bench {
            return if street {
                bytemuck::cast_slice(model.street())
            } else {
                bytemuck::cast_slice(model.overview())
            };
        }
        let stride = if street { 44 } else { 36 };
        let count = &COUNTS[usize::from(!street)];
        let offset = if street { 0 } else { STREET_BYTES };
        let start = offset + count[1..self as usize].iter().sum::<usize>() * stride;
        &BYTES[start..start + count[self as usize] * stride]
    }
}

pub type Bounds = [[[[f32; 3]; 2]; 8]; 2];
pub(super) fn measure(model: &PreparedBenches) -> Result<Bounds> {
    ensure!(sha256(BYTES) == SHA, "street furniture source identity");
    let mut bounds = [[[[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]]; 8]; 2];
    let mut total = 0;
    for (view, slots) in bounds.iter_mut().enumerate() {
        let street = view == 0;
        let stride = if street { 44 } else { 36 };
        for family in ALL {
            let b = &mut slots[family as usize];
            let bytes = family.bytes(model, street);
            total += bytes.len();
            ensure!(
                bytes.len() == family.vertices(street) as usize * stride,
                "street prop vertex count"
            );
            for v in bytes.chunks_exact(stride) {
                let p = bytemuck::pod_read_unaligned::<[f32; 3]>(&v[..12]);
                for (i, c) in p.into_iter().enumerate() {
                    ensure!(c.is_finite(), "street prop vertex");
                    b[0][i] = b[0][i].min(c);
                    b[1][i] = b[1][i].max(c);
                }
            }
        }
    }
    ensure!(total as u64 == GPU_BYTES, "street prop bank extent");
    Ok(bounds)
}

#[test]
fn every_model_matches_the_source_builder_and_impact_box() {
    let data: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../assets/furniture-street-props-v1.json"
    ))
    .unwrap();
    let m = PreparedBenches::prepare().unwrap();
    for (index, mesh) in data["meshes"].as_array().unwrap().iter().enumerate() {
        let family =
            Family::from_kind(Kind::try_from(mesh["kind"].as_u64().unwrap() as u8).unwrap())
                .unwrap();
        let street = index < 7;
        assert_eq!(mesh["count"], family.vertices(street));
        assert_eq!(
            m.bounds(family, street),
            serde_json::from_value::<[[f32; 3]; 2]>(mesh["bounds"].clone()).unwrap()
        );
        assert!(family.kind().knockable());
    }
    assert_eq!(m.physical_box(), m.rigid_box(Family::Bench));
}
