//! One shared actual male10 evaluator; the global actor keeps only Source policy
//! clocks. Drawing and rigid-person preparation reconstruct the same palette.
use crate::{native_medical_assets::Assets, native_medical_people::Medic};
use anyhow::{Result, ensure};
use sop_core::{
    network::{GraphBudget, GraphMemory},
    presentation::Transform,
};
use sop_world::models::{
    ModelIdentity,
    avatar::{AvatarAction, AvatarDrawPacket, AvatarEvaluator},
};
pub(crate) const SCRATCH_BYTES: usize = 256 * 1024;
pub(crate) struct Scratch {
    owner: ModelIdentity,
    evaluator: AvatarEvaluator,
    _memory: GraphMemory,
}
impl Scratch {
    pub fn new(assets: &Assets, budget: &GraphBudget) -> Result<Self> {
        let memory = budget.reserve_memory(SCRATCH_BYTES)?;
        let evaluator = assets.medic.clips.evaluator(&assets.medic.source)?;
        ensure!(
            evaluator.retained_bytes() + std::mem::size_of::<Self>()
                - std::mem::size_of::<AvatarEvaluator>()
                <= SCRATCH_BYTES,
            "medical shared pose scratch bound"
        );
        Ok(Self {
            owner: assets.medic.source.identity(),
            evaluator,
            _memory: memory,
        })
    }
    pub fn packet(
        &mut self,
        assets: &Assets,
        medic: &Medic,
        life_size: bool,
    ) -> Result<AvatarDrawPacket> {
        ensure!(
            assets.medic.source.owns(&self.owner),
            "medical pose source owner"
        );
        let a = medic.policy.animation;
        let h = medic.policy.heading;
        let (c, s) = (h.cos(), h.sin());
        let transform = Transform {
            origin: [
                medic.policy.point[0],
                medic.policy.point[1],
                medic
                    .support
                    .height
                    .filter(|h| h.is_finite())
                    .ok_or_else(|| anyhow::anyhow!("medical pose support preparing"))?,
            ],
            axes: [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]],
        };
        assets.medic.source_action_packet(
            &mut self.evaluator,
            AvatarAction {
                name: a.name.as_str(),
                time: a.t,
                from: a.from.map(|c| c.as_str()),
                from_time: a.ft,
                from_weight: a.w,
                looped: a.name.looping(),
                from_looped: a.from.is_some_and(|c| c.looping()),
                blend: a.blend,
                gait: a.gait,
                phase: a.phase,
                foot_down: 0.,
            },
            transform.render_matrix_f64(),
            if life_size { 1. } else { 1.35 },
        )
    }
    #[cfg(feature = "rapier-physics")]
    pub fn bounds(
        &mut self,
        assets: &Assets,
        medic: &Medic,
        cache: &mut Option<Box<crate::native_police::r2_bounds::Cache>>,
    ) -> Result<[[f64; 3]; 2]> {
        // Same complete source action and evaluator as the actual draw; this
        // evaluates a pose, never steps the Core animation or another person.
        let _ = self.packet(assets, medic, true)?;
        crate::native_police::r2_bounds::evaluator_bounds(cache, &assets.medic, &self.evaluator)
    }
}
