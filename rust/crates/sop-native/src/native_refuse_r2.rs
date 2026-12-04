//! Same primary pool/relevance query and two authentic role skin caches.
//! No draw-cap truncation, new movement owner or second collision solve.
use super::*;
use crate::native_physics::actors::{Inputs, Key as ActorKey, Primitive, Snapshot};
impl State {
    pub fn append_r2(
        &mut self,
        input: &mut Inputs,
        physics: &crate::native_physics_main::State,
        epoch: u64,
        near: &impl Fn(f64, f64, f64) -> bool,
        world: &impl Ground,
    ) -> anyhow::Result<Option<&'static str>> {
        self.r2_needed = None;
        for round in &self.rounds {
            for (policy, member) in round.policy.crew.iter().zip(&round.members) {
                if policy.gone || !policy.walking() {
                    continue;
                }
                let id = member
                    .id()
                    .ok_or_else(|| anyhow::anyhow!("R2 actual walking Dustman lease"))?;
                let speed = policy.velocity[0].hypot(policy.velocity[1]);
                // The shared skin scanner rejects any coordinate outside6m.
                // This same conservative bound queries the complete current
                // car/prop/Walker census before deciding not to scan a skin.
                if !near(policy.point[0], policy.point[1], speed)
                    && !physics.r2_person_unknown_relevant(
                        epoch,
                        id,
                        policy.point,
                        6. + speed * crate::native_physics::DT,
                    )?
                {
                    continue;
                }
                let Some(height) = member.support.height.filter(|h| h.is_finite()) else {
                    self.r2_needed = Some(policy.point);
                    return Ok(Some("actual_refuse_person_support"));
                };
                if !world.ready(policy.point[0], policy.point[1]) {
                    self.r2_needed = Some(policy.point);
                    return Ok(Some("actual_refuse_person_support"));
                }
                let role = policy.logical_id as usize % 2;
                let bounds =
                    self.scratch
                        .bounds(&self.assets, policy, height, &mut self.skins[role])?;
                let half = std::array::from_fn(|a| (bounds[1][a] - bounds[0][a]) / 2.);
                let offset = std::array::from_fn(|a| (bounds[1][a] + bounds[0][a]) / 2.);
                let matrix = glam::DMat4::from_rotation_translation(
                    glam::DQuat::from_rotation_y(policy.heading)
                        * sop_world::models::avatar::avatar_front(),
                    glam::dvec3(policy.point[0], height, -policy.point[1]),
                )
                .to_cols_array_2d();
                let candidate = Snapshot {
                    key: ActorKey::ExternalPerson(id),
                    primitive: Primitive::Box { half, offset },
                    matrix,
                    velocity: [policy.velocity[0], 0., -policy.velocity[1]],
                    angular_velocity: [0.; 3],
                    mass: 0.,
                };
                if !near(policy.point[0], policy.point[1], speed)
                    && !physics.r2_person_proxy_relevant(epoch, &candidate)?
                {
                    continue;
                }
                input.push_primary(candidate, &self.ids).map_err(|e| {
                    anyhow::anyhow!("R2 actual shared-primary Dustman union: {e:?}")
                })?;
            }
        }
        Ok(None)
    }
    pub fn begin_r2_people(
        &mut self,
        stamp: (u64, u64),
        selected: &dyn Fn(CityActorId) -> bool,
    ) -> Result<(), NetworkError> {
        let mut ids = [None; 1024];
        let mut len = 0;
        for person in self.people() {
            if selected(person.id) {
                if len == ids.len() {
                    return Err(NetworkError::Limit("actual shared-primary Dustman witness"));
                }
                ids[len] = Some(person.id);
                len += 1;
            }
        }
        self.rigid.begin(stamp, ids)
    }
}
