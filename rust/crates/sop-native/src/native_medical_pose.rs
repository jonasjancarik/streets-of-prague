//! One shared actual evaluator per Source male10/female05 role; the global actor keeps only Source policy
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
    owners: [ModelIdentity; 2],
    evaluators: [AvatarEvaluator; 2],
    _memory: GraphMemory,
}
impl Scratch {
    pub fn new(assets: &Assets, budget: &GraphBudget) -> Result<Self> {
        let memory = budget.reserve_memory(SCRATCH_BYTES)?;
        let evaluators = [
            assets.medics[0].clips.evaluator(&assets.medics[0].source)?,
            assets.medics[1].clips.evaluator(&assets.medics[1].source)?,
        ];
        ensure!(
            evaluators
                .iter()
                .map(AvatarEvaluator::retained_bytes)
                .sum::<usize>()
                + std::mem::size_of::<Self>()
                - 2 * std::mem::size_of::<AvatarEvaluator>()
                <= SCRATCH_BYTES,
            "medical shared pose scratch bound"
        );
        Ok(Self {
            owners: std::array::from_fn(|i| assets.medics[i].source.identity()),
            evaluators,
            _memory: memory,
        })
    }
    pub fn packet(
        &mut self,
        assets: &Assets,
        medic: &Medic,
        life_size: bool,
    ) -> Result<AvatarDrawPacket> {
        let member = usize::from(medic.policy.member);
        ensure!(member < 2, "actual Source medic member");
        let role = &assets.medics[member];
        ensure!(
            role.source.owns(&self.owners[member]),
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
        role.source_action_packet(
            &mut self.evaluators[member],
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
        let member = usize::from(medic.policy.member);
        crate::native_police::r2_bounds::evaluator_bounds(
            cache,
            &assets.medics[member],
            &self.evaluators[member],
        )
    }
}
