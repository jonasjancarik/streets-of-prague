//! One shared actual evaluator per Source male10/male17 role; the global actor keeps only Source policy
//! clocks. Drawing and rigid-person preparation reconstruct the same palette.
use crate::{native_fire_assets::Assets, native_fire_people::Fighter};
use anyhow::{Context, Result, ensure};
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
    heads: [usize; 2],
    attachments: [glam::DMat4; 2],
    _memory: GraphMemory,
}
impl Scratch {
    pub fn new(assets: &Assets, budget: &GraphBudget) -> Result<Self> {
        let memory = budget.reserve_memory(SCRATCH_BYTES)?;
        let evaluators = [
            assets.fighters[0]
                .clips
                .evaluator(&assets.fighters[0].source)?,
            assets.fighters[1]
                .clips
                .evaluator(&assets.fighters[1].source)?,
        ];
        let heads = [0, 1]
            .map(|i| {
                assets.fighters[i]
                    .source
                    .rig
                    .nodes
                    .iter()
                    .position(|n| n.name == "Bip01_Head")
                    .context("actual firefighter head joint")
            })
            .into_iter()
            .collect::<Result<Vec<_>>>()?;
        let attachments = std::array::from_fn(|i| {
            let rest = assets.fighters[i].source.rig.rest_globals()[heads[i]];
            rest.inverse() * glam::DMat4::from_translation(rest.w_axis.truncate())
        });
        ensure!(
            evaluators
                .iter()
                .map(AvatarEvaluator::retained_bytes)
                .sum::<usize>()
                + std::mem::size_of::<Self>()
                - 2 * std::mem::size_of::<AvatarEvaluator>()
                <= SCRATCH_BYTES,
            "fire shared pose scratch bound"
        );
        Ok(Self {
            owners: std::array::from_fn(|i| assets.fighters[i].source.identity()),
            evaluators,
            heads: heads
                .try_into()
                .map_err(|_| anyhow::anyhow!("fire two actual role heads"))?,
            attachments,
            _memory: memory,
        })
    }
    pub fn packet(
        &mut self,
        assets: &Assets,
        fighter: &Fighter,
        life_size: bool,
    ) -> Result<AvatarDrawPacket> {
        let member = usize::from(fighter.policy.member) % 2;
        ensure!(
            fighter.policy.member < 3,
            "actual Source firefighter member"
        );
        let role = &assets.fighters[member];
        ensure!(
            role.source.owns(&self.owners[member]),
            "fire pose source owner"
        );
        let a = fighter.policy.animation;
        let h = fighter.policy.heading;
        let (c, s) = (h.cos(), h.sin());
        let transform = Transform {
            origin: [
                fighter.policy.point[0],
                fighter.policy.point[1],
                fighter
                    .support
                    .height
                    .filter(|h| h.is_finite())
                    .ok_or_else(|| anyhow::anyhow!("fire pose support preparing"))?,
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
        fighter: &Fighter,
        cache: &mut Option<Box<crate::native_police::r2_bounds::Cache>>,
    ) -> Result<[[f64; 3]; 2]> {
        // Same complete source action and evaluator as the actual draw; this
        // evaluates a pose, never steps the Core animation or another person.
        let _ = self.packet(assets, fighter, true)?;
        let member = usize::from(fighter.policy.member) % 2;
        crate::native_police::r2_bounds::evaluator_bounds(
            cache,
            &assets.fighters[member],
            &self.evaluators[member],
        )
    }
    /// Called once per visible real actor. Gear uses the SAME just-evaluated
    /// Source palette/root; it does not sample a second clock or head pose.
    pub fn picture(
        &mut self,
        assets: &Assets,
        fighter: &Fighter,
        life_size: bool,
    ) -> Result<(AvatarDrawPacket, sop_render::fire_gear::Instance)> {
        let packet = self.packet(assets, fighter, life_size)?;
        let role = usize::from(fighter.policy.member) % 2;
        let root =
            glam::DMat4::from_cols_array_2d(&packet.uniform().body.model.map(|c| c.map(f64::from)));
        let helmet =
            root * self.evaluators[role].globals()[self.heads[role]] * self.attachments[role];
        let a = fighter.policy.animation;
        let hose = |c| {
            matches!(
                c,
                sop_core::player::Clip::Hose | sop_core::player::Clip::HoseWalk
            )
        };
        let weight = if hose(a.name) { 1. - a.w } else { 0. }
            + if a.from.is_some_and(hose) { a.w } else { 0. };
        let gear = sop_render::fire_gear::Instance {
            id: fighter.id(),
            helmet: helmet.to_cols_array_2d(),
            nozzle: root.to_cols_array_2d(),
            show_nozzle: weight > 0.5,
        };
        Ok((packet, gear))
    }
}
