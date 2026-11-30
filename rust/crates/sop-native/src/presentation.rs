//! Host-owned retained evaluation. Shared extraction contains no asset/GPU state.
use anyhow::{Context, Result};
use sop_app::mvp::Mvp;
use sop_core::presentation::{ForegroundFrame, ModelId};
use sop_render::hatch::{HatchAppearance, HatchMotion, HatchPose};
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
    hatch: Option<HatchState>,
}
struct HatchState {
    motion: HatchMotion,
    evaluator: PoseEvaluator,
    appearance: HatchAppearance,
    pose: Option<HatchPose>,
}
/// Copy logical inputs before extraction. Wheel phase does not derive from the
/// Physical render-origin shift, nor does it mutate the simulation Car.
#[derive(Clone, Copy)]
pub struct HatchInput {
    position: [f64; 2],
    heading: f64,
    steering: f64,
    travel: [f64; 4],
    lamps: u32,
}
impl HatchInput {
    pub fn from_game(game: &sop_core::play::Game, night: bool) -> Self {
        let car = &game.car;
        let on = night && (game.driving || car.speed() >= 0.5);
        Self {
            position: [car.x, car.y],
            heading: car.h,
            steering: car.steer,
            travel: car.travel,
            lamps: if on { 16 } else { 0 }
                + if car.braking && game.driving {
                    64
                } else if on {
                    32
                } else {
                    0
                },
        }
    }
}
pub fn initial_hatch_pose(
    mvp: &Mvp,
    input: HatchInput,
    frame: ForegroundFrame,
) -> Result<HatchPose> {
    let source = mvp
        .formed_hatch
        .as_ref()
        .context("formed CPU model absent")?;
    let mut motion = HatchMotion::new(&source.fittings, input.position)?;
    let wheels = motion.update(input.position, input.heading, input.steering, input.travel)?;
    HatchPose::new(
        frame.actors[1].transform.render_matrix(),
        HatchAppearance::from_hex(&mvp.car_paint, input.lamps)?,
        frame.actors[1].animation.door_angles,
        wheels,
    )
}
impl ForegroundPoses {
    pub fn hatch_pose_status(&self) -> Option<serde_json::Value> {
        self.hatch.as_ref().and_then(|h|h.pose).map(|p|serde_json::json!({"roll":p.roll,"level":p.level,"shift":p.shift,"doors":p.doors,"paint":p.paint,"model":p.model}))
    }
    pub fn hatch_registration(&self) -> Option<u32> {
        self.hatch.as_ref().map(|h| h.motion.registration())
    }
    pub fn new(mvp: &Mvp, input: HatchInput) -> Result<Self> {
        let mut poses = Self {
            avatar: mvp.avatar.evaluator(),
            car: mvp.car.evaluator(),
            hatch: None,
        };
        poses.reset_car(mvp, input)?;
        Ok(poses)
    }
    pub fn reset_car(&mut self, mvp: &Mvp, input: HatchInput) -> Result<()> {
        self.hatch = mvp
            .formed_hatch
            .as_ref()
            .map(|source| -> Result<_> {
                Ok(HatchState {
                    motion: HatchMotion::new(&source.fittings, input.position)?,
                    evaluator: source.model.evaluator(),
                    appearance: HatchAppearance::from_hex(&mvp.car_paint, input.lamps)?,
                    pose: None,
                })
            })
            .transpose()?;
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        self.avatar.retained_bytes()
            + self.car.retained_bytes()
            + self.hatch.as_ref().map_or(0, |h| {
                std::mem::size_of::<HatchState>() + h.evaluator.retained_bytes()
            })
    }
    pub fn update(
        &mut self,
        renderer: &mut Renderer,
        mvp: &Mvp,
        frame: ForegroundFrame,
        input: HatchInput,
    ) -> Result<()> {
        for actor in frame.actors {
            let a = actor.animation;
            if actor.model == ModelId::Hatchback && renderer.hatch_active() {
                let source = mvp
                    .formed_hatch
                    .as_ref()
                    .context("active formed model absent")?;
                let state = self.hatch.as_mut().context("formed motion owner absent")?;
                let wheels = state.motion.update(
                    input.position,
                    input.heading,
                    input.steering,
                    input.travel,
                )?;
                let mut appearance = state.appearance;
                appearance.lamps = input.lamps;
                let pose = HatchPose::new(
                    actor.transform.render_matrix(),
                    appearance,
                    a.door_angles,
                    wheels,
                )?;
                renderer.hatch_pose(&source.model, &pose)?;
                state.pose = Some(pose);
                continue;
            }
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
