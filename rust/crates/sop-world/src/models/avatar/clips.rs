//! Source packed tracks and per-avatar inPlace/action fitting. No gameplay state.
use super::AvatarSource;
use crate::models::ModelIdentity;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
pub const MAX_CLIP_BYTES: usize = 8 * 1024 * 1024;
#[derive(Clone)]
pub enum AvatarKeys {
    Position(Vec<[f32; 3]>),
    Rotation(Vec<[f32; 4]>),
}
impl AvatarKeys {
    pub fn len(&self) -> usize {
        match self {
            Self::Position(v) => v.len(),
            Self::Rotation(v) => v.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn bytes(&self) -> usize {
        match self {
            Self::Position(v) => v.capacity() * 12,
            Self::Rotation(v) => v.capacity() * 16,
        }
    }
}
#[derive(Clone)]
pub struct AvatarTrack {
    pub node: usize,
    pub keys: AvatarKeys,
}
#[derive(Clone)]
pub struct AvatarClip {
    pub key: String,
    pub name: String,
    pub duration: f64,
    pub times: Vec<f32>,
    pub tracks: Vec<AvatarTrack>,
    pub action: bool,
}
impl AvatarClip {
    pub fn times<'a>(&'a self, track: &AvatarTrack) -> &'a [f32] {
        if track.keys.len() == 1 {
            &[0.]
        } else {
            &self.times
        }
    }
    pub fn retained_bytes(&self) -> usize {
        self.key.capacity()
            + self.name.capacity()
            + self.times.capacity() * 4
            + self.tracks.capacity() * std::mem::size_of::<AvatarTrack>()
            + self.tracks.iter().map(|t| t.keys.bytes()).sum::<usize>()
    }
}
#[derive(Clone)]
pub struct AvatarClips {
    pub clips: Vec<AvatarClip>,
    pub stride: [f64; 3],
    pub contact_phase: f64,
    pub standing: Vec<usize>,
    pub seated_hips: [f64; 3],
    owner: ModelIdentity,
    pub(super) evaluation_identity: ModelIdentity,
}
#[derive(Deserialize)]
struct Header {
    clips: Vec<Description>,
}
#[derive(Deserialize)]
struct Description {
    name: String,
    frames: usize,
    fps: u32,
    joints: Vec<String>,
    still: Vec<String>,
}
struct Plan {
    description: Description,
    start: usize,
    end: usize,
    decoded_bytes: usize,
}
fn plans(bytes: &[u8], nodes: &BTreeMap<&str, usize>) -> Result<Vec<Plan>> {
    ensure!(
        bytes.len() <= MAX_CLIP_BYTES && bytes.len() >= 4,
        "avatar clip encoded budget/header"
    );
    let header = u32::from_le_bytes(bytes[..4].try_into()?) as usize;
    ensure!(
        header <= 64 * 1024
            && header.is_multiple_of(2)
            && header + 4 <= bytes.len()
            && bytes.len().is_multiple_of(2),
        "avatar clip JSON/alignment budget"
    );
    let parsed: Header =
        serde_json::from_slice(&bytes[4..4 + header]).context("avatar clip header JSON")?;
    ensure!(parsed.clips.len() <= 64, "avatar clip count budget");
    let mut at = header + 4;
    let mut output = 0usize;
    let mut names = BTreeSet::new();
    let mut result = Vec::with_capacity(parsed.clips.len());
    for c in parsed.clips {
        ensure!(
            c.name.len() <= 128
                && names.insert(c.name.clone())
                && c.frames > 1
                && c.frames <= 2048
                && matches!(c.fps, 15 | 24 | 30),
            "avatar clip name/frame/rate profile"
        );
        ensure!(
            c.joints.len() + c.still.len() <= 128,
            "avatar clip track count budget"
        );
        let mut joints = BTreeSet::new();
        for n in c.joints.iter().chain(&c.still) {
            ensure!(
                n.len() <= 128 && nodes.contains_key(n.as_str()) && joints.insert(n),
                "unknown/duplicate avatar clip joint"
            );
        }
        let elements = c
            .frames
            .checked_mul(3)
            .and_then(|p| {
                c.joints
                    .len()
                    .checked_mul(c.frames)
                    .and_then(|n| n.checked_mul(4))
                    .and_then(|n| n.checked_add(p))
            })
            .and_then(|n| n.checked_add(c.still.len() * 4))
            .context("avatar clip dimensions overflow")?;
        let end = at
            .checked_add(elements * 2)
            .context("avatar clip input overflow")?;
        ensure!(end <= bytes.len(), "short avatar packed track data");
        output = output
            .checked_add(elements * 4 + c.frames * 4)
            .context("avatar clip output overflow")?;
        ensure!(output <= MAX_CLIP_BYTES, "avatar decoded clip budget");
        result.push(Plan {
            decoded_bytes: elements * 4 + c.frames * 4,
            description: c,
            start: at,
            end,
        });
        at = end;
    }
    ensure!(at == bytes.len(), "trailing avatar clip bytes");
    Ok(result)
}
fn decode(bytes: &[u8], plan: Plan, nodes: &BTreeMap<&str, usize>) -> Result<AvatarClip> {
    let c = plan.description;
    let mut at = plan.start;
    let mut take = |unit: f64| {
        let v = i16::from_le_bytes(bytes[at..at + 2].try_into().unwrap());
        at += 2;
        (f64::from(v) / unit) as f32
    };
    let positions = (0..c.frames)
        .map(|_| std::array::from_fn(|_| take(1000.)))
        .collect();
    let mut tracks = Vec::with_capacity(1 + c.joints.len() + c.still.len());
    tracks.push(AvatarTrack {
        node: nodes["Bip01"],
        keys: AvatarKeys::Position(positions),
    });
    for name in &c.joints {
        tracks.push(AvatarTrack {
            node: nodes[name.as_str()],
            keys: AvatarKeys::Rotation(
                (0..c.frames)
                    .map(|_| std::array::from_fn(|_| take(32767.)))
                    .collect(),
            ),
        });
    }
    for name in &c.still {
        tracks.push(AvatarTrack {
            node: nodes[name.as_str()],
            keys: AvatarKeys::Rotation(vec![std::array::from_fn(|_| take(32767.))]),
        });
    }
    debug_assert_eq!(at, plan.end);
    for track in &tracks {
        if let AvatarKeys::Rotation(values) = &track.keys {
            ensure!(
                values.iter().all(|q| (0.99..=1.01)
                    .contains(&q.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>())),
                "invalid avatar packed quaternion"
            );
        }
    }
    Ok(AvatarClip {
        key: c.name.clone(),
        name: c.name,
        duration: (c.frames - 1) as f64 / c.fps as f64,
        times: (0..c.frames)
            .map(|i| (i as f64 / c.fps as f64) as f32)
            .collect(),
        tracks,
        action: false,
    })
}
fn in_place(clip: &mut AvatarClip, root: usize, hips: f64) -> Result<f64> {
    let positions = clip
        .tracks
        .iter_mut()
        .find(|t| t.node == root && matches!(t.keys, AvatarKeys::Position(_)))
        .context("avatar clip root position missing")?;
    let AvatarKeys::Position(v) = &mut positions.keys else {
        unreachable!()
    };
    let first = v[0].map(f64::from);
    let last = v[v.len() - 1].map(f64::from);
    let t0 = f64::from(clip.times[0]);
    let duration = f64::from(*clip.times.last().unwrap()) - t0;
    ensure!(
        first[1] != 0. && duration > 0.,
        "avatar inPlace root height/duration"
    );
    let dx = last[0] - first[0];
    let dz = last[2] - first[2];
    let ratio = hips / first[1];
    for (p, &t) in v.iter_mut().zip(&clip.times) {
        let f = (f64::from(t) - t0) / duration;
        p[0] = (f64::from(p[0]) - (first[0] + dx * f)) as f32;
        p[1] = (f64::from(p[1]) * ratio) as f32;
        p[2] = (f64::from(p[2]) - (first[2] + dz * f)) as f32;
    }
    for t in &mut clip.times {
        *t = (f64::from(*t) - t0) as f32;
    }
    clip.duration = duration;
    Ok(dx.hypot(dz))
}
impl AvatarClips {
    pub fn prepare(source: &AvatarSource, motion: &[u8], actions: &[u8]) -> Result<Self> {
        ensure!(
            source
                .encoded_bytes
                .checked_add(motion.len())
                .and_then(|n| n.checked_add(actions.len()))
                .is_some_and(|n| n <= MAX_CLIP_BYTES),
            "avatar aggregate encoded asset budget"
        );
        let nodes: BTreeMap<_, _> = source
            .rig
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.name.as_str(), i))
            .collect();
        let motions = plans(motion, &nodes)?;
        let action_plans = plans(actions, &nodes)?;
        ensure!(
            motions
                .iter()
                .chain(&action_plans)
                .map(|p| p.decoded_bytes)
                .sum::<usize>()
                <= MAX_CLIP_BYTES,
            "avatar aggregate decoded clip budget"
        );
        let mut raw: BTreeMap<_, _> = motions
            .into_iter()
            .map(|p| {
                let c = decode(motion, p, &nodes)?;
                Ok((c.key.clone(), c))
            })
            .collect::<Result<_>>()?;
        let figure: BTreeMap<_, _> = action_plans
            .into_iter()
            .map(|p| {
                let c = decode(actions, p, &nodes)?;
                Ok((c.key.clone(), c))
            })
            .collect::<Result<_>>()?;
        let sex = if source.choice.female() { "f" } else { "m" };
        let hips = source.rig.nodes[source.rig.root].local.translation[1];
        ensure!((0.1..=2.).contains(&hips), "invalid avatar hip height");
        let mut clips = Vec::new();
        let mut stride = [0.; 3];
        for (i, (key, name)) in [
            ("walk", "walk_neutral_01"),
            ("jog", "run_slow_01"),
            ("run", "run_neutral_01"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut c = raw
                .remove(&format!("{sex}_{name}"))
                .context("required avatar gait missing")?;
            stride[i] = in_place(&mut c, source.rig.root, hips)?;
            c.key = key.to_string();
            clips.push(c);
        }
        let mut standing = Vec::new();
        for name in [
            "idle_neutral_01",
            "idle_neutral_02",
            "idle_neutral_09",
            "idle_look_around_01",
            "cell_phone_textmessage",
        ]
        .into_iter()
        .chain((!source.choice.female()).then_some("cell_phone_talk_01"))
        {
            let mut c = raw
                .remove(&format!("{sex}_{name}"))
                .context("required avatar standing clip missing")?;
            in_place(&mut c, source.rig.root, hips)?;
            c.key = name.to_string();
            standing.push(clips.len());
            clips.push(c);
        }
        let umbrella = if source.choice.female() {
            "umbrella_idle_01"
        } else {
            "umbrella_idle_02"
        };
        let mut c = raw
            .remove(&format!("{sex}_{umbrella}"))
            .context("required avatar umbrella missing")?;
        in_place(&mut c, source.rig.root, hips)?;
        c.key = "umbrella".to_string();
        let arm = AvatarClip {
            key: "arm".to_string(),
            name: "arm".to_string(),
            duration: c.duration,
            times: c.times.clone(),
            tracks: c
                .tracks
                .iter()
                .filter(|t| {
                    let name = &source.rig.nodes[t.node].name;
                    name.strip_prefix("Bip01_L_").is_some_and(|s| {
                        ["Clavicle", "UpperArm", "Forearm", "Hand", "Finger"]
                            .iter()
                            .any(|p| s.starts_with(p))
                    })
                })
                .cloned()
                .collect(),
            action: false,
        };
        clips.push(c);
        clips.push(arm);
        // Preserve the source packed file's action order, not BTreeMap key order:
        // first activation order is observable in quaternion weighted accumulation.
        for plan in plans(actions, &nodes)? {
            let name = plan.description.name;
            if name.ends_with("Male") {
                continue;
            }
            let riding = matches!(name.as_str(), "bike" | "moto" | "bikeStand" | "motoStand");
            let chosen = if riding && !source.choice.female() {
                figure
                    .get(&(name.clone() + "Male"))
                    .or_else(|| figure.get(&name))
            } else {
                figure.get(&name)
            }
            .context("required avatar action missing")?;
            let mut c = chosen.clone();
            c.key = name.clone();
            c.name = name;
            c.action = true;
            let AvatarKeys::Position(v) = &mut c.tracks[0].keys else {
                unreachable!()
            };
            for p in v {
                for value in p {
                    *value = (f64::from(*value) * hips) as f32;
                }
            }
            clips.push(c);
        }
        ensure!(clips.len() <= 64, "prepared avatar clip count budget");
        let getin = clips
            .iter()
            .find(|c| c.key == "getin")
            .context("avatar getin action missing")?;
        let AvatarKeys::Position(p) = &getin.tracks[0].keys else {
            unreachable!()
        };
        let seated = glam::DVec3::from_array(p.last().unwrap().map(f64::from));
        let globals = source.rig.rest_globals();
        let seated_hips = source.rig.nodes[source.rig.root]
            .parent
            .map_or(seated, |p| globals[p].transform_point3(seated))
            .to_array();
        let result = Self {
            clips,
            stride,
            standing,
            seated_hips,
            contact_phase: if source.choice.female() { 0.425 } else { 0.97 },
            owner: source.identity(),
            evaluation_identity: ModelIdentity(Arc::new(())),
        };
        ensure!(
            result.retained_bytes() <= MAX_CLIP_BYTES,
            "prepared avatar clip storage budget"
        );
        Ok(result)
    }
    pub fn owns(&self, source: &AvatarSource) -> bool {
        source.owns(&self.owner)
    }
    pub fn index(&self, key: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.key == key)
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.clips.capacity() * std::mem::size_of::<AvatarClip>()
            + self
                .clips
                .iter()
                .map(AvatarClip::retained_bytes)
                .sum::<usize>()
            + self.standing.capacity() * std::mem::size_of::<usize>()
    }
}
