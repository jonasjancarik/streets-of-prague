//! Same pure Source carried-bag picture shared by actual hosts.
use anyhow::Result;
use sop_core::{
    play::Game,
    presentation::{ForegroundFrame, ModelId},
};
/// Bags.back is a child of the source walker's unscaled body, not the avatar's
/// size-adjusted Figure mesh or detailed skeleton. The actual extracted root
/// already contains support, jump/fall offsets and the flight harness transform.
pub fn carried_bag_instance(
    game: &Game,
    carried: &sop_core::driving::cycle::bags::Carried,
    frame: &ForegroundFrame,
    actual_life_size: bool,
) -> Result<Option<sop_render::ground_bags::CarriedInstance>> {
    let actor = &frame.actors[0];
    let Some(colour) = carried.back().filter(|_| actor.visible && !game.driving) else {
        return Ok(None);
    };
    anyhow::ensure!(
        actor.model == ModelId::Avatar,
        "carried bag needs the actual walker root"
    );
    let scale = game.walker.base_scale / 1.35;
    anyhow::ensure!(
        scale.is_finite() && scale > 0.,
        "invalid source walker base scale"
    );
    let mut body = actor.transform.render_matrix_f64();
    body.x_axis /= scale;
    body.y_axis /= scale;
    body.z_axis /= scale;
    anyhow::ensure!(body.is_finite(), "nonfinite source walker body");
    body = crate::native_bag_placement::source_unit_matrix(body, actual_life_size)?;
    Ok(Some(sop_render::ground_bags::CarriedInstance {
        colour,
        model: body.as_mat4().to_cols_array_2d(),
    }))
}
