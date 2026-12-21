//! Source follow-camera math using the running native MVP collision/support view.
//! Source main.ts tests the global grid along the camera ray, separately
//! from the tracked support used for the vehicle's height and coverage.
use sop_core::{
    Camera,
    follow_camera::{
        self as follow, Blocked, Bounds, Collision, FollowCamera, FollowKey, Incoming, host,
    },
    play::{Game, Ground, View},
};

const MAX_PROBES: usize = 256;
const MAX_RADIUS: f64 = 20.;

#[test]
fn view_choices_replace_free_look_without_turning_or_moving_the_player() {
    let mut follow = NativeFollow::new(1).unwrap();
    let mut game = Game::default();
    let start = (game.walker.x, game.walker.y, game.walker.h);
    for view in [View::Overhead, View::Eye, View::Third] {
        game.orbit(1.2, -0.5);
        game.camera.fresh = false;
        follow.looked();
        follow.select_view(&mut game, view);
        assert_eq!(game.view, view);
        assert!(game.camera.fresh);
        assert_eq!([game.orbit_yaw, game.orbit_pitch], [0., 0.]);
        assert_eq!(follow.state.eyes.still, None);
        assert_eq!((game.walker.x, game.walker.y, game.walker.h), start);
    }
}

/// Source main.ts eyeH also advances during chase, ready for the next
/// on-foot frame. Read the selected tunnel floor without retracking a body.
#[cfg_attr(test,allow(dead_code,reason="Standalone camera tests omit the native app"))]
pub fn eye_base(game: &Game, world: &impl Ground, air_z: Option<f64>) -> f64 {
    if let Some(z) = air_z {
        return z;
    }
    let (x, y, support, offset) = if game.driving {
        (game.car.x, game.car.y, &game.car_support, 0.)
    } else {
        let w = &game.walker;
        (w.x, w.y, &game.walker_support, w.z + w.perch + 1.75)
    };
    let floor = if support.level.is_some_and(|level| level < 0)
        && let Some(z) = support.height
        && world.terrain_height(x, y) - z > sop_core::support::CLIMB
    {
        z
    } else {
        support.view(world).height(x, y)
    };
    floor + offset
}

#[test]
fn eye_height_continues_through_aircraft_and_uses_tracked_tunnel_floor() {
    struct Street(f64);
    impl Ground for Street {
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn height(&self, _: f64, _: f64) -> f64 { self.0 }
        fn level_height(&self, _: f64, _: f64, level: i32) -> f64 {
            if level < 0 { 180.25 } else { self.0 }
        }
    }
    let mut game = Game::default();
    game.driving = false;
    game.walker.z = 0.;
    game.walker.perch = 0.;
    let mut eye = sop_core::camera::EyeCamera::default();
    let street = Street(190.);
    for (air, expected) in [(Some(220.), 220.), (Some(190.), 190.), (None, 190.35)] {
        assert!(eye.follow_height(eye_base(&game, &street, air), 1. / 60.));
        assert_eq!(eye.height(), expected);
    }
    game.walker_support.level = Some(-1);
    game.walker_support.height = Some(180.);
    assert_eq!(eye_base(&game, &street, None), 181.75);
    assert_eq!(eye_base(&game, &Street(181.5), None), 182.);
    game.driving = true;
    game.car_support.level = Some(-1);
    game.car_support.height = Some(180.);
    assert_eq!(eye_base(&game, &street, None), 180.);
    assert_eq!(eye_base(&game, &Street(181.5), None), 180.25);
}

/// Source main.ts carried actors outside the player's own vehicle.
/// Taxi.seat updates the walker and consequently stays on the shoulder path.
pub enum Transit<'a> {
    Bus(&'a sop_core::driving::Car),
    Tram(sop_core::trams::Part, f64),
}

/// Metro keeps the player's street view preference while its own camera
/// watches the train from above. Require the actual map camera transform
/// so a retained street frame cannot inherit overhead clearance.
pub fn overhead_clearance(view: View, metro_watch: bool, camera: Camera) -> bool {
    view == View::Overhead || (metro_watch
        && sop_app::overhead_zoom::overhead_axis(camera.up)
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
    /// cameraChoice.set replaces eyesFor(choice), including its absent still
    /// timer. The previous free look must not steer the next walking step.
    pub fn select_view(&mut self, game: &mut Game, view: View) {
        game.view = view;
        game.camera.fresh = true;
        game.orbit_yaw = 0.;
        game.orbit_pitch = 0.;
        self.state.eyes = host::Eyes { yaw: 0., pitch: 0., still: None };
        self.state.angles = Some([0., 0.]);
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
    /// The chase centre is the vehicle. Ground height follows the seated walker.
    pub fn transit_frame(
        &mut self,
        game: &mut Game,
        ground: &impl Ground,
        transit: Transit<'_>,
        previous: Option<Camera>,
        dt: f64,
    ) -> Result<Camera, follow::Error> {
        let (x, y, h, vx, vy, len, tall, tram) = match transit {
            Transit::Bus(car) => {
                let shape = car.dimensions();
                (car.x, car.y, car.h, car.vx, car.vy, shape.length, shape.height, false)
            }
            Transit::Tram(part, speed) => (
                part.x, part.y, part.angle, part.angle.cos() * speed,
                part.angle.sin() * speed, 10.2, 3.6, true,
            ),
        };
        if ![x, y, h, vx, vy, dt].into_iter().all(f64::is_finite)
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
            x, y, h, vx, vy,
        };
        next.recenter.update(
            &mut next.follow,
            &mut eyes,
            host::LookInput {
                dt,
                carried: Some(carried),
                vehicle: false,
                headset: false,
            },
        )?;
        let actor = [game.walker.x, game.walker.y];
        if !ground.ready(actor[0], actor[1]) {
            return Err(follow::Error::Unready);
        }
        let support = game.walker_support.view(ground);
        let (floor, covered) = chase_support(ground, actor, &game.walker_support, support.height(actor[0], actor[1]));
        if !floor.is_finite() {
            return Err(follow::Error::Unready);
        }
        let mut blocker = NativeBlocking {
            ground,
            covered,
            centre: [x, y],
            probes: 0,
        };
        let camera = next.follow.chase(
            dt,
            carried,
            follow::ChaseOptions {
                ground: floor,
                len,
                tall,
                car: true,
                tram,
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
        let selected = if game.driving { &game.car_support } else { &game.walker_support };
        let (floor, covered) = chase_support(ground, actor, selected, support.height(actor[0], actor[1]));
        if !floor.is_finite() {
            return Err(follow::Error::Invalid);
        }
        let incoming = previous.map(incoming).transpose()?;
        let mut blocker = NativeBlocking {
            ground,
            covered: game.driving && covered,
            centre: actor,
            probes: 0,
        };
        let (mut camera, collision) = if game.driving {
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

fn chase_support(
    world: &impl Ground,
    actor: [f64; 2],
    support: &sop_core::support::Support,
    floor: f64,
) -> (f64, bool) {
    // A passage alone is a cutaway trigger, not a covered chase camera.
    // Unknown support retains ordinary blocking until tracking is complete.
    let Some(o) = sop_core::source_cutaway::Observation::tracked(world, actor, support, false, false) else {
        return (floor, false);
    };
    (if o.buried { support.height.unwrap_or(floor) } else { floor }, o.covered)
}

struct NativeBlocking<'a, G> {
    ground: &'a G,
    covered: bool,
    centre: [f64; 2],
    probes: usize,
}
impl<G: Ground> Blocked for NativeBlocking<'_, G> {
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
        // Even when Source suppresses wall checks under cover, keep the
        // native streaming guard. Camera queries never alter actor collision.
        Ok(if self.covered {
            !self.ground.ready(x, y)
        } else {
            sop_core::support::untracked_cell(self.ground, x, y) != Some(0)
        })
    }
}
/// Preserve the live orbit and accepted vehicle chase spring. A walking
/// orbit also follows the sampled heading. Check its final sight line.
pub(crate) fn picture_camera(mut camera: Camera, game: &Game, world: &impl Ground,
    centre: [f64; 2], delta: [f64; 2], turn: f64) -> Option<Camera> {
    if !world.ready(centre[0], centre[1]) { return None; }
    for p in [&mut camera.eye, &mut camera.target] {
        p[0] += delta[0];
        p[2] -= delta[1];
    }
    if turn != 0. {
        let (sin, cos) = turn.sin_cos();
        // Camera space is [east, up, -north].
        for p in [&mut camera.eye, &mut camera.target] {
            let (x, z) = (p[0] - centre[0], p[2] + centre[1]);
            p[0] = centre[0] + cos * x + sin * z;
            p[2] = -centre[1] - sin * x + cos * z;
        }
        let [x, y, z] = camera.up;
        camera.up = [cos * x + sin * z, y, -sin * x + cos * z];
    }
    // Match host::foot's collision policy. The untracked street grid sees
    // the building beneath a rooftop walker as a wall across the whole ray.
    if game.driving || (game.walker_support.level != Some(sop_core::support::ROOFTOP)
        && game.walker.flight.is_none())
    {
        let covered = game.driving && chase_support(world, centre, &game.car_support, 0.).1;
        let mut blocker = NativeBlocking { ground: world, covered, centre, probes: 0 };
        clamp_eye(&mut camera, centre, &mut blocker).ok()?;
    }
    Some(camera)
}

#[test]
fn shifted_walker_camera_clears_roofs_but_respects_street_walls() {
    struct Building;
    impl Ground for Building {
        fn solid(&self, x: f64, _: f64) -> bool { x >= 1. }
        fn ready(&self, x: f64, _: f64) -> bool { x >= 0. }
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
    }
    let mut game = Game::default();
    game.driving = false;
    game.walker.x = 0.;
    game.walker.y = 0.;
    let raw = Camera {
        eye: [3., 2., 0.], target: [0., 1., 0.], up: [0., 1., 0.], fov: 50., near: 0.1,
    };
    let shifted = |game: &Game, delta| picture_camera(raw, game, &Building, delta, delta, 0.);
    game.walker_support.level = Some(sop_core::support::ROOFTOP);
    let roof = shifted(&game, [0.125, 0.25]).unwrap();
    assert_eq!(roof.eye, [3.125, 2., -0.25]);
    assert_eq!(roof.target, [0.125, 1., -0.25]);
    assert!(shifted(&game, [-0.125, 0.]).is_none());
    game.walker_support.level = Some(0);
    let street = shifted(&game, [0.125, 0.25]).unwrap();
    assert_eq!(street.target, roof.target);
    assert!((0.125..1.).contains(&street.eye[0]));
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
