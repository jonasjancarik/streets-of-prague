//! Source people.ts Walker motion and figures.ts Anim clock. Ledge flight and
//! skeletal foot IK are separate contracts; this slice covers grounded controls,
//! the captured jump arc and knock/get-up without inventing a ballistic jump.
use crate::driving::Controls;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Clip {
    Idle,
    Walk,
    Jog,
    Run,
    Jump,
    Fall,
    Getup,
    Getin,
    #[serde(rename = "latchLeft")]
    LatchLeft,
    #[serde(rename = "latchRight")]
    LatchRight,
    #[serde(rename = "seatLeft")]
    SeatLeft,
    #[serde(rename = "seatRight")]
    SeatRight,
    Pull,
    Handsup,
    Cuffed,
    Cuffedwalk,
    Escort,
    Cuff,
    Tackle,
    Pin,
    Tackled,
    Pinned,
    Cuffedup,
    Attend,
    Hose,
    #[serde(rename="hosewalk")]
    HoseWalk,
    Push,
    Hold,
}
impl Clip {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walk => "walk",
            Self::Jog => "jog",
            Self::Run => "run",
            Self::Jump => "jump",
            Self::Fall => "fall",
            Self::Getup => "getup",
            Self::Getin => "getin",
            Self::LatchLeft => "latchLeft",
            Self::LatchRight => "latchRight",
            Self::SeatLeft => "seatLeft",
            Self::SeatRight => "seatRight",
            Self::Pull => "pull",
            Self::Handsup => "handsup",
            Self::Cuffed => "cuffed",
            Self::Cuffedwalk => "cuffedwalk",
            Self::Escort => "escort",
            Self::Cuff => "cuff",
            Self::Tackle => "tackle",
            Self::Pin => "pin",
            Self::Tackled => "tackled",
            Self::Pinned => "pinned",
            Self::Cuffedup => "cuffedup",
            Self::Attend => "attend",
            Self::Hose => "hose",
            Self::HoseWalk => "hosewalk",
            Self::Push => "push",
            Self::Hold => "hold",
        }
    }
    /// Source FigureKit quantizes these figures.glb clips to 24 fps.
    pub fn duration(self) -> f64 {
        match self {
            Self::Idle => 3.,
            Self::Walk | Self::Jog | Self::Run => 32. / 24.,
            Self::Jump => 22. / 24.,
            Self::Fall => 1.,
            Self::Getup => 1.25,
            Self::Getin => 13. / 24.,
            Self::LatchLeft | Self::LatchRight => 9. / 24.,
            Self::SeatLeft | Self::SeatRight => 15. / 24.,
            Self::Pull => 17. / 24.,
            Self::Handsup => 8. / 24.,
            Self::Cuffed | Self::Pinned => 1. / 24.,
            Self::Cuffedwalk | Self::Escort => 32. / 24.,
            Self::Cuff | Self::Pin => 16. / 24.,
            Self::Tackle => 37. / 24.,
            Self::Tackled => 25. / 24.,
            Self::Cuffedup => 33. / 24.,
            Self::Attend => 1., // actual actions.bin25 frames at24fps, looping
            Self::Hose => 16. /24., // actual figures.glb/actions.bin17 frames
            Self::HoseWalk => 32. /24., // actual33-frame Source clip
            Self::Push => 32. /24., // actual Source figures.glb32 quantized frames
            Self::Hold => 1., // actual Source figures.glb24 quantized frames
        }
    }
    pub fn looping(self) -> bool {
        matches!(
            self,
            Self::Idle
                | Self::Walk
                | Self::Jog
                | Self::Run
                | Self::Cuffedwalk
                | Self::Escort
                | Self::Cuff
                | Self::Pin
                | Self::Attend
                | Self::Hose
                | Self::HoseWalk
                | Self::Push
                | Self::Hold
        )
    }
    fn gait(self) -> Option<usize> {
        match self {
            Self::Walk => Some(0),
            Self::Jog => Some(1),
            Self::Run => Some(2),
            _ => None,
        }
    }
}
const GAITS: [Clip; 3] = [Clip::Walk, Clip::Jog, Clip::Run];
const STRIDE: [f64; 3] = [1.6, 2.6, 3.8];
fn gait_at(speed: f64) -> f64 {
    let speed = speed.abs();
    if speed <= 1.9 {
        0.
    } else if speed < 2.9 {
        (speed - 1.9) / (2.9 - 1.9)
    } else if speed <= 4.4 {
        1.
    } else if speed < 6.2 {
        1. + (speed - 4.4) / (6.2 - 4.4)
    } else {
        2.
    }
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct AnimationState {
    pub name: Clip,
    pub t: f64,
    pub from: Option<Clip>,
    pub ft: f64,
    pub w: f64,
    pub fade: f64,
    pub blend: bool,
    pub phase: f64,
    pub gait: f64,
}
impl Default for AnimationState {
    fn default() -> Self {
        Self {
            name: Clip::Idle,
            t: 0.,
            from: None,
            ft: 0.,
            w: 0.,
            fade: 0.15,
            blend: false,
            phase: 0.,
            gait: 0.,
        }
    }
}
impl AnimationState {
    pub fn done(&self) -> bool {
        !self.name.looping() && self.t >= self.name.duration()
    }
    pub fn play(&mut self, name: Clip, restart: bool, fade: f64) {
        if name == self.name && !restart && !self.blend {
            return;
        }
        if self.blend
            && self.w > 0.5
            && let Some(from) = self.from
        {
            self.name = from;
            self.t = self.ft;
        }
        self.blend = false;
        self.from = Some(self.name);
        self.ft = self.t;
        self.w = if fade > 0. { 1. } else { 0. };
        self.fade = fade;
        self.name = name;
        self.t = 0.;
    }
    pub fn step(&mut self, dt: f64, rate: f64) {
        self.t += dt * rate;
        if self.w > 0. {
            self.ft += dt * rate;
            self.w = (self.w - dt / self.fade).max(0.);
        }
    }
    pub fn move_at(&mut self, dt: f64, speed: f64, figure_size: f64) {
        let want = gait_at(speed);
        if self.name.gait().is_none() {
            self.gait = want.round();
            self.phase = 0.;
            self.play(GAITS[self.gait as usize], false, 0.2);
        }
        if !self.blend && self.w > 0. {
            self.gait = self.name.gait().unwrap() as f64;
        } else {
            self.blend = true;
            self.gait += (want - self.gait) * (dt * 6.).min(1.);
        }
        let lo = (self.gait.floor() as usize).min(GAITS.len() - 2);
        let mix = self.gait - lo as f64;
        let stride =
            (STRIDE[lo] + (STRIDE[lo + 1] - STRIDE[lo]) * mix) * (figure_size / 1.35).min(1.);
        self.phase = (((self.phase + dt * speed / stride) % 1.) + 1.) % 1.;
        if self.blend {
            self.name = GAITS[lo];
            self.from = Some(GAITS[lo + 1]);
            self.w = mix;
            self.ft = self.phase * self.from.unwrap().duration();
        } else {
            self.ft += dt;
            self.w = (self.w - dt / self.fade).max(0.);
        }
        self.t = self.phase * self.name.duration();
    }
    pub fn locomote(&mut self, dt: f64, speed: f64, figure_size: f64) {
        if speed.abs() < 0.2 {
            self.play(Clip::Idle, false, 0.3);
            self.step(dt, 1.);
        } else {
            self.move_at(dt, speed, figure_size);
        }
    }
}
pub fn jump_height(t: f64, height: f64) -> f64 {
    const UP: f64 = 7. / 24.;
    const DOWN: f64 = 16. / 24.;
    if t <= UP || t >= DOWN {
        return 0.;
    }
    let u = (t - UP) / (DOWN - UP);
    4. * height * u * (1. - u)
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Walker {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub speed: f64,
    pub phase: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub side: f64,
    pub down: f64,
    pub perch: f64,
    pub animation: AnimationState,
    /// Source Walker.base uniform scale, before the global street-view size.
    pub base_scale: f64,
    pub flight: Option<crate::flight::Flight>,
    pub flight_pose: crate::flight::FlightPose,
}
impl Default for Walker {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            h: 0.,
            speed: 0.,
            phase: 0.,
            z: 0.,
            vx: 0.,
            vy: 0.,
            side: 0.,
            down: 0.,
            perch: 0.,
            animation: Default::default(),
            base_scale: 1.35,
            flight: None,
            flight_pose: Default::default(),
        }
    }
}
impl Walker {
    pub fn visual_offset(&self) -> f64 {
        self.perch + self.z
    }
    pub fn jumping(&self) -> bool {
        self.animation.name == Clip::Jump && !self.animation.done()
    }
    pub fn airborne(&self) -> bool {
        self.visual_offset() > 0.5
    }
    pub fn knock(&mut self, vx: f64, vy: f64) {
        self.end_flight();
        self.down = 2.2;
        self.vx = vx;
        self.vy = vy;
        self.h = vy.atan2(vx) + std::f64::consts::PI;
        self.animation.play(Clip::Fall, true, 0.08);
    }
    /// `blocked` includes the source 0.3 m body stencil and current dynamic
    /// obstacles. This method does not hold references into world tiles.
    pub fn update(
        &mut self,
        dt: f64,
        ctl: Controls,
        figure_size: f64,
        blocked: impl Fn(f64, f64) -> bool,
    ) {
        // This compatibility entry point has no world queries for flight.
        if self.flight.is_some() {
            return;
        }
        self.update_with_ledge(dt, ctl, figure_size, |_,x,y|blocked(x,y), |_| false, |_| None);
    }
    pub(crate) fn update_with_ledge(
        &mut self,
        dt: f64,
        ctl: Controls,
        figure_size: f64,
        blocked: impl Fn(&Self,f64, f64) -> bool,
        mut leave_ledge: impl FnMut(&mut Self) -> bool,
        escape: impl Fn(&Self)->Option<[f64;2]>,
    ) {
        if self.down > 0. {
            self.down -= dt;
            let k = (-4. * dt).exp();
            self.vx *= k;
            self.vy *= k;
            if !blocked(self,self.x + self.vx * dt, self.y) {
                self.x += self.vx * dt;
            }
            if !blocked(self,self.x, self.y + self.vy * dt) {
                self.y += self.vy * dt;
            }
            if self.down < 1.25 / 1.5 {
                self.animation.play(Clip::Getup, false, 0.1);
            }
            self.animation.step(
                dt,
                if self.animation.name == Clip::Getup {
                    1.5
                } else {
                    1.
                },
            );
            self.z = 0.;
            self.side = 0.;
            self.phase = self.animation.phase;
            return;
        }
        let mut turn = ctl.steer;
        let move_by = ctl.throttle;
        let target = if let Some(aim) = ctl.aim {
            let off = (aim.h - self.h).sin().atan2((aim.h - self.h).cos());
            turn = off.signum() * (off.abs() * 3.).min(1.);
            self.h += off.signum() * off.abs().min(12. * dt);
            (if aim.mag > 0.9 || ctl.run {
                7.5
            } else {
                3.6 * (aim.mag / 0.8).min(1.)
            }) * off.cos().max(0.)
        } else {
            if !ctl.strafe {
                self.h += turn * (if ctl.run { 3.6 } else { 4.2 }) * dt;
            }
            if move_by > 0. {
                move_by * (if ctl.run { 7.5 } else { 3.6 })
            } else {
                move_by * 2.
            }
        };
        let mut target = target;
        let mut across = if ctl.strafe && ctl.aim.is_none() {
            turn * (if ctl.run { 5. } else { 3. })
        } else {
            0.
        };
        if across != 0. && target != 0. {
            let length = move_by.hypot(turn);
            if length > 1. {
                target /= length;
                across /= length;
            }
        }
        self.side += (across - self.side) * (dt * 10.).min(1.);
        if self.side.abs() < 0.01 {
            self.side = 0.;
        }
        if ctl.jump && !self.jumping() {
            self.animation.play(Clip::Jump, true, 0.06);
        }
        self.speed += (target - self.speed) * (dt * 10.).min(1.);
        let c = self.h.cos();
        let s = self.h.sin();
        self.vx = c * self.speed - s * self.side;
        self.vy = s * self.speed + c * self.side;
        if self.jumping() && self.z > 0.45 && leave_ledge(self) {
            return;
        }
        let before=[self.x,self.y];
        if !blocked(self,self.x + self.vx * dt, self.y) {
            self.x += self.vx * dt;
        }
        if !blocked(self,self.x, self.y + self.vy * dt) {
            self.y += self.vy * dt;
        }
        if before==[self.x,self.y] && !self.jumping() && let Some(point)=escape(self) {
            [self.x,self.y]=point;
        }
        let pace = if self.side.abs() > self.speed.abs() {
            self.side.abs()
        } else {
            self.speed
        };
        if self.jumping() {
            self.animation.step(dt, 1.);
        } else {
            self.animation.locomote(
                dt,
                if pace.abs() > 0.2 {
                    pace
                } else if ctl.strafe {
                    0.
                } else {
                    turn.abs() * 0.9
                },
                figure_size,
            );
        }
        self.z = if self.animation.name == Clip::Jump {
            jump_height(self.animation.t, 1.1)
        } else {
            0.
        };
        self.phase = self.animation.phase;
    }
}
