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

/// The two actual mounted-action weights retained per full City identity.
/// No evaluator, pose clock, random state or palette belongs to this record.
#[derive(Clone,Copy,Debug,Default)]
pub struct MountedWeights { weights:[f64;2], claimed:bool }
impl MountedWeights {
    pub fn consume(&mut self,foot_down:f64,dt:f64)->Result<()> {
        ensure!(foot_down.is_finite()&&(0. ..=1.).contains(&foot_down)&&dt.is_finite()&&dt>=0.,"actual mounted weights/dt");
        let want=[1.-foot_down,foot_down];
        if !self.claimed {self.weights=want;self.claimed=true;}
        else {for (v,w) in self.weights.iter_mut().zip(want){*v+=(w-*v)*(dt*8.).min(1.);if *v<0.01&&w==0.{*v=0.;}}}
        Ok(())
    }
}
impl PreparedAvatar {
    /// Same first-claim/foot-down blend as the non-SELF controller, with one
    /// scratch evaluator reset between full identities. Packet storage is inline.
    pub fn mounted_packet(&self,evaluator:&mut AvatarEvaluator,weights:MountedWeights,
        action:AvatarAction<'_>,target:DMat4,figure_size:f64,outfit:i8)->Result<AvatarDrawPacket>{
        ensure!(weights.claimed&&matrix_valid(target)&&(figure_size==1.||figure_size==1.35),"mounted packet actual claim/root");
        let stand=match action.name{"bike"=>"bikeStand","moto"=>"motoStand",_=>anyhow::bail!("actual mounted action")};
        let index=|name|self.clips.index(name).context("actual mounted clip absent");
        let current=index(action.name)?;let standing=index(stand)?;
        let samples=[AvatarClipSample{clip:current,time:action.time.rem_euclid(self.clips.clips[current].duration),weight:weights.weights[0]},
            AvatarClipSample{clip:standing,time:action.time.rem_euclid(self.clips.clips[standing].duration),weight:weights.weights[1]}];
        evaluator.reset_source_action(&self.source,&self.clips)?;
        evaluator.sample(&self.source,&self.clips,&samples)?;
        AvatarDrawPacket::new(&self.source,evaluator,target*DMat4::from_quat(avatar_front())*DMat4::from_scale(DVec3::splat(figure_size)),self.wardrobe.wear(outfit)?,&self.phone,false)
    }
}
