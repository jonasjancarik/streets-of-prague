//! Installed Photo controls and owned export. Camera math stays in native_photo;
//! Game, Clock, Renderer and the live HWND retain their existing owners.
use crate::{App, Ground, GroundView, View, native_photo, native_save_dialog};
use anyhow::{Context, Result, ensure};
use sop_app::mvp::PhotoAction;
use sop_render::source_scene::SourceOverlays;
use std::path::{Path, PathBuf};
use winit::{
    keyboard::KeyCode,
};
use sop_app::overhead_zoom::{Error as ZoomError,State as Zoom,Subject};

// testkit.view0 reads camPos and height before lens shake. The picture's
// actual terrain replaces camGround, never the independent orbit altitude.
pub(super) fn initial_camera(zoom:&Zoom,epoch:u32,shown:sop_core::Camera)->Result<sop_core::Camera>{
    if zoom.viewpoint(epoch).is_none(){return Ok(shown)}
    Ok(zoom.scene_frame()?)
}

pub(super) struct Surface<'a> {
    pub zoom:&'a mut Zoom,
    pub epoch:u32,
    pub photo:&'a mut native_photo::State,
    pub missing:&'a mut Option<[f64;2]>,
}
impl Surface<'_> {
    pub fn follow(&mut self,subject:Subject,[point,velocity]:[[f64;2];2],dt:f64,
        floor:impl Fn(f64,f64)->Option<f64>,mapped:impl Fn([f64;2])->bool)->Result<(),ZoomError>{
        let epoch=self.epoch;
        // main.ts still eases height before free overrides camPos. A Photo
        // drag awaiting its terrain must not pull the last picture off axis.
        if self.photo.free() && let Some((centre,_))=self.zoom.viewpoint(epoch) {
            let ground=self.zoom.view_ground(epoch);
            return self.zoom.advance_scene(epoch,subject,centre,[0.;2],dt,|_,_|ground);
        }
        if dt==0. && self.photo.returning(epoch) && self.zoom.viewpoint(epoch).is_some(){
            return Ok(());
        }
        *self.missing=None;
        if !self.photo.returning(epoch) {
            return self.zoom.advance_scene(epoch,subject,point,velocity,dt,floor);
        }
        let missing=std::cell::Cell::new(None);
        let result=self.zoom.advance_scene(epoch,subject,point,velocity,dt,|x,y|{
            floor(x,y).or_else(||{missing.set(Some([x,y]));None})
        });
        if let Some(p)=missing.get(){
            // An absent resident is a streaming request. An authored hole
            // cannot be loaded. Rejoin only at the actor's real support.
            if mapped(p) {
                *self.missing=Some(p);
                return result;
            }
            let z=floor(point[0],point[1]).ok_or(ZoomError::Camera)?;
            self.zoom.cut_centre(epoch,point,Some(z))?;
        }else{result?;}
        if let Some(([x,y],_))=self.zoom.viewpoint(epoch)
            && (x-point[0]).hypot(y-point[1])<5. {
            self.photo.end_return();
        }
        Ok(())
    }
}
pub(super) fn next_view(view: View) -> View {
    match view {
        // main.ts KeyV and the Settings choice list use this same order.
        View::Third => View::Overhead,
        View::Overhead => View::Eye,
        View::Eye => View::Third,
    }
}

pub(super) fn camera_pad_rows(
    rows: &[String], view: View, cs: bool, photo: bool,
) -> [&str; crate::native_first_person_settings::ROWS] {
    let mut hints = std::array::from_fn(|i| rows[i].as_str());
    hints[2] = match (cs, view) {
        (false, View::Third) => "THIRD PERSON | X OVERHEAD",
        (false, View::Eye) => "FIRST PERSON | X THIRD PERSON",
        (false, View::Overhead) if photo => "OVERHEAD | X FIRST PERSON | Y PHOTO",
        (false, View::Overhead) => "OVERHEAD | X FIRST PERSON",
        (true, View::Third) => "TŘETÍ OSOBA | X SHORA",
        (true, View::Eye) => "PRVNÍ OSOBA | X TŘETÍ OSOBA",
        (true, View::Overhead) if photo => "SHORA | X PRVNÍ OSOBA | Y FOTO",
        (true, View::Overhead) => "SHORA | X PRVNÍ OSOBA",
    };
    hints[8] = if cs { "DPAD/LS VÝBĚR A ÚPRAVA" } else { "DPAD/LS SELECT AND ADJUST" };
    hints[9] = if cs { "B ZPĚT" } else { "B BACK" };
    hints
}

// main.ts eyeStreet and fromStreet. Neither changes the camera near
// plane, walking scale or shelter tests, which still belong to streetCam.
#[derive(Clone, Copy)]
pub(super) struct Detail {
    pub street: bool,
    pub models: bool,
}
impl Detail {
    fn new(view:View, photo:Option<native_photo::Free>, above:bool) -> Self {
        let street=photo.map_or(view!=View::Overhead, native_photo::Free::detail);
        Self { street, models:street || (photo.is_none() && above) }
    }
    // Native Photo opens only from overhead. The ring belongs to the
    // walker, independent of panel visibility and Custom model detail.
    pub(super) fn ring_depth(self,view:View)->Option<bool>{
        (view==View::Overhead).then_some(self.street)
    }
    pub(super) fn lanterns(self,tier:sop_app::persistence::graphics::Tier)->bool {
        use sop_app::persistence::graphics::Tier;
        self.models && !matches!(tier,Tier::Lowest|Tier::Low)
    }
    pub(super) fn river(self,tier:sop_app::persistence::graphics::Tier,water:bool)->bool {
        self.street && water && tier!=sop_app::persistence::graphics::Tier::Lowest
    }
}
impl App {
    pub(super) fn picture_detail(&self) -> Detail {
        Detail::new(self.game.view,self.photo.picture(),self.models_above().is_some())
    }
    pub(super) fn render_detail(&self) -> bool {
        self.picture_detail().street
    }
    // Source distinguishes the actual lens (sky, trees, grass, blur)
    // from the models selected around the ground point below it.
    fn models_above(&self) -> Option<sop_render::source_viewpoint::View> {
        if self.game.view != View::Overhead || self.photo.free()
            || !self.audio_preferences.graphics().above() {
            return None;
        }
        self.street_lamps.models_above(self.scene_epoch)
    }
    pub(super) fn render_models(&self) -> bool {
        self.picture_detail().models
    }
    pub(super) fn model_quality(&self) -> sop_app::persistence::graphics::Street {
        let q = self.graphics_settings.inputs().street;
        self.models_above().map_or(q, |v| q.overhead(v.radius - 10.))
    }
    /// Source centres tree, hedge and grass selection on the free
    /// camera's target. Projection and material fading still use its eye.
    pub(super) fn vegetation_focus(&self)->Option<[f64;2]>{
        self.photo.picture().map(|p|[p.x,p.y])
    }
    pub(super) fn model_eye(&self, camera: sop_core::Camera) -> [f64;3] {
        let Some(v) = self.models_above() else { return camera.eye };
        let [x,y] = v.point;
        let h = self.camera_ground_height(camera);
        h.map_or(camera.eye, |h| [x,h+1.7,-y])
    }
    pub(super) fn fleet_view(&self, camera: sop_core::Camera) -> sop_render::city_cars::fleet::View {
        sop_render::city_cars::fleet::View {
            eye: self.model_eye(camera),
            detail: self.render_models(),
            reach: self.model_quality().car_reach,
        }
    }
    pub(super) fn render_life_size(&self) -> bool {
        !self.photo.active() && self.game.view != View::Overhead
    }
    pub(super) fn photo_overlays(&self) -> SourceOverlays {
        if self.metro_trip.active() || self.navigation_map.active() {
            SourceOverlays::PanelOnly
        } else if !self.photo.active() {
            SourceOverlays::Game
        } else if self.photo.hidden() {
            SourceOverlays::None
        } else {
            SourceOverlays::PanelOnly
        }
    }
    pub(super) fn photo_available(&self) -> bool {
        self.overhead_input_available() && self.photo_scene_available()
    }
    pub(super) fn photo_scene_available(&self) -> bool {
        // A suspended city tick may still owe a charge at its pre-Photo
        // timestamp. Finish that tick before loaning the clock to the slider.
        self.city_continuation.is_none() && self.contact_prefix.is_none()
            && !self.police.active() && self.game.view == View::Overhead
            && !self.metro_trip.active() && !self.navigation_map.active()
            && self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.source_scene().is_some())
            && !self.missions.as_ref().is_some_and(|m| m.dialog_active())
            && self.recovery.pending.is_none()
            && self.recovery.state.frozen <= 0.
    }
    // Open over the actual paused camera settings. The settings retain
    // their previous pause state, including when opened through Pause.
    pub(super) fn camera_panel_ready(&self, focused: bool) -> bool {
        self.visible_panel(focused) == crate::native_pointer::Panel::Camera
            && !self.suspended && !self.occluded && self.game.paused
            && !self.transfer.busy() && self.mvp.is_some()
            && !self.metro_trip.active() && !self.weather.borrow().open
            && !self.settings_panel.is_open()
            && self.pause_snapshot().operation != crate::native_pause_menu::Operation::Loading
    }
    pub(super) fn camera_panel_pad(&mut self, button: u32, focused: bool) -> Result<()> {
        if !self.camera_panel_ready(focused) { return Ok(()); }
        match button {
            2 if self.settings_view_available() => {
                self.select_player_view(next_view(self.game.view));
                self.pointer.invalidate();
                self.refresh(0.);
            }
            3 if self.photo_scene_available() => {
                self.apply_photo(PhotoAction::Toggle, true)?;
                self.pointer.invalidate();
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn photo_action(&mut self, action: PhotoAction) -> Result<()> {
        self.apply_photo(action, false)
    }
    fn apply_photo(&mut self, action: PhotoAction, from_camera: bool) -> Result<()> {
        match action {
            PhotoAction::Toggle if !self.photo.active() => {
                ensure!(
                    self.photo_available() || from_camera && self.photo_scene_available(),
                    "Photo requires actual ready overhead view without a modal/dialog"
                );
                let mvp = self.mvp.as_ref().context("Photo world unavailable")?;
                let world = GroundView::new(&mvp.world, self.streaming.as_ref());
                let c = initial_camera(&self.overhead_zoom,self.scene_epoch,
                    self.camera.context("Photo camera unavailable")?)?;
                ensure!(
                    world.ready(c.target[0], -c.target[2])
                        && world.ground(c.target[0], -c.target[2]).is_finite(),
                    "Photo terrain is preparing"
                );
                self.photo
                    .enter(self.scene_epoch, c, self.progress.clock.t, self.game.paused)?;
                self.game.paused = true;
                self.pistol.clear();self.keys.clear();
                self.keyboard_keys.clear();
                self.pad.suspend();self.street_touch.cancel();
                self.input = Default::default();
                self.photo_drag = None;
            }
            PhotoAction::Toggle | PhotoAction::Back => {
                // The slider changes only the preview clock. Use the actual
                // entry fraction once, never the offset of a preview hour.
                if let Some(bikes) = &mut self.shared_bikes {
                    bikes.photo_rewind(self.photo.rewind_seconds(self.scene_epoch)?)?;
                }
                let restore = self.photo.close(self.scene_epoch)?;
                self.progress.clock.set_time(restore.seconds_of_day);
                self.game.paused = restore.paused;
                self.game.camera.fresh = true;
                self.photo_drag = None;
                self.pistol.clear();self.keys.clear();
                self.keyboard_keys.clear();
                self.pad.suspend();self.street_touch.cancel();
                self.input = Default::default();
            }
            PhotoAction::Hide => {self.photo_drag=None;self.photo.hide(self.scene_epoch)?;}
            PhotoAction::Drag { dx, dy, turn } => {
                let window = self.window.as_ref().context("Photo viewport unavailable")?;
                let height = f64::from(window.inner_size().height) / window.scale_factor();
                self.photo.drag(self.scene_epoch, dx, dy, turn, height)?;
            }
            PhotoAction::Time { minutes } => {
                let seconds = self.photo.time(self.scene_epoch, minutes)?;
                self.progress.clock.set_time(seconds);
            }
            PhotoAction::Tilt { degrees } => {
                let p = self.photo.wanted().context("Photo inactive")?;
                self.photo.orbit(self.scene_epoch, p.heading, degrees)?;
            }
            PhotoAction::Rotation { degrees } => {
                let p = self.photo.wanted().context("Photo inactive")?;
                self.photo.orbit(self.scene_epoch, degrees, p.tilt)?;
            }
            PhotoAction::Save { path } => {
                ensure!(
                    self.photo.active() && !self.photo.waiting(),
                    "Photo terrain is not ready"
                );
                let path = match path {
                    Some(path) => {
                        ensure!(
                            self.options.scripted,
                            "explicit Photo path requires scripted mode"
                        );
                        Some(scripted_path(&path)?)
                    }
                    None => self.photo_save_as()?,
                };
                if let Some(path) = path {
                    ensure!(
                        path.extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("png")),
                        "Photo export requires PNG"
                    );
                    self.refresh(0.);
                    self.capture_photo(&path)?;
                }
            }
        }
        self.sync_audio_state();
        self.refresh(0.);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
        Ok(())
    }
    pub(super) fn photo_key(&mut self, key: KeyCode) -> Result<()> {
        self.photo_drag=None;
        let c = self.photo.wanted().context("Photo inactive")?;
        let selected = self.photo.selected();
        match key {
            KeyCode::KeyC | KeyCode::Escape => return self.photo_action(PhotoAction::Back),
            KeyCode::KeyH => return self.photo_action(PhotoAction::Hide),
            KeyCode::ArrowUp => self.photo.select(self.scene_epoch, -1)?,
            KeyCode::ArrowDown => self.photo.select(self.scene_epoch, 1)?,
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                let d = if key == KeyCode::ArrowLeft { -1. } else { 1. };
                match selected {
                    0 => {
                        let m = (self.progress.clock.t % 86400. / 300.).floor() * 5.;
                        return self.photo_action(PhotoAction::Time {
                            minutes: (m + 5. * d).clamp(0., 1435.),
                        });
                    }
                    1 => {
                        return self.photo_action(PhotoAction::Tilt {
                            degrees: c.tilt + d,
                        });
                    }
                    2 => {
                        return self.photo_action(PhotoAction::Rotation {
                            degrees: c.heading + d,
                        });
                    }
                    _ => {}
                }
            }
            KeyCode::Enter => match selected {
                3 => return self.photo_action(PhotoAction::Save { path: None }),
                4 => return self.photo_action(PhotoAction::Back),
                _ => {}
            },
            _ => {}
        }
        self.refresh(0.);
        Ok(())
    }
    fn photo_save_as(&self) -> Result<Option<PathBuf>> {
        native_save_dialog::select(
            self.window.as_deref().context("Photo window unavailable")?,
            self.pause_menu.status().language,
            native_save_dialog::Purpose::Picture,
        ).map_err(|e| anyhow::anyhow!("Photo Save As: {e:?}"))
    }
    pub(super) fn photo_status(&self) -> serde_json::Value {
        let p = self.photo.wanted();
        let picture = self.photo.picture();
        let free = |p: native_photo::Free| serde_json::json!({"x":p.x,"y":p.y,"height":p.height,"tilt":p.tilt,"heading":p.heading});
        serde_json::json!({"profile":"native_source_photo","active":self.photo.active(),"available":self.photo_available(),
            "window_input":{"focused":self.input_focused,"occluded":self.occluded,"suspended":self.suspended,"exit_requested":self.exit_requested},
            "waiting":self.photo.waiting(),"hidden":self.photo.hidden(),"wanted":p.map(free),"picture":picture.map(free),
            "detail":self.render_detail(),"sky":picture.is_some_and(|p|p.sky()),"life_size":self.render_life_size(),
            "fov":native_photo::FOV,"near":1.,"last_export":self.photo_export,"error":self.photo_error,
            "coverage":"native_eye_radius2_and_source_target_circle","source_full_camera_coverage":false})
    }
}
#[cfg(test)]
mod controller_tests {
    use super::*;
    use crate::native_first_person_settings::{ROWS, WIDTH};

    #[test]
    fn preview_eases_the_gameplay_radius_without_moving_the_free_camera() {
        for paused in [true,false] {
            let mut zoom=Zoom::default();
            zoom.advance_scene(1,Subject::Foot,[0.;2],[0.;2],0.,|_,_|Some(10.)).unwrap();
            let mut photo=native_photo::State::default();
            photo.enter(1,zoom.scene_frame().unwrap(),0.,paused).unwrap();
            photo.orbit(1,0.,60.).unwrap();
            let shot=photo.frame(1,|_,_|Some(30.)).unwrap().unwrap();
            zoom.cut_centre(1,[shot.target[0],-shot.target[2]],Some(shot.target[1])).unwrap();
            let dt=if photo.running_preview(1){0.05}else{0.};
            let mut missing=None;
            let mut s=Surface{zoom:&mut zoom,epoch:1,photo:&mut photo,missing:&mut missing};
            s.follow(Subject::Drive(10.),[[7.,8.],[10.,0.]],dt,|_,_|panic!(),|_|panic!()).unwrap();
            // Preserve main.ts multiplication order, including rounding.
            let h=if paused {90.}else{90.+(110.5-90.)*(0.05*1.6)};
            assert_eq!(zoom.viewpoint(1),Some(([0.;2],h)));
            assert_eq!(zoom.view_ground(1),Some(30.));
            assert_eq!(photo.frame(1,|_,_|Some(30.)).unwrap().unwrap().eye,shot.eye);
        }
    }

    #[test]
    fn paused_same_slot_reload_discards_photo_pan_before_the_first_tick() {
        let actor = [-3550.9249992112414, 1794.3244818595936];
        let mut zoom = Zoom::default();
        zoom.advance_scene(3, Subject::Foot, actor, [0.; 2], 0., |_, _| Some(18.)).unwrap();
        zoom.pad(1.25).unwrap();
        zoom.advance_scene(3, Subject::Foot, actor, [0.; 2], 0.05, |_, _| Some(18.)).unwrap();
        let height = zoom.height();
        let mut photo = native_photo::State::default();
        photo.enter(3, zoom.scene_frame().unwrap(), 43200., true).unwrap();
        photo.drag(3, -120., 0., false, 800.).unwrap();
        let [x, z, neg_y] = photo.frame(3, |_, _| Some(24.)).unwrap().unwrap().target;
        zoom.cut_centre(3, [x, -neg_y], Some(z)).unwrap();
        assert_ne!([x, -neg_y], actor);
        assert!(photo.close(3).unwrap().paused);
        let mut missing = None;
        Surface { zoom: &mut zoom, epoch: 3, photo: &mut photo, missing: &mut missing }
            .follow(Subject::Foot, [actor, [0.; 2]], 0., |_, _| panic!(), |_| panic!()).unwrap();
        assert_eq!(zoom.viewpoint(3), Some(([x, -neg_y], height)));

        photo.reset_on_commit();
        zoom.rebind_pause_load(4, actor, actor);
        assert!(zoom.viewpoint(4).is_none());
        let mut surface = Surface { zoom: &mut zoom, epoch: 4, photo: &mut photo, missing: &mut missing };
        assert!(surface.follow(Subject::Foot, [actor, [0.; 2]], 0., |_, _| None, |_| true).is_err());
        assert_eq!(surface.zoom.viewpoint(4), None);
        surface.follow(Subject::Foot, [actor, [0.; 2]], 0.,
            |x, y| ([x, y] == actor).then_some(18.), |_| true).unwrap();
        assert_eq!(surface.zoom.viewpoint(4), Some((actor, height)));
        assert_eq!(surface.zoom.view_ground(4), Some(18.));
        assert_eq!(surface.zoom.factor(), 1.25);
    }

    #[test]
    fn photo_returns_from_last_real_target_with_no_lens_shake_or_orbit_height() {
        let mut zoom=Zoom::default();
        let actor=[0.;2];
        zoom.advance_scene(1,Subject::Foot,actor,actor,0.,|_,_|Some(10.)).unwrap();
        let mut shaken=zoom.scene_frame().unwrap();
        shaken.eye[0]+=0.4;
        shaken.target[0]+=0.4;
        let mut photo=native_photo::State::default();
        photo.enter(1,initial_camera(&zoom,1,shaken).unwrap(),123.,false).unwrap();
        assert_eq!(photo.wanted().unwrap().x,0.);
        photo.drag(1,-640.,0.,false,640.).unwrap();
        photo.orbit(1,20.,60.).unwrap();
        let shot=photo.frame(1,|_,_|Some(30.)).unwrap().unwrap();
        let [x,z,neg_y]=shot.target;
        zoom.cut_centre(1,[x,-neg_y],Some(z)).unwrap();
        photo.drag(1,-300.,0.,false,640.).unwrap();
        assert!(photo.frame(1,|_,_|None).unwrap().is_none());
        photo.close(1).unwrap();
        let mut missing=None;
        let mut s=Surface{zoom:&mut zoom,epoch:1,photo:&mut photo,missing:&mut missing};
        let motion=[actor,actor];
        assert!(s.follow(Subject::Foot,motion,0.05,|_,_|None,|_|true).is_err());
        s.follow(Subject::Foot,motion,0.,|_,_|panic!(),|_|panic!()).unwrap();
        assert!((s.missing.unwrap()[0]-0.8*x).abs()<1e-10);
        assert_eq!(s.zoom.viewpoint(1),Some(([x,-neg_y],90.)));
        s.follow(Subject::Foot,motion,0.05,|_,_|Some(10.),|_|true).unwrap();
        assert_eq!(*s.missing,None);
        assert_eq!(s.zoom.view_ground(1),Some(27.));
        assert!((s.zoom.viewpoint(1).unwrap().0[0]-0.8*x).abs()<1e-10);
        s.follow(Subject::Foot,motion,0.05,|x,_|(x==0.).then_some(10.),|_|false).unwrap();
        assert_eq!(s.zoom.viewpoint(1),Some((actor,90.)));
        assert!(!s.photo.returning(1));
    }

    #[test]
    fn street_surfaces_and_model_detail_follow_distinct_source_views() {
        use sop_app::persistence::graphics::Tier;
        let blur=sop_render::source_post::PostSettings::default();
        for (view,tilt,above,street,models) in [
            (View::Overhead,None,false,false,false),
            (View::Overhead,None,true,false,true),
            (View::Overhead,Some(35.),true,false,false),
            (View::Overhead,Some(35.001),false,true,true),
            (View::Third,None,false,true,true),
            (View::Eye,None,false,true,true),
        ] {
            let photo=tilt.map(|tilt|native_photo::Free{x:0.,y:0.,height:30.,tilt,heading:0.});
            let d=Detail::new(view,photo,above);
            assert_eq!((d.street,d.models),(street,models));
            assert_eq!(d.ring_depth(view), if view==View::Overhead {Some(street)} else {None});
            assert_eq!(blur.blur_share(true,d.street,17.),f64::from(street));
            assert_eq!(blur.blur_share(false,d.street,17.),0.);
            for tier in [Tier::Lowest,Tier::Low,Tier::Medium,Tier::High,Tier::Ultra] {
                assert_eq!(d.lanterns(tier),models && matches!(tier,Tier::Medium|Tier::High|Tier::Ultra));
                assert_eq!(d.river(tier,true),street && tier!=Tier::Lowest);
                assert!(!d.river(tier,false));
            }
            if let Some(p)=photo {
                let lens=p.frame(10.).unwrap();
                assert_eq!((lens.fov,lens.near,p.sky()),(38.,1.,true));
            }
        }
    }

    #[test]
    fn camera_pad_cycles_all_views_and_preserves_setting_values() {
        let rows: [String; ROWS] = std::array::from_fn(|i| format!("setting {i}"));
        for cs in [false, true] {
            let mut view = View::Third;
            for expected in [View::Overhead, View::Eye, View::Third] {
                for available in [true, false] {
                    let hints = camera_pad_rows(&rows, view, cs, available);
                    assert!(hints.iter().all(|l| l.chars().count() <= WIDTH));
                    assert_eq!(&hints[3..8], &rows[3..8]);
                    assert_eq!(hints[2].contains("Y "), available && view == View::Overhead);
                    let label = match (cs, expected) {
                        (false, View::Third) => "X THIRD PERSON",
                        (false, View::Eye) => "X FIRST PERSON",
                        (false, View::Overhead) => "X OVERHEAD",
                        (true, View::Third) => "X TŘETÍ OSOBA",
                        (true, View::Eye) => "X PRVNÍ OSOBA",
                        (true, View::Overhead) => "X SHORA",
                    };
                    assert!(hints[2].contains(label));
                }
                view = next_view(view);
                assert_eq!(view, expected);
            }
        }
    }

    #[test]
    fn pad_photo_reuses_real_drag_zoom_and_retains_pause() {
        let mut state = native_photo::State::default();
        let mut pointer = native_photo::State::default();
        for camera in [&mut state, &mut pointer] {
            camera.enter(3, sop_core::Camera {
                eye: [12., 137.5, -8.999], target: [12., 37.5, -9.],
                up: [0., 0., -1.], fov: 55., near: 1.,
            }, 43278., true).unwrap();
            camera.orbit(3, 32., 41.).unwrap();
        }
        let zero = [0.; 2];
        assert!(!state.pad_motion(3, None, zero).unwrap());
        assert!(state.pad_motion(2, Some(4), zero).is_err());
        assert!(state.pad_motion(3, None, [-0.05, 0.025]).unwrap());
        pointer.drag(3, -40., 20., false, 800.).unwrap();
        for (button, wheel) in [(5, -120.), (4, 120.)] {
            state.pad_motion(3, Some(button), zero).unwrap();
            pointer.wheel(3, wheel).unwrap();
            assert_eq!(state.wanted(), pointer.wanted());
        }
        assert!(state.frame(3, |_, _| None).unwrap().is_none());
        assert!(state.waiting());
        assert!(state.frame(3, |_, _| Some(37.5)).unwrap().is_some());
        for cs in [false, true] {
            let rows = state.rows(721, cs, true, None);
            assert!(rows[0].contains("RS ") && rows[6].contains("DPAD"));
            assert!(rows[7].contains("X ") && rows[7].contains("B "));
            assert!(rows.iter().all(|l| l.chars().count() <= 48));
            assert!(state.rows(721, cs, false, None)[7].contains("ESC"));
            state.pad_motion(3, Some(2), zero).unwrap();
        }
        assert!(!state.hidden());
        let restore = state.close(3).unwrap();
        assert_eq!(restore.seconds_of_day, 43260.);
        assert!(restore.paused);
    }
}
/// Automated export is confined to the existing repository's owned evidence
/// directory. Canonicalizing the existing parent also rejects junction escapes.
fn scripted_path(path:&Path)->Result<PathBuf>{scripted_export_path(path,"png")}
pub(super) fn scripted_export_path(path: &Path,extension:&str) -> Result<PathBuf> {
    ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension)),
        "export requires its actual file extension"
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .context("Photo repository unavailable")?;
    let root = repo.join("docs/evidence").canonicalize()?;
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    let parent = absolute
        .parent()
        .context("Photo parent unavailable")?
        .canonicalize()?;
    ensure!(
        parent.starts_with(&root),
        "scripted Photo export must stay in this repository docs/evidence"
    );
    ensure!(!absolute.exists(), "Photo destination already exists");
    Ok(parent.join(absolute.file_name().context("Photo filename unavailable")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scripted_picture_path_is_owned_existing_parent_png_and_no_overwrite() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let dir = repo.join("docs/evidence").join(format!(
            "photo-path-cpu-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("actual picture.png");
        assert_eq!(
            scripted_path(&file).unwrap(),
            dir.canonicalize().unwrap().join("actual picture.png")
        );
        assert!(scripted_path(&dir.join("not-json.json")).is_err());
        assert!(scripted_path(&repo.join("outside-evidence.png")).is_err());
        assert!(scripted_path(&dir.join("absent/child.png")).is_err());
        std::fs::write(&file, b"retained owned picture").unwrap();
        assert!(scripted_path(&file).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"retained owned picture");
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
