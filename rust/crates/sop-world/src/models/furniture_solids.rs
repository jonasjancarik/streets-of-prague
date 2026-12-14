//! Source looseFurniture.MAKES for the companion bank.
//! The bench keeps its existing compressed geometry. The companion bank
//! shares its atlas, vertex formats and both view pipelines.
use super::furniture_benches::PreparedBenches;
use crate::{asset_hash::sha256, furniture_placement::Kind};
use anyhow::{Result, ensure};

const BYTES: &[u8; 1835952] = include_bytes!("../../../../assets/furniture-street-props-v1.bin");
const SHA: [u8; 32] = [
    0x99, 0x48, 0x3d, 0xc4, 0x81, 0x36, 0xa0, 0x35, 0xb8, 0x43, 0xb9, 0xae, 0x6d, 0x8e, 0x4f, 0xb7,
    0xbb, 0xbe, 0xd8, 0x28, 0x68, 0x0c, 0x98, 0x20, 0x4f, 0xae, 0x9d, 0x0b, 0xb2, 0x1b, 0xdf, 0xb0,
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
    Paper,
    Plastic,
    Cartons,
    Metal,
    Glass,
    ClearGlass,
}
pub const ALL: [Family; 14] = [
    Family::Bench,
    Family::Planter,
    Family::BikeStand,
    Family::ParkingMachine,
    Family::Bollard,
    Family::PostBox,
    Family::Cabinet,
    Family::PosterCase,
    Family::Paper,
    Family::Plastic,
    Family::Cartons,
    Family::Metal,
    Family::Glass,
    Family::ClearGlass,
];
const COUNTS: [[usize; ALL.len()]; 2] = [
    [
        3180, 840, 1224, 648, 1080, 312, 540, 324, 6120, 6120, 6120, 6120, 5712, 5712,
    ],
    [324, 252, 108, 72, 36, 72, 36, 36, 72, 72, 72, 72, 72, 72],
];
const STREET_BYTES: usize = 1798368;

impl Family {
    pub fn castors(self) -> bool {
        matches!(
            self,
            Self::Paper | Self::Plastic | Self::Cartons | Self::Metal
        )
    }
    pub fn bottles(self) -> bool {
        matches!(self, Self::Glass | Self::ClearGlass)
    }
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
            Self::Paper => Kind::Paper,
            Self::Plastic => Kind::Plastic,
            Self::Cartons => Kind::Cartons,
            Self::Metal => Kind::Metal,
            Self::Glass => Kind::Glass,
            Self::ClearGlass => Kind::ClearGlass,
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
            Self::Paper | Self::Plastic | Self::Cartons | Self::Metal => (70., 2., 0.),
            Self::Glass | Self::ClearGlass => (250., 2.5, 0.),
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

pub type Bounds = [[[[f32; 3]; 2]; ALL.len()]; 2];
pub(super) fn measure(model: &PreparedBenches) -> Result<Bounds> {
    ensure!(sha256(BYTES) == SHA, "street furniture source identity");
    let mut bounds = [[[[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]]; ALL.len()]; 2];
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
        let street = index < ALL.len() - 1;
        assert_eq!(mesh["count"], family.vertices(street));
        assert_eq!(
            m.bounds(family, street),
            serde_json::from_value::<[[f32; 3]; 2]>(mesh["bounds"].clone()).unwrap()
        );
        assert!(family.kind().knockable());
    }
    assert_eq!(m.physical_box(), m.rigid_box(Family::Bench));
}
