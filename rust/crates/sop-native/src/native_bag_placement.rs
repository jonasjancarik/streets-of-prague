//! Deliberate native accessory adaptation for an actually life-size picture.
//! Source bag vertices bake the overhead SCALE but plain Lambert never clamps
//! them with FIGURE_SIZE. Preserve the bank and convert units at its rigid root.
use glam::{DMat4, DVec3};

/// Source FIGURE_SIZE=1 / legacy SCALE=1.35, not a fitted visual offset.
pub const BAG_SCALE: f64 = 1. / 1.35;
pub const fn scale(actual_life_size: bool) -> f64 {
    if actual_life_size { BAG_SCALE } else { 1. }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidBody,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bag placement requires the unscaled proper rigid source body")
    }
}
impl std::error::Error for Error {}

/// Apply to BOTH Ground and Foot with the same actual presentation proof. False
/// preserves literal Source overhead/simple fallback. Input is the original
/// T(support/jump/sink)*R body; already adapted matrices refuse double scaling.
/// No translation, rotation, local attachment, geometry or gameplay is changed.
pub fn source_unit_matrix(body: DMat4, actual_life_size: bool) -> Result<DMat4, Error> {
    let axes = [
        body.x_axis.truncate(),
        body.y_axis.truncate(),
        body.z_axis.truncate(),
    ];
    if !body.is_finite()
        || body.x_axis.w != 0.
        || body.y_axis.w != 0.
        || body.z_axis.w != 0.
        || body.w_axis.w != 1.
        || axes.iter().any(|a| (a.length_squared() - 1.).abs() > 1e-5)
        || axes[0].dot(axes[1]).abs() > 1e-5
        || axes[0].dot(axes[2]).abs() > 1e-5
        || axes[1].dot(axes[2]).abs() > 1e-5
        || (body.determinant() - 1.).abs() > 1e-5
    {
        return Err(Error::InvalidBody);
    }
    Ok(if actual_life_size {
        body * DMat4::from_scale(DVec3::splat(scale(actual_life_size)))
    } else {
        body
    })
}
/// Existing Ground packets are Float32; retain that original translation exactly.
pub fn source_unit_matrix_f32(
    body: [[f32; 4]; 4],
    actual_life_size: bool,
) -> Result<[[f32; 4]; 4], Error> {
    let body = glam::Mat4::from_cols_array_2d(&body).as_dmat4();
    Ok(source_unit_matrix(body, actual_life_size)?
        .as_mat4()
        .to_cols_array_2d())
}
