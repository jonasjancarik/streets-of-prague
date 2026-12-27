//! Source LifeSize foreground visual clocks/weights, independent of gameplay.
use super::{
    AvatarClipSample, AvatarClips, AvatarContactInput, AvatarCorrections, AvatarEvaluator,
    AvatarSeat, AvatarSource, avatar_front, math, placement::matrix_valid,
};
use crate::models::ModelIdentity;
use anyhow::{Context as _, Result, ensure};
use glam::{DMat4, DQuat, DVec3};
use std::sync::Arc;

/// One validated presentation-only random draw, consumed at the source idle
/// successor choice point. It is neither a gameplay draw nor a stored RNG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarIdleDraw(f64);
impl AvatarIdleDraw {
    pub fn new(value: f64) -> Result<Self> {
        ensure!(
            value.is_finite() && (0. ..1.).contains(&value),
            "invalid avatar idle random draw"
        );
        Ok(Self(value))
    }
    /// The caller owns the independent presentation RNG and supplies one u64.
    pub fn from_u64(bits: u64) -> Self {
        Self((bits >> 11) as f64 * (1. / 9007199254740992.))
    }
    pub fn fraction(self) -> f64 {
        self.0
    }
}

/// Read-only figure Anim snapshot. Named action times may be held, reversed or
/// scrubbed (including fall at 99); this layer never changes gameplay state.
#[derive(Clone, Copy)]
pub struct AvatarAction<'a> {
    pub name: &'a str,
    pub time: f64,
    pub from: Option<&'a str>,
    pub from_time: f64,
    pub from_weight: f64,
    pub looped: bool,
    pub from_looped: bool,
    pub blend: bool,
    pub gait: f64,
    pub phase: f64,
    pub foot_down: f64,
}
#[derive(Clone, Copy)]
pub struct AvatarVisualInput<'a> {
    /// Actual body/display target before source TURN, without simple-kit scale.
    pub target: DMat4,
    pub action: AvatarAction<'a>,
    pub seat: Option<AvatarSeat>,
    pub dt: f64,
    pub camera_forward: [f64; 3],
    /// Compatibility/fixture value used by update(). Live hosts should call
    /// update_with_idle_choice(), supplying their RNG only at the actual event.
    pub idle_choice: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct AvatarVisualState {
    pub root: DMat4,
    pub phone_visible: bool,
    pub speed: f64,
    pub phase: f64,
    pub sampled_phase: f64,
    pub stride_sign: f64,
    pub stride_yaw: f64,
    pub plant: f64,
    pub gaze: f64,
    pub grounded: f64,
    pub rest: usize,
}
pub struct AvatarController {
    owner: ModelIdentity,
    clips_owner: ModelIdentity,
    evaluator: AvatarEvaluator,
    corrections: AvatarCorrections,
    group: u32,
    person: u32,
    claimed: bool,
    /// Source p.self. Civilians share posing, without player-only corrections.
    self_actor: bool,
    mounted: bool,
    plain_palette: bool,
    order: [usize; 64],
    registered: [bool; 64],
    count: usize,
    weights: [f64; 64],
    want: [f64; 64],
    times: [f64; 64],
    sample_times: [f64; 64],
    samples: [AvatarClipSample; 64],
    gaits: [usize; 3],
    umbrella: usize,
    umbrella_up:bool,
    texting: Option<bool>,
    text_mix: f64,
    text_time: f64,
    arm: usize,
    getin: usize,
    last: DVec3,
    state: AvatarVisualState,
}
fn chance(serial: u32, salt: u32) -> f64 {
    let value = (f64::from(serial) * 12.9898 + f64::from(salt) * 78.233).sin() * 43758.5453;
    value - value.floor()
}
impl AvatarController {
    pub fn new(
        source: &AvatarSource,
        clips: &AvatarClips,
        group: u32,
        person: u32,
    ) -> Result<Self> {
        ensure!(
            !clips.standing.is_empty() && clips.standing.iter().all(|&i| i < clips.clips.len()),
            "invalid prepared source standing catalogue"
        );
        let evaluator = clips.evaluator(source)?;
        let corrections = AvatarCorrections::new(source)?;
        let index = |key| {
            clips
                .index(key)
                .with_context(|| format!("missing foreground source clip {key}"))
        };
        let mut result = Self {
            owner: source.identity(),
            clips_owner: clips.evaluation_identity.clone(),
            evaluator,
            corrections,
            group,
            person,
            claimed: false,
            self_actor: true,
            mounted: false,
            plain_palette: false,
            order: [0; 64],
            registered: [false; 64],
            count: 0,
            weights: [0.; 64],
            want: [0.; 64],
            times: [0.; 64],
            sample_times: [0.; 64],
            samples: [AvatarClipSample {
                clip: 0,
                time: 0.,
                weight: 0.,
            }; 64],
            gaits: [index("walk")?, index("jog")?, index("run")?],
            umbrella: index("umbrella")?,
            umbrella_up:false,
            texting: None,
            text_mix: 0.,
            text_time: 0.,
            arm: index("arm")?,
            getin: index("getin")?,
            last: DVec3::ZERO,
            state: AvatarVisualState {
                root: DMat4::IDENTITY,
                phone_visible: false,
                speed: 0.,
                phase: 0.,
                sampled_phase: 0.,
                stride_sign: 1.,
                stride_yaw: 0.,
                plant: 0.,
                gaze: 0.,
                grounded: 0.,
                rest: clips.standing[0],
            },
        };
        for (i, clip) in clips.clips.iter().enumerate() {
            if !clip.action {
                result.register(i);
            }
        }
        Ok(result)
    }
    pub fn new_civilian(
        source: &AvatarSource,
        clips: &AvatarClips,
        group: u32,
        person: u32,
    ) -> Result<Self> {
        let mut controller = Self::new(source, clips, group, person)?;
        controller.self_actor = false;
        Ok(controller)
    }
    fn register(&mut self, clip: usize) {
        if !self.registered[clip] {
            self.order[self.count] = clip;
            self.count += 1;
            self.registered[clip] = true;
        }
    }
    fn action_time(&mut self, clips: &AvatarClips, clip: usize, time: f64, looped: bool) {
        self.register(clip);
        let len = clips.clips[clip].duration;
        self.times[clip] = if looped {
            ((time % len) + len) % len
        } else {
            time.clamp(0., len)
        };
    }
    /// Source Rocketbox claim owns the umbrella decision; clips/pose remain in
    /// this one controller. Other roles retain their existing default false.
    pub fn set_umbrella(&mut self,up:bool){self.umbrella_up=up;}
    /// None preserves ordinary idle selection for actors without a phone schedule.
    pub fn set_texting(&mut self, texting: Option<bool>) { self.texting = texting; }

    fn targets(&mut self, clips: &AvatarClips, input: AvatarVisualInput<'_>) {
        self.want.fill(0.);
        let a = input.action;
        if a.from_weight > 0.
            && a.from != Some(a.name)
            && let Some(from) = a
                .from
                .and_then(|n| clips.index(n))
                .filter(|&i| clips.clips[i].action)
        {
            self.action_time(clips, from, a.from_time, a.from_looped);
        }
        if let Some(current) = clips.index(a.name).filter(|&i| clips.clips[i].action) {
            self.action_time(clips, current, a.time, a.looped);
            self.want[current] = 1.;
            let stand = match a.name {
                "bike" => clips.index("bikeStand"),
                "moto" => clips.index("motoStand"),
                _ => None,
            };
            if let Some(stand) = stand.filter(|&i| a.foot_down > 0. || self.weights[i] > 0.) {
                self.action_time(clips, stand, a.time, a.looped);
                self.want[stand] = a.foot_down;
                self.want[current] = 1. - a.foot_down;
            }
        } else if a.name == "idle" {
            self.want[if self.umbrella_up{self.umbrella}else{self.state.rest}] = 1.;
        } else {
            let gait = if a.blend {
                a.gait
            } else {
                self.gaits
                    .iter()
                    .position(|&i| clips.clips[i].key == a.name)
                    .unwrap() as f64
            };
            let lo = (gait.floor() as usize).min(1);
            let mix = (gait - lo as f64).clamp(0., 1.);
            self.want[self.gaits[lo]] = 1. - mix;
            self.want[self.gaits[lo + 1]] = mix;
            if self.umbrella_up {self.want[self.arm]=1.;}
        }
        if let Some(seat) = input.seat {
            let takeover = seat.standing_weight();
            for v in &mut self.want {
                *v *= takeover;
            }
            self.action_time(
                clips,
                self.getin,
                clips.clips[self.getin].duration * seat.seated_phase(),
                false,
            );
            self.want[self.getin] = 1. - takeover;
        }
    }
    fn validate(
        &self,
        source: &AvatarSource,
        clips: &AvatarClips,
        input: AvatarVisualInput<'_>,
    ) -> Result<()> {
        ensure!(
            source.owns(&self.owner)
                && clips.owns(source)
                && Arc::ptr_eq(&self.clips_owner.0, &clips.evaluation_identity.0),
            "avatar controller owner mismatch"
        );
        let a = input.action;
        ensure!(
            matrix_valid(input.target)
                && input.target.w_axis.truncate().abs().max_element() <= 1e12
                && input.dt.is_finite()
                && (0. ..=3600.).contains(&input.dt)
                && input.idle_choice.is_finite()
                && (0. ..1.).contains(&input.idle_choice)
                && input.camera_forward.iter().all(|v| v.is_finite())
                && (DVec3::from_array(input.camera_forward).length_squared() - 1.).abs() < 1e-6,
            "invalid source avatar visual input"
        );
        ensure!(
            [
                a.time,
                a.from_time,
                a.from_weight,
                a.gait,
                a.phase,
                a.foot_down
            ]
            .iter()
            .all(|v| v.is_finite())
                && (0. ..=1.).contains(&a.from_weight)
                && (0. ..=2.).contains(&a.gait)
                && (0. ..=1.).contains(&a.foot_down)
                && (0. ..=1.).contains(&a.phase),
            "invalid source avatar action clocks/weights"
        );
        ensure!(
            a.name == "idle"
                || self.gaits.iter().any(|&i| clips.clips[i].key == a.name)
                || clips.index(a.name).is_some_and(|i| clips.clips[i].action),
            "unsupported source avatar action"
        );
        if let Some(seat) = input.seat {
            seat.validate()?;
        }
        Ok(())
    }
    /// Source claim/pose/frame for one foreground self actor. The borrowed height
    /// query is used only by visual footing and is never stored.
    pub fn update(
        &mut self,
        source: &AvatarSource,
        clips: &AvatarClips,
        input: AvatarVisualInput<'_>,
        ground: Option<&mut dyn FnMut(f64, f64) -> f64>,
    ) -> Result<AvatarVisualState> {
        self.update_with_idle_choice(source, clips, input, ground, &mut || {
            AvatarIdleDraw(input.idle_choice)
        })
    }
    /// Invoke choose exactly once if the source idle has reached its handoff
    /// window AND another standing clip currently has zero weight. Never reads
    /// random during ordinary frames, mounted actions, or first-use preparation.
    pub fn update_with_idle_choice(
        &mut self,
        source: &AvatarSource,
        clips: &AvatarClips,
        input: AvatarVisualInput<'_>,
        ground: Option<&mut dyn FnMut(f64, f64) -> f64>,
        choose: &mut dyn FnMut() -> AvatarIdleDraw,
    ) -> Result<AvatarVisualState> {
        self.validate(source, clips, input)?;
        let (position, turn, _) = math::decompose(input.target);
        let was_plain = std::mem::take(&mut self.plain_palette);
        let previous_count = self.count;
        if !self.claimed {
            self.state.speed = 0.;
            self.last = position;
            self.state.stride_sign = 1.;
            self.state.stride_yaw = 0.;
            self.state.phase = input.action.phase;
            self.state.rest =
                clips.standing[((u64::from(self.group) * 31 + u64::from(self.person) * 17)
                    % clips.standing.len() as u64) as usize];
            self.times.fill(0.);
            self.times[self.state.rest] =
                chance(self.person, 9) * clips.clips[self.state.rest].duration;
            self.times[self.umbrella] =
                chance(self.person, 10) * clips.clips[self.umbrella].duration;
            self.times[self.arm] = self.times[self.umbrella];
            self.targets(clips, input);
            if self.texting.is_some() && clips.clips[self.state.rest].key.contains("phone") {
                self.want[clips.standing[0]] = self.want[self.state.rest];
                self.want[self.state.rest] = 0.;
            }
            self.weights = self.want;
            self.claimed = true;
        }
        self.targets(clips, input);
        let mounted = matches!(input.action.name, "bike" | "moto");
        if mounted != self.mounted {
            self.mounted = mounted;
            self.state.stride_yaw = 0.;
            self.state.speed = 0.;
            self.corrections.release(source, &mut self.evaluator)?;
            self.weights = self.want;
        }
        if input.seat.is_some() {
            self.corrections.release(source, &mut self.evaluator)?;
            self.state.stride_yaw = 0.;
        }
        self.corrections.restore(source, &mut self.evaluator)?;
        let dt = input.dt;
        let gait_sum = |w: &[f64; 64]| self.gaits.iter().map(|&i| w[i]).sum::<f64>();
        if dt > 0. {
            let dx = position.x - self.last.x;
            let dz = position.z - self.last.z;
            let v = dx.hypot(dz) / dt;
            let measured = v.min(12.);
            if self.self_actor && !self.mounted {
                self.state.speed = measured.min(
                    self.state.speed + (measured - self.state.speed) * (1. - (-12. * dt).exp()),
                );
                let mut yaw = self.state.stride_yaw;
                if gait_sum(&self.want) > 0. {
                    if gait_sum(&self.weights) < 0.01 {
                        self.state.phase = (clips.contact_phase + 0.17) % 1.;
                    }
                    if !clips.clips[self.state.rest].key.starts_with("idle_neutral") {
                        self.state.rest = clips.standing[0];
                    }
                    if v > 0.12 {
                        let step = math::rotate(math::conjugate(turn), DVec3::new(dx, 0., dz));
                        let forward = step.x / (v * dt);
                        if forward < -0.32 {
                            self.state.stride_sign = -1.;
                        } else if forward > -0.10 {
                            self.state.stride_sign = 1.;
                        }
                        yaw = (-step.z * self.state.stride_sign)
                            .atan2(step.x * self.state.stride_sign);
                    }
                    let moving = math::smooth(measured, 0.06, 0.72);
                    for &i in &self.gaits {
                        self.want[i] *= moving;
                    }
                    self.want[self.state.rest] = 1. - moving;
                } else if self.want[self.state.rest] == 0. && self.want[self.umbrella] == 0. {
                    yaw = 0.;
                }
                let delta = yaw - self.state.stride_yaw;
                let turn = delta.sin().atan2(delta.cos());
                self.state.stride_yaw += (turn * (1. - (-13. * dt).exp())).clamp(-9. * dt, 9. * dt);
            } else {
                self.state.speed += (measured - self.state.speed) * (dt * 8.).min(1.);
            }
        }
        self.last = position;
        if self.want[self.state.rest] > 0.
            && self.times[self.state.rest] >= clips.clips[self.state.rest].duration - 0.3
        {
            let mut others = [0usize; 64];
            let mut count = 0;
            for &i in &clips.standing {
                if i != self.state.rest && self.weights[i] == 0. {
                    others[count] = i;
                    count += 1;
                }
            }
            if count > 0 {
                self.state.rest = others[(choose().fraction() * count as f64).floor() as usize];
                self.times[self.state.rest] = 0.;
                self.want[self.state.rest] = 1.;
            }
        }
        // Keep the normal idle clock and its RNG handoffs. If the schedule
        // controls the phone, use a neutral base in place of random calls.
        if self.texting.is_some() && self.want[self.state.rest] > 0.
            && clips.clips[self.state.rest].key.contains("phone") {
            self.want[self.state.rest] = 0.;
            self.want[clips.standing[0]] = 1.;
        }
        let mut stride = 0.;
        let mut sum = 0.;
        for &i in &self.order[..self.count] {
            self.weights[i] += (self.want[i] - self.weights[i]) * (dt * 8.).min(1.);
            if self.weights[i] < 0.01 && self.want[i] == 0. {
                self.weights[i] = 0.;
            }
            if let Some(g) = self.gaits.iter().position(|&g| g == i) {
                stride += clips.stride[g] * self.weights[i];
                sum += self.weights[i];
            }
        }
        let mut sampled_phase = self.state.phase;
        let mut plant = 0.;
        if sum > 0.01 && stride > 0. {
            let capture_rate = self.state.speed * sum / stride;
            let cadence = capture_rate.min(
                (1.46 * self.weights[self.gaits[0]]
                    + 1.58 * self.weights[self.gaits[1]]
                    + 1.89 * self.weights[self.gaits[2]])
                    / sum,
            );
            let phase = self.state.phase + self.state.stride_sign * cadence * dt;
            self.state.phase = phase - phase.floor();
            let stretch = if cadence > 0. {
                (capture_rate / cadence - 1.).min(0.78)
            } else {
                0.
            };
            plant = (stretch * 3.).min(1.) * sum.min(1.);
            sampled_phase = self.state.phase
                + stretch
                    * (4. * std::f64::consts::PI * (self.state.phase - clips.contact_phase)).sin()
                    / (4. * std::f64::consts::PI);
            sampled_phase -= sampled_phase.floor();
        }
        // All animation, idle draws and identity checks still run. Only
        // uncorrected civilian skeletons are independent of camera and root.
        let plain = !self.self_actor && !self.mounted && input.seat.is_none();
        let mut same = cfg!(windows) && dt == 0. && plain && was_plain && self.count == previous_count;
        let mut phone = 0.;
        for (slot, &i) in self.order[..self.count].iter().enumerate() {
            let c = &clips.clips[i];
            let w = self.weights[i];
            if w != 0. {
                if self.gaits.contains(&i) {
                    self.sample_times[i] = sampled_phase * c.duration;
                } else if c.action {
                    self.sample_times[i] = self.times[i];
                } else {
                    self.times[i] += dt;
                    self.sample_times[i] = if i == self.umbrella || i == self.arm {
                        self.times[i] % c.duration
                    } else {
                        self.times[i].min(c.duration)
                    };
                    if c.key.contains("phone") {
                        phone += w;
                    }
                }
            }
            let next = AvatarClipSample {
                clip: i,
                time: self.sample_times[i],
                weight: if i == self.arm { w * 50. } else { w },
            };
            if same {
                let old = self.samples[slot];
                same = old.clip == next.clip && old.time.to_bits() == next.time.to_bits()
                    && old.weight.to_bits() == next.weight.to_bits();
            }
            self.samples[slot] = next;
        }
        let allowed = plain && !self.umbrella_up && matches!(input.action.name, "idle" | "walk");
        let target = f64::from(self.texting == Some(true) && allowed);
        let prior = self.text_mix;
        self.text_mix = if !allowed { 0. } else {
            prior + (target - prior).clamp(-dt * 2.8, dt * 2.8)
        };
        let mut overlay = None;
        if self.text_mix > 0. {
            let clip = clips.index("cell_phone_textmessage").context("missing texting clip")?;
            let duration = clips.clips[clip].duration;
            if prior == 0. { self.text_time = chance(self.person, 11) * duration; }
            self.text_time = (self.text_time + dt) % duration;
            overlay = Some(AvatarClipSample { clip, time: self.text_time, weight: self.text_mix });
            phone += self.text_mix;
        }
        if !same || prior != self.text_mix {
            self.evaluator.sample_with_texting(source, clips, &self.samples[..self.count], overlay)?;
        }
        let placed = if let Some(seat) = input.seat {
            seat.place(input.target, clips.seated_hips)?
        } else {
            DMat4::from_rotation_translation(turn, position)
        };
        let (p, mut q, s) = math::decompose(placed);
        if self.self_actor && self.state.stride_yaw != 0. {
            q *= DQuat::from_rotation_y(self.state.stride_yaw);
        }
        q *= avatar_front();
        let root = DMat4::from_scale_rotation_translation(s, q, p);
        let neutral = if clips.clips[self.state.rest].key.starts_with("idle_neutral") {
            self.weights[self.state.rest]
        } else {
            0.
        };
        let gaze = (neutral + self.gaits.iter().map(|&i| self.weights[i]).sum::<f64>()).min(1.);
        let grounded = (self.weights[self.state.rest]
            + self.gaits.iter().map(|&i| self.weights[i]).sum::<f64>()
            + self.weights[self.umbrella])
            .min(1.);
        if let Some(seat) = input.seat {
            self.corrections.sit(source, &mut self.evaluator, root, seat.seat, 1. - seat.standing_weight())?;
        } else if self.self_actor && !self.mounted {
            self.corrections.apply(
                source,
                &mut self.evaluator,
                AvatarContactInput {
                    root,
                    camera_forward: input.camera_forward,
                    dt,
                    gaze,
                    floor: position.y,
                    grounded,
                    phase: sampled_phase - clips.contact_phase,
                    plant,
                },
                ground,
            )?;
        }
        self.state = AvatarVisualState {
            root,
            phone_visible: phone > 0.5,
            sampled_phase,
            plant,
            gaze,
            grounded,
            ..self.state
        };
        self.plain_palette = plain;
        Ok(self.state)
    }
    pub fn evaluator(&self) -> &AvatarEvaluator {
        &self.evaluator
    }
    pub fn samples(&self) -> &[AvatarClipSample] {
        &self.samples[..self.count]
    }
    pub fn state(&self) -> AvatarVisualState {
        self.state
    }
    pub fn release(&mut self, source: &AvatarSource) -> Result<()> {
        self.corrections.release(source, &mut self.evaluator)?;
        self.claimed = false;
        self.plain_palette = false;
        self.umbrella_up=false;
        self.texting = None;
        self.text_mix = 0.;
        self.text_time = 0.;
        self.mounted = false;
        Ok(())
    }
    /// Reuse a prepared nonSELF evaluator for an actual new civilian figure
    /// identity. Its next source claim starts fresh, without mounted clocks.
    pub fn reclaim_civilian(
        &mut self,
        source: &AvatarSource,
        clips: &AvatarClips,
        group: u32,
        person: u32,
    ) -> Result<()> {
        ensure!(
            !self.self_actor
                && source.owns(&self.owner)
                && clips.owns(source)
                && Arc::ptr_eq(&self.clips_owner.0, &clips.evaluation_identity.0),
            "civilian rebind source/clip/self owner mismatch"
        );
        self.release(source)?;
        self.group = group;
        self.person = person;
        self.order.fill(0);
        self.registered.fill(false);
        self.count = 0;
        self.weights.fill(0.);
        self.want.fill(0.);
        self.times.fill(0.);
        self.sample_times.fill(0.);
        self.samples.fill(AvatarClipSample {
            clip: 0,
            time: 0.,
            weight: 0.,
        });
        self.last = DVec3::ZERO;
        self.state = AvatarVisualState {
            root: DMat4::IDENTITY,
            phone_visible: false,
            speed: 0.,
            phase: 0.,
            sampled_phase: 0.,
            stride_sign: 1.,
            stride_yaw: 0.,
            plant: 0.,
            gaze: 0.,
            grounded: 0.,
            rest: clips.standing[0],
        };
        for (i, clip) in clips.clips.iter().enumerate() {
            if !clip.action {
                self.register(i);
            }
        }
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.evaluator.retained_bytes()
            - std::mem::size_of::<AvatarEvaluator>()
            + self.corrections.retained_bytes()
            - std::mem::size_of::<AvatarCorrections>()
    }
}
