//! Source people.ts ledge/helicopter takeoff, freefall and wing equations.
//! The Native host resolves a helicopter splash's real nearest-bank request
//! before publishing its retained candidate; no bank is fabricated here.
use crate::{
    driving::Controls,
    interaction::distance,
    play::Ground,
    player::{Clip, Walker},
    support::{self, Support},
};
use serde::{Deserialize, Serialize};
#[cfg(test)]
#[path="walker_fence_tests.rs"]
mod walker_fence_tests;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    pub height: f64,
    pub peak: f64,
    pub vz: f64,
    pub inflation: f64,
    pub open: bool,
    pub from_x: f64,
    pub from_y: f64,
    pub deck: i32,
    #[serde(default)]
    pub helicopter: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FlightPose {
    /// Source Three Euler XYZ and local translation, before the world heading.
    pub body_rotation: [f64; 3],
    pub body_position: [f64; 3],
    pub canopy_scale: [f64; 3],
    pub canopy_visible: bool,
}
impl Default for FlightPose {
    fn default() -> Self {
        Self {
            body_rotation: [0.; 3],
            body_position: [0.; 3],
            canopy_scale: [1.; 3],
            canopy_visible: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct HelicopterLanding {
    pub water:bool,pub search:[f64;2],pub point:[f64;3],pub flight:Flight,pub pose:FlightPose,pub velocity:[f64;2],
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct PlayerOutcomes {
    pub landed: bool,
    pub splash: bool,
    pub hurt_points: f64,
    /// Exact pre-landing flight and attempted point. The host resolves its
    /// authoritative sweep before a water landing chooses the Source dry bank.
    #[serde(default)]
    pub helicopter_landing: Option<HelicopterLanding>,
}
#[derive(Clone, Copy, Debug)]
pub struct MotionOptions {
    pub figure_size: f64,
    pub allow_deploy: bool,
}
type Waiting = [f64; 2];
fn ready(world: &impl Ground, x: f64, y: f64) -> Result<(), Waiting> {
    if world.ready(x, y) {
        Ok(())
    } else {
        Err([x, y])
    }
}
fn water_surface(world: &impl Ground, x: f64, y: f64) -> Result<f64, Waiting> {
    let h = world.water_height(x, y);
    if h.is_finite() { Ok(h) } else { Err([x, y]) }
}
impl Walker {
    /// Source Player.blocked uses current feet height and allows escape from
    /// inside a rail. The second axis observes any accepted first-axis move.
    pub fn fence_blocked(&self,world:&impl Ground,roof:bool,x:f64,y:f64)->Result<bool,crate::network::NetworkError>{
        self.fence_blocked_at(world,roof,x,y,None)
    }
    pub fn fence_blocked_at(&self,world:&impl Ground,roof:bool,x:f64,y:f64,ground:Option<f64>)->Result<bool,crate::network::NetworkError>{
        self.fence_from(world,roof,[self.x,self.y],[x,y],ground)
    }
    pub fn fence_from(&self,world:&impl Ground,roof:bool,from:[f64;2],[x,y]:[f64;2],ground:Option<f64>)->Result<bool,crate::network::NetworkError>{
        if roof || self.perch>=0.3{return Ok(false);}
        let standing=|a,b|world.walker_fence(a,b,self.z,ground);
        Ok(standing(x,y)? && !standing(from[0],from[1])?)
    }

    // walkOverlap.ts. A newly streamed doorstep can overlap the stationary
    // walker. Never step through a raw grid obstacle or onto another flight.
    fn leave_step_overlap(&self,world:&impl Ground,blocked:&impl Fn(f64,f64)->bool)->Result<Option<[f64;2]>,Waiting>{
        let speed=self.vx.hypot(self.vy);
        if speed<0.1 || !world.doorstep_at(self.x,self.y){return Ok(None);}
        let mut left=false;
        for i in 1..=16 {
            let x=self.x+self.vx/speed*f64::from(i)*0.05;
            let y=self.y+self.vy/speed*f64::from(i)*0.05;
            for [dx,dy] in [[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]] {
                ready(world,x+dx,y+dy)?;
                if world.placement_cell(x+dx,y+dy).ok_or([x+dx,y+dy])?!=0{return Ok(None);}
            }
            if world.crowd_fence(x,y,0.15,self.z,&|_,_|true).map_err(|_|[x,y])?{return Ok(None);}
            let step=world.doorstep_at(x,y);
            if left && step{return Ok(None);}
            left |= !step;
            if !blocked(x,y){return Ok(Some([x,y]));}
        }
        Ok(None)
    }

    /// Host supplies an actual static upward contact close to this canonical
    /// landing. No policy step, timer, random draw or animation is replayed.
    pub fn land_flight_from_static(&mut self,world:&impl Ground,support:&mut Support)->Result<PlayerOutcomes,[f64;2]>{
        let f=self.flight.ok_or([self.x,self.y])?;
        ready(world,self.x,self.y)?;
        let under=support::landing(world,self.x,self.y,f.height);
        if !under.height.is_finite()||f.height-under.height>0.3||world.water_at(self.x,self.y)!=Some(false){return Err([self.x,self.y]);}
        self.end_flight();support.place(world,self.x,self.y,under.level);
        self.speed=0.;self.side=0.;self.vx=0.;self.vy=0.;self.animation.play(Clip::Idle,true,0.1);
        Ok(PlayerOutcomes{landed:true,hurt_points:landing_damage(f,under.height),..Default::default()})
    }
    pub fn jump_from_helicopter(
        &mut self,
        world: &impl Ground,
        support: &mut Support,
        c: crate::helicopter::Snapshot,
    ) -> Result<(), crate::helicopter::Error> {
        use crate::helicopter::Error;
        if !c.validate() || c.wrecked || self.flight.is_some() {
            return Err(Error::Invalid);
        }
        let left = [-c.heading.sin(), c.heading.cos()];
        let mut point = c.point;
        let mut side = 0.;
        for k in [1., -1.] {
            let p = [c.point[0] + k * left[0] * 2., c.point[1] + k * left[1] * 2.];
            ready(world, p[0], p[1]).map_err(Error::Waiting)?;
            let roof = world.rooftop_at(p[0], p[1]);
            let landing = support::landing(world, p[0], p[1], c.z);
            if roof.is_nan() || roof==f64::INFINITY || !landing.height.is_finite() {
                return Err(Error::Waiting(p));
            }
            if roof >= c.z || landing.height >= c.z {
                continue;
            }
            point = p;
            side = k;
            break;
        }
        let flight = Flight {
            height: c.z + 0.8,
            peak: c.z + 0.8,
            vz: c.vz,
            inflation: 0.,
            open: false,
            from_x: self.x,
            from_y: self.y,
            deck: support.level.unwrap_or(0),
            helicopter: true,
        };
        self.x = point[0];
        self.y = point[1];
        self.h = c.heading;
        self.vx = c.velocity[0] + left[0] * side * 2.;
        self.vy = c.velocity[1] + left[1] * side * 2.;
        self.perch = 0.;
        self.side = 0.;
        self.speed = 0.;
        self.down = 0.;
        self.flight = Some(flight);
        self.flight_pose = FlightPose::default();
        *support = Support::default();
        self.animation.play(Clip::Jump, true, 0.);
        Ok(())
    }
    pub fn end_flight(&mut self) {
        self.flight = None;
        self.z = 0.;
        self.flight_pose.canopy_visible = false;
        self.flight_pose.body_rotation = [0.; 3];
        self.flight_pose.body_position = [0.; 3];
    }
    /// Source grounded update plus real ledge/flight queries. Live callers keep
    /// `allow_deploy` false until the actual canopy is available in presentation.
    /// Unready queries roll back the small owned player/support state atomically.
    pub fn update_world(
        &mut self,
        dt: f64,
        ctl: Controls,
        support: &mut Support,
        world: &impl Ground,
        blocked: impl Fn(f64, f64) -> bool,
        options: MotionOptions,
    ) -> PlayerOutcomes {
        self.try_update_world(dt, ctl, support, world, blocked, options)
            .unwrap_or_default()
    }
    /// The same Source policy with an explicit chosen-query readiness result.
    /// Rollback remains local and complete; retained Native requests can wait
    /// before the sole Scene step without advancing the actual Walker twice.
    pub fn try_update_world(
        &mut self,
        dt: f64,
        ctl: Controls,
        support: &mut Support,
        world: &impl Ground,
        blocked: impl Fn(f64, f64) -> bool,
        options: MotionOptions,
    ) -> Result<PlayerOutcomes, Waiting> {
        self.try_update_swept(dt,ctl,support,world,blocked,options).map(|(outcomes,_)|outcomes)
    }
    /// A physical cast ends at the actual landing point. In particular a
    /// return to the takeoff deck after hitting water is a separate event.
    /// Keep that point transient and preserve the ordinary outcome/save ABI.
    pub fn try_update_swept(
        &mut self,
        dt: f64,
        ctl: Controls,
        support: &mut Support,
        world: &impl Ground,
        blocked: impl Fn(f64, f64) -> bool,
        options: MotionOptions,
    ) -> Result<(PlayerOutcomes, Option<HelicopterLanding>), Waiting> {
        let previous = self.clone();
        let previous_support = support.clone();
        let result = (|| {
            ready(world, self.x, self.y)?;
            let (outcomes,landing) = if self.flight.is_some() {
                self.fly(dt, ctl, world, support, options.allow_deploy)?
            } else {
                let waiting = std::cell::Cell::new(None);
                let roof=support.level==Some(crate::support::ROOFTOP);
                let height=support.height;
                let street=support.level.unwrap_or(0)==0;
                self.update_with_ledge(
                    dt,
                    ctl,
                    options.figure_size,
                    |walker,x, y| {
                        if [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                            .iter()
                            .any(|d| !world.ready(x + d[0], y + d[1]))
                        {
                            waiting.set(Some([x, y]));
                            true
                        } else {
                            blocked(x,y) || walker.fence_blocked_at(world,roof,x,y,height).unwrap_or_else(|_|{
                                waiting.set(Some([x,y]));
                                true
                            })
                        }
                    },
                    |w| {
                        if support.level.unwrap_or(0) < 0 {
                            return false;
                        }
                        match w.leave_ledge(dt, support, world) {
                            Ok(started) => started,
                            Err(point) => {
                                waiting.set(Some(point));
                                true
                            }
                        }
                    },
                    |w| {
                        if !street || waiting.get().is_some(){return None;}
                        w.leave_step_overlap(world,&blocked).unwrap_or_else(|point|{
                            waiting.set(Some(point));
                            None
                        })
                    },
                );
                if let Some(point) = waiting.get() {
                    return Err(point);
                }
                (PlayerOutcomes::default(),None)
            };
            // The retained helicopter candidate has not chosen its actual dry
            // bank yet. Do not query/place the old boarding fallback early:
            // Source searches first, and needs that fallback only on failure.
            if outcomes.helicopter_landing.is_some_and(|l|l.water){return Ok((outcomes,landing));}
            ready(world, self.x, self.y)?;
            support.track(world, self.x, self.y);
            let ground = support.view(world).height(self.x, self.y);
            if let Some(f) = self.flight {
                self.z = f.height - ground;
            }
            self.phase = self.animation.phase;
            Ok((outcomes,landing))
        })();
        match result {
            Ok(events) => Ok(events),
            Err(point) => {
                *self = previous;
                *support = previous_support;
                Err(point)
            }
        }
    }
    fn leave_ledge(
        &mut self,
        dt: f64,
        support: &Support,
        world: &impl Ground,
    ) -> Result<bool, Waiting> {
        let speed = distance(self.vx, self.vy);
        if speed < 1. {
            return Ok(false);
        }
        let deck = support.level.unwrap_or(0);
        let height = support.height.unwrap_or(0.);
        for distance in [0.38, 0.85, 1.45, 2.2] {
            let reach = dt + distance / speed;
            let x = self.x + self.vx * reach;
            let y = self.y + self.vy * reach;
            ready(world, x, y)?;
            let water = world.water_at(x, y) == Some(true);
            let ahead = if deck == 0 && water {
                water_surface(world, x, y)?
            } else {
                world.level_height(x, y, deck)
            };
            if ahead >= height - 1.5 {
                continue;
            }
            let below = support::landing(world, x, y, height);
            let surface = if below.level == 0 && water {
                water_surface(world, x, y)?
            } else {
                below.height
            };
            if height - surface <= 1.5 || world.rooftop_at(x, y) > height + self.z {
                continue;
            }
            if !water && world.cell_at(x, y, below.level, below.height) != 0 {
                continue;
            }
            self.flight = Some(Flight {
                height: height + self.z,
                peak: height + self.z,
                vz: 1.,
                inflation: 0.,
                open: false,
                from_x: self.x,
                from_y: self.y,
                deck,
                helicopter: false,
            });
            self.x = x;
            self.y = y;
            self.h = self.vy.atan2(self.vx);
            return Ok(true);
        }
        Ok(false)
    }
    fn fly(
        &mut self,
        dt: f64,
        ctl: Controls,
        world: &impl Ground,
        support: &mut Support,
        allow_deploy: bool,
    ) -> Result<(PlayerOutcomes, Option<HelicopterLanding>), Waiting> {
        let mut f = self.flight.expect("active flight");
        if ctl.jump && allow_deploy && !f.open {
            f.open = true;
            self.flight_pose.canopy_visible = true;
        }
        let mut turn = ctl.steer;
        let mut move_by = ctl.throttle;
        if let Some(aim) = ctl.aim {
            turn = ((aim.h - self.h).sin().atan2((aim.h - self.h).cos()) * 2.).clamp(-1., 1.);
            if move_by == 0. {
                move_by = aim.mag;
            }
        }
        self.h += turn * (if f.open { 1.25 } else { 2. }) * dt;
        let dive = move_by.max(0.);
        let flare = (-move_by).max(0.);
        let speed = if f.open {
            7. + 6. * dive - 4.5 * flare
        } else {
            4. + 10. * dive - 3. * flare
        };
        let grip = 1. - (-dt * if f.open { 2.6 } else { 1.4 }).exp();
        self.vx += (speed * self.h.cos() - self.vx) * grip;
        self.vy += (speed * self.h.sin() - self.vy) * grip;
        if f.open {
            f.inflation = (f.inflation + dt / 0.35).min(1.);
            self.flight_pose.canopy_scale = [
                0.55 + 0.45 * f.inflation,
                0.8 + 0.2 * f.inflation,
                0.2 + 0.8 * f.inflation,
            ];
            let rotation = &mut self.flight_pose.body_rotation;
            rotation[0] += (-turn * 0.35 - rotation[0]) * grip;
            rotation[2] += ((0.1 + 0.18 * flare - 0.3 * dive) * f.inflation - rotation[2]) * grip;
            let q =
                glam::DQuat::from_euler(glam::EulerRot::XYZ, rotation[0], rotation[1], rotation[2]);
            let position = q * glam::DVec3::new(0., -1.2, 0.) + glam::DVec3::new(0., 1.2, 0.);
            self.flight_pose.body_position = position.to_array();
            let sink = 2.8 + 3.8 * dive - flare + turn.abs() * 0.6;
            f.vz += (-sink - f.vz) * (1. - (-4. * f.inflation * dt).exp());
        } else {
            f.vz = (f.vz - (9.81 + 6. * dive) * dt).max(-48.);
        }
        let nx = self.x + self.vx * dt;
        let ny = self.y + self.vy * dt;
        ready(world, nx, ny)?;
        let mut under = support::landing(world, nx, ny, f.height);
        let mut wet = under.level == 0 && world.water_at(nx, ny) == Some(true);
        let clear = wet
            || (under.height <= f.height + 0.6
                && world.cell_at(nx, ny, under.level, under.height) == 0);
        if clear && world.rooftop_at(nx, ny) <= f.height + 0.6 {
            self.x = nx;
            self.y = ny;
        } else {
            ready(world, self.x, self.y)?;
            under = support::landing(world, self.x, self.y, f.height);
            wet = under.level == 0 && world.water_at(self.x, self.y) == Some(true);
        }
        let surface = if wet {
            water_surface(world, self.x, self.y)?
        } else {
            under.height
        };
        f.height += f.vz * dt;
        f.peak = f.peak.max(f.height);
        let mut outcomes = PlayerOutcomes::default();
        let mut landing=None;
        if f.height <= surface {
            landing=Some(HelicopterLanding{water:wet,search:[nx,ny],point:[self.x,self.y,surface],flight:f,pose:self.flight_pose,velocity:[self.vx,self.vy]});
            if f.helicopter { outcomes.helicopter_landing=landing; }
            self.end_flight();
            outcomes.landed = true;
            let level = if wet {
                if !f.helicopter {ready(world, f.from_x, f.from_y)?;}
                self.x = f.from_x;
                self.y = f.from_y;
                outcomes.splash = true;

                f.deck
            } else {
                under.level
            };
            if !outcomes.helicopter_landing.is_some_and(|l|l.water){support.place(world, self.x, self.y, level);}
            self.speed = 0.;
            self.side = 0.;
            self.vx = 0.;
            self.vy = 0.;
            self.animation.play(Clip::Idle, true, 0.1);
            if !wet {outcomes.hurt_points=landing_damage(f,surface);}
        } else {
            self.flight = Some(f);
        }
        Ok((outcomes,landing))
    }
}
fn landing_damage(f:Flight,surface:f64)->f64{
    if f.open{return 0.;}
    let drop=f.peak-surface;
    let speed_height=(-f.vz).max(0.).powi(2)/(2.*9.81);
    let severity=((speed_height-6.).min((drop-6.)*1.5)/(25.-6.)).clamp(0.,0.95);
    if drop>=25.{100.}else{100.*severity}
}
