//! Retained Three-style sparse property mixing. Visual controller/gaze/feet sit
//! above this sampler; no gameplay clocks or transitions are advanced here.
use super::{AvatarClips, AvatarKeys, AvatarLocal, AvatarSource, JOINTS};
use crate::models::ModelIdentity;
use anyhow::{Result, ensure};
use glam::DMat4;
use std::sync::Arc;
pub type AvatarPalette = [[[f32; 4]; 4]; JOINTS];
#[derive(Clone, Copy, Debug)]
pub struct AvatarClipSample {
    pub clip: usize,
    pub time: f64,
    pub weight: f64,
}
pub struct AvatarEvaluator {
    source: ModelIdentity,
    clips: ModelIdentity,
    pub(super) locals: Vec<AvatarLocal>,
    pub(super) globals: Vec<DMat4>,
    palette: AvatarPalette,
    rest: Vec<AvatarLocal>,
    position: [Vec<[f64; 3]>; 2],
    rotation: [Vec<[f64; 4]>; 2],
    position_bound: Vec<bool>,
    rotation_bound: Vec<bool>,
    position_weight: Vec<f64>,
    rotation_weight: Vec<f64>,
    index: usize,
    registration: [usize; 64],
    registered: [bool; 64],
    registration_len: usize,
    times: [f64; 64],
    weights: [f64; 64],
}
pub(super) fn slerp(a: [f64; 4], mut b: [f64; 4], mut t: f64) -> [f64; 4] {
    if a == b {
        return a;
    }
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0. {
        b = b.map(|v| -v);
        dot = -dot;
    }
    let mut s = 1. - t;
    if dot < 0.9995 {
        let theta = dot.acos();
        let sin = theta.sin();
        s = (s * theta).sin() / sin;
        t = (t * theta).sin() / sin;
        std::array::from_fn(|i| a[i] * s + b[i] * t)
    } else {
        let mut q: [f64; 4] = std::array::from_fn(|i| a[i] * s + b[i] * t);
        let factor = 1. / (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        for v in &mut q {
            *v *= factor;
        }
        q
    }
}
fn span(times: &[f32], time: f64) -> (usize, usize, f64) {
    let right = times.partition_point(|&t| f64::from(t) <= time);
    if right == 0 {
        (0, 0, 0.)
    } else if right == times.len() {
        (right - 1, right - 1, 0.)
    } else {
        let left = right - 1;
        (
            left,
            right,
            (time - f64::from(times[left])) / (f64::from(times[right]) - f64::from(times[left])),
        )
    }
}
impl AvatarClips {
    pub fn evaluator(&self, source: &AvatarSource) -> Result<AvatarEvaluator> {
        ensure!(
            self.owns(source) && self.clips.len() <= 64,
            "avatar evaluator source owner/count mismatch"
        );
        let n = source.rig.nodes.len();
        for c in &self.clips {
            ensure!(
                c.times.len() >= 2
                    && c.times
                        .windows(2)
                        .all(|t| t[0].is_finite() && t[1].is_finite() && t[0] < t[1]),
                "invalid prepared avatar key times"
            );
            ensure!(
                c.tracks
                    .iter()
                    .all(|t| t.node < n && (t.keys.len() == 1 || t.keys.len() == c.times.len())),
                "invalid prepared avatar track dimensions"
            );
        }
        let rest: Vec<_> = source.rig.nodes.iter().map(|n| n.local).collect();
        let mut result = AvatarEvaluator {
            source: source.identity(),
            clips: self.evaluation_identity.clone(),
            locals: rest.clone(),
            globals: vec![DMat4::IDENTITY; n],
            palette: [[[0.; 4]; 4]; JOINTS],
            position: std::array::from_fn(|_| rest.iter().map(|t| t.translation).collect()),
            rotation: std::array::from_fn(|_| rest.iter().map(|t| t.rotation).collect()),
            position_bound: vec![false; n],
            rotation_bound: vec![false; n],
            position_weight: vec![0.; n],
            rotation_weight: vec![0.; n],
            rest,
            index: 0,
            registration: [0; 64],
            registered: [false; 64],
            registration_len: 0,
            times: [0.; 64],
            weights: [0.; 64],
        };
        for (i, c) in self.clips.iter().enumerate() {
            if !c.action {
                result.register(self, i);
            }
        }
        result.refresh(source);
        Ok(result)
    }
}
impl AvatarEvaluator {
    /// All eleven evaluator Vecs are created with the real rig node count:
    /// rest/local, global, two position/rotation banks, masks and weights.
    /// Exact-size collect/clone/vec construction keeps every capacity at n.
    pub(super) fn heap_bytes_for_nodes(n:usize)->Result<usize>{
        let per=2*std::mem::size_of::<AvatarLocal>()+std::mem::size_of::<DMat4>()
            +2*std::mem::size_of::<[f64;3]>()+2*std::mem::size_of::<[f64;4]>()
            +2*std::mem::size_of::<bool>()+2*std::mem::size_of::<f64>();
        n.checked_mul(per).ok_or_else(||anyhow::anyhow!("actual avatar evaluator node invoice"))
    }

    /// Reusable Source-role scratch. No actor action/time is advanced and no
    /// source random draw occurs. Reset every mutable mixer field before a
    /// different full identity supplies its complete current action snapshot.
    /// One unowned Source-action scratch can serve another authenticated rig
    /// with the SAME prepaid node storage. Every mixer field is reset; packets
    /// already produced own their palette bits and retain their original model.
    pub fn rebind_source_scratch(&mut self,source:&AvatarSource,clips:&AvatarClips)->Result<()> {
        if source.owns(&self.source)&&clips.owns(source)&&Arc::ptr_eq(&self.clips.0,&clips.evaluation_identity.0){return Ok(());}
        let n=source.rig.nodes.len();
        ensure!(clips.owns(source)&&clips.clips.len()<=64&&self.rest.len()==n&&self.locals.len()==n&&self.globals.len()==n,"same paid donor scratch node room");
        ensure!(clips.clips.iter().all(|clip|clip.tracks.iter().all(|track|track.node<n&&(track.keys.len()==1||track.keys.len()==clip.times.len()))),"actual donor scratch fitted tracks");
        for (rest,node) in self.rest.iter_mut().zip(&source.rig.nodes){*rest=node.local;}
        self.source=source.identity();self.clips=clips.evaluation_identity.clone();self.reset_source_action(source,clips)
    }
    pub fn reset_source_action(&mut self, source:&AvatarSource, clips:&AvatarClips)->Result<()> {
        ensure!(source.owns(&self.source) && clips.owns(source)
            && Arc::ptr_eq(&self.clips.0,&clips.evaluation_identity.0),
            "shared avatar scratch source/clip owner mismatch");
        self.locals.clone_from_slice(&self.rest);
        self.position_bound.fill(false);self.rotation_bound.fill(false);
        self.position_weight.fill(0.);self.rotation_weight.fill(0.);
        for (position,rotation) in self.position.iter_mut().zip(&mut self.rotation) {
            for (i,rest) in self.rest.iter().enumerate(){
                position[i]=rest.translation;
                rotation[i]=rest.rotation;
            }
        }
        self.index=0;self.registration.fill(0);self.registered.fill(false);
        self.registration_len=0;self.times.fill(0.);self.weights.fill(0.);
        for(i,c)in clips.clips.iter().enumerate(){if !c.action{self.register(clips,i);}}
        self.refresh(source);
        Ok(())
    }
    fn register(&mut self, clips: &AvatarClips, clip: usize) {
        if self.registered[clip] {
            return;
        }
        self.registered[clip] = true;
        self.registration[self.registration_len] = clip;
        self.registration_len += 1;
        for t in &clips.clips[clip].tracks {
            match t.keys {
                AvatarKeys::Position(_) => self.position_bound[t.node] = true,
                AvatarKeys::Rotation(_) => self.rotation_bound[t.node] = true,
            }
        }
    }
    /// Incoming samples carry source effective weights/clocks. A zero-weight first
    /// request still establishes the named action's source registration order.
    pub fn sample(
        &mut self,
        source: &AvatarSource,
        clips: &AvatarClips,
        samples: &[AvatarClipSample],
    ) -> Result<&AvatarPalette> {
        self.sample_with_texting(source, clips, samples, None)
    }

    pub(super) fn sample_with_texting(
        &mut self,
        source: &AvatarSource,
        clips: &AvatarClips,
        samples: &[AvatarClipSample],
        texting: Option<AvatarClipSample>,
    ) -> Result<&AvatarPalette> {
        ensure!(
            source.owns(&self.source)
                && clips.owns(source)
                && Arc::ptr_eq(&self.clips.0, &clips.evaluation_identity.0),
            "avatar evaluator asset/clip owner mismatch"
        );
        let mut seen = [false; 64];
        for sample in samples {
            ensure!(
                sample.clip < clips.clips.len()
                    && sample.clip < 64
                    && !seen[sample.clip]
                    && sample.time.is_finite()
                    && sample.weight.is_finite()
                    && (0.0..=64.).contains(&sample.weight),
                "invalid avatar clip sample"
            );
            seen[sample.clip] = true;
        }
        self.weights.fill(0.);
        for sample in samples {
            self.register(clips, sample.clip);
            self.times[sample.clip] = sample.time;
            self.weights[sample.clip] = sample.weight;
        }
        self.index ^= 1;
        let current = self.index;
        let other = current ^ 1;
        self.position_weight.fill(0.);
        self.rotation_weight.fill(0.);
        for r in 0..self.registration_len {
            let clip = self.registration[r];
            let weight = self.weights[clip];
            if weight == 0. {
                continue;
            }
            let c = &clips.clips[clip];
            let (left, right, alpha) = span(&c.times, self.times[clip]);
            for track in &c.tracks {
                let node = track.node;
                let (l, r, a) = if track.keys.len() == 1 {
                    (0, 0, 0.)
                } else {
                    (left, right, alpha)
                };
                match &track.keys {
                    AvatarKeys::Position(v) => {
                        let input = if l == r {
                            v[l].map(f64::from)
                        } else {
                            std::array::from_fn(|i| {
                                f64::from(v[l][i]) * (1. - a) + f64::from(v[r][i]) * a
                            })
                        };
                        let prior = self.position_weight[node];
                        let sum = prior + weight;
                        self.position[current][node] = if prior == 0. {
                            input
                        } else {
                            let t = weight / sum;
                            std::array::from_fn(|i| {
                                self.position[current][node][i] * (1. - t) + input[i] * t
                            })
                        };
                        self.position_weight[node] = sum;
                    }
                    AvatarKeys::Rotation(v) => {
                        let input = if l == r {
                            v[l].map(f64::from)
                        } else {
                            slerp(v[l].map(f64::from), v[r].map(f64::from), a)
                        };
                        let prior = self.rotation_weight[node];
                        let sum = prior + weight;
                        self.rotation[current][node] = if prior == 0. {
                            input
                        } else {
                            slerp(self.rotation[current][node], input, weight / sum)
                        };
                        self.rotation_weight[node] = sum;
                    }
                }
            }
        }
        for node in 0..self.locals.len() {
            if self.position_bound[node] {
                let w = self.position_weight[node];
                if w < 1. {
                    let old = self.position[current][node];
                    let t = 1. - w;
                    let s = 1. - t;
                    self.position[current][node] =
                        std::array::from_fn(|i| old[i] * s + self.rest[node].translation[i] * t);
                }
                if self.position[current][node] != self.position[other][node] {
                    self.locals[node].translation = self.position[current][node];
                }
            }
            if self.rotation_bound[node] {
                let w = self.rotation_weight[node];
                if w < 1. {
                    self.rotation[current][node] = slerp(
                        self.rotation[current][node],
                        self.rest[node].rotation,
                        1. - w,
                    );
                }
                if self.rotation[current][node] != self.rotation[other][node] {
                    self.locals[node].rotation = self.rotation[current][node];
                }
            }
        }
        // Overlay local rotations only. Root, hips and feet stay on the
        // gait clock. Record the result in the comparison bank as well so
        // lowering the phone restores even otherwise static bones.
        if let Some(sample) = texting {
            let clip = &clips.clips[sample.clip];
            let (l, r, t) = span(&clip.times, sample.time);
            for track in &clip.tracks {
                let AvatarKeys::Rotation(keys) = &track.keys else { continue };
                let node = track.node;
                let name = source.rig.nodes[node].name.as_str();
                let arm = name.strip_prefix("Bip01_L_").or_else(|| name.strip_prefix("Bip01_R_"));
                if !name.starts_with("Bip01_Neck") && name != "Bip01_Head"
                    && !arm.is_some_and(|s| ["Clavicle","UpperArm","Forearm","Hand","Finger"]
                        .iter().any(|prefix| s.starts_with(prefix))) { continue; }
                let pose = if keys.len() == 1 { keys[0].map(f64::from) } else {
                    slerp(keys[l].map(f64::from), keys[r].map(f64::from), t)
                };
                let value = slerp(self.rotation[current][node], pose, sample.weight);
                self.rotation[current][node] = value;
                self.locals[node].rotation = value;
            }
        }
        self.refresh(source);
        Ok(&self.palette)
    }
    pub(super) fn refresh(&mut self, source: &AvatarSource) {
        self.refresh_globals(source);
        for (i, &node) in source.rig.joints.iter().enumerate() {
            self.palette[i] = (self.globals[node] * source.rig.inverse[i])
                .as_mat4()
                .to_cols_array_2d();
        }
    }
    pub(super) fn refresh_globals(&mut self, source: &AvatarSource) {
        for &i in &source.rig.order {
            let local = self.locals[i].matrix();
            self.globals[i] = source.rig.nodes[i]
                .parent
                .map_or(local, |p| self.globals[p] * local);
        }
    }
    pub(super) fn owns(&self, source: &AvatarSource) -> bool {
        source.owns(&self.source)
    }
    pub fn palette(&self) -> &AvatarPalette {
        &self.palette
    }
    pub fn locals(&self) -> &[AvatarLocal] {
        &self.locals
    }
    pub fn globals(&self) -> &[DMat4] {
        &self.globals
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + (self.locals.capacity() + self.rest.capacity()) * std::mem::size_of::<AvatarLocal>()
            + self.globals.capacity() * std::mem::size_of::<DMat4>()
            + self
                .position
                .iter()
                .map(|v| v.capacity() * 24)
                .sum::<usize>()
            + self
                .rotation
                .iter()
                .map(|v| v.capacity() * 32)
                .sum::<usize>()
            + self.position_bound.capacity()
            + self.rotation_bound.capacity()
            + (self.position_weight.capacity() + self.rotation_weight.capacity()) * 8
    }
}
