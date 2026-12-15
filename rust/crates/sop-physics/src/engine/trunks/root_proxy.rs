//! Actual Source horizontal post/root contact, never a support surface.
use super::*;
use rapier3d_f64::prelude::{
    ActiveHooks, CoefficientCombineRule, ContactModificationContext, PairFilterContext,
    PhysicsHooks, SolverFlags,
};
const TAG: u128 = (super::super::raycast_vehicle::SOURCE_ROOT_PROXY_TAG as u128) << 64;
pub(super) const SHAPE_BYTES: usize = 128;
pub(crate) fn tag(ground: f64) -> u128 {
    TAG | u128::from(ground.to_bits())
}
// A transit stop is attached to the street even if the terrain sampler
// differs from its deck (stopSign.ts stand). Keep the actual cylinder
// overlap and side-normal tests, without the tree height filter.
pub(crate) const STOP: u128 = TAG | 0x7ff8_0000_0000_5354;
fn ground(c: &Collider) -> Option<f64> {
    ((c.user_data >> 64) == (TAG >> 64)).then(|| f64::from_bits(c.user_data as u64))
}
pub(super) fn cook(
    standing: &sop_world::standing_trees::Prepared,
    ordinal: usize,
) -> Result<Collider, Error> {
    let m = standing
        .instances
        .matrices
        .get(ordinal)
        .ok_or(Error::Invalid)?;
    let crown = DVec3::new(f64::from(m[0]), f64::from(m[1]), f64::from(m[2])).length();
    let radius = standing
        .breakable(ordinal)
        .map_or(0.35 + 0.06 * crown, |r| r.reach);
    let pivot = standing.ground(ordinal).ok_or(Error::Invalid)?;
    if !pivot.is_finite()
        || !radius.is_finite()
        || radius <= 0.
        || !matches!(standing.source_kind(ordinal), Some(1 | 2))
    {
        return Err(Error::ForeignSource);
    }
    Ok(ColliderBuilder::cylinder(2.5, radius)
        .translation(Vector::new(f64::from(m[12]), pivot, f64::from(m[14])))
        .user_data(tag(pivot))
        .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS | ActiveHooks::MODIFY_SOLVER_CONTACTS)
        .friction(0.)
        .friction_combine_rule(CoefficientCombineRule::Min)
        .restitution(0.)
        .build())
}
/// Chassis origins are the authenticated model root (not Rapier COM); four-wheel
/// reference_up is0 and the two-wheel source_reference is its body origin.
/// Props use their actual retained body origin. This filter adds no movement.
pub(crate) struct Hooks;
impl PhysicsHooks for Hooks {
    fn filter_contact_pair(&self, c: &PairFilterContext) -> Option<SolverFlags> {
        let a = &c.colliders[c.collider1];
        let b = &c.colliders[c.collider2];
        let (level, body) = if let Some(g) = ground(a) {
            (g, c.rigid_body2)
        } else if let Some(g) = ground(b) {
            (g, c.rigid_body1)
        } else {
            return Some(SolverFlags::COMPUTE_RIGID_IMPULSES);
        };
        let body = c.bodies.get(body?)?;
        (body.is_dynamic() && (a.user_data == STOP || b.user_data == STOP
            || (level.is_finite() && (body.position().translation.y - level).abs() <= 2.5)))
            .then_some(SolverFlags::COMPUTE_RIGID_IMPULSES)
    }
    fn modify_solver_contacts(&self, c: &mut ContactModificationContext) {
        if (ground(&c.colliders[c.collider1]).is_some()
            || ground(&c.colliders[c.collider2]).is_some())
            && let Some(m) = c.rigid_mut()
        {
            let horizontal = Vector::new(m.normal.x, 0., m.normal.z);
            if m.normal.y.abs() > 0.5 || horizontal.length_squared() <= 1e-20 {
                m.solver_contacts.clear();
            } else {
                // Source post/circle response is horizontal. Even a rounded
                // cylinder-rim normal must never supply suspension/ground.
                *m.normal = horizontal.normalize();
            }
        }
    }
}
