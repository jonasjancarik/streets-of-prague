//! Shared immutable dustman roles/evaluators; actual car-root rear-step attachment.
use crate::native_refuse_assets::Assets;
use anyhow::{Result, ensure};
use sop_core::{
    network::{GraphBudget, GraphMemory},
    presentation::Transform,
    refuse::{Cart, Dustman, Job, STEP},
};
use sop_world::models::{
    ModelIdentity,
    avatar::{AvatarAction, AvatarDrawPacket, AvatarEvaluator},
};
pub(crate) const SCRATCH_BYTES: usize = 256 * 1024;
#[derive(Clone, Copy)]
pub(crate) struct Figure {
    pub id: sop_core::city_identity::CityActorId,
    pub policy: Dustman,
    pub root: Root,
}

pub(crate) struct Scratch {
    owners: [ModelIdentity; 2],
    evaluators: [AvatarEvaluator; 2],
    _memory: GraphMemory,
}
impl Scratch {
    pub fn new(assets: &Assets, budget: &GraphBudget) -> Result<Self> {
        let memory = budget.reserve_memory(SCRATCH_BYTES)?;
        let evaluators = [
            assets.workers[0]
                .clips
                .evaluator(&assets.workers[0].source)?,
            assets.workers[1]
                .clips
                .evaluator(&assets.workers[1].source)?,
        ];
        ensure!(
            evaluators
                .iter()
                .map(AvatarEvaluator::retained_bytes)
                .sum::<usize>()
                + std::mem::size_of::<Self>()
                + std::mem::size_of::<[Option<Figure>; sop_core::refuse::FIGURES]>()
                - 2 * std::mem::size_of::<AvatarEvaluator>()
                <= SCRATCH_BYTES,
            "Refuse shared evaluator invoice"
        );
        Ok(Self {
            owners: std::array::from_fn(|i| assets.workers[i].source.identity()),
            evaluators,
            _memory: memory,
        })
    }
    pub fn packet(
        &mut self,
        assets: &Assets,
        policy: &Dustman,
        root: Root,
        life_size: bool,
    ) -> Result<AvatarDrawPacket> {
        let member = policy.logical_id as usize % 2;
        let role = &assets.workers[member];
        ensure!(
            role.source.owns(&self.owners[member]),
            "Refuse actual role owner"
        );
        let target = match root {
            Root::Step { cart, transform } => {
                ensure!(
                    policy.job == Job::Ride && policy.down <= 0.,
                    "Refuse actual attached step"
                );
                transform.render_matrix_f64()
                    * glam::DMat4::from_translation(glam::DVec3::new(
                        -cart.length / 2. + 0.22,
                        STEP + 0.016,
                        -policy.side * (cart.width / 2. - 0.32),
                    ))
            }
            Root::Foot { height } => {
                ensure!(height.is_finite(), "Refuse actual foot height");
                let (s, c) = policy.heading.sin_cos();
                Transform {
                    origin: [policy.point[0], policy.point[1], height],
                    axes: [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]],
                }
                .render_matrix_f64()
            }
        };
        let a = policy.animation;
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
            target,
            if life_size { 1. } else { 1.35 },
        )
    }
    #[cfg(feature = "rapier-physics")]
    pub fn bounds(
        &mut self,
        assets: &Assets,
        policy: &Dustman,
        height: f64,
        cache: &mut Option<Box<crate::native_police::r2_bounds::Cache>>,
    ) -> Result<[[f64; 3]; 2]> {
        let _ = self.packet(assets, policy, Root::Foot { height }, true)?;
        let member = policy.logical_id as usize % 2;
        crate::native_police::r2_bounds::evaluator_bounds(
            cache,
            &assets.workers[member],
            &self.evaluators[member],
        )
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Root {
    Step { cart: Cart, transform: Transform },
    Foot { height: f64 },
}
