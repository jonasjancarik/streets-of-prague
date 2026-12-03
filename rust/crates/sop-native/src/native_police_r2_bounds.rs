//! Actual current Rocketbox skin bounds. No animation or gameplay is advanced.
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3, DVec4};
use sop_world::models::{
    ModelIdentity,
    avatar::{AvatarController, AvatarEvaluator, AvatarPalette, PreparedAvatar},
};
pub(crate) struct Cache {
    owner: ModelIdentity,
    palette: AvatarPalette,
    mesh: [f64; 3],
    bounds: [[f64; 3]; 2],
    pub scans: u64,
    pub vertices: usize,
}
pub(crate) fn bounds(
    cache: &mut Option<Box<Cache>>,
    prepared: &PreparedAvatar,
    controller: &AvatarController,
) -> Result<[[f64; 3]; 2]> {
    // The existing packet constructor authenticates this exact source/evaluator
    // pair without evaluating or advancing an animation.
    let _ = prepared.pose(controller)?;
    evaluator_bounds(cache,prepared,controller.evaluator())
}
pub(crate) fn evaluator_bounds(
    cache:&mut Option<Box<Cache>>,
    prepared:&PreparedAvatar,
    evaluator:&AvatarEvaluator,
)->Result<[[f64;3];2]>{
    let _=prepared.source_evaluator_packet(evaluator)?;
    let source = &prepared.source;
    let mesh = evaluator.globals()[source.rig.mesh]
        .w_axis
        .truncate()
        .to_array();
    if let Some(c) = cache.as_ref()
        && source.owns(&c.owner)
        && c.palette == *evaluator.palette()
        && c.mesh == mesh
    {
        return Ok(c.bounds);
    }
    ensure!(
        !source.vertices.is_empty() && source.vertices.len() <= 16384,
        "R2 officer skin work bound"
    );
    let matrices = evaluator
        .palette()
        .map(|m| DMat4::from_cols_array_2d(&m.map(|c| c.map(f64::from))));
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for v in &source.vertices {
        let p = DVec4::new(
            f64::from(v.position[0]),
            f64::from(v.position[1]),
            f64::from(v.position[2]),
            1.,
        );
        let mut weighted = DVec4::ZERO;
        for i in 0..4 {
            weighted += matrices[v.joints[i] as usize] * p * f64::from(v.weights[i]);
        }
        // Same attached-skin correction as the actual avatar vertex shader.
        let p = weighted.truncate() + DVec3::from_array(mesh) * (1. - weighted.w);
        ensure!(p.is_finite(), "R2 officer finite actual skin");
        lo = lo.min(p);
        hi = hi.max(p);
    }
    ensure!(
        (hi - lo).min_element() > 0.
            && (hi - lo).max_element() <= 6.
            && lo.abs().max_element() <= 6.
            && hi.abs().max_element() <= 6.,
        "R2 officer actual model bounds"
    );
    let result = [lo.to_array(), hi.to_array()];
    if let Some(c) = cache.as_mut() {
        c.owner = source.identity();
        c.palette = *evaluator.palette();
        c.mesh = mesh;
        c.bounds = result;
        c.scans = c
            .scans
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("R2 officer bound sequence"))?;
        c.vertices = source.vertices.len();
    } else {
        *cache = Some(Box::new(Cache {
            owner: source.identity(),
            palette: *evaluator.palette(),
            mesh,
            bounds: result,
            scans: 1,
            vertices: source.vertices.len(),
        }));
    }
    Ok(result)
}
