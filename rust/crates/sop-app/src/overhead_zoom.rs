//! Source zoomBy/input scaling and ground vehicle height over the Core overhead camera.
//! No clock, actor, saved field, ground query or renderer resource ownership.
use sop_core::Camera;

const MIN: f64 = 0.5;
const MAX: f64 = 4.;
const BASE: f64 = sop_core::camera::WALK_CAMERA_HEIGHT;
const CAR_HEIGHT:f64=94.;
pub fn car_height(speed:f64)->f64{
    let lift=speed*1.65;
    if lift.is_finite() { CAR_HEIGHT + lift.min(42.) } else { lift }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Input,
    Camera,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "overhead zoom {self:?}")
    }
}
impl std::error::Error for Error {}

/// Source main.ts retains spin through street views and free photography.
/// Metro and aircraft use the slower return to north. A manually driven
/// tram gets the short lead but only inCar supplies a nose heading.
#[derive(Clone,Copy,Debug)]
pub struct Compass {
    spin:f64,
    up:[f64;2],
}
impl Default for Compass {
    fn default()->Self {Self{spin:std::f64::consts::FRAC_PI_2,up:[0.,-1.]}}
}
impl Compass {
    pub fn screen_up(self)->[f64;2]{self.up}
    pub fn advance(&mut self,turning:bool,nose:Option<f64>,dt:f64)->Result<[f64;3],Error>{
        let north=std::f64::consts::FRAC_PI_2;
        let target=if turning {nose.unwrap_or(north)} else {north};
        if !target.is_finite() || !dt.is_finite() || dt<0. {return Err(Error::Input);}
        let d=target-self.spin;
        self.spin+=d.sin().atan2(d.cos())*(dt*if turning {5.} else {2.5}).min(1.);
        self.up=if turning || (self.spin-north).abs()>0.002 {
            [self.spin.cos(),-self.spin.sin()]
        }else{[0.,-1.]};
        Ok([self.up[0],0.,self.up[1]])
    }
}

pub const OVERHEAD_FOV:f64=38.;

#[test]
fn ride_preserves_zoom_spring_and_cuts_only_at_the_two_station_boundaries() {
    let mut z=State::default();
    z.advance_scene(5,Subject::Foot,[3.,5.],[0.;2],0.,|_,_|Some(20.)).unwrap();
    z.pad(2.).unwrap();
    z.advance_scene(5,Subject::Metro(150.),[10.,15.],[12.,-8.],0.,|_,_|Some(30.)).unwrap();
    assert_eq!(z.viewpoint(5),Some(([3.,5.],90.)));
    z.advance_scene(5,Subject::Metro(150.),[10.,15.],[12.,-8.],0.1,|_,_|Some(30.)).unwrap();
    let (centre,height)=z.viewpoint(5).unwrap();
    assert_eq!(centre,[7.,8.2]);
    assert!((height-123.6).abs()<1e-12);
    assert_eq!(z.view_ground(5),Some(23.));
    assert!(z.cut_centre(6,[0.;2],None).is_err());
    assert!(z.cut_centre(5,[f64::NAN,1.],None).is_err());
    z.cut_centre(5,[2100.,400.],None).unwrap();
    assert_eq!(z.view_ground(5),Some(23.));
    z.cut_centre(5,[2102.,399.],Some(50.)).unwrap();
    z.advance_scene(5,Subject::Foot,[2102.,399.],[0.;2],0.,|_,_|Some(50.)).unwrap();
    // main.ts evaluates the spring before adding camGround. The decimal
    // literal 173.6 rounds one representable value below that JS result.
    let eye_height = 50. + (90. + (300. - 90.) * (0.1 * 1.6));
    assert_eq!(z.scene_frame().unwrap().eye,[2102.,eye_height,-399.+0.001]);
}

pub fn overhead_axis([x,y,z]:[f64;3])->bool {
    y==0. && (x.hypot(z)-1.).abs()<1e-10
}

/// Source main.ts overhead look-ahead. Bus, taxi and water passengers
/// share the walker velocity. Only a rail passenger uses the travel scale.
#[derive(Clone, Copy)]
pub enum Subject {
    Foot,
    Drive(f64),
    CentredDrive(f64),
    TramDriver { speed:f64, centred:bool },
    Tram(f64),
    Metro(f64),
    Helicopter { speed: f64, above_ground: f64 },
}
impl Subject {
    fn target(self, zoom: f64) -> Result<(f64, f64), Error> {
        let (height, lead) = match self {
            Self::Foot => (BASE * zoom, 0.3),
            Self::Drive(s) if s.is_finite() && s >= 0. => (car_height(s) * zoom, 0.7),
            Self::CentredDrive(s) if s.is_finite() && s >= 0. => (car_height(s) * zoom, 0.1),
            Self::TramDriver{speed,centred} if speed.is_finite() && speed>=0. =>
                ((120. + speed * 3.4) * zoom, if centred {0.1} else {0.7}),
            Self::Tram(scale) if (1. ..=12.).contains(&scale) => ((125. + (scale - 1.) * 12.) * zoom, 0.5),
            Self::Metro(height) => (height * zoom, 0.25),
            Self::Helicopter { speed, above_ground } if speed.is_finite() && speed >= 0. =>
                ((130. + speed * 2.5) * zoom + above_ground, 0.7),
            _ => return Err(Error::Input),
        };
        if !height.is_finite() || height <= 0. {return Err(Error::Camera);}
        Ok((height, lead))
    }
}
#[derive(Clone, Copy)]
pub struct State {
    factor: f64,
    drive: Option<(u32, f64)>,
    wanted: f64,
    centre: Option<[f64; 3]>,
}
impl Default for State {
    fn default() -> Self {
        Self { factor: 1., drive: None, wanted: BASE, centre: None }
    }
}
impl State {
    /// testkit.fromLink calls view(z) directly. The ordinary wheel limits
    /// apply on the next zoom input, not while restoring a shared view.
    pub fn linked_view(&mut self, epoch: u32, factor: f64, driving: bool) -> Result<(), Error> {
        let height = if driving { CAR_HEIGHT } else { BASE } * factor;
        if !height.is_finite() || height <= 0. {
            return Err(Error::Input);
        }
        if self.drive.is_none_or(|(scene, _)| scene != epoch) {
            self.centre = None;
        }
        self.drive = Some((epoch, height));
        self.wanted = height;
        self.factor = factor;
        Ok(())
    }
    pub fn factor(&self) -> f64 {
        self.factor
    }
    pub fn height(&self) -> f64 {
        self.drive.map_or(BASE * self.factor, |(_, height)| height)
    }
    /// One history across boarding, flight, alighting and zoom. Advance even
    /// in street views, where the height also informs offscreen tests.
    pub fn advance_scene(
        &mut self,
        epoch: u32,
        subject: Subject,
        actor: [f64; 2],
        velocity: [f64; 2],
        dt: f64,
        floor: impl Fn(f64, f64) -> Option<f64>,
    ) -> Result<(), Error> {
        let (wanted, lead) = subject.target(self.factor)?;
        let mut next = *self;
        let previous = self.drive.filter(|(scene, _)| *scene == epoch);
        if previous.is_none() { next.centre = None; }
        let current = previous.map_or(BASE * self.factor, |(_, h)| h);
        next.drive = Some((epoch, Self::ease(current, wanted, dt)?));
        next.wanted = wanted;
        next.follow(actor, velocity, lead, dt, floor)?;
        *self = next;
        Ok(())
    }

    /// A platform observer follows the actual scheduled actor. Only a
    /// distant switch (including the return) cuts instead of panning. Seed
    /// camGround from terrain, then apply the usual surface spring once.
    /// No camera history is published if either sample is missing.
    pub fn advance_waiting(
        &mut self,
        epoch: u32,
        subject: Subject,
        [actor,velocity]: [[f64;2];2],
        dt:f64,
        terrain:impl FnOnce(f64,f64)->Option<f64>,
        floor:impl Fn(f64,f64)->Option<f64>,
    )->Result<bool,Error>{
        let mut next=*self;
        let (_,lead)=subject.target(self.factor)?;
        let x=actor[0]+lead*velocity[0];
        let y=actor[1]+lead*velocity[1];
        let distance=|[a,b]:[f64;2]| (a-x).powi(2)+(b-y).powi(2);
        if next.viewpoint(epoch).is_some_and(|(p,_)|distance(p)>250.*250.) {
            let z=terrain(x,y).filter(|v|v.is_finite()).ok_or(Error::Camera)?;
            next.centre=Some([x,y,z]);
        }
        next.advance_scene(epoch,subject,actor,velocity,dt,floor)?;
        let (p,_)=next.viewpoint(epoch).ok_or(Error::Camera)?;
        *self=next;
        Ok(distance(p)<25.)
    }
    pub fn viewpoint(&self, epoch:u32) -> Option<([f64;2], f64)> {
        let (_,height)=self.drive.filter(|(e,_)|*e==epoch)?;
        let [x,y,_]=self.centre?;
        Some(([x,y],height))
    }
    /// Source camGround belongs to the last accepted camera step. Additional
    /// pictures of that step must not run the spring again.
    pub fn view_ground(&self, epoch: u32) -> Option<f64> {
        self.viewpoint(epoch)?;
        Some(self.centre?[2])
    }
    pub fn rebind_player(&mut self,epoch:u32,before:[f64;2],after:[f64;2]) {
        if before!=after {self.detach();}
        else if let Some((e,_))=&mut self.drive {*e=epoch;}
    }
    /// A pause-menu load is a teleport even if the same save was just loaded.
    /// Photo can pan without moving the player. Resample the restored support
    /// on the first frame, preserving any same-position height easing.
    pub fn rebind_pause_load(&mut self, epoch: u32, before: [f64; 2], after: [f64; 2]) {
        self.rebind_player(epoch, before, after);
        self.centre = None;
    }
    /// main.ts teleportTo cuts horizontally before the destination is ready,
    /// then snaps to real foot support. Both cuts preserve height easing.
    /// Photo likewise overrides camPos and camGround but leaves height alone.
    pub fn cut_centre(&mut self, epoch:u32, xy:[f64;2], ground:Option<f64>) -> Result<(),Error> {
        let z=ground.or_else(||self.view_ground(epoch)).ok_or(Error::Camera)?;
        if self.viewpoint(epoch).is_none() || !xy.into_iter().chain([z]).all(f64::is_finite) {
            return Err(Error::Camera);
        }
        self.centre=Some([xy[0],xy[1],z]);
        Ok(())
    }

    pub fn detach(&mut self) {
        self.drive = None;
        self.centre = None;
    }

    fn ease(current: f64, wanted: f64, dt: f64) -> Result<f64, Error> {
        if !dt.is_finite() || dt < 0. {return Err(Error::Input);}
        let rate = if wanted > current { 1.6 } else { 0.9 };
        let height = current + (wanted - current) * (dt * rate).min(1.);
        if !height.is_finite() || height <= 0. {
            return Err(Error::Camera);
        }
        Ok(height)
    }
    /// main.ts uses the actual car speed even while viewing
    /// the street. Retain the same height for later visibility queries.
    pub fn advance_drive(&mut self, epoch: u32, speed: Option<f64>, dt: f64) -> Result<(), Error> {
        if !dt.is_finite() || dt < 0. || speed.is_some_and(|s| !s.is_finite() || s < 0.) {
            return Err(Error::Input);
        }
        let previous = self.drive.filter(|(scene, _)| *scene == epoch);
        if speed.is_none() && previous.is_none() {
            self.drive = None;
            self.centre = None;
            return Ok(());
        }
        let current = previous.map_or(BASE * self.factor, |(_, h)| h);
        let wanted = speed.map_or(BASE, car_height) * self.factor;
        if !wanted.is_finite() {
            return Err(Error::Camera);
        }
        let height = Self::ease(current, wanted, dt)?;
        // End the return to Foot once floating-point interpolation settles.
        let settled = height == wanted || (dt > 0. && current == height);
        if previous.is_none() || speed.is_none() {
            self.centre = None;
        }
        self.wanted = wanted;
        self.drive = (speed.is_some() || !settled).then_some((epoch, height));
        Ok(())
    }
    /// Source ground vehicle look-ahead and camGround. The caller supplies
    /// the selected support at the interpolated position, never a new track.
    pub fn follow_drive(
        &mut self,
        actor: [f64; 2],
        velocity: [f64; 2],
        dt: f64,
        floor: impl Fn(f64, f64) -> Option<f64>,
    ) -> Result<(), Error> {
        self.follow(actor, velocity, 0.7, dt, floor)
    }
    fn follow(
        &mut self,
        actor: [f64; 2],
        velocity: [f64; 2],
        lead: f64,
        dt: f64,
        floor: impl Fn(f64, f64) -> Option<f64>,
    ) -> Result<(), Error> {
        if self.drive.is_none() || !actor.into_iter().chain(velocity).all(f64::is_finite)
            || !dt.is_finite() || dt < 0. {
            return Err(Error::Input);
        }
        let [x, y, z] = match self.centre {
            Some(p) => p,
            None => [actor[0], actor[1], floor(actor[0], actor[1]).ok_or(Error::Camera)?],
        };
        let k = (dt * 4.).min(1.);
        let x = x + (actor[0] + velocity[0] * lead - x) * k;
        let y = y + (actor[1] + velocity[1] * lead - y) * k;
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Camera);
        }
        let below = floor(x, y).ok_or(Error::Camera)?;
        let z = z + (below - z) * (dt * 3.).min(1.);
        if !z.is_finite() {
            return Err(Error::Camera);
        }
        self.centre = Some([x, y, z]);
        Ok(())
    }
    /// Actual Source main.ts2155–2162, with finite input refusal before
    /// mutation. Infinite exp results clamp exactly as Source; none is retained.
    pub fn wheel(&mut self, delta_y: f64) -> Result<bool, Error> {
        if !delta_y.is_finite() {
            return Err(Error::Input);
        }
        let next = (self.factor * (delta_y * 0.0012).exp()).clamp(MIN, MAX);
        let changed = next != self.factor;
        self.factor = next;
        Ok(changed)
    }
    /// Frame.zoom already contains gamepad.ts's exact dead-zone/exp mapping.
    pub fn pad(&mut self, factor: f64) -> Result<bool, Error> {
        if !factor.is_finite() || factor <= 0. {
            return Err(Error::Input);
        }
        let next = (self.factor * factor).clamp(MIN, MAX);
        let changed = next != self.factor;
        self.factor = next;
        Ok(changed)
    }
    /// Use the actual interpolated support. The hidden walker may still
    /// be at a helipad whose tile is no longer resident.
    pub fn scene_frame(&self) -> Result<Camera, Error> {
        let [x,y,z] = self.centre.ok_or(Error::Camera)?;
        let height = self.height();
        if !(z + height).is_finite() { return Err(Error::Camera); }
        Ok(Camera {
            eye: [x,z + height,-y + 0.001],
            target: [x,z,-y],
            up: [0.,0.,-1.],
            fov: OVERHEAD_FOV,
            near: 1.,
        })
    }

    /// Only the genuine ready Core overhead frame may enter. Its real target
    /// height is retained; no ground0, street camera scaling or second spring.
    pub fn frame(&self, mut camera: Camera) -> Result<Camera, Error> {
        if !camera
            .eye
            .into_iter()
            .chain(camera.target)
            .chain(camera.up)
            .all(f64::is_finite)
            || !camera.fov.is_finite()
            || !camera.near.is_finite()
            || (camera.eye[1] - camera.target[1] - BASE).abs() > 1e-6
            || (camera.eye[0] - camera.target[0]).abs() > 1e-6
            || (camera.eye[2] - camera.target[2] - 0.001).abs() > 1e-6
            || camera.up != [0., 0., -1.]
        {
            return Err(Error::Camera);
        }
        if let Some([x, y, z]) = self.centre {
            camera.target = [x, z, -y];
            camera.eye = [x, z, -y + 0.001];
        }
        camera.eye[1] = camera.target[1] + self.height();
        Ok(camera)
    }
    /// Source passenger overhead height follows the actual shared ride scale.
    /// Validate the genuine Core 90 m frame before applying that transit height;
    /// feeding a125m+ frame to `frame` would retain the previous street camera.
    #[cfg_attr(test, allow(dead_code, reason = "Other standalone carriers exclude the live passenger host"))]
    pub fn tram_frame(&self, camera: Camera, scale: f64) -> Result<Camera, Error> {
        if !scale.is_finite() || !(1. ..=12.).contains(&scale) {
            return Err(Error::Input);
        }
        let mut camera = self.frame(camera)?;
        camera.eye[1] = camera.target[1] + (125. + (scale - 1.) * 12.) * self.factor;
        Ok(camera)
    }
    /// Existing NativeKnown Source offscreen radius, now using its actual
    /// overhead input height rather than a stale100m literal. No world demand.
    pub fn offscreen_radius(&self, fov: f64, aspect: f64) -> Result<f64, Error> {
        Self::radius(self.height(), fov, aspect)
    }
    /// main.ts pre-dresses the view about to open during zoom out. Loading
    /// and gameplay visibility continue to use the current smoothed height.
    pub fn draw_radius(&self, fov: f64, aspect: f64) -> Result<f64, Error> {
        let height = self.height();
        Self::radius(if self.drive.is_some() { height.max(self.wanted) } else { height }, fov, aspect)
    }
    fn radius(height: f64, fov: f64, aspect: f64) -> Result<f64, Error> {
        if !fov.is_finite()
            || !(0. ..179.).contains(&fov)
            || fov == 0.
            || !aspect.is_finite()
            || aspect <= 0.
        {
            return Err(Error::Camera);
        }
        let radius = height * (fov.to_radians() / 2.).tan() * 1f64.hypot(aspect) + 15.;
        if !radius.is_finite() {
            return Err(Error::Camera);
        }
        Ok(radius)
    }
}

#[test]
fn paused_place_change_discards_old_street_even_before_new_ground_arrives() {
    let mut zoom = State::default();
    let old = [-4479.928402238271, 3188.6307090520127];
    let new = [-3674.13, 2032.85];
    zoom.linked_view(7, 1.25, false).unwrap();
    zoom.advance_scene(7, Subject::Foot, old, [0.; 2], 0., |_, _| Some(23.)).unwrap();
    zoom.rebind_player(7, old, old);
    assert_eq!(zoom.viewpoint(7).unwrap().0, old);
    zoom.rebind_player(7, old, new);
    assert!(zoom.advance_scene(7, Subject::Foot, new, [0.; 2], 0., |_, _| None).is_err());
    assert_eq!(zoom.viewpoint(7), None);
    zoom.advance_scene(7, Subject::Foot, new, [0.; 2], 0., |x, y| {
        ([x, y] == new).then_some(12.)
    }).unwrap();
    assert_eq!(zoom.viewpoint(7).unwrap().0, new);
    assert_eq!(zoom.view_ground(7), Some(12.));
    assert_eq!(zoom.factor(), 1.25);
}

#[test]
fn link_cuts_to_initial_car_height_before_the_speed_spring() {
    let mut zoom = State::default();
    zoom.linked_view(7, 1.25, true).unwrap();
    assert_eq!(zoom.height(), 117.5);
    assert!(zoom.linked_view(7, f64::MAX, false).is_err());
    assert_eq!(zoom.height(), 117.5);
    zoom.linked_view(8, 0.75, false).unwrap();
    assert_eq!(zoom.height(), 67.5);
}
