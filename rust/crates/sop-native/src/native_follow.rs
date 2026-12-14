//! Source follow-camera math using the running native MVP collision/support view.
//! This is not a receipt for exact TypeScript land.cells, fences or covered().
use sop_core::{
    Camera,
    follow_camera::{
        self as follow, Blocked, Bounds, Collision, FollowCamera, FollowKey, Incoming, host,
    },
    play::{Game, Ground, View},
};

const MAX_PROBES: usize = 256;
const MAX_RADIUS: f64 = 20.;

/// Metro keeps the player's street view preference while its own camera
/// watches the train from above. Require the actual map camera transform
/// so a retained street frame cannot inherit overhead clearance.
pub fn overhead_clearance(view: View, metro_watch: bool, camera: Camera) -> bool {
    view == View::Overhead || (metro_watch
        && camera.up == [0., 0., -1.]
        && camera.eye[0] == camera.target[0]
        && camera.eye[1] > camera.target[1]
        && camera.eye[2] == camera.target[2] + 0.001)
}

/// A horizontal actor footprint is not an overhead eye collision. The host
/// supplies a complete prepared terrain/deck/roof top; absent proof stays solid.
/// This does not change the ordinary Foot/TPV collision sampler or move a camera.
pub fn overhead_eye_blocked(camera: Camera, complete_top: Option<f64>) -> bool {
    !camera.eye.into_iter().all(f64::is_finite)
        || complete_top.is_none_or(|top| !top.is_finite() || camera.eye[1] <= top + 0.05)
}

#[derive(Clone, Copy)]
struct State {
    follow: FollowCamera,
    recenter: host::Recentring,
    key: FollowKey,
    object: u64,
    eyes: host::Eyes,
    angles: Option<[f64; 2]>,
}

/// Retained application state. Call reset after replacing/restoring/teleporting
/// the Game, looked for actual look input, and rest when leaving follow views.
pub struct NativeFollow {
    host: u64,
    state: State,
}
impl NativeFollow {
    pub fn new(host: u64) -> Result<Self, follow::Error> {
        Ok(Self {
            host,
            state: State {
                follow: FollowCamera::default(),
                recenter: Default::default(),
                key: FollowKey::new(host, 1).ok_or(follow::Error::Invalid)?,
                object: 1,
                eyes: host::Eyes {
                    yaw: 0.,
                    pitch: 0.,
                    still: Some(0.),
                },
                angles: None,
            },
        })
    }
    pub fn reset(&mut self) -> Result<(), follow::Error> {
        let object = self
            .state
            .object
            .checked_add(1)
            .ok_or(follow::Error::Limit)?;
        let mut next = Self::new(self.host)?;
        next.state.key = FollowKey::new(self.host, object).ok_or(follow::Error::Invalid)?;
        next.state.object = object;
        *self = next;
        Ok(())
    }
    pub fn looked(&mut self) {
        self.state.eyes.still = Some(0.);
    }
    pub fn rest(&mut self) {
        self.state.follow.rest();
        self.state.recenter = Default::default();
        self.state.angles = None;
    }
    pub fn snapshot(&self) -> follow::Snapshot {
        self.state.follow.snapshot()
    }
    /// Actual Source carried-aircraft camera: both non-VR street views use the
    /// existing chase/recentring state, 14m length/4m height and no wall callback.
    #[cfg_attr(test,allow(dead_code,reason="Standalone ground-camera carrier excludes the actual aircraft host"))]
    pub fn aircraft_frame(&mut self,game:&mut Game,air:sop_core::helicopter::Snapshot,previous:Option<Camera>,dt:f64)->Result<Camera,follow::Error>{
        if !air.validate()||!dt.is_finite()||!(0. ..=1.).contains(&dt)||game.driving||game.view==View::Overhead{return Err(follow::Error::Invalid);}
        let dt=if game.paused{0.}else{dt};let mut next=self.state;
        let angles=[game.orbit_yaw,game.orbit_pitch];let mut eyes=next.eyes;
        if next.angles!=Some(angles){eyes=host::Eyes{yaw:angles[0].to_degrees(),pitch:angles[1].to_degrees(),still:Some(0.)};}
        let carried=follow::Followed{key:next.key,x:air.point[0],y:air.point[1],h:air.heading,vx:air.velocity[0],vy:air.velocity[1]};
        next.recenter.update(&mut next.follow,&mut eyes,host::LookInput{dt,carried:Some(carried),vehicle:true,headset:false})?;
        let camera=next.follow.chase(dt,carried,follow::ChaseOptions{ground:air.z,len:14.,tall:4.,car:false,tram:false,forward_speed:0.,slide:false,yaw:eyes.yaw.to_radians(),pitch:eyes.pitch.to_radians()},previous.map(incoming).transpose()?,Collision::Absent,MAX_PROBES)?;
        next.eyes=eyes;next.angles=Some([eyes.yaw.to_radians(),eyes.pitch.to_radians()]);self.state=next;
        [game.orbit_yaw,game.orbit_pitch]=next.angles.unwrap();Ok(camera)
    }
    /// Source main.ts3612: front logical rail part, ordinary retained chase state.
    /// The caller provides the genuine middle-seat support floor, not a GLB height.
    #[cfg_attr(test,allow(dead_code,reason="Standalone follow-camera carrier excludes the live tram host caller"))]
    pub fn tram_frame(
        &mut self,
        game: &mut Game,
        ground: &impl Ground,
        part: sop_core::trams::Part,
        speed: f64,
        previous: Option<Camera>,
        dt: f64,
    ) -> Result<Camera, follow::Error> {
        if ![part.x, part.y, part.angle, speed, dt]
            .into_iter()
            .all(f64::is_finite)
            || !(0. ..=1.).contains(&dt)
            || game.driving
            || game.view != View::Third
        {
            return Err(follow::Error::Invalid);
        }
        let mut next = self.state;
        let angles = [game.orbit_yaw, game.orbit_pitch];
        let mut eyes = next.eyes;
        if next.angles != Some(angles) {
            eyes = host::Eyes {
                yaw: angles[0].to_degrees(),
                pitch: angles[1].to_degrees(),
                still: Some(0.),
            };
        }
        let carried = follow::Followed {
            key: next.key,
            x: part.x,
            y: part.y,
            h: part.angle,
            vx: part.angle.cos() * speed,
            vy: part.angle.sin() * speed,
        };
        next.recenter.update(
            &mut next.follow,
            &mut eyes,
            host::LookInput {
                dt,
                carried: Some(carried),
                vehicle: true,
                headset: false,
            },
        )?;
        let actor = [game.walker.x, game.walker.y];
        if !ground.ready(actor[0], actor[1]) {
            return Err(follow::Error::Unready);
        }
        let support = game.walker_support.view(ground);
        let floor = support.height(actor[0], actor[1]);
        if !floor.is_finite() {
            return Err(follow::Error::Unready);
        }
        let mut blocker = NativeBlocking {
            ground,
            support: &support,
            centre: [part.x, part.y],
            probes: 0,
        };
        let camera = next.follow.chase(
            dt,
            carried,
            follow::ChaseOptions {
                ground: floor,
                len: 10.2,
                tall: 3.6,
                car: true,
                tram: true,
                forward_speed: 0.,
                slide: false,
                yaw: eyes.yaw.to_radians(),
                pitch: eyes.pitch.to_radians(),
            },
            previous.map(incoming).transpose()?,
            Collision::Prepared(&mut blocker),
            MAX_PROBES,
        )?;
        next.eyes = eyes;
        next.angles = Some([eyes.yaw.to_radians(), eyes.pitch.to_radians()]);
        self.state = next;
        [game.orbit_yaw, game.orbit_pitch] = next.angles.unwrap();
        Ok(camera)
    }
    /// Updates Third and the native driving Eye/chase view only. The host keeps
    /// its existing walking Eye and Overhead paths. On error neither controller
    /// nor Game look angles change; the host retains its last actual camera.
    pub fn frame(
        &mut self,
        game: &mut Game,
        ground: &impl Ground,
        previous: Option<Camera>,
        dt: f64,
    ) -> Result<Camera, follow::Error> {
        if !dt.is_finite()
            || !(0. ..=1.).contains(&dt)
            || game.view == View::Overhead
            || (game.view == View::Eye && !game.driving)
        {
            return Err(follow::Error::Invalid);
        }
        let dt = if game.paused { 0. } else { dt };
        let mut next = self.state;
        let angles = [game.orbit_yaw, game.orbit_pitch];
        // The explicit hook also catches a repeated mouse/command sample whose
        // numerical angles are unchanged. This catches direct scripted edits.
        let mut eyes = next.eyes;
        if next.angles != Some(angles) {
            eyes = host::Eyes {
                yaw: angles[0].to_degrees(),
                pitch: angles[1].to_degrees(),
                still: Some(0.),
            };
        }
        // Keep source degree-valued spring inputs between frames. Converting
        // our just-published radians back to degrees can differ by one ULP;
        // source recentre treats a changed value as a fresh look and resets
        // spring velocity. Only actual native angle changes resync this state.
        let actor = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        if !actor.into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(follow::Error::Invalid);
        }
        if !ground.ready(actor[0], actor[1]) {
            return Err(follow::Error::Unready);
        }
        let support = game.active_ground(ground);
        let floor = support.height(actor[0], actor[1]);
        if !floor.is_finite() {
            return Err(follow::Error::Invalid);
        }
        let incoming = previous.map(incoming).transpose()?;
        let mut blocker = NativeBlocking {
            ground,
            support: &support,
            centre: actor,
            probes: 0,
        };
        let (mut camera, collision) = if game.driving {
            // Only known native inputs are used. No invented covered/deep or
            // source base-grid readiness: driving retains native wall blocking.
            let car = &game.car;
            let shape = car.dimensions();
            let carried = follow::Followed {
                key: next.key,
                x: car.x,
                y: car.y,
                h: car.h,
                vx: car.vx,
                vy: car.vy,
            };
            next.recenter.update(
                &mut next.follow,
                &mut eyes,
                host::LookInput {
                    dt,
                    carried: Some(carried),
                    vehicle: true,
                    headset: false,
                },
            )?;
            let floor = if car
                .bridge()
                .is_some_and(|b| b.snapshot().overboard.is_some())
                && (car.external_motion.is_some()||car.physical.is_some())
            {
                car.origin[2]
            } else {
                floor
            };
            let camera = next.follow.chase(
                dt,
                carried,
                follow::ChaseOptions {
                    ground: floor,
                    len: shape.length,
                    tall: shape.height,
                    car: true,
                    tram: false,
                    forward_speed: car.forward(),
                    slide: car.external_motion.is_some()||car.physical.is_some(),
                    yaw: eyes.yaw.to_radians(),
                    pitch: eyes.pitch.to_radians(),
                },
                incoming,
                Collision::Prepared(&mut blocker),
                MAX_PROBES,
            )?;
            (camera, true)
        } else {
            next.recenter.update(
                &mut next.follow,
                &mut eyes,
                host::LookInput {
                    dt,
                    carried: None,
                    vehicle: false,
                    headset: false,
                },
            )?;
            let input = host::foot(
                &game.walker,
                &game.walker_support,
                game.boarding.play,
                host::Floor::Ground(Some(floor)),
                angles[0],
                angles[1],
            )?;
            let collision = if input.blocked {
                Collision::Prepared(&mut blocker)
            } else {
                Collision::Absent
            };
            (
                next.follow.foot(
                    dt,
                    input.actor,
                    input.options,
                    incoming,
                    collision,
                    MAX_PROBES,
                )?,
                input.blocked,
            )
        };
        if collision {
            // A source mode blend can sweep across a corner. Retain the native
            // safety rule: inspect the final rendered eye ray, not just its goal.
            clamp_eye(&mut camera, actor, &mut blocker)?;
        }
        next.eyes = eyes;
        next.angles = Some([eyes.yaw.to_radians(), eyes.pitch.to_radians()]);
        self.state = next;
        [game.orbit_yaw, game.orbit_pitch] = next.angles.unwrap();
        Ok(camera)
    }
}

fn incoming(camera: Camera) -> Result<Incoming, follow::Error> {
    let mut direction = std::array::from_fn::<_, 3, _>(|i| camera.target[i] - camera.eye[i]);
    let length = direction.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !camera
        .eye
        .into_iter()
        .chain(camera.target)
        .all(f64::is_finite)
        || !length.is_finite()
        || length < 1e-12
    {
        return Err(follow::Error::Invalid);
    }
    for v in &mut direction {
        *v /= length;
    }
    Ok(Incoming {
        position: camera.eye,
        direction,
    })
}

struct NativeBlocking<'a, G, S> {
    ground: &'a G,
    support: &'a S,
    centre: [f64; 2],
    probes: usize,
}
impl<G: Ground, S: Ground> Blocked for NativeBlocking<'_, G, S> {
    fn prepare(&mut self, bounds: Bounds) -> Result<(), follow::Error> {
        if bounds.centre != self.centre
            || !bounds.radius.is_finite()
            || bounds.radius < 0.
            || bounds.radius > MAX_RADIUS
            || bounds.max_queries > MAX_PROBES
        {
            return Err(follow::Error::Limit);
        }
        Ok(())
    }
    fn at(&mut self, x: f64, y: f64) -> Result<bool, follow::Error> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(follow::Error::Invalid);
        }
        if (x - self.centre[0]).hypot(y - self.centre[1]) > MAX_RADIUS || self.probes == MAX_PROBES
        {
            return Err(follow::Error::Limit);
        }
        self.probes += 1;
        // Missing live tiles are solid. Do not call the selected-level view on
        // unavailable tile data or reinterpret its missing height as flat earth.
        Ok(!self.ground.ready(x, y) || self.support.solid(x, y))
    }
}
fn clamp_eye(
    camera: &mut Camera,
    actor: [f64; 2],
    blocking: &mut impl Blocked,
) -> Result<(), follow::Error> {
    let dx = camera.eye[0] - actor[0];
    let dy = -camera.eye[2] - actor[1];
    let length = dx.hypot(dy);
    if !length.is_finite() || length > MAX_RADIUS {
        return Err(follow::Error::Limit);
    }
    let steps = (length / 0.1).ceil().max(1.) as usize;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        if blocking.at(actor[0] + dx * t, actor[1] + dy * t)? {
            let safe = i.saturating_sub(3) as f64 / steps as f64;
            camera.eye[0] = actor[0] + dx * safe;
            camera.eye[2] = -(actor[1] + dy * safe);
            break;
        }
    }
    Ok(())
}
