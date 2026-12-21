//! Native presentation only. Both endpoints must have completed a city step.
//! A held frame, handoff, camera cut or missed step starts a new history.
use crate::{App, presentation::BodyFrame};
use glam::{DMat3, DMat4, DQuat, DVec3};
use sop_core::{
    Camera,
    city_identity::CityActorId,
    play::{Game, View},
    presentation::Transform,
};
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sample {
    pub epoch: u32,
    pub tick: u64,
    pub alpha: f64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Off,
    Auto,
    Blend,
    Midpoint,
}

/// Avoid an extra fractional tick of latency on a 60 Hz presentation
/// loop. Observe real redraws so high-refresh FIFO benefits too. Across
/// half a second, require three spare presents to start and one to stay.
#[derive(Default)]
struct Cadence {
    elapsed: f64,
    frames: u32,
    active: bool,
}

impl Cadence {
    fn observe(&mut self, dt: f64) -> bool {
        if dt >= 0.25 || dt < 0. || !dt.is_finite() {
            *self = Self::default();
        } else if dt > 0. {
            self.frames += 1;
            self.elapsed += dt;
            if self.elapsed >= 0.5 {
                let extra = (f64::from(self.frames) - self.elapsed * 60.).round();
                self.active = extra >= if self.active { 1. } else { 3. };
                self.elapsed = 0.;
                self.frames = 0;
            }
        }
        self.active
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Subject {
    Walking(Option<i32>),
    Driving(Option<CityActorId>, u64),
}

#[derive(Clone, Copy, Debug)]
struct Endpoint {
    epoch: u32,
    tick: u64,
    view: View,
    subject: Subject,
    point: [f64; 2],
    heading: f64,
    pose: Option<Transform>,
    wheels: Option<Wheels>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Wheels {
    pub(crate) phase: [f64; 4],
    pub(crate) steering: [f64; 4],
    pub(crate) travel: [f64; 4],
    pub(crate) steer: f64,
}

impl Endpoint {
    fn read(game: &Game, epoch: u32, tick: u64, id: Option<CityActorId>) -> Option<Self> {
        let (subject, point, heading, pose, wheels) = if game.driving {
            let car = &game.car;
            // Dedicated responder, bus and heavy pages publish their own
            // bodies. Never move a camera or lamp ahead of that body.
            if id.is_some() && !sop_core::traffic::CityVehicle::supported_player_four_wheel(car) {
                return None;
            }
            let ext = car.external_motion.filter(|m| m.wheel_count == 4)?;
            let t = Transform {
                origin: car.origin,
                axes: car.axes,
            };
            if !t.render_matrix_f64().is_finite() {
                return None;
            }
            (
                Subject::Driving(id, ext.owner),
                [car.x, car.y],
                car.h,
                Some(t),
                Some(Wheels {
                    phase: ext.wheel_rotation,
                    steering: ext.wheel_steering,
                    travel: car.travel,
                    steer: car.steer,
                }),
            )
        } else {
            let w = &game.walker;
            if w.flight.is_some() || w.down > 0. || w.perch != 0. {
                return None;
            }
            (Subject::Walking(game.walker_support.level), [w.x, w.y], w.h, None, None)
        };
        (point.into_iter().all(f64::is_finite) && heading.is_finite()).then_some(Self {
            epoch,
            tick,
            view: game.view,
            subject,
            point,
            heading,
            pose,
            wheels,
        })
    }

    fn follows(&self, old: &Self) -> bool {
        if self.epoch != old.epoch || self.view != old.view || self.subject != old.subject {
            return false;
        }
        let dist = (self.point[0] - old.point[0]).hypot(self.point[1] - old.point[1]);
        if self.tick == old.tick {
            // A same-step teleport or ownership transfer cannot be motion.
            return dist < 1e-7 && self.heading == old.heading
                && self.pose.map(|p| p.origin) == old.pose.map(|p| p.origin);
        }
        if old.tick.checked_add(1) != Some(self.tick) {
            return false;
        }
        match (self.pose, old.pose) {
            (Some(a), Some(b)) => {
                dist <= 2.
                    && (a.origin[2] - b.origin[2]).abs() <= 1.
                    && DVec3::from(a.axes[0]).dot(b.axes[0].into()) > 0.7
                    && DVec3::from(a.axes[2]).dot(b.axes[2].into()) > 0.7
            }
            (None, None) => dist <= 0.5 && turn(self.heading - old.heading).abs() <= 0.35,
            _ => false,
        }
    }
}

fn from_matrix(m: DMat4) -> Transform {
    let v = |a: glam::DVec4| [a.x, -a.z, a.y];
    Transform {
        origin: v(m.w_axis),
        axes: [v(m.x_axis), v(-m.z_axis), v(m.y_axis)],
    }
}

fn pose(a: Transform, b: Transform, t: f64) -> Transform {
    if t >= 1. {
        return b;
    }
    if t <= 0. {
        return a;
    }
    if a.axes == b.axes && a.origin == b.origin {
        return b;
    }
    let rot = |p: Transform| DQuat::from_mat3(&DMat3::from_mat4(p.render_matrix_f64())).normalize();
    let q = rot(a).slerp(rot(b), t);
    let mut result = from_matrix(DMat4::from_quat(q));
    result.origin = std::array::from_fn(|i| lerp(a.origin[i], b.origin[i], t));
    result
}

fn turn(angle: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    if angle.abs() <= PI { angle } else { (angle + PI).rem_euclid(TAU) - PI }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn blend(a: Endpoint, b: Endpoint, t: f64, middle: Option<Transform>) -> Endpoint {
    let mut out = b;
    if let (Some(old), Some(new)) = (a.pose, b.pose) {
        let root = match middle {
            Some(m) if t <= 0.5 => pose(old, m, 2. * t),
            Some(m) => pose(m, new, 2. * t - 1.),
            None => pose(old, new, t),
        };
        out.point = [root.origin[0], root.origin[1]];
        out.heading = root.axes[0][1].atan2(root.axes[0][0]);
        out.pose = Some(root);
    } else {
        out.point = std::array::from_fn(|i| lerp(a.point[i], b.point[i], t));
        // Orbit and free look are still sampled directly from current input.
        out.heading = b.heading - (1. - t) * turn(b.heading - a.heading);
    }
    if let (Some(old), Some(next)) = (a.wheels, b.wheels) {
        let row = |x: [f64; 4], y: [f64; 4]| std::array::from_fn(|i| lerp(x[i], y[i], t));
        out.wheels = Some(Wheels {
            phase: row(old.phase, next.phase),
            steering: row(old.steering, next.steering),
            travel: row(old.travel, next.travel),
            steer: lerp(old.steer, next.steer, t),
        });
    }
    out
}

pub(crate) struct History {
    mode: Mode,
    cadence: Cadence,
    tracing: bool,
    generation: u64,
    previous: Option<Endpoint>,
    latest: Option<Endpoint>,
    shown: Option<Endpoint>,
    middle: Option<Transform>,
    player_alpha: f64,
    original_camera: Option<Camera>,
    command: Option<(u64, Instant, [f64; 2])>,
}

impl Default for History {
    fn default() -> Self {
        let mode = match std::env::var("SOP_PRESENTATION_INTERPOLATION").as_deref() {
            Ok("1") if cfg!(windows) => Mode::Blend,
            Ok("midpoint") if cfg!(windows) => Mode::Midpoint,
            Err(std::env::VarError::NotPresent) if cfg!(windows) => Mode::Auto,
            _ => Mode::Off,
        };
        Self {
            mode,
            cadence: Cadence::default(),
            tracing: std::env::var_os("SOP_MOTION_TRACE").is_some(),
            generation: 0,
            previous: None,
            latest: None,
            shown: None,
            middle: None,
            player_alpha: 1.,
            original_camera: None,
            command: None,
        }
    }
}

impl History {
    fn clear(&mut self) {
        if self.latest.is_some() {
            self.generation = self.generation.wrapping_add(1);
        }
        self.previous = None;
        self.latest = None;
        self.shown = None;
        self.middle = None;
    }

    fn push(&mut self, now: Endpoint, phase: f64, midpoint: Option<Transform>) -> Sample {
        if let Some(old) = self.latest {
            if !now.follows(&old) {
                self.clear();
            } else if now.tick != old.tick {
                self.previous = Some(old);
                self.middle = midpoint;
            }
        }
        self.latest = Some(now);
        let mut alpha = phase.clamp(0., 1.);
        if self.mode == Mode::Midpoint {
            // The split-only control reveals a real half-step when available.
            // No synthetic midpoint for a 60 Hz walker or an unrelated actor.
            alpha = if self.middle.is_some() && alpha < 0.5 {
                0.5
            } else {
                1.
            };
        }
        self.shown = self.previous.map(|a| blend(a, now, alpha, self.middle));
        self.player_alpha = if self.shown.is_some() { alpha } else { 1. };
        Sample {
            epoch: now.epoch,
            tick: now.tick,
            alpha,
            generation: self.generation,
        }
    }

    pub(crate) fn note_input(&mut self, throttle: f64, steer: f64) {
        if !self.tracing {
            return;
        }
        let axes = [throttle, steer];
        if self.command.is_none_or(|(_, _, v)| v != axes) {
            self.command = Some((
                self.command.map_or(1, |(n, _, _)| n + 1),
                Instant::now(),
                axes,
            ));
        }
    }

    pub(crate) fn walker(&self) -> Option<([f64; 2], f64)> {
        self.shown
            .filter(|s| matches!(s.subject, Subject::Walking(_)))
            .map(|s| (s.point, s.heading))
    }

    pub(crate) fn set_picture_camera(&mut self, camera: &mut Option<Camera>, adjusted: Camera) {
        if self.original_camera.is_none() {
            self.original_camera = *camera;
        }
        *camera = Some(adjusted);
    }

    pub(crate) fn driving_pose(&self) -> Option<(Transform, Wheels)> {
        let shown = self.shown?;
        Some((shown.pose?, shown.wheels?))
    }

    pub(crate) fn end_redraw(&mut self, camera: &mut Option<Camera>) {
        self.shown = None;
        if let Some(raw) = self.original_camera.take() {
            *camera = Some(raw);
        }
    }

    pub(crate) fn camera(
        &self,
        raw: Camera,
        game: &Game,
        world: &impl sop_core::play::Ground,
        cockpit: bool,
    ) -> Option<Camera> {
        let (now, s) = (self.latest?, self.shown?);
        match s.view {
            View::Third | View::Eye if s.view == View::Third || (game.driving && !cockpit) => {
                let delta = [s.point[0] - now.point[0], s.point[1] - now.point[1]];
                let yaw = if matches!(s.subject, Subject::Walking(_)) {
                    turn(s.heading - now.heading)
                } else {
                    0.
                };
                if delta == [0.; 2] && yaw == 0. {
                    return None;
                }
                crate::native_follow::picture_camera(raw, game, world, s.point, delta, yaw)
            }
            View::Eye if cockpit => {
                // Preserve manual look and carry the entire eye rigidly with its cabin.
                let a = now.pose?.render_matrix_f64();
                let b = s.pose?.render_matrix_f64();
                let delta = b * a.inverse();
                if !delta.is_finite() {
                    return None;
                }
                Some(Camera {
                    eye: delta.transform_point3(raw.eye.into()).into(),
                    target: delta.transform_point3(raw.target.into()).into(),
                    up: delta.transform_vector3(raw.up.into()).normalize().into(),
                    ..raw
                })
            }
            // Overhead already integrates a damped look-ahead each redraw.
            // Walking eyes use the normal wall and floor probes at the sampled XY.
            _ => None,
        }
    }

    pub(crate) fn apply(&self, bodies: &mut BodyFrame) {
        let (Some(now), Some(s)) = (self.latest, self.shown) else {
            return;
        };
        match s.subject {
            Subject::Walking(_) => {
                let actor = &mut bodies.frame.actors[0];
                if actor.visible && bodies.frame.canopy.is_none() {
                    actor.transform.origin[0] += s.point[0] - now.point[0];
                    actor.transform.origin[1] += s.point[1] - now.point[1];
                    if s.heading != now.heading {
                        let (sin, cos) = (s.heading - now.heading).sin_cos();
                        for [x, y, _] in &mut actor.transform.axes {
                            (*x, *y) = (cos * *x - sin * *y, sin * *x + cos * *y);
                        }
                    }
                }
            }
            Subject::Driving(id, _) => {
                let (Some(raw), Some(root), Some(w)) = (bodies.controlled, s.pose, s.wheels) else {
                    return;
                };
                if now
                    .pose
                    .is_none_or(|t| t.origin != raw.origin || t.axes != raw.axes)
                {
                    return;
                }
                if let Some(id) = id {
                    let Some(c) = bodies.city_four_wheel.as_mut().filter(|c| c.id == id) else {
                        return;
                    };
                    c.transform = root;
                    if let Some(ext) = &mut c.external {
                        c.accepted_phase = Some(ext.wheel_rotation[0]);
                        ext.wheel_rotation = w.phase;
                        ext.wheel_steering = w.steering;
                        c.travel = w.travel;
                        c.steering = w.steer;
                    }
                } else {
                    bodies.frame.actors[1].transform = root;
                    #[cfg(windows)]
                    bodies
                        .hatch
                        .sample_wheels(w.phase, w.steering, w.travel, w.steer);
                }
                bodies.controlled = Some(root);
                bodies.frame.actors[0].transform = root;
            }
        }
    }
}

impl App {
    pub(crate) fn player_picture_pose(&self) -> Option<Transform> {
        self.presentation_motion.shown?.pose
    }

    #[cfg(feature = "rapier-physics")]
    pub(crate) fn admit_motion(&mut self, redraw: Instant, dt: f64) {
        self.motion_sample = None;
        if self.presentation_motion.mode == Mode::Off
            || (self.presentation_motion.mode == Mode::Auto
                && !self.presentation_motion.cadence.observe(dt))
        {
            self.presentation_motion.clear();
            return;
        }
        let Some(remainder) = self.physics.motion_remainder() else {
            self.presentation_motion.clear();
            return;
        };
        let allowed = self.options.rapier_r2
            && !self.options.scripted
            && !self.fixed_frame_held()
            && !self.retained_r2_frame()
            && self.physics.ready()
            && self.presentation_frame_ready
            && self.exit_after_source.is_none()
            && self.game.boarding.play.is_none()
            && self.crash_scale == 1.
            && !self.crash_camera.pending_cut()
            && self.crash_camera.angle().is_none()
            && !self.photo.free()
            && self.metro_trip.trip.is_none()
            && !self.player_air.active()
            && !self.police.active()
            && !self.surface_ride();
        let endpoint = self
            .physics
            .scripted_sequence()
            .filter(|_| allowed)
            .and_then(|step| {
                Endpoint::read(
                    &self.game,
                    self.scene_epoch,
                    step,
                    self.player_vehicle.city_id(),
                )
            });
        let Some(now) = endpoint else {
            self.presentation_motion.clear();
            return;
        };
        // The fixed clock was sampled at redraw start. A frame that solved
        // physics is several milliseconds older here than a repeat. Sample
        // at extraction so the same motion does not alternate between long
        // and short strides. push clamps to the last accepted pose.
        let phase = (remainder + redraw.elapsed().as_secs_f64()) * 60.;
        let midpoint = if matches!(now.subject, Subject::Driving(..))
            && self
                .presentation_motion
                .latest
                .is_some_and(|p| p.tick != now.tick)
        {
            self.physics
                .presentation_midpoint(
                    u64::from(now.epoch),
                    now.tick,
                    self.player_vehicle.city_id(),
                )
                .map(|r| from_matrix(DMat4::from_cols_array_2d(&r)))
                .filter(|m| {
                    m.render_matrix_f64().is_finite()
                        && (DVec3::from(m.origin) - DVec3::from(now.pose.unwrap().origin)).length()
                            < 2.
                })
        } else {
            None
        };
        let mut sample = self.presentation_motion.push(now, phase, midpoint);
        if self.presentation_motion.mode == Mode::Midpoint {
            sample.alpha = 1.;
        }
        self.motion_sample = Some(sample);
    }
}

#[derive(serde::Serialize)]
pub(crate) struct Trace {
    /// Authoritative XY, displayed XY, actual steering, displayed steering.
    subject: [f64; 6],
    eye: [f64; 3],
    target: [f64; 3],
    view: View,
    driving: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    sample: Option<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    input: Option<(u64, f64, [f64; 2])>,
    #[serde(skip_serializing_if = "Option::is_none")]
    traffic: Option<(u64, [f64; 2], [f64; 2])>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pedestrian: Option<(u64, [f64; 2], [f64; 2])>,
}

impl History {
    pub(crate) fn trace(
        &self,
        game: &Game,
        camera: Option<Camera>,
        bodies: Option<&BodyFrame>,
        sample: Option<Sample>,
        traffic: Option<(u64, [f64; 2], [f64; 2])>,
        cycles: Option<&crate::native_cycle_view::CycleView>,
    ) -> Option<Trace> {
        if !self.tracing {
            return None;
        }
        let c = camera?;
        let bodies = bodies?;
        let subject = if game.driving {
            let t = bodies.controlled?;
            let steer = self
                .shown
                .and_then(|s| s.wheels)
                .map_or(game.car.steer, |w| w.steer);
            [
                game.car.x,
                game.car.y,
                t.origin[0],
                t.origin[1],
                game.car.steer,
                steer,
            ]
        } else {
            let w = &game.walker;
            let (p, heading) = self.walker().unwrap_or(([w.x, w.y], w.h));
            [w.x, w.y, p[0], p[1], w.h, heading]
        };
        let input = self
            .command
            .map(|(n, start, v)| (n, start.elapsed().as_secs_f64() * 1000., v));
        Some(Trace {
            subject,
            eye: c.eye,
            target: c.target,
            view: game.view,
            driving: game.driving,
            sample: sample.map(|s| {
                [
                    s.generation as f64,
                    self.player_alpha,
                    u8::from(self.middle.is_some()) as f64,
                ]
            }),
            input,
            traffic,
            pedestrian: cycles.and_then(|view| view.motion_example()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn endpoint(tick: u64, x: f64) -> Endpoint {
        let q = DQuat::from_rotation_y(x * 0.2);
        let root = from_matrix(DMat4::from_rotation_translation(q, DVec3::new(x, 0., 0.)));
        Endpoint {
            epoch: 1,
            tick,
            point: [x, 0.],
            view: View::Third,
            subject: Subject::Driving(None, 1),
            heading: x * 0.2,
            pose: Some(root),
            wheels: None,
        }
    }
    #[test]
    fn cadence_only_blends_when_presenting_spare_frames() {
        let mut c = Cadence::default();
        for _ in 0..64 {
            assert!(!c.observe(1. / 60.));
        }
        for hz in [75., 144., 120.] {
            for _ in 0..150 { c.observe(1. / hz); }
            assert!(c.active, "{hz} Hz");
        }
        for _ in 0..90 { c.observe(1. / 60.); }
        assert!(!c.active);
        for _ in 0..72 { c.observe(1. / 120.); }
        assert!(c.active);
        assert!(!c.observe(1.5));
        assert!(!c.observe(f64::NAN));
    }
    #[test]
    fn repeat_samples_use_only_the_two_accepted_endpoints() {
        let mut h = History::default();
        h.mode = Mode::Blend;
        h.push(endpoint(20, 0.), 0., None);
        for i in 0..=4 {
            h.push(endpoint(21, 0.4), i as f64 / 4., None);
            let root = h.shown.unwrap().pose.unwrap();
            assert!((root.origin[0] - i as f64 * 0.1).abs() < 1e-12);
            assert!((root.render_matrix_f64().determinant() - 1.).abs() < 1e-10);
        }
        let shown = h.shown.unwrap().pose.unwrap();
        assert_eq!(shown.axes, endpoint(21, 0.4).pose.unwrap().axes);
        h.clear();
        h.push(endpoint(22, 0.8), 0., None);
        assert!(h.shown.is_none());
    }
    #[test]
    fn never_blend_over_a_teleport_cut_missed_step_or_ownership_change() {
        let start = endpoint(14, 0.);
        let ok = endpoint(15, 0.3);
        for new in [
            endpoint(14, 1.),
            endpoint(15, 4.),
            endpoint(16, 0.4),
            endpoint(12, 0.2),
            Endpoint {
                view: View::Eye,
                ..ok
            },
            Endpoint { epoch: 2, ..ok },
            Endpoint {
                subject: Subject::Driving(None, 2),
                ..ok
            },
            Endpoint {
                subject: Subject::Walking(None),
                ..ok
            },
        ] {
            let mut h = History::default();
            let first = h.push(start, 0.1, None);
            let next = h.push(new, 0.5, None);
            assert_ne!(next.generation, first.generation);
            assert!(h.shown.is_none());
        }
    }
    #[test]
    fn walker_turns_use_the_short_arc_and_do_not_join_floors_or_immediate_look_changes() {
        let start = Endpoint { subject: Subject::Walking(Some(1)), pose: None,
            heading: 3.10, ..endpoint(4, 0.) };
        let next = Endpoint { tick: 5, heading: -3.10, ..start };
        assert!(next.follows(&start));
        let half = blend(start, next, 0.5, None);
        assert!((half.heading.abs() - std::f64::consts::PI).abs() < 1e-12);
        // Turning in place rotates the third-person eye even when XY
        // does not change and the accepted heading passes through ±pi.
        struct Roof;
        impl sop_core::play::Ground for Roof {
            fn ready(&self, _: f64, _: f64) -> bool { true }
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn height(&self, _: f64, _: f64) -> f64 { 0. }
        }
        let mut game = Game::default();
        game.driving = false;
        game.walker_support.level = Some(sop_core::support::ROOFTOP);
        let mut h = History::default();
        h.mode = Mode::Blend;
        h.push(start, 0., None);
        h.push(next, 0.5, None);
        let raw = Camera {
            eye: [3., 2., 0.], target: [0., 1., 0.], up: [0., 1., 0.], fov: 50., near: 0.1,
        };
        let camera = h.camera(raw, &game, &Roof, false).unwrap();
        let delta = 3.10 - std::f64::consts::PI;
        assert!((camera.eye[0] - 3. * delta.cos()).abs() < 1e-12);
        assert!((camera.eye[2] + 3. * delta.sin()).abs() < 1e-12);
        assert_eq!(camera.target, raw.target);
        assert_eq!(camera.up, raw.up);
        assert!(!Endpoint { subject: Subject::Walking(Some(2)), ..next }.follows(&start));
        assert!(!Endpoint { tick: 4, ..next }.follows(&start));
        assert!(!Endpoint { heading: 1.5, ..next }.follows(&start));
    }
    #[test]
    fn an_accepted_midpoint_can_describe_nonuniform_motion() {
        let mut h = History::default();
        h.mode = Mode::Blend;
        h.push(endpoint(1, 0.), 0., None);
        h.push(endpoint(2, 0.4), 0.5, endpoint(2, 0.12).pose);
        assert_eq!(h.shown.unwrap().point, [0.12, 0.]);
        h.push(endpoint(2, 0.4), 0.75, None);
        assert_eq!(h.shown.unwrap().point, [0.26, 0.]);
    }
}
