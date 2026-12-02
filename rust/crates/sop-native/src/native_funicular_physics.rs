//! Four authentic, kinematic-only pieces in the existing fixed Scene. Source
//! owns their schedule; one prepared target is committed at the original phase.
use super::*;
use crate::native_physics::actors::{Inputs, Key, Primitive, RailKey, Snapshot};
#[derive(Default)]
pub(super) struct Clock {
    pub enabled: bool,
    pub committed: Option<f64>,
    pub next: Option<Next>,
    pub needed:Option<([f64;2],[f64;2])>,
}
pub(super) struct Next {
    pub clock: f64,
    pub epoch: u32,
    pub poses: [funicular::Pose;funicular::CARS],
}
impl State {
    pub(crate) fn prepare_physics(
        &mut self,
        clock: f64,
        world: &impl Ground,
        near: &impl Fn(f64, f64, f64) -> bool,
        input: &mut Inputs,
    ) -> Result<Option<&'static str>> {
        self.physics.enabled = true;
        self.physics.next = None;
        self.physics.needed=None;
        let Some(p) = &self.prepared else {
            return Ok(Some("actual_funicular_model_owner"));
        };
        ensure!(self.epoch > 0, "actual funicular map epoch");
        // The real retained arrest prefix has ALREADY advanced Clock. Never
        // advance it again here, including when a readiness hold is retried.
        let mut next = self.owner.clone();
        next.update(&p.metadata.lines, &p.cars, clock, world);
        let mut begin = self.owner.clone();
        let begin_clock=if let Some(clock)=self.physics.committed{clock}else{
            let mut c = sop_core::clock::Clock {
                t: clock,
                linked_time: false,
            };
            c.advance(-crate::native_physics::DT);
            c.t
        };
        // Readiness can arrive while a prefix is held. Refresh support at the
        // SAME committed time so an old invisible pose never deadlocks entry.
        begin.update(&p.metadata.lines,&p.cars,begin_clock,world);
        for id in 0..3 {
            let a = begin.poses[id];
            let b = next.poses[id];
            if !near(a.point[0], a.point[1], 8.)
                && !near(b.point[0], b.point[1], 8.)
                && self.owner.rider != Some(id)
            {
                continue;
            }
            // Actual Source opening/closing can reset a carriage to its end.
            // It is a schedule reposition, not a500m rigid sweep in1/60s.
            let reposition=a.open!=b.open;
            if self.owner.rider==Some(id)&&!b.visible{
                self.physics.needed=Some((p.cars[id].path.at(b.along-8.).point,p.cars[id].path.at(b.along+8.).point));
            }
            if !b.visible || !reposition&&!a.visible {
                return Ok(Some("actual_funicular_swept_support"));
            }
            for part in 0..=usize::from(p.metadata.cars[id].frame.is_some()) {
                let (to,next_half,next_offset)=p.rigid_part(id,part,&b)?;
                let (from,half,offset)=p.rigid_part(id,part,if reposition{&b}else{&a})?;
                ensure!(half==next_half&&offset==next_offset,"actual funicular shape changed during fixed tick");
                let (_, qa, ta) = from.to_scale_rotation_translation();
                let (_, qb, tb) = to.to_scale_rotation_translation();
                let delta = qb * qa.conjugate();
                let delta = if delta.w < 0. { -delta } else { delta };
                let angular = delta.to_scaled_axis() / crate::native_physics::DT;
                let velocity = (tb - ta) / crate::native_physics::DT;
                if !velocity.is_finite()
                    || velocity.length() > 16.
                    || !angular.is_finite()
                    || angular.length() > 8.
                {
                    return Ok(Some("actual_funicular_schedule_discontinuity"));
                }
                input
                    .push(Snapshot {
                        key: Key::Funicular(
                            RailKey::for_prepared_car(self.epoch, id, part)
                                .context("actual funicular key")?,
                        ),
                        primitive: Primitive::Box{half,offset},
                        matrix: from.to_cols_array_2d(),
                        velocity: velocity.to_array(),
                        angular_velocity: angular.to_array(),
                        mass: 0.,
                    })
                    .map_err(|e| anyhow::anyhow!("R2 actual rail reservation: {e:?}"))?;
            }
        }
        if let Some(id) = self.owner.rider
            && self.standing_at(id, &next.poses[id], world).is_none()
        {
            return Ok(Some("actual_funicular_standing_volume"));
        }
        self.physics.next = Some(Next {
            clock,
            epoch: self.epoch,
            poses: next.poses,
        });
        Ok(None)
    }
}
