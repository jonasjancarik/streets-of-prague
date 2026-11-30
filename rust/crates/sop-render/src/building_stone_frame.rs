//! Private first-scope ABI. Only captured source matrices/light positions enter;
//! no camera policy, solar anchor or native application producer is inferred.
use anyhow::{Result, ensure};
use bytemuck::{Pod, Zeroable};
pub const HOT_BYTES: usize = 160;
pub const TRANSFORM_BYTES: usize = 320;
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct StoneTransforms {
    projection: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    sun_position: [f32; 4],
    sun_target: [f32; 4],
    model: [[f32; 4]; 4],
    geometry_normal: [[f32; 4]; 3],
    relief_normal: [[f32; 4]; 3],
}
const _: () = assert!(std::mem::size_of::<StoneTransforms>() == TRANSFORM_BYTES);
fn matrix<const N: usize>(bytes: &[u8]) -> Result<[[f32; 4]; N]> {
    ensure!(bytes.len() == N * 16, "captured source matrix byte length");
    let a = std::array::from_fn(|c| {
        std::array::from_fn(|r| {
            f32::from_le_bytes(
                bytes[c * 16 + r * 4..c * 16 + r * 4 + 4]
                    .try_into()
                    .unwrap(),
            )
        })
    });
    ensure!(
        a.iter().flatten().all(|v| v.is_finite()),
        "captured source matrix nonfinite"
    );
    Ok(a)
}
fn vector(bytes: &[u8]) -> Result<[f32; 4]> {
    ensure!(
        bytes.len() == 12,
        "captured source light vector byte length"
    );
    let v = [
        f32::from_le_bytes(bytes[0..4].try_into().unwrap()),
        f32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        f32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        0.,
    ];
    ensure!(
        v.iter().all(|v| v.is_finite()),
        "captured source light vector nonfinite"
    );
    Ok(v)
}
impl StoneTransforms {
    /// Raw packed fields, preserving signed zeros that ordinary JSON numbers lose.
    pub fn captured(
        projection: &[u8],
        view: &[u8],
        sun_position: &[u8],
        sun_target: &[u8],
        model: &[u8],
        geometry_normal: &[u8],
        relief_normal: &[u8],
    ) -> Result<Self> {
        let s = Self {
            projection: matrix(projection)?,
            view: matrix(view)?,
            sun_position: vector(sun_position)?,
            sun_target: vector(sun_target)?,
            model: matrix(model)?,
            geometry_normal: matrix(geometry_normal)?,
            relief_normal: matrix(relief_normal)?,
        };
        s.validate()?;
        Ok(s)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            bytemuck::cast_slice::<_, f32>(&self.bytes())
                .iter()
                .all(|x| x.is_finite()),
            "stone transform nonfinite"
        );
        let identity4 = glam::Mat4::IDENTITY.to_cols_array_2d();
        let identity3 = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
        ensure!(
            self.model == identity4
                && self.geometry_normal == identity3
                && self.relief_normal == identity3,
            "stone first profile requires source identity object transforms"
        );
        ensure!(
            self.sun_position[3] == 0. && self.sun_target[3] == 0.,
            "stone light padding"
        );
        let d =
            glam::Vec3::from_slice(&self.sun_position) - glam::Vec3::from_slice(&self.sun_target);
        ensure!(
            d.is_finite() && d.length_squared() > 1e-12,
            "source sun direction degenerates"
        );
        let p = glam::Mat4::from_cols_array_2d(&self.projection);
        let v = glam::Mat4::from_cols_array_2d(&self.view);
        ensure!(
            p.determinant().is_finite()
                && p.determinant() != 0.
                && v.determinant().is_finite()
                && v.determinant() != 0.,
            "captured source transform degenerates"
        );
        Ok(())
    }
    pub fn bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
    pub fn hot_bytes(&self) -> &[u8] {
        &self.bytes()[..HOT_BYTES]
    }
}
