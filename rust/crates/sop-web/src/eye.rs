//! Browser first-person lens on foot: the same shared Source eye as native
//! (sop_core::camera::EyeCamera: eye height easing, the lens ahead of the face,
//! close-wall retraction) moved by the shared Source walking gait
//! (sop_app::sound::WalkingGait), with the stored Field of view and Walking
//! camera. Presentation only: no Game, collision, clock or save state changes.
//! A seat, a ride, a headset and the other views keep the host's camera.
use sop_app::sound::{Contact, WalkingGait};
use sop_core::{
    Camera,
    camera::{EyeCamera, EyeInput},
    play::{Game, Ground, View},
};

#[derive(Default)]
pub struct Eye {
    camera: EyeCamera,
    gait: WalkingGait,
    gait_active: bool,
    /// Last lens decision, for status.
    motion: Option<bool>,
    error: Option<&'static str>,
    frames: u64,
    /// Actual gait contacts (steps and landings), muted or not.
    contacts: u64,
}
/// Native foot_view: first person, on foot, not boarding, not lying down.
fn foot_view(game: &Game) -> bool {
    game.view == View::Eye && !game.driving && !game.boarding.active() && game.walker.down <= 0.
}
impl Eye {
    /// A whole scene replacement (Source load): the lens starts again.
    pub fn reset(&mut self) {
        *self = Self {
            frames: self.frames,
            contacts: self.contacts,
            ..Self::default()
        };
    }
    /// Before a fixed step: leaving the foot view stops the gait (native
    /// before_walk).
    pub fn before_step(&mut self, game: &Game, riding:bool) {
        let active = !riding&&foot_view(game);
        if !active && self.gait_active {
            self.gait.reset();
        }
        self.gait_active = active;
    }
    /// After a fixed step: the gait advances from distance actually walked
    /// (also while muted). Returns the actual Source contact, with the gait
    /// strength at that contact, for the footfall/landing sound.
    pub fn after_step(&mut self, game: &Game, before: [f64; 2], dt: f64) -> Option<(Contact, f64)> {
        if !self.gait_active {
            return None;
        }
        let w = &game.walker;
        let metres = (w.x - before[0]).hypot(w.y - before[1]);
        let contact = self.gait.advance(dt, metres, w.jumping() || w.flight.is_some())?;
        self.contacts += 1;
        Some((contact, self.gait.strength))
    }
    /// Native refresh_shelter sample predicate: eye view, active gait, no flight.
    pub fn shelter_sample(&self, game: &Game) -> bool {
        game.view == View::Eye && self.gait_active && game.walker.flight.is_none()
    }
    /// The on-foot first-person camera for this frame: Ok(None) for any other
    /// view (the host keeps its own camera); Err when the lens cannot be placed
    /// (probe tile not ready), where native keeps the previous frame's camera.
    #[allow(clippy::too_many_arguments,reason="Existing camera/prefs ports and the actual passenger role use the same Source eye")]
    pub fn frame(
        &mut self,
        game: &Game,
        ground: &impl Ground,
        dt: f64,
        aspect: f64,
        fov: f64,
        motion: bool,
        riding: bool,
    ) -> Result<Option<Camera>, &'static str> {
        let g = game;
        let w = &g.walker;
        // Source eyeH follows every street view, including the chase camera.
        if g.view != View::Overhead {
            let base = if g.driving {
                g.car_support.view(ground).height(g.car.x, g.car.y)
            } else {
                g.walker_support.view(ground).height(w.x, w.y) + w.z + w.perch + 1.75
            };
            if !self.camera.follow_height(base, dt) {
                self.error = Some("non-finite eye base");
                return Err("non-finite eye base");
            }
        }
        if g.view != View::Eye || g.driving {
            self.motion = None;
            return Ok(None);
        }
        let eye_motion = !riding&&self.gait_active && motion;
        self.motion = Some(motion);
        let support = &g.walker_support;
        let result = self.camera.frame_with_clearance(
            EyeInput {
                x: w.x,
                y: w.y,
                heading: w.h,
                yaw: g.orbit_yaw,
                pitch: g.orbit_pitch,
                dt,
                aspect,
                wall_probe: !riding&&w.flight.is_none()
                    && support.level != Some(sop_core::support::ROOFTOP)
                    && w.perch < 0.4,
                gait_active: self.gait_active,
                motion: eye_motion,
                rise: self.gait.rise(),
                sway: self.gait.sway(),
            },
            |x, y| {
                if ground.ready(x, y) {
                    Ok(ground.cell_at(
                        x,
                        y,
                        support.level.unwrap_or(0),
                        support.height.unwrap_or(0.),
                    ) != 0)
                } else {
                    Err("first-person camera probe tile is not ready")
                }
            },
        );
        let error = match result {
            Ok(Some(mut frame)) => {
                frame.camera.fov = fov;
                self.error = None;
                self.frames += 1;
                return Ok(Some(frame.camera));
            }
            Ok(None) => "invalid first-person camera inputs",
            Err(error) => error,
        };
        self.error = Some(error);
        Err(error)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"gait_active":self.gait_active,"gait":{"phase":self.gait.phase,"strength":self.gait.strength,"rise":self.gait.rise(),"sway":self.gait.sway()},
            "walking_motion":self.motion,"error":self.error,"frames":self.frames,"contacts":self.contacts,"height":self.camera.height(),"ahead":self.camera.ahead()})
    }
}
