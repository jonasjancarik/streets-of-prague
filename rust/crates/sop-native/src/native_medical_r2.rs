//! Bounded actually-near Medic skin caches. All global crew keep policy/lease;
//! only this explicit16-person finite envelope owns current skinned bounds.
use crate::native_medical::{R2Skin, State};
use crate::native_motion;
use crate::native_physics::actors::{Inputs, Key, Primitive, Snapshot};
use anyhow::{Result, ensure};
use sop_core::{play::Ground, presentation};
impl State {
    #[cfg(feature = "rapier-physics")]
    pub fn consume_retirements(
        &mut self,
        physics: &mut crate::native_physics_main::State,
        motion: &mut native_motion::NativeMotion,
        epoch: u64,
    ) -> anyhow::Result<()> {
        for slot in &mut self.retired {
            let Some(id) = *slot else { continue };
            physics.retire_r2_car(epoch, Some(id))?;
            motion.retire_external_body(native_motion::Key::City(id));
            *slot = None;
        }
        Ok(())
    }

    pub fn append_r2(
        &mut self,
        input: &mut Inputs,
        finite: &crate::native_ridden_host::Plan,
        near: &impl Fn(f64, f64, f64) -> bool,
        ground: &impl Ground,
        support:&mut Option<crate::native_physics::driver::AdmissionSupport>,
    ) -> Result<Option<&'static str>> {
        let mut ids = [None; 16];
        let mut used = 0;
        // Count the COMPLETE selected union before mutation, never clip crews.
        for medic in &self.crew {
            let p = &medic.policy;
            if near(p.point[0], p.point[1], p.velocity[0].hypot(p.velocity[1])) {
                if used == ids.len() {
                    return Ok(Some("actual_local_medical_people_envelope"));
                }
                if medic.support.height.is_none() || !ground.ready(p.point[0], p.point[1]) {
                    return Ok(Some("actual_medical_person_support"));
                }
                ids[used] = Some(medic.id());
                used += 1;
            }
        }
        self.local_skins.retain(|skin| ids.contains(&Some(skin.id)));
        for medic in self.crew.iter().filter(|m| ids.contains(&Some(m.id()))) {
            let i = if let Some(i) = self.local_skins.iter().position(|s| s.id == medic.id()) {
                i
            } else {
                ensure!(
                    self.local_skins.len() < 16,
                    "medical actual local skin envelope"
                );
                self.local_skins.push(R2Skin {
                    id: medic.id(),
                    cache: None,
                });
                self.local_skins.len() - 1
            };
            let bounds =
                self.scratch
                    .bounds(&self.assets, medic, &mut self.local_skins[i].cache)?;
            let half = std::array::from_fn(|a| (bounds[1][a] - bounds[0][a]) / 2.);
            let offset = std::array::from_fn(|a| (bounds[1][a] + bounds[0][a]) / 2.);
            let p = &medic.policy;
            let matrix = glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(p.heading) * sop_world::models::avatar::avatar_front(),
                glam::DVec3::new(p.point[0], medic.support.height.unwrap(), -p.point[1]),
            )
            .to_cols_array_2d();
            input
                .push(Snapshot {
                    key: Key::ExternalPerson(medic.id()),
                    primitive: Primitive::Box { half, offset },
                    matrix,
                    velocity: [p.velocity[0], 0., -p.velocity[1]],
                    angular_velocity: [0.; 3],
                    mass: 0.,
                })
                .map_err(|e| anyhow::anyhow!("R2 medical selected union: {e:?}"))?;
        }
        for rig in &self.rigs {
            let v = &rig.vehicle;
            if finite.contains(v.id()) || !near(v.car.x, v.car.y, v.car.speed()) {
                continue;
            }
            if let Some(reason) =
                crate::native_physics::actors::legacy_car_consumer(&v.car, false, ground)
                    .map_err(|e| anyhow::anyhow!("R2 medical Source mover: {e:?}"))?
            {
                crate::native_ridden_host::consumer_support(v,reason,support)?;
                return Ok(Some(reason));
            }
            let pose = presentation::car_transform(&v.car, &v.support, ground)
                .map_err(|e| anyhow::anyhow!("R2 medical actual support pose: {e:?}"))?;
            input
                .push(crate::native_r2_host::car_snapshot(
                    native_motion::Key::City(v.id()),
                    &v.car,
                    pose.render_matrix_f64().to_cols_array_2d(),
                    false,
                ))
                .map_err(|e| anyhow::anyhow!("R2 medical body union: {e:?}"))?;
        }
        Ok(None)
    }
    pub fn begin_r2_people(&mut self, input: &Inputs, stamp: (u64, u64)) -> Result<()> {
        let mut ids = [None; 16];
        let mut used = 0;
        for s in input.iter() {
            if let Key::ExternalPerson(id) = s.key
                && self.crew.iter().any(|m| m.id() == id)
            {
                ensure!(
                    used < ids.len() && !ids[..used].contains(&Some(id)),
                    "R2 actual medical witness full IDs"
                );
                ids[used] = Some(id);
                used += 1;
            }
        }
        self.r2_people.begin(stamp, ids)?;
        Ok(())
    }
    pub fn return_far_r2(
        &mut self,
        physics: &mut crate::native_physics_main::State,
        centres: [[f64; 2]; 2],
        ground: &impl Ground,
        epoch: u64,
    ) -> Result<()> {
        for rig in &mut self.rigs {
            let v = &mut rig.vehicle;
            if v.car.external_motion.is_some()
                && centres.into_iter().all(|p| {
                    (v.car.x - p[0]).abs() > 32. + v.car.speed() / 60.
                        || (v.car.y - p[1]).abs() > 32. + v.car.speed() / 60.
                })
                && crate::native_traffic::traffic_footprint_ready(ground, &v.car)
            {
                physics.return_r2_police(epoch, v.id(), &mut v.car, &v.support.view(ground))?;
            }
        }
        Ok(())
    }
}
