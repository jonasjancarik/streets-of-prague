//! Non-SELF Source roles retain their actual compact Anim snapshot globally.
//! One immutable role/evaluator scratch reconstructs current geometry without
//! advancing an animation, drawing randomness or allocating a second actor.
use super::{
    AvatarAction, AvatarClipSample, AvatarDrawPacket, AvatarEvaluator, PreparedAvatar,
    avatar_front, placement::matrix_valid,
};
use anyhow::{Context, Result, ensure};
use glam::{DMat4, DVec3};

impl PreparedAvatar {
    pub fn source_action_packet(
        &self,
        evaluator: &mut AvatarEvaluator,
        action: AvatarAction<'_>,
        target: DMat4,
        figure_size: f64,
    ) -> Result<AvatarDrawPacket> {
        ensure!(
            matrix_valid(target)
                && (figure_size == 1. || figure_size == 1.35)
                && action.time.is_finite()
                && action.from_time.is_finite()
                && action.from_weight.is_finite()
                && (0. ..=1.).contains(&action.from_weight),
            "actual Source role action/root"
        );
        let clip = |name: &str| -> Result<usize> {
            // Same person-zero uniform claim as the existing NPC controller:
            // its initial rest is the first actual prepared standing clip.
            if name == "idle" {
                self.clips
                    .standing
                    .first()
                    .copied()
                    .context("Source role idle absent")
            } else {
                self.clips
                    .index(name)
                    .with_context(|| format!("Source role clip {name} absent"))
            }
        };
        let time = |index: usize, value: f64, looped: bool| {
            let duration = self.clips.clips[index].duration;
            if looped {
                value.rem_euclid(duration)
            } else {
                value.clamp(0., duration)
            }
        };
        let current = clip(action.name)?;
        let previous = action
            .from
            .filter(|name| *name != action.name)
            .filter(|_| action.from_weight > 0.)
            .map(clip)
            .transpose()?;
        let mut samples = [AvatarClipSample {
            clip: current,
            time: time(current, action.time, action.looped),
            weight: 1.,
        }; 2];
        let count = if let Some(previous) = previous {
            samples[0].weight = 1. - action.from_weight;
            samples[1] = AvatarClipSample {
                clip: previous,
                time: time(previous, action.from_time, action.from_looped),
                weight: action.from_weight,
            };
            2
        } else {
            1
        };
        evaluator.reset_source_action(&self.source, &self.clips)?;
        evaluator.sample(&self.source, &self.clips, &samples[..count])?;
        AvatarDrawPacket::new(
            &self.source,
            evaluator,
            target
                * DMat4::from_quat(avatar_front())
                * DMat4::from_scale(DVec3::splat(figure_size)),
            self.dye,
            &self.phone,
            false,
        )
    }
    pub fn source_evaluator_packet(&self, evaluator: &AvatarEvaluator) -> Result<AvatarDrawPacket> {
        AvatarDrawPacket::new(
            &self.source,
            evaluator,
            DMat4::IDENTITY,
            self.dye,
            &self.phone,
            false,
        )
    }
}
