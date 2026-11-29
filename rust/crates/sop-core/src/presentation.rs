//! Owned foreground render inputs. Simulation owns identity/pose/action; the host
//! resolves assets and the renderer owns buffers, bindings and skeleton palettes.
//! IDs are scoped to a Game lifetime; dynamic traffic identity is a later contract.
use crate::play::{Game, Ground, View};
use serde::Serialize;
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
    pub view: View,
    pub paused: bool,
}
pub fn extract(game: &Game, world: &impl Ground) -> ForegroundFrame {
    let w = &game.walker;
    let c = &game.car;
    let (cos, sin) = (w.h.cos(), w.h.sin());
    let scale = w.base_scale / 1.35;
    ForegroundFrame {
        actors: [
            ActorFrame {
                id: PLAYER,
                model: ModelId::Avatar,
                transform: Transform {
                    origin: [
                        w.x,
                        w.y,
                        game.walker_support.view(world).height(w.x, w.y) + w.visual_offset(),
                    ],
                    axes: [
                        [cos * scale, sin * scale, 0.],
                        [-sin * scale, cos * scale, 0.],
                        [0., 0., scale],
                    ],
                },
                horizontal_velocity: [w.vx, w.vy],
                support_level: game.walker_support.level,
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
            ActorFrame {
                id: PLAYER_CAR,
                model: ModelId::Hatchback,
                transform: Transform {
                    origin: c.origin,
                    axes: c.axes,
                },
                horizontal_velocity: [c.vx, c.vy],
                support_level: game.car_support.level,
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
            },
        ],
        view: game.view,
        paused: game.paused,
    }
}
