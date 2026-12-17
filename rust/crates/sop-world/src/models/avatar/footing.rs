//! Source avatarGaze.ts/playerFooting.ts corrections on a retained source rig.
//! Ground is borrowed synchronously; no tile references or gameplay mutation.
use super::{
    AvatarEvaluator, AvatarSource,
    math::{conjugate, decompose, from_unit, rotate, smooth, unit},
};
use crate::models::ModelIdentity;
use anyhow::{Context as _, Result, ensure};
use glam::{DMat4, DQuat, DVec3};
#[derive(Clone, Copy)]
pub struct AvatarContactInput {
    pub root: DMat4,
    pub camera_forward: [f64; 3],
    pub dt: f64,
    pub gaze: f64,
    pub floor: f64,
    pub grounded: f64,
    pub phase: f64,
    pub plant: f64,
}
struct GazeJoint {
    node: usize,
    share: f64,
    base: DQuat,
}
struct Gaze {
    joints: [GazeJoint; 3],
    applied: bool,
    yaw: f64,
    pitch: f64,
}
struct Leg {
    thigh: usize,
    shin: usize,
    foot: usize,
    toe: usize,
    offset: f64,
    base: [DQuat; 3],
    applied: bool,
    planted: bool,
    plant_x: f64,
    plant_z: f64,
    sole_normal: DVec3,
}
pub struct AvatarCorrections {
    owner: ModelIdentity,
    gaze: Gaze,
    legs: [Leg; 2],
}
struct Context<'a> {
    source: &'a AvatarSource,
    evaluator: &'a mut AvatarEvaluator,
    root: DMat4,
}
impl Context<'_> {
    fn world(&self, node: usize) -> DMat4 {
        self.root * self.evaluator.globals[node]
    }
    fn position(&self, node: usize) -> DVec3 {
        self.world(node).w_axis.truncate()
    }
    fn rotation(&self, node: usize) -> DQuat {
        decompose(self.world(node)).1
    }
    fn local(&self, node: usize) -> DQuat {
        DQuat::from_array(self.evaluator.locals[node].rotation)
    }
    fn set(&mut self, node: usize, q: DQuat) {
        self.evaluator.locals[node].rotation = q.to_array();
        self.evaluator.refresh_globals(self.source);
    }
    fn parent_rotation(&self, node: usize) -> DQuat {
        self.source.rig.nodes[node]
            .parent
            .map_or_else(|| decompose(self.root).1, |p| self.rotation(p))
    }
}
impl Gaze {
    fn restore(&mut self, e: &mut AvatarEvaluator) {
        if self.applied {
            for j in &self.joints {
                e.locals[j.node].rotation = j.base.to_array();
            }
            self.applied = false;
        }
    }
    fn release(&mut self, e: &mut AvatarEvaluator) {
        self.restore(e);
        self.yaw = 0.;
        self.pitch = 0.;
    }
    fn apply(&mut self, c: &mut Context<'_>, input: AvatarContactInput) {
        let root_rotation = decompose(input.root).1;
        let heading = rotate(root_rotation, DVec3::Z);
        let sight = DVec3::from_array(input.camera_forward);
        let flat = sight.x.hypot(sight.z);
        let angle = if flat < 0.1 {
            self.yaw
        } else {
            (heading.z * sight.x - heading.x * sight.z)
                .atan2(heading.x * sight.x + heading.z * sight.z)
        };
        let follow = input.gaze * (1. - smooth(angle.abs(), 1.68, 2.72));
        let target_yaw = angle.clamp(-0.98, 0.98) * follow;
        let target_pitch = sight.y.atan2(flat).clamp(-0.30, 0.34) * follow;
        let ease = 1. - (-input.dt.max(0.) * 9.).exp();
        self.yaw += (target_yaw - self.yaw) * ease;
        self.pitch += (target_pitch - self.pitch) * ease;
        if self.yaw.abs() + self.pitch.abs() < 0.002 || input.gaze < 0.01 {
            return;
        }
        let axis = unit(heading.cross(DVec3::Y));
        for joint in &mut self.joints {
            joint.base = c.local(joint.node);
            let parent = c.parent_rotation(joint.node);
            let turn = DQuat::from_axis_angle(DVec3::Y, self.yaw * joint.share);
            let tilt = DQuat::from_axis_angle(axis, self.pitch * joint.share);
            let local = conjugate(parent) * turn * tilt * parent;
            c.set(joint.node, local * joint.base);
        }
        self.applied = true;
    }
}
impl Leg {
    fn restore(&mut self, e: &mut AvatarEvaluator) {
        if self.applied {
            for (node, q) in [self.thigh, self.shin, self.foot]
                .into_iter()
                .zip(self.base)
            {
                e.locals[node].rotation = q.to_array();
            }
            self.applied = false;
        }
    }
    fn reset(&mut self, e: &mut AvatarEvaluator) {
        self.restore(e);
        self.offset = 0.;
        self.planted = false;
        self.sole_normal = DVec3::Y;
    }
    fn rotate(c: &mut Context<'_>, node: usize, from: DVec3, to: DVec3) {
        let parent = c.parent_rotation(node);
        let change = conjugate(parent) * from_unit(unit(from), unit(to)) * parent;
        c.set(node, change * c.local(node));
    }
    fn pose(
        &mut self,
        c: &mut Context<'_>,
        input: AvatarContactInput,
        contact: f64,
        ground: &mut dyn FnMut(f64, f64) -> f64,
    ) {
        let weight = input.grounded;
        if weight < 0.01 {
            return;
        }
        let ankle = c.position(self.foot);
        let (mut x, mut z) = (ankle.x, ankle.z);
        if contact > 0. {
            let sole = c.position(self.toe);
            if !self.planted || (sole.x - self.plant_x).hypot(sole.z - self.plant_z) > 0.55 {
                self.plant_x = sole.x;
                self.plant_z = sole.z;
            }
            let (dx, dz) = (self.plant_x - sole.x, self.plant_z - sole.z);
            let distance = dx.hypot(dz);
            let follow = (0.20 / if distance == 0. { 1. } else { distance }).min(1.) * contact;
            x += dx * follow;
            z += dz * follow;
        }
        self.planted = contact > 0.;
        let height = ground(x, z);
        let difference = height - input.floor;
        if !difference.is_finite() || difference.abs() >= 0.30 {
            self.reset(c.evaluator);
            return;
        }
        let ease = 1. - (-18. * input.dt.max(0.)).exp();
        self.offset += (difference * weight - self.offset) * ease;
        let mut measured = DVec3::Y;
        let planted = weight * (1. - smooth(ankle.y - input.floor, 0.16, 0.32));
        if planted > 0.01 {
            let toe = c.position(self.toe) - ankle;
            let span = toe.x.hypot(toe.z);
            if span > 0.03 {
                let (fx, fz) = (toe.x / span, toe.z / span);
                let along = (ground(x + fx * 0.20, z + fz * 0.20) - height) / 0.20;
                let across = (ground(x - fz * 0.14, z + fx * 0.14) - height) / 0.14;
                if (along + across).is_finite() && along.hypot(across) < 0.55 {
                    measured = unit(DVec3::new(
                        -(along * fx - across * fz) * planted,
                        1.,
                        -(along * fz + across * fx) * planted,
                    ));
                }
            }
        }
        self.sole_normal = unit(self.sole_normal + (measured - self.sole_normal) * ease);
        if self.offset.abs() < 0.008
            && self.sole_normal.y > 0.9995
            && (x - ankle.x).abs() + (z - ankle.z).abs() < 0.002
        {
            return;
        }
        self.solve(c, ankle, DVec3::new(x, ankle.y + self.offset, z));
    }
    fn sit(&mut self, c: &mut Context<'_>, seat: DMat4, inverse: DMat4, weight: f64) {
        let ankle = c.position(self.foot);
        let mut target = inverse.transform_point3(ankle);
        let toe = inverse.transform_point3(c.position(self.toe));
        let lift = (-0.12 - target.y.min(toe.y)).max(0.);
        if lift < 0.001 { return; }
        target.y += lift * weight;
        self.sole_normal = DVec3::Y;
        self.solve(c, ankle, seat.transform_point3(target));
    }
    fn solve(&mut self, c: &mut Context<'_>, ankle: DVec3, target: DVec3) {
        let hip = c.position(self.thigh);
        let knee = c.position(self.shin);
        let mut axis = target - hip;
        let distance = axis.length();
        let upper = hip.distance(knee);
        let lower = knee.distance(ankle);
        if distance < 0.01 || upper < 0.01 || lower < 0.01 {
            return;
        }
        axis /= distance;
        let mut bend = knee - hip;
        bend -= axis * bend.dot(axis);
        if bend.length_squared() < 0.00001 {
            return;
        }
        bend = unit(bend);
        let reach = distance.clamp((upper - lower).abs() + 0.0001, upper + lower - 0.0001);
        let along = (reach * reach + upper * upper - lower * lower) / (2. * reach);
        bend = bend * (upper * upper - along * along).max(0.).sqrt() + axis * along;
        let target = hip + axis * reach;
        self.base = [c.local(self.thigh), c.local(self.shin), c.local(self.foot)];
        let ankle_turn = from_unit(DVec3::Y, self.sole_normal) * c.rotation(self.foot);
        Self::rotate(c, self.thigh, knee - hip, bend);
        let knee = c.position(self.shin);
        let ankle = c.position(self.foot);
        Self::rotate(c, self.shin, ankle - knee, target - knee);
        let parent = c.parent_rotation(self.foot);
        c.set(self.foot, conjugate(parent) * ankle_turn);
        self.applied = true;
    }
}
impl AvatarCorrections {
    // Existing constructor's exact3/2 Vecs coexist before becoming inline
    // arrays. Four bounded64B bone-name format slots cover its literal names
    // and ordinary failure context; none survives in the controller.
    pub(super) const PREPARATION_HEAP_BYTES:usize=3*std::mem::size_of::<GazeJoint>()
        +2*std::mem::size_of::<Leg>()+4*64;

    pub fn new(source: &AvatarSource) -> Result<Self> {
        let node = |name: &str| -> Result<usize> {
            let index = source
                .rig
                .nodes
                .iter()
                .position(|n| n.name == name)
                .with_context(|| format!("avatar correction bone {name} missing"))?;
            ensure!(
                source.rig.nodes[index].parent.is_some(),
                "avatar correction bone has no parent"
            );
            Ok(index)
        };
        let mut joints = Vec::with_capacity(3);
        for (name, share) in [
            ("Bip01_Spine2", 0.28),
            ("Bip01_Neck", 0.34),
            ("Bip01_Head", 0.38),
        ] {
            joints.push(GazeJoint {
                node: node(name)?,
                share,
                base: DQuat::IDENTITY,
            });
        }
        let mut legs = Vec::with_capacity(2);
        for side in ["L", "R"] {
            legs.push(Leg {
                thigh: node(&format!("Bip01_{side}_Thigh"))?,
                shin: node(&format!("Bip01_{side}_Calf"))?,
                foot: node(&format!("Bip01_{side}_Foot"))?,
                toe: node(&format!("Bip01_{side}_Toe0"))?,
                offset: 0.,
                base: [DQuat::IDENTITY; 3],
                applied: false,
                planted: false,
                plant_x: 0.,
                plant_z: 0.,
                sole_normal: DVec3::Y,
            });
        }
        Ok(Self {
            owner: source.identity(),
            gaze: Gaze {
                joints: joints.try_into().ok().unwrap(),
                applied: false,
                yaw: 0.,
                pitch: 0.,
            },
            legs: legs.try_into().ok().unwrap(),
        })
    }
    fn check(&self, source: &AvatarSource, e: &AvatarEvaluator) -> Result<()> {
        ensure!(
            source.owns(&self.owner) && e.owns(source),
            "avatar correction source owner mismatch"
        );
        Ok(())
    }
    /// Source order is restore -> mixer sample -> apply. Corrections never modify
    /// the mixer's original/accumulation buffers. This step updates locals only.
    pub fn restore(&mut self, source: &AvatarSource, e: &mut AvatarEvaluator) -> Result<()> {
        self.check(source, e)?;
        self.gaze.restore(e);
        for leg in &mut self.legs {
            leg.restore(e);
        }
        Ok(())
    }
    pub fn release(&mut self, source: &AvatarSource, e: &mut AvatarEvaluator) -> Result<()> {
        self.check(source, e)?;
        self.gaze.release(e);
        for leg in &mut self.legs {
            leg.reset(e);
        }
        e.refresh(source);
        Ok(())
    }
    // Input seat validated by the controller. Keep shoes inside the cabin
    // using the car's frame even when its roof is on the road.
    pub(super) fn sit(&mut self, source: &AvatarSource, evaluator: &mut AvatarEvaluator,
        root: DMat4, seat: DMat4, weight: f64) -> Result<()> {
        self.check(source, evaluator)?;
        if weight < 0.01 { return Ok(()); }
        let mut c = Context { source, evaluator, root };
        let inverse = seat.inverse();
        for leg in &mut self.legs {
            leg.sit(&mut c, seat, inverse, weight);
        }
        c.evaluator.refresh(source);
        Ok(())
    }
    pub fn apply(
        &mut self,
        source: &AvatarSource,
        e: &mut AvatarEvaluator,
        input: AvatarContactInput,
        ground: Option<&mut dyn FnMut(f64, f64) -> f64>,
    ) -> Result<()> {
        self.check(source, e)?;
        let determinant = input.root.determinant();
        ensure!(
            input.root.is_finite()
                && determinant.is_finite()
                && determinant != 0.
                && [input.root.x_axis, input.root.y_axis, input.root.z_axis]
                    .iter()
                    .all(|v| {
                        let length = v.truncate().length();
                        length.is_finite() && length > 0.
                    })
                && input.root.x_axis.w == 0.
                && input.root.y_axis.w == 0.
                && input.root.z_axis.w == 0.
                && input.root.w_axis.w == 1.,
            "invalid avatar correction root"
        );
        ensure!(
            input.camera_forward.iter().all(|v| v.is_finite())
                && (DVec3::from_array(input.camera_forward).length_squared() - 1.).abs() < 1e-6
                && input.dt.is_finite()
                && (0.0..=3600.).contains(&input.dt)
                && input.floor.is_finite()
                && input.phase.is_finite()
                && (-2.0..=2.).contains(&input.phase)
                && [input.gaze, input.grounded, input.plant]
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.).contains(v)),
            "invalid avatar correction input"
        );
        let mut c = Context {
            source,
            evaluator: e,
            root: input.root,
        };
        self.gaze.apply(&mut c, input);
        if input.grounded > 0.01 {
            if let Some(ground) = ground {
                for (i, leg) in self.legs.iter_mut().enumerate() {
                    let step = input.phase - i as f64 * 0.5;
                    let rounded = (step + 0.5).floor();
                    let contact = input.plant * (1. - smooth((step - rounded).abs(), 0.095, 0.175));
                    leg.pose(&mut c, input, contact, ground);
                }
            } else {
                for leg in &mut self.legs {
                    leg.reset(c.evaluator);
                }
            }
        } else {
            for leg in &mut self.legs {
                leg.reset(c.evaluator);
            }
        }
        c.evaluator.refresh(source);
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
    }
}
