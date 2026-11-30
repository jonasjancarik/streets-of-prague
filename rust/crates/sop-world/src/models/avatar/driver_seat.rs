//! Source SeatedDrivers.put/putAt pelvis fit, not a guessed walking origin.
use super::placement::matrix_valid;
use crate::models::{HatchFittings, decoder};
use anyhow::{Context as _, Result, ensure};
use glam::{DMat4, DVec3};
const DONORS: [&str; 3] = ["seated_driver_0", "seated_driver_1", "seated_driver_police"];
/// Actual source donor mesh bounds. Geometry is not retained or substituted for
/// the detailed avatar; the source car seat scale is defined by these bounds.
#[derive(Clone, Copy, Debug)]
pub struct AvatarDriverSeats {
    heights: [f64; 3],
}
impl AvatarDriverSeats {
    pub fn prepare(car_drivers_glb: &[u8]) -> Result<Self> {
        ensure!(
            car_drivers_glb.len() <= 1024 * 1024,
            "source driver fit asset exceeds bound"
        );
        let doc = decoder::load(car_drivers_glb)?;
        ensure!(
            doc.nodes().count() == 3
                && doc.meshes().count() == 3
                && doc.skins().count() == 0
                && doc.animations().count() == 0,
            "unsupported source driver fit asset"
        );
        let mut heights = [0.; 3];
        for (i, name) in DONORS.iter().enumerate() {
            let node = doc
                .nodes()
                .find(|n| n.name() == Some(name))
                .context("source driver donor missing")?;
            let mesh = node.mesh().context("source donor is not a mesh")?;
            ensure!(
                mesh.primitives().count() == 1,
                "source donor has multiple primitive meshes"
            );
            let primitive = mesh.primitives().next().unwrap();
            let position = primitive
                .get(&gltf::Semantic::Positions)
                .context("source driver position missing")?;
            ensure!(
                position.count() > 0
                    && position.count() <= 65536
                    && position.data_type() == gltf::accessor::DataType::F32
                    && position.dimensions() == gltf::accessor::Dimensions::Vec3
                    && !position.normalized()
                    && position.sparse().is_none()
                    && primitive.get(&gltf::Semantic::Colors(0)).is_some(),
                "unsupported source donor geometry"
            );
            let reader = primitive.reader(|_| Some(doc.bin()));
            let positions = reader
                .read_positions()
                .context("source donor position buffer missing")?;
            let mut height = f64::NEG_INFINITY;
            for p in positions {
                ensure!(
                    p.iter().all(|v| v.is_finite()),
                    "nonfinite source donor position"
                );
                height = height.max(f64::from(p[1]));
            }
            ensure!(
                height > 0. && height <= 4.,
                "invalid source donor seated height"
            );
            heights[i] = height;
        }
        Ok(Self { heights })
    }
    pub fn heights(&self) -> [f64; 3] {
        self.heights
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
    }
    /// Source passengerCabin SeatedDrivers.put layout mapping. Variant is the
    /// source registration/donor selector, not the detailed avatar catalogue.
    pub fn seat(
        &self,
        fit: &HatchFittings,
        variant: u32,
        officer: bool,
        car_root: DMat4,
        dent: Option<[f64; 2]>,
    ) -> Result<DMat4> {
        let l = &fit.cabin_layout;
        ensure!(
            l.len() >= 11 && l.iter().all(|v| v.is_finite()),
            "source cabin layout missing"
        );
        self.put_at(
            [l[9] - 0.14, l[3] + 0.205, -l[10], l[5]],
            variant,
            officer,
            car_root,
            dent,
        )
    }
    /// x, pelvis, z, roof from actual cabin/driverSeat metadata. Optional dent
    /// is the source-computed [inward displacement, retained height share].
    /// This helper never creates or advances damage state.
    pub fn put_at(
        &self,
        seat: [f64; 4],
        variant: u32,
        officer: bool,
        car_root: DMat4,
        dent: Option<[f64; 2]>,
    ) -> Result<DMat4> {
        ensure!(
            matrix_valid(car_root) && seat.iter().all(|v| v.is_finite()),
            "invalid source driver seat root/inputs"
        );
        let [inward, keep] = dent.unwrap_or([0., 1.]);
        ensure!(
            inward.is_finite() && inward >= 0. && keep.is_finite() && keep > 0. && keep <= 1.,
            "invalid source driver dent clearance"
        );
        let index = if officer { 2 } else { (variant % 2) as usize };
        let [x, pelvis, z, roof] = seat;
        let size = ((roof - 0.115 - pelvis) / self.heights[index]).min(1.01) * keep;
        ensure!(
            size.is_finite() && size > 0.,
            "source driver has no positive cabin clearance"
        );
        let sign = if z == 0. { z } else { z.signum() };
        let local = DMat4::from_scale_rotation_translation(
            DVec3::splat(size),
            glam::DQuat::IDENTITY,
            DVec3::new(x, pelvis * keep, z - sign * inward.min(z.abs())),
        );
        let world = car_root * local;
        ensure!(matrix_valid(world), "invalid source driver fitted matrix");
        Ok(world)
    }
}
