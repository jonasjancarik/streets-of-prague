//! Actual mapped-bin inputs and model/centre-of-mass conversion. No simulation.
use anyhow::{Context, Result, ensure};
use glam::{DMat4, DQuat, DVec3};
use sop_world::{MapIndex, models::furniture_bins::PreparedBins, native_bins::Receipt};
use std::sync::Arc;

/// Authored gameplay rule inputs from looseFurniture.ts. The new solver owns
/// motion; these are not a claim that the old solver's trajectory is preserved.
pub const MASS: f64 = 25.;
pub const TOUGH: f64 = 2.5;
pub const GIVE: f64 = 0.05;
pub const KICK: f64 = 5.;
/// Authored game rule, deliberately outside the Rapier backend.
pub fn detaches(closing_speed: f64) -> bool {
    closing_speed.is_finite() && closing_speed > TOUGH
}

pub struct Assets {
    source: Arc<PreparedBins>,
    half: DVec3,
    centre: DVec3,
}
impl Assets {
    /// Source boxOf computes its cuboid from the real street geometry, not the
    /// overview mesh or map-placement footprint.
    pub fn prepare(source: Arc<PreparedBins>) -> Result<Self> {
        ensure!(
            !source.street().is_empty(),
            "bin street geometry unavailable"
        );
        let mut min = DVec3::splat(f64::INFINITY);
        let mut max = DVec3::splat(f64::NEG_INFINITY);
        for vertex in source.street() {
            let p = DVec3::from_array(vertex.position.map(f64::from));
            ensure!(p.is_finite(), "bin geometry nonfinite");
            min = min.min(p);
            max = max.max(p);
        }
        let half = (max - min) * 0.5;
        ensure!(
            half.min_element() > 0. && half.max_element() < 5.,
            "bin geometry bounds"
        );
        Ok(Self {
            source,
            half,
            centre: (min + max) * 0.5,
        })
    }
    pub fn owns(&self, source: &PreparedBins) -> bool {
        source.owns(&self.source.identity())
    }
    pub fn half(&self) -> [f64; 3] {
        self.half.to_array()
    }
    pub fn centre(&self) -> [f64; 3] {
        self.centre.to_array()
    }
    pub fn source_bytes(&self) -> usize {
        self.source.retained_bytes()
    }
    pub fn owned_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
    }
    /// A Rapier pose is the cuboid COM; the source instance origin is at its foot.
    pub fn model_pose(&self, centre: [f64; 3], rotation: [f64; 4]) -> Result<[[f64; 4]; 4]> {
        let q = rotation_checked(rotation)?;
        let p = DVec3::from_array(centre);
        ensure!(p.is_finite(), "bin COM nonfinite");
        Ok(DMat4::from_rotation_translation(q, p - q * self.centre).to_cols_array_2d())
    }
}

/// Pins the exact native source receipt. Row identity survives GPU slots and
/// Rapier handle reuse; map/catalogue identity is checked by the scene owner.
pub struct Seed {
    receipt: Arc<Receipt>,
    row: u32,
    centre: DVec3,
    rotation: DQuat,
}
impl Seed {
    pub fn from_receipt(receipt: Arc<Receipt>, row: u32, assets: &Assets) -> Result<Self> {
        let mut found = receipt.instances().iter().filter(|i| i.row == row);
        let item = found
            .next()
            .context("mapped bin row not eligible in receipt")?;
        ensure!(found.next().is_none(), "duplicate mapped bin row");
        let m = DMat4::from_cols_array(&item.matrix.map(f64::from));
        ensure!(
            m.is_finite()
                && m.w_axis.w == 1.
                && m.x_axis.w == 0.
                && m.y_axis.w == 0.
                && m.z_axis.w == 0.,
            "bin source affine pose"
        );
        ensure!(
            m.y_axis == glam::DVec4::Y && m.x_axis.y == 0. && m.z_axis.y == 0.,
            "bin standing source T*Ry required"
        );
        let (scale, rotation, _) = m.to_scale_rotation_translation();
        ensure!(
            (scale - DVec3::ONE).abs().max_element() < 1e-5 && m.determinant() > 0.,
            "bin source rigid pose"
        );
        let rotation = rotation_checked(rotation.to_array())?;
        let centre = m.transform_point3(assets.centre);
        Ok(Self {
            receipt,
            row,
            centre,
            rotation,
        })
    }
    pub fn row(&self) -> u32 {
        self.row
    }
    pub fn receipt(&self) -> &Arc<Receipt> {
        &self.receipt
    }
    pub fn map(&self) -> &Arc<MapIndex> {
        &self.receipt.world().index
    }
    pub fn centre(&self) -> [f64; 3] {
        self.centre.to_array()
    }
    pub fn rotation(&self) -> [f64; 4] {
        self.rotation.to_array()
    }
}
fn rotation_checked(rotation: [f64; 4]) -> Result<DQuat> {
    let q = DQuat::from_array(rotation);
    ensure!(
        q.is_finite() && (q.length_squared() - 1.).abs() < 1e-5,
        "bin rotation not unit/finite"
    );
    Ok(q.normalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_box_and_tilted_model_com_roundtrip() {
        let source = Arc::new(PreparedBins::prepare().unwrap());
        let assets = Assets::prepare(source.clone()).unwrap();
        assert!(assets.owns(&source));
        assert!(!assets.owns(&PreparedBins::prepare().unwrap()));
        assert!(assets.half().into_iter().all(|v| v > 0.));
        let q = DQuat::from_rotation_x(1.2) * DQuat::from_rotation_y(0.7);
        let p = DVec3::new(80.6, 3.2, 214.2);
        let matrix =
            DMat4::from_cols_array_2d(&assets.model_pose(p.to_array(), q.to_array()).unwrap());
        assert!((matrix.transform_point3(assets.centre) - p).length() < 1e-12);
        assert!((matrix.transform_vector3(DVec3::Y) - q * DVec3::Y).length() < 1e-12);
        assert!(assets.model_pose(p.to_array(), [0.; 4]).is_err());
        assert!(assets.model_pose([f64::NAN, 0., 0.], q.to_array()).is_err());
    }
}
