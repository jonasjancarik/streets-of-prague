//! Owned foreground render inputs. Simulation owns identity/pose/action; the host
//! resolves assets and the renderer owns buffers, bindings and skeleton palettes.
//! IDs are scoped to a Game lifetime; dynamic traffic identity is a later contract.
use crate::play::{Game, Ground, View};
use serde::Serialize;
pub mod avatar_claims;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ActorId(pub u64);
pub const PLAYER: ActorId = ActorId(1);
pub const PLAYER_CAR: ActorId = ActorId(2);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelId {
    Avatar,
    Hatchback,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Transform {
    /// East, north, height in map metres; basis is forward, left, up.
    pub origin: [f64; 3],
    pub axes: [[f64; 3]; 3],
}
impl Transform {
    /// Retain map precision for source skin placement and fitted cabin matrices.
    pub fn render_matrix_f64(self) -> glam::DMat4 {
        let axis = |a: [f64; 3]| glam::DVec4::new(a[0], a[2], -a[1], 0.);
        glam::DMat4::from_cols(
            axis(self.axes[0]),
            axis(self.axes[2]),
            -axis(self.axes[1]),
            glam::DVec4::new(self.origin[0], self.origin[2], -self.origin[1], 1.),
        )
    }
    fn from_render_matrix(m: glam::DMat4) -> Self {
        let map = |v: glam::DVec4| [v.x, -v.z, v.y];
        Self {
            origin: map(m.w_axis),
            axes: [map(m.x_axis), map(-m.z_axis), map(m.y_axis)],
        }
    }
    pub fn render_matrix(self) -> [[f32; 4]; 4] {
        let axis = |a: [f64; 3]| glam::Vec4::new(a[0] as f32, a[2] as f32, -a[1] as f32, 0.);
        glam::Mat4::from_cols(
            axis(self.axes[0]),
            axis(self.axes[2]),
            -axis(self.axes[1]),
            glam::Vec4::new(
                self.origin[0] as f32,
                self.origin[2] as f32,
                -self.origin[1] as f32,
                1.,
            ),
        )
        .to_cols_array_2d()
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct AnimationInput {
    pub action: Option<crate::player::AnimationState>,
    pub elapsed: f64,
    pub gait_phase: f64,
    pub walk_blend: f32,
    pub speed: f64,
    pub steering: f64,
    pub door_angles: [f32; 4],
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ActorFrame {
    pub id: ActorId,
    pub model: ModelId,
    pub transform: Transform,
    pub horizontal_velocity: [f64; 2],
    pub support_level: Option<i32>,
    pub visible: bool,
    pub animation: AnimationInput,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ForegroundFrame {
    pub actors: [ActorFrame; 2],
    /// Fixed foreground attachment, distinct from dynamic city actor identity.
    pub canopy: Option<[[f32; 4]; 4]>,
    pub view: View,
    pub paused: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtractError {
    Unready,
    NonFinite,
    Unsupported,
}
/// One authoritative body pose for foreground and ordinary loose/city cars.
/// Actual solver output wins while retained Physics exists. Otherwise this is
/// CarPool's plain-car four-height/YZX placement, including lean and rollover.
/// No world query mutates support and no render call creates Physics.
pub fn car_transform(
    car: &crate::driving::Car,
    support: &crate::support::Support,
    world: &impl Ground,
) -> Result<Transform, ExtractError> {
    if car.two_wheel().is_some() && car.physical.is_some() {
        return Err(ExtractError::Unsupported);
    }
    if car.physical.is_some() || car.external_motion.is_some() {
        let transform = Transform {
            origin: car.origin,
            axes: car.axes,
        };
        if !transform
            .origin
            .into_iter()
            .chain(transform.axes.into_iter().flatten())
            .all(f64::is_finite)
        {
            return Err(ExtractError::NonFinite);
        }
        return Ok(transform);
    }
    car_ground_transform(car,support,world)
}
/// Source CarPool's accepted pre-body ground placement (`springGround`).
/// This is the existing four-height/YZX branch, in its original query order.
/// Physics remains the sole body pose; a picture owner may retain this separate
/// ground result once for Source under-car shade, including physical cars.
pub fn car_ground_transform(car:&crate::driving::Car,support:&crate::support::Support,world:&impl Ground)->Result<Transform,ExtractError>{
    let shape = car.dimensions();
    if ![car.x, car.y, car.h, car.lean(), shape.length, shape.width]
        .into_iter()
        .all(f64::is_finite)
        || shape.length <= 0.
        || shape.width <= 0.
        || support.height.is_some_and(|h| !h.is_finite())
    {
        return Err(ExtractError::NonFinite);
    }
    let (fx, fy) = (car.h.cos(), car.h.sin());
    let l = shape.length / 2.;
    let w = shape.width / 2.;
    let points = [
        [car.x + fx * l, car.y + fy * l],
        [car.x - fx * l, car.y - fy * l],
        [car.x - fy * w, car.y + fx * w],
        [car.x + fy * w, car.y - fx * w],
    ];
    if !world.ready(car.x, car.y) || !points.into_iter().all(|[x, y]| world.ready(x, y)) {
        return Err(ExtractError::Unready);
    }
    let view = support.view(world);
    // Preserve source provider call order: front, back, left, right.
    let [hf, hb, hl, hr] = points.map(|[x, y]| view.height(x, y));
    if ![hf, hb, hl, hr].into_iter().all(f64::is_finite) {
        return Err(ExtractError::NonFinite);
    }
    let lift = if car.two_wheel().is_some_and(|s| s.tipped.is_some()) {
        car.lean().sin().abs() * shape.width / 2.
    } else {
        car.rollover()
            .map_or(0., |r| r.snapshot().lift - car.sunk())
    };
    let height = (hf + hb + hl + hr) / 4. + lift;
    let bank = (hl - hr).atan2(2. * w) - car.lean();
    let pitch = (hf - hb).atan2(2. * l);
    // Three Object3D Euler order YZX: model x forward, y up, z right.
    let matrix = glam::DMat4::from_translation(glam::DVec3::new(car.x, height, -car.y))
        * glam::DMat4::from_rotation_y(car.h)
        * glam::DMat4::from_rotation_z(pitch)
        * glam::DMat4::from_rotation_x(bank);
    if !matrix.is_finite() {
        return Err(ExtractError::NonFinite);
    }
    Ok(Transform::from_render_matrix(matrix))
}
/// Compatibility entry point for callers already holding a validated ready
/// frame. Native refresh should use try_extract and retain its prior frame on Err.
pub fn extract(game: &Game, world: &impl Ground) -> ForegroundFrame {
    try_extract(game, world).expect("foreground extraction requires finite ready actor poses")
}
pub fn try_extract(game: &Game, world: &impl Ground) -> Result<ForegroundFrame, ExtractError> {
    let c = &game.car;
    let car_transform = car_transform(c, &game.car_support, world)?;
    extract_with_car_pose(game, c, &game.car_support, car_transform, None, world)
}
/// Explicit host body context: this slot is the original actual hatch, even
/// while Game.car owns a controlled city cycle. The supplied pose may be the
/// body's last genuine held transform when its own support leaves residency;
/// the host must validate its body/key owner before calling. No ground query
/// for the parked hatch is made here, so it cannot stall a ready active player.
pub fn try_extract_with_hatch_pose(
    game: &Game,
    hatch: &crate::driving::Car,
    support: &crate::support::Support,
    pose: Transform,
    world: &impl Ground,
) -> Result<ForegroundFrame, ExtractError> {
    let active = if game.driving && game.car.two_wheel().is_some() {
        Some(car_transform(&game.car, &game.car_support, world)?)
    } else {
        None
    };
    try_extract_with_body_poses(game, hatch, support, pose, active, world)
}
/// Native explicit original-hatch and currently controlled body poses. The
/// active pose is used only for the hidden seated SELF root, never model slot2.
pub fn try_extract_with_body_poses(
    game: &Game,
    hatch: &crate::driving::Car,
    support: &crate::support::Support,
    pose: Transform,
    active: Option<Transform>,
    world: &impl Ground,
) -> Result<ForegroundFrame, ExtractError> {
    if !hatch
        .four_wheel()
        .is_some_and(|c| c.class == crate::vehicle::FourWheelClass::Hatch && c.variant.is_none())
    {
        return Err(ExtractError::Unsupported);
    }
    extract_checked_hatch_poses(game,hatch,support,pose,active,world)
}
/// Catalogue-backed Source Hatch geometry, selected only by an authenticated
/// host stock/model owner. The legacy explicit baseline entry keeps its gate.
pub fn try_extract_with_source_hatch_poses(game:&Game,hatch:&crate::driving::Car,support:&crate::support::Support,pose:Transform,active:Option<Transform>,world:&impl Ground)->Result<ForegroundFrame,ExtractError>{
    if !hatch.four_wheel().is_some_and(|c|c.class==crate::vehicle::FourWheelClass::Hatch&&crate::vehicle::matches_car(hatch)){return Err(ExtractError::Unsupported);}
    extract_checked_hatch_poses(game,hatch,support,pose,active,world)
}
fn extract_checked_hatch_poses(game:&Game,hatch:&crate::driving::Car,support:&crate::support::Support,pose:Transform,active:Option<Transform>,world:&impl Ground)->Result<ForegroundFrame,ExtractError>{
    if !pose
        .origin
        .into_iter()
        .chain(pose.axes.into_iter().flatten())
        .all(f64::is_finite)
    {
        return Err(ExtractError::NonFinite);
    }
    // The hidden walking figure remains at its mount point in the source.
    // Mounted SELF uses the actual controlled cycle root instead; sampling the
    // old walking support after it leaves residency would stall a ready rider.
    if active.is_some_and(|p| {
        !p.origin
            .into_iter()
            .chain(p.axes.into_iter().flatten())
            .all(f64::is_finite)
    }) {
        return Err(ExtractError::NonFinite);
    }
    let mounted = if game.driving { active } else { None };
    extract_with_car_pose(game, hatch, support, pose, mounted, world)
}
/// A retired original remains genuine inert storage, never a world model or
/// ground query. Its supplied last actual pose only fills the hidden fixed slot;
/// current SELF/City placement continues to use the real active body.
pub fn try_extract_with_retired_hatch(
    game:&Game,hatch:&crate::driving::Car,support:&crate::support::Support,
    pose:Transform,active:Option<Transform>,world:&impl Ground,
)->Result<ForegroundFrame,ExtractError>{
    let mut frame=try_extract_with_body_poses(game,hatch,support,pose,active,world)?;
    frame.actors[1].visible=false;
    Ok(frame)
}
/// Genuine Source startup exclusion has no Original pose or support to query.
/// The fixed hidden model slot aliases the actual player root; it is not an
/// Original-body transform and must never be published as a world body.
pub fn try_extract_without_hatch(
    game: &Game,
    active: Option<Transform>,
    world: &impl Ground,
) -> Result<ForegroundFrame, ExtractError> {
    if game.driving && active.is_none() {
        return Err(ExtractError::Unsupported);
    }
    if active.is_some_and(|p| !p.origin.into_iter().chain(p.axes.into_iter().flatten()).all(f64::is_finite)) {
        return Err(ExtractError::NonFinite);
    }
    extract_with_optional_car_pose(game, None, if game.driving { active } else { None }, world)
}
fn extract_with_car_pose(
    game: &Game,
    c: &crate::driving::Car,
    support: &crate::support::Support,
    car_transform: Transform,
    mounted: Option<Transform>,
    world: &impl Ground,
) -> Result<ForegroundFrame, ExtractError> {
    extract_with_optional_car_pose(game, Some((c, support, car_transform)), mounted, world)
}
fn extract_with_optional_car_pose(
    game: &Game,
    car: Option<(&crate::driving::Car, &crate::support::Support, Transform)>,
    mounted: Option<Transform>,
    world: &impl Ground,
) -> Result<ForegroundFrame, ExtractError> {
    let w = &game.walker;
    let scale = w.base_scale / 1.35;
    let origin = if let Some(pose) = mounted {
        pose.render_matrix_f64().w_axis.truncate()
    } else {
        glam::DVec3::new(
            w.x,
            game.walker_support.view(world).height(w.x, w.y) + w.visual_offset(),
            -w.y,
        )
    };
    let p = w.flight_pose;
    let body = glam::DMat4::from_translation(origin)
        * glam::DMat4::from_rotation_y(w.h)
        * glam::DMat4::from_translation(p.body_position.into())
        * glam::DMat4::from_euler(
            glam::EulerRot::XYZ,
            p.body_rotation[0],
            p.body_rotation[1],
            p.body_rotation[2],
        );
    let matrix = mounted.map_or_else(
        || body * glam::DMat4::from_scale(glam::DVec3::splat(scale)),
        Transform::render_matrix_f64,
    );
    if !matrix.is_finite() {
        return Err(ExtractError::NonFinite);
    }
    Ok(ForegroundFrame {
        canopy: (mounted.is_none() && p.canopy_visible).then(|| {
            (body * glam::DMat4::from_scale(p.canopy_scale.into()))
                .as_mat4()
                .to_cols_array_2d()
        }),
        actors: [
            ActorFrame {
                id: PLAYER,
                model: ModelId::Avatar,
                transform: Transform::from_render_matrix(matrix),
                horizontal_velocity: [w.vx, w.vy],
                support_level: if mounted.is_some() {
                    game.car_support.level
                } else {
                    game.walker_support.level
                },
                visible: !game.driving,
                animation: AnimationInput {
                    action: Some(w.animation),
                    elapsed: game.elapsed,
                    gait_phase: w.phase,
                    walk_blend: w.speed.abs().min(1.) as f32,
                    speed: w.speed,
                    steering: 0.,
                    door_angles: [0.; 4],
                },
            },
            if let Some((c, support, car_transform)) = car { ActorFrame {
                id: PLAYER_CAR,
                model: ModelId::Hatchback,
                transform: car_transform,
                horizontal_velocity: [c.vx, c.vy],
                support_level: support.level,
                visible: true,
                animation: AnimationInput {
                    action: None,
                    elapsed: game.elapsed,
                    gait_phase: 0.,
                    walk_blend: 0.,
                    speed: c.forward(),
                    steering: c.steer,
                    door_angles: c.door.map_or([0.; 4], |d| [d[0], d[1], d[2], d[3]]),
                },
            } } else { ActorFrame {
                id: PLAYER_CAR,
                model: ModelId::Hatchback,
                transform: Transform::from_render_matrix(matrix),
                horizontal_velocity: [w.vx, w.vy],
                support_level: None,
                visible: false,
                animation: AnimationInput {
                    action: None, elapsed: game.elapsed, gait_phase: 0.,
                    walk_blend: 0., speed: 0., steering: 0., door_angles: [0.; 4],
                },
            } },
        ],
        view: game.view,
        paused: game.paused,
    })
}
