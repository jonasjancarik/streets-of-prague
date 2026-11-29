//! Host-owned retained evaluation. Shared extraction contains no asset/GPU state.
use anyhow::Result;
use sop_app::mvp::Mvp;
use sop_core::presentation::{ForegroundFrame, ModelId};
use sop_render::{Renderer, actors::Pose};
use sop_world::models::{ActionSample, BakedSample, BonePalette, PoseEvaluator};
const IDENTITY: BonePalette = [[
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
]; 64];
pub struct ForegroundPoses {
    avatar: PoseEvaluator,
    car: PoseEvaluator,
}
impl ForegroundPoses {
    pub fn new(mvp: &Mvp) -> Self {
        Self {
            avatar: mvp.avatar.evaluator(),
            car: mvp.car.evaluator(),
        }
    }
    pub fn retained_bytes(&self) -> usize {
        self.avatar.retained_bytes() + self.car.retained_bytes()
    }
    pub fn update(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        frame: ForegroundFrame,
    ) -> Result<()> {
        for actor in frame.actors {
            let a = actor.animation;
            let mut sample = BakedSample::default();
            let (slot, bones) = match (actor.model, a.action) {
                (ModelId::Avatar, Some(action)) => {
                    sample = mvp.avatar.action_sample(ActionSample {
                        clip: action.name.as_str(),
                        time: action.t,
                        from: action.from.map(|c| c.as_str()),
                        from_time: action.ft,
                        weight: action.w,
                    })?;
                    (0, &IDENTITY)
                }
                (ModelId::Avatar, None) => (
                    0,
                    mvp.avatar
                        .evaluate(&mut self.avatar, a.elapsed, a.gait_phase, a.walk_blend)?,
                ),
                (ModelId::Hatchback, _) => {
                    (1, mvp.car.evaluate_doors(&mut self.car, a.door_angles)?)
                }
            };
            renderer.pose(
                slot,
                &Pose {
                    model: actor.transform.render_matrix(),
                    bones: *bones,
                    sample,
                },
            );
        }
        renderer.avatar_visible(frame.actors[0].visible);
        renderer.canopy_pose(frame.canopy)?;
        Ok(())
    }
}
