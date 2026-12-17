//! Source photo.ts + testkit free-camera controls. Presentation ownership only:
//! no actor, movement, Wallet, saved field or simulation clock is owned here.
use sop_core::Camera;
pub const FOV: f64 = 38.;
pub(super) const END: usize = 48;
pub(super) fn track_start(row: usize) -> usize {
    if row == 1 { 20 } else { 17 }
}
const DAY: f64 = 86400.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Inactive,
    Active,
    Stale,
    Invalid,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Photo {self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Free {
    pub x: f64,
    pub y: f64,
    pub height: f64,
    pub tilt: f64,
    pub heading: f64,
}
impl Free {
    pub fn detail(self) -> bool {
        self.tilt > 35.
    }
    pub fn sky(self) -> bool {
        self.tilt > 25.
    }
    /// Exact horizontal free-eye coordinates need no guessed target elevation.
    /// They can drive visibility preparation before the real terrain is ready.
    pub fn eye_xy(self) -> Result<[f64; 2], Error> {
        if ![self.x, self.y, self.height, self.tilt, self.heading]
            .into_iter()
            .all(f64::is_finite)
            || self.x.abs() > 10_000_000.
            || self.y.abs() > 10_000_000.
            || (self.height <= 0. || self.height > 1500.)
            || !(0. ..=75.).contains(&self.tilt)
        {
            return Err(Error::Invalid);
        }
        let hd = (90. - self.heading).to_radians();
        let back = self.height * self.tilt.to_radians().tan();
        let eye = [self.x - hd.cos() * back, self.y - hd.sin() * back];
        if !eye.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid);
        }
        Ok(eye)
    }
    pub fn frame(self, terrain: f64) -> Result<Camera, Error> {
        if !terrain.is_finite()
            || ![self.x, self.y, self.height, self.tilt, self.heading]
                .into_iter()
                .all(f64::is_finite)
            || self.x.abs() > 10_000_000.
            || self.y.abs() > 10_000_000.
            || (self.height <= 0. || self.height > 1500.)
            || !(0. ..=75.).contains(&self.tilt)
        {
            return Err(Error::Invalid);
        }
        let hd = (90. - self.heading).to_radians();
        let back = self.height * self.tilt.to_radians().tan();
        let camera = Camera {
            eye: [
                self.x - hd.cos() * back,
                terrain + self.height,
                -(self.y - hd.sin() * back),
            ],
            target: [self.x, terrain, -self.y],
            up: if self.tilt > 45. {
                [0., 1., 0.]
            } else {
                [hd.cos(), 0., -hd.sin()]
            },
            fov: FOV,
            near: 1.,
        };
        if !camera
            .eye
            .into_iter()
            .chain(camera.target)
            .all(f64::is_finite)
        {
            return Err(Error::Invalid);
        }
        Ok(camera)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreamInterest {
    pub epoch: u32,
    pub eye: [f64; 2],
    pub terrain: [f64; 2],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Restore {
    pub seconds_of_day: f64,
    pub paused: bool,
}
#[derive(Clone, Copy, Debug)]
struct Session {
    epoch: u32,
    was: Restore,
    rewind_seconds: f64,
    wanted: Free,
    picture: Option<Free>,
    waiting: bool,
    hidden: bool,
    selected: usize,
}
#[derive(Clone, Copy)]
struct Linked {
    epoch:u32,
    wanted:Free,
    altitude:Option<f64>,
    level:bool,
    shown:Option<Free>,
}
pub struct State {
    linked:Option<Linked>,
    session: Option<Session>,
    returning: Option<u32>,
    rows: [String; 8],
}
impl Default for State {
    fn default() -> Self {
        Self {
            linked:None,
            session: None,
            returning: None,
            rows: std::array::from_fn(|_| String::with_capacity(96)),
        }
    }
}
impl State {
    pub(super) fn owns_rows(&self, lines: &[String]) -> bool {
        self.active() && !self.hidden() && lines == self.rows
    }
    /// Retain the same selections across pointer, keyboard and pad input.
    pub fn rows(&mut self, minutes: u32, cs: bool, pad: bool, notice: Option<&str>) -> &[String; 8] {
        use std::fmt::Write;
        let t = |en, cz| if cs { cz } else { en };
        for row in &mut self.rows {
            row.clear();
        }
        if let Some(s) = self.session {
            self.rows[0].push_str(t(
                "PHOTO | DRAG MOVE | RIGHT-DRAG TURN | WHEEL ZOOM",
                "FOTO | TAŽENÍ POSUN | PRAVÉ TAŽENÍ OTOČIT | KOLEČKO ZOOM",
            ));
            for i in 0..5 {
                let _ = write!(
                    self.rows[i + 1],
                    "{} ",
                    if i == s.selected { ">" } else { " " }
                );
            }
            let _ = write!(
                self.rows[1],
                "{} {:02}:{:02}",
                t("Time of day", "Denní doba"),
                minutes / 60,
                minutes % 60
            );
            let _ = write!(
                self.rows[2],
                "{} {:.0}°",
                t("Tilt", "Sklon"),
                s.wanted.tilt
            );
            let rotation = (s.wanted.heading + 180.).rem_euclid(360.) - 180.;
            let _ = write!(
                self.rows[3],
                "{} {:.0}°",
                t("Rotation", "Natočení"),
                rotation
            );
            for (index, (row, fraction)) in self.rows[1..4].iter_mut().zip([
                f64::from(minutes.min(1435)) / 1435., s.wanted.tilt / 75., (rotation + 180.) / 360.,
            ]).enumerate() {
                let start = track_start(index + 1);
                let steps = END - start - 1;
                for _ in row.chars().count()..start { row.push(' '); }
                let mark = (fraction * steps as f64).round() as usize;
                for i in 0..=steps {
                    row.push(if i == mark { 'O' } else if i == 0 || i == steps { '|' } else { '-' });
                }
            }
            self.rows[4].push_str(t("Save picture", "Uložit obrázek"));
            self.rows[5].push_str(t("Back to the game", "Zpět do hry"));
            self.rows[6].push_str(t(
                "UP/DOWN SELECT | LEFT/RIGHT ADJUST | ENTER USE",
                "NAHORU/DOLŮ VOLBA | VLEVO/VPRAVO ÚPRAVA | ENTER POTVRDIT",
            ));
            self.rows[7].push_str(t("H HIDE | C/ESC BACK", "H SKRÝT | C/ESC ZPĚT"));
            if pad {
                for (i, en, cz) in [
                    (0, "PHOTO | RS MOVE | LB/RB ZOOM OUT/IN", "FOTO | RS POSUN | LB/RB ODDÁLIT/PŘIBLÍŽIT"),
                    (6, "DPAD/LS SELECT AND ADJUST | A USE", "DPAD/LS VÝBĚR A ÚPRAVA | A POTVRDIT"),
                    (7, "X HIDE | B BACK", "X SKRÝT | B ZPĚT"),
                ] {
                    self.rows[i].clear();
                    self.rows[i].push_str(t(en, cz));
                }
            }
            if s.waiting {
                self.rows[7].clear();
                self.rows[7].push_str(t(
                    "WAITING FOR ACTUAL TERRAIN; RETAINING PREVIOUS CAMERA",
                    "ČEKÁNÍ NA SKUTEČNÝ TERÉN; PŘEDCHOZÍ KAMERA ZACHOVÁNA",
                ));
            }
        }
        if let Some(notice) = notice {
            self.rows[7].clear();
            self.rows[7].extend(notice.chars().take(64));
        }
        &self.rows
    }
    pub(super) fn pad_motion(
        &mut self, epoch: u32, button: Option<u32>, [dx, dy]: [f64; 2],
    ) -> Result<bool, Error> {
        match button {
            Some(2) => self.hide(epoch)?,
            Some(4) => self.wheel(epoch, 120.)?,
            Some(5) => self.wheel(epoch, -120.)?,
            // The input is already a fraction of viewport height. The
            // same level pan and terrain publication apply at every DPI.
            None if dx != 0. || dy != 0. => self.drag(epoch, dx, dy, false, 1.)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn link(&mut self,epoch:u32,wanted:Free,altitude:Option<f64>)->Result<(),Error>{
        if self.active() || epoch==0 || altitude.is_some_and(|v|!v.is_finite()) {return Err(Error::Invalid);}
        wanted.eye_xy()?;
        self.returning=None;
        self.linked=Some(Linked{epoch,wanted,altitude,level:altitude.is_some(),shown:None});
        Ok(())
    }
    pub(super) fn free(&self)->bool { self.active() || self.linked.is_some() }
    pub(super) fn release_link(&mut self){
        if let Some(link)=self.linked.take() && link.shown.is_some() {
            self.returning=Some(link.epoch);
        }
    }
    pub fn active(&self) -> bool {
        self.session.is_some()
    }
    pub fn hidden(&self) -> bool {
        self.session.is_some_and(|s| s.hidden)
    }
    pub fn waiting(&self) -> bool {
        self.session.is_some_and(|s| s.waiting)
    }
    pub fn selected(&self) -> usize {
        self.session.map_or(0, |s| s.selected)
    }
    pub fn original_paused(&self) -> Option<bool> {
        self.session.map(|s| s.was.paused)
    }
    pub fn wanted(&self) -> Option<Free> {
        self.session.map(|s| s.wanted)
    }
    pub fn picture(&self) -> Option<Free> {
        self.session.and_then(|s| s.picture).or_else(||self.linked.and_then(|l|l.shown))
    }
    /// Only the current scene may request either retained Photo interest. Both
    /// persist while active: dropping terrain after readiness would make a far
    /// tilted target repeatedly retire/reload outside the eye's radius2.
    pub fn streaming(&self, epoch: u32) -> Result<Option<StreamInterest>, Error> {
        if let Some(link)=self.linked {
            if link.epoch!=epoch{return Err(Error::Stale);}
            return Ok(Some(StreamInterest{epoch,eye:link.wanted.eye_xy()?,terrain:[link.wanted.x,link.wanted.y]}));
        }
        let Some(s) = self.session else {
            return Ok(None);
        };
        if s.epoch != epoch {
            return Err(Error::Stale);
        }
        Ok(Some(StreamInterest {
            epoch,
            eye: s.wanted.eye_xy()?,
            terrain: self.demand().expect("active Photo"),
        }))
    }
    pub fn demand(&self) -> Option<[f64; 2]> {
        self.wanted().map(|c| [c.x, c.y])
    }
    /// App must first prove the actual Source admission and ready renderer/World.
    /// Initial camera comes from that same actual overhead owner, never a point
    /// assignment. Source saves HH:mm, not seconds or a full gameplay snapshot.
    pub fn enter(
        &mut self,
        epoch: u32,
        camera: Camera,
        now: f64,
        paused: bool,
    ) -> Result<(), Error> {
        if self.active() {
            return Err(Error::Active);
        }
        let height = camera.eye[1] - camera.target[1];
        if epoch == 0
            || !now.is_finite()
            || !(0. ..7. * DAY).contains(&now)
            || !camera
                .target
                .into_iter()
                .chain(camera.eye)
                .all(f64::is_finite)
            || !(5. ..=1500.).contains(&height)
            || !sop_app::overhead_zoom::overhead_axis(camera.up)
            || (camera.eye[0] - camera.target[0]).abs() > 1e-6
            || (camera.eye[2] - camera.target[2]).abs() > 0.01
        {
            return Err(Error::Invalid);
        }
        self.returning=None;
        self.linked=None;
        self.session = Some(Session {
            epoch,
            rewind_seconds: now % 60.,
            was: Restore {
                seconds_of_day: ((now % DAY) / 60.).floor() * 60.,
                paused,
            },
            wanted: Free {
                x: camera.target[0],
                y: -camera.target[2],
                height,
                tilt: 0.,
                heading: 0.,
            },
            picture: None,
            waiting: true,
            hidden: false,
            selected: 0,
        });
        Ok(())
    }
    fn session(&mut self, epoch: u32) -> Result<&mut Session, Error> {
        let s = self.session.as_mut().ok_or(Error::Inactive)?;
        if s.epoch != epoch {
            return Err(Error::Stale);
        }
        Ok(s)
    }
    pub fn rewind_seconds(&mut self, epoch: u32) -> Result<f64, Error> {
        Ok(self.session(epoch)?.rewind_seconds)
    }
    pub fn close(&mut self, epoch: u32) -> Result<Restore, Error> {
        let session=*self.session(epoch)?;
        let was=session.was;
        self.returning=session.picture.map(|_|epoch);
        self.session = None;
        Ok(was)
    }
    /// Successful whole-scene commit only. Imported scene values stay authoritative;
    /// a failed candidate must keep this owner intact instead of calling reset.
    pub fn reset_on_commit(&mut self) {
        self.linked=None;
        self.session = None;
        self.returning=None;
    }
    pub(super) fn returning(&self,epoch:u32)->bool { self.returning==Some(epoch) }
    pub(super) fn end_return(&mut self) {self.returning=None;}
    pub(super) fn running_preview(&self,epoch:u32)->bool {
        self.session.is_some_and(|s|s.epoch==epoch && !s.was.paused)
    }
    pub fn hide(&mut self, epoch: u32) -> Result<(), Error> {
        let s = self.session(epoch)?;
        s.hidden = !s.hidden;
        Ok(())
    }
    pub fn select(&mut self, epoch: u32, delta: i32) -> Result<(), Error> {
        let s = self.session(epoch)?;
        s.selected = (s.selected as i32 + delta).rem_euclid(5) as usize;
        Ok(())
    }
    fn drag_target(&mut self, epoch: u32, orbit: bool) -> Result<&mut Free, Error> {
        if let Some(link) = self.linked.as_mut() {
            if link.epoch != epoch { return Err(Error::Stale); }
            link.level |= orbit;
            return Ok(&mut link.wanted);
        }
        let session = self.session.as_mut().ok_or(Error::Inactive)?;
        if session.epoch != epoch { return Err(Error::Stale); }
        Ok(&mut session.wanted)
    }
    pub fn orbit(&mut self, epoch: u32, heading: f64, tilt: f64) -> Result<(), Error> {
        if !heading.is_finite() || !tilt.is_finite() {
            return Err(Error::Invalid);
        }
        let camera = self.drag_target(epoch, true)?;
        let next = tilt.clamp(0., 75.);
        if next != camera.tilt {
            let distance = camera.height / camera.tilt.to_radians().cos();
            camera.height = (distance * next.to_radians().cos()).clamp(5., 1500.);
        }
        camera.tilt = next;
        camera.heading = heading.rem_euclid(360.);
        Ok(())
    }
    pub fn wheel(&mut self, epoch: u32, delta_y: f64) -> Result<(), Error> {
        if !delta_y.is_finite() {
            return Err(Error::Invalid);
        }
        if let Some(link)=self.linked.as_mut() {
            if link.epoch!=epoch{return Err(Error::Stale);}
            link.wanted.height=(link.wanted.height*(delta_y*0.0012).exp()).clamp(5.,1500.);
            return Ok(());
        }
        let s = self.session(epoch)?;
        s.wanted.height = (s.wanted.height * (delta_y * 0.0012).exp()).clamp(5., 1500.);
        Ok(())
    }
    /// Same real CSS-pixel deltas/viewport height as Source testkit pointer drag.
    /// Source level=true Photo pan equations intentionally remain unchanged.
    pub fn drag(
        &mut self,
        epoch: u32,
        dx: f64,
        dy: f64,
        turn: bool,
        viewport_height: f64,
    ) -> Result<(), Error> {
        if ![dx, dy, viewport_height].into_iter().all(f64::is_finite)
            || viewport_height <= 0.
            || dx.abs() > 100000.
            || dy.abs() > 100000.
        {
            return Err(Error::Invalid);
        }
        let north_up = self.linked.is_some_and(|link| !link.level);
        let c = *self.drag_target(epoch, false)?;
        if turn {
            return self.orbit(epoch, c.heading + dx * 0.25, c.tilt - dy * 0.2);
        }
        let cos = c.tilt.to_radians().cos();
        let metres = 2. * c.height * (FOV.to_radians() / 2.).tan() / (viewport_height * cos);
        // testkit.ts uses rad(compass), the same axis as the free eye.
        let h = (90. - c.heading).to_radians();
        // testkit.ts projects north into the orbit camera's screen axes
        // until the first turn. A terrain-relative link stays terrain-relative.
        let (dx, dy) = if north_up {
            let x = -h.cos();
            let y = h.sin() * cos;
            let len = x.hypot(y);
            ((y * dx - x * dy) / len, (x * dx + y * dy) / len)
        } else {
            (dx, dy)
        };
        let across = -dx * metres;
        let forward = dy * metres / cos;
        let x = c.x + across * h.sin() + forward * h.cos();
        let y = c.y - across * h.cos() + forward * h.sin();
        if ![x, y]
            .into_iter()
            .all(|n| n.is_finite() && n.abs() <= 10_000_000.)
        {
            return Err(Error::Invalid);
        }
        let camera = self.drag_target(epoch, false)?;
        camera.x = x;
        camera.y = y;
        Ok(())
    }
    /// Returns Source slider's actual time edit; App owns Clock::set_time and
    /// its existing light consumers. A passive UI read never changes the clock.
    pub fn time(&mut self, epoch: u32, minutes: f64) -> Result<f64, Error> {
        if !minutes.is_finite() || !(0. ..=1435.).contains(&minutes) || minutes % 5. != 0. {
            return Err(Error::Invalid);
        }
        self.session(epoch)?;
        Ok(minutes * 60.)
    }
    /// Missing real terrain is explicit waiting. Keep the last coherent picture
    /// policy/camera while demand targets the requested actual camera point.
    pub fn frame(
        &mut self,
        epoch: u32,
        mut terrain: impl FnMut(f64, f64) -> Option<f64>,
    ) -> Result<Option<Camera>, Error> {
        if let Some(link)=self.linked.as_mut() {
            if link.epoch!=epoch{return Err(Error::Stale);}
            let c=link.wanted;
            let Some(ground)=terrain(c.x,c.y) else{return Ok(None)};
            let mut view=c.frame(link.altitude.unwrap_or(ground))?;
            if !link.level{view.up=[0.,0.,-1.];}
            link.shown=Some(c);
            return Ok(Some(view));
        }
        let s = self.session(epoch)?;
        let c = s.wanted;
        let Some(height) = terrain(c.x, c.y) else {
            s.waiting = true;
            return Ok(None);
        };
        let frame = c.frame(height)?;
        s.picture = Some(c);
        s.waiting = false;
        Ok(Some(frame))
    }
}

#[test]
fn live_link_keeps_eye_and_target_while_the_town_runs() {
    let mut state=State::default();
    let camera=Free{x:10.,y:100.,height:2.,tilt:60.,heading:90.};
    state.link(4,camera,None).unwrap();
    assert!(state.free() && !state.active());
    assert_eq!(state.original_paused(),None);
    assert!(state.frame(4,|_,_|None).unwrap().is_none());
    assert!(state.picture().is_none());
    let demand=state.streaming(4).unwrap().unwrap();
    assert_eq!(demand.terrain,[10.,100.]);
    let frame=state.frame(4,|_,_|Some(7.)).unwrap().unwrap();
    assert_eq!(frame.up,[0.,0.,-1.]);
    assert_eq!(frame.eye,[demand.eye[0],9.,-demand.eye[1]]);
    state.link(4,camera,Some(12.)).unwrap();
    let fixed=state.frame(4,|_,_|Some(7.)).unwrap().unwrap();
    assert_eq!(fixed.target,[10.,12.,-100.]);
    assert_eq!(fixed.up,[0.,1.,0.]);
    assert_eq!(state.streaming(5),Err(Error::Stale));
    state.release_link();
    assert!(!state.free() && state.returning(4));
    assert!(state.streaming(4).unwrap().is_none());
}

#[test]
fn live_north_up_pan_then_orbit_tracks_terrain_without_pausing() {
    let mut state = State::default();
    let camera = Free { x: 0., y: 0., height: 100., tilt: 0., heading: 90. };
    state.link(4, camera, None).unwrap();
    assert_eq!(state.drag(5, 1., 1., true, 600.), Err(Error::Stale));
    state.drag(4, 60., 0., false, 600.).unwrap();
    let demand = state.streaming(4).unwrap().unwrap();
    let metres = 20. * (FOV.to_radians() / 2.).tan();
    assert!((demand.terrain[0] + metres).abs() < 1e-10);
    assert!(demand.terrain[1].abs() < 1e-10);
    state.drag(4, 0., -150., true, 600.).unwrap();
    let turned = state.frame(4, |_, _| Some(11.)).unwrap().unwrap();
    assert_eq!(turned.up, [1., 0., 0.]);
    assert_eq!(turned.target[1], 11.);
    assert!((turned.eye[1] - 11. - 100. * 30f64.to_radians().cos()).abs() < 1e-10);
    state.drag(4, 60., 0., false, 600.).unwrap();
    let next = state.streaming(4).unwrap().unwrap();
    assert!((next.terrain[1] - metres).abs() < 1e-10);
    assert_eq!(state.original_paused(), None);
}
