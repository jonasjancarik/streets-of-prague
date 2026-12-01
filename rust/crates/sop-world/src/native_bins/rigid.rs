//! Cold eligibility proof for the same mapped row after an authoritative rigid
//! body detaches. Retains the shared catalogue, never the old home World/IR.
use super::*;
pub const MAX_RIGID_BINS: usize = 32;
pub struct RigidSource {
    catalogue: Arc<Catalogue>,
    row: u32,
    tile: TileId,
    digest: [u8; 32],
}
impl RigidSource {
    pub fn from_receipt(receipt: &Receipt, row: u32) -> Result<Self> {
        ensure!(
            Arc::ptr_eq(&receipt.world.index, &receipt.catalogue.index),
            "rigid bin foreign map"
        );
        let mut found = receipt.instances.iter().filter(|i| i.row == row);
        ensure!(
            found.next().is_some() && found.next().is_none(),
            "rigid bin requires exactly one eligible mapped row"
        );
        Ok(Self {
            catalogue: receipt.catalogue.clone(),
            row,
            tile: receipt.tile,
            digest: receipt.source_digest,
        })
    }
    pub fn row(&self) -> u32 {
        self.row
    }
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
    pub fn home(&self) -> TileId {
        self.tile
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn pose(&self, model: [[f64; 4]; 4]) -> Result<RigidPose<'_>> {
        validate(model)?;
        Ok(RigidPose {
            source: self,
            model,
        })
    }
}
#[derive(Clone, Copy)]
pub struct RigidPose<'a> {
    source: &'a RigidSource,
    model: [[f64; 4]; 4],
}
impl RigidPose<'_> {
    pub fn source(&self) -> &RigidSource {
        self.source
    }
    pub fn model(&self) -> [[f64; 4]; 4] {
        self.model
    }
}
fn validate(model: [[f64; 4]; 4]) -> Result<()> {
    let m = glam::DMat4::from_cols_array_2d(&model);
    ensure!(
        m.is_finite()
            && m.x_axis.w == 0.
            && m.y_axis.w == 0.
            && m.z_axis.w == 0.
            && m.w_axis.w == 1.,
        "rigid bin affine matrix"
    );
    ensure!(
        m.w_axis.truncate().abs().max_element() <= 1e6,
        "rigid bin coordinate bounds"
    );
    let axes = [
        m.x_axis.truncate(),
        m.y_axis.truncate(),
        m.z_axis.truncate(),
    ];
    ensure!(
        axes.iter().all(|v| (v.length_squared() - 1.).abs() < 1e-5)
            && axes[0].dot(axes[1]).abs() < 1e-5
            && axes[1].dot(axes[2]).abs() < 1e-5
            && axes[0].dot(axes[2]).abs() < 1e-5
            && (m.determinant() - 1.).abs() < 1e-5,
        "rigid bin proper unscaled rotation required"
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rigid_pose_admits_tilt_and_refuses_scale_shear_reflection_and_nonfinite() {
        let tilt = glam::DMat4::from_rotation_translation(
            glam::DQuat::from_rotation_z(1.2),
            glam::dvec3(80., 2., 206.),
        );
        validate(tilt.to_cols_array_2d()).unwrap();
        for bad in [
            glam::DMat4::from_scale(glam::dvec3(1., 2., 1.)),
            glam::DMat4::from_scale(glam::dvec3(-1., 1., 1.)),
            glam::DMat4::from_translation(glam::DVec3::splat(f64::NAN)),
        ] {
            assert!(validate(bad.to_cols_array_2d()).is_err());
        }
        let mut shear = glam::DMat4::IDENTITY.to_cols_array_2d();
        shear[0][1] = 0.1;
        assert!(validate(shear).is_err());
    }
}
