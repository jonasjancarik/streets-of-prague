//! Read-only source DriverExit placement and the real retained phone attachment.
//! Neither advances gameplay clocks nor allocates resources on first visibility.
use super::{AvatarEvaluator, AvatarSource, AvatarSurfaceVertex, math};
use crate::models::{ActorVertex, ModelIdentity, hatch_geometry};
use anyhow::{Context as _, Result, ensure};
use glam::{DMat3, DMat4, DQuat, DVec3};

/// Copied source DriverExit state. A stationary seated player uses elapsed=0;
/// the host owns reseating, elapsed advancement and the authoritative seat fit.
#[derive(Clone, Copy, Debug)]
pub struct AvatarSeat {
    pub seat: DMat4,
    pub door: [f64; 2],
    pub elapsed: f64,
    pub duration: f64,
}
pub fn avatar_front() -> DQuat {
    DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2)
}
pub(super) fn matrix_valid(m: DMat4) -> bool {
    m.is_finite()
        && m.determinant().is_finite()
        && m.determinant() != 0.
        && m.x_axis.w == 0.
        && m.y_axis.w == 0.
        && m.z_axis.w == 0.
        && m.w_axis.w == 1.
}
/// THREE.Quaternion.slerp, distinct from the mixer's slerpFlat approximation.
fn slerp(a: DQuat, mut b: DQuat, t: f64) -> DQuat {
    if t == 0. {
        return a;
    }
    if t == 1. {
        return b;
    }
    let mut dot = a.dot(b);
    if dot < 0. {
        b = -b;
        dot = -dot;
    }
    if dot >= 1. {
        return a;
    }
    let square = 1. - dot * dot;
    if square <= f64::EPSILON {
        return math::normalized(DQuat::from_array(std::array::from_fn(|i| {
            a.to_array()[i] * (1. - t) + b.to_array()[i] * t
        })));
    }
    let sin = square.sqrt();
    let theta = sin.atan2(dot);
    let ra = ((1. - t) * theta).sin() / sin;
    let rb = (t * theta).sin() / sin;
    DQuat::from_array(std::array::from_fn(|i| {
        a.to_array()[i] * ra + b.to_array()[i] * rb
    }))
}
impl AvatarSeat {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matrix_valid(self.seat)
                && self.door.iter().all(|v| v.is_finite())
                && self.elapsed.is_finite()
                && self.elapsed >= 0.
                && self.duration.is_finite()
                && self.duration > 0.,
            "invalid source avatar seat descriptor"
        );
        Ok(())
    }
    pub fn progress(&self) -> f64 {
        (self.elapsed / self.duration).min(1.)
    }
    pub fn standing_weight(&self) -> f64 {
        math::smooth(self.progress(), 0.45, 1.)
    }
    pub fn seated_phase(&self) -> f64 {
        1. - math::smooth(self.progress(), 0.03, 0.87)
    }
    /// Returns placement BEFORE the caller multiplies strideYaw and source TURN.
    /// Ordinary source placement ignores target scale; seat scale eases to one.
    pub fn place(&self, target: DMat4, seated_hips: [f64; 3]) -> Result<DMat4> {
        self.place_from(target, math::rotate(avatar_front(), DVec3::from_array(seated_hips)))
    }
    /// Source people.ts uses the FigureKit hips directly, with identity front.
    pub fn place_figure(&self, target: DMat4) -> Result<DMat4> {
        self.place_from(target, DVec3::new(-0.06, 0.46, 0.))
    }
    fn place_from(&self, target: DMat4, seated_hips: DVec3) -> Result<DMat4> {
        self.validate()?;
        ensure!(
            matrix_valid(target) && seated_hips.is_finite(),
            "invalid source avatar placement target"
        );
        let (position, turn, _) = math::decompose(target);
        let (_, facing, size) = math::decompose(self.seat);
        let u = math::smooth(self.progress(), 0., 1.);
        let back = 1. - u;
        let start = self.seat.transform_point3(-seated_hips);
        let door = DVec3::new(self.door[0], (start.y + position.y) * 0.5, -self.door[1]);
        let position = position * (u * u) + door * (2. * u * back) + start * (back * back);
        let turn = slerp(turn, facing, 1. - math::smooth(self.progress(), 0.20, 0.95));
        let scale = size + (DVec3::ONE - size) * u;
        Ok(DMat4::from_scale_rotation_translation(
            scale, turn, position,
        ))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AvatarPhonePose {
    pub model: DMat4,
    pub normal: DMat3,
}
#[derive(Clone)]
pub struct AvatarPhone {
    pub vertices: Vec<ActorVertex>,
    pub surface: Vec<AvatarSurfaceVertex>,
    pub indices: Vec<u32>,
    pub color: [f32; 3],
    owner: ModelIdentity,
    hand: usize,
    local: DMat4,
}
impl AvatarPhone {
    pub fn owns(&self, source: &AvatarSource) -> bool {
        source.owns(&self.owner)
    }
    pub fn prepare(source: &AvatarSource) -> Result<Self> {
        let hand = source
            .rig
            .nodes
            .iter()
            .position(|n| n.name == "Bip01_R_Hand")
            .context("source avatar has no right hand for required phone attachment")?;
        let globals = source.rig.rest_globals();
        let (_, _, scale) = math::decompose(globals[hand]);
        ensure!(
            scale.x.is_finite() && scale.x > 0.,
            "invalid source phone hand scale"
        );
        let cm = 1. / scale.x;
        let local = DMat4::from_scale_rotation_translation(
            DVec3::splat(cm),
            DQuat::IDENTITY,
            DVec3::new(0.06, 0.022, 0.012) * cm,
        );
        let geometry = hatch_geometry::box_geometry(0.145, 0.008, 0.07, 1);
        let vertices = geometry
            .positions
            .iter()
            .zip(&geometry.normals)
            .map(|(&position, &normal)| ActorVertex {
                position,
                normal,
                color: [1.; 3],
                joints: [0; 4],
                weights: [0.; 4],
            })
            .collect();
        Ok(Self {
            vertices,
            surface: vec![
                AvatarSurfaceVertex {
                    uv: [0.; 2],
                    alpha: 1.
                };
                geometry.positions.len()
            ],
            indices: geometry.indices,
            color: hatch_geometry::rgb(0x15161a),
            owner: source.identity(),
            hand,
            local,
        })
    }
    pub fn local(&self) -> DMat4 {
        self.local
    }
    /// The final root includes source TURN and DriverExit scale. The hand is
    /// sampled/corrected once and shared with every draw pass.
    pub fn pose(
        &self,
        source: &AvatarSource,
        evaluator: &AvatarEvaluator,
        root: DMat4,
        visible: bool,
    ) -> Result<Option<AvatarPhonePose>> {
        ensure!(
            source.owns(&self.owner) && evaluator.owns(source),
            "avatar phone owner mismatch"
        );
        ensure!(matrix_valid(root), "invalid source phone root transform");
        if !visible {
            return Ok(None);
        }
        let model = root * evaluator.globals()[self.hand] * self.local;
        ensure!(matrix_valid(model), "invalid posed source phone transform");
        Ok(Some(AvatarPhonePose {
            model,
            normal: DMat3::from_mat4(model).inverse().transpose(),
        }))
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.vertices.capacity() * std::mem::size_of::<ActorVertex>()
            + self.surface.capacity() * std::mem::size_of::<AvatarSurfaceVertex>()
            + self.indices.capacity() * std::mem::size_of::<u32>()
    }
    pub fn stream_bytes(&self) -> usize {
        self.vertices.len() * std::mem::size_of::<ActorVertex>()
            + self.surface.len() * std::mem::size_of::<AvatarSurfaceVertex>()
            + self.indices.len() * std::mem::size_of::<u32>()
    }
}
