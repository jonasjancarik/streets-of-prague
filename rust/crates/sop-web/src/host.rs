//! Browser owns presentation scheduling and inputs; shared Core owns movement.
use crate::browser::FetchAssets;
use anyhow::{Context, Result, bail, ensure};
use sop_app::mvp::Mvp;
use sop_core::{
    driving::Controls,
    play::{Game, View},
    presentation::ModelId,
};
use sop_render::actors::Pose;
use sop_world::models::{ActionSample, BakedSample, PoseEvaluator};
use wasm_bindgen::prelude::*;
mod xr;
mod arrival;
mod metro;
mod bus;
pub(crate) mod frame;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Profile { Base, Source, Materials, Detailed, Rapier{materials:bool,detailed:bool}, Van, Ordinary, Formed(crate::van::Request), Bus(crate::van::Request), Traffic }

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&format!("{error:#}"))
}

/// Initial B1 host with bounded Source-format persistence. Wider native content
/// and browser release gates remain separate; no private Game saves are written.
#[wasm_bindgen]
pub struct WebGame {
    // Keep the retained renderer out of every async startup/result temporary.
    // The full shared Renderer grows with admitted families; inline copies of
    // it exhausted the 1MiB Wasm stack inside the genuine KTX2 decoder. Source
    // prepays this exact allocation before either current or recovered GPU exists.
    gpu: Option<Box<crate::gpu::BrowserGpu>>,
    // Both possible renderer owners must drop before Source's GPU permits.
    xr_graphics: Option<Box<xr::Graphics>>,
    canvas: web_sys::HtmlCanvasElement,
    graphics_generation: u64,
    destroyed_by_host: bool,
    previous_loss_callback: bool,
    mvp: Mvp,
    source: Option<crate::source::State>,
    materials:bool,
    shadow_quality:sop_render::shadow_quality::Quality,
    post_asked:Option<bool>,
    post_request:crate::post::Request,ambient_prepared:bool,
    blur_asked_off:bool,blur_full:bool,
    post_picture:crate::post::Picture,
    car_areas:Option<crate::car_environment::Owner>,
    umbrellas:Option<crate::umbrella_picture::State>,umbrella_renderer_cpu:Option<sop_world::streaming::TemporaryCpu>,
    spray:Option<crate::spray::State>,spray_renderer_cpu:Option<sop_world::streaming::TemporaryCpu>,
    mist:Option<crate::mist::State>,
    volume:Option<crate::mist_volume::State>,
    mist_mode:sop_render::local_mist::Mode,volume_renderer_cpu:Option<sop_world::streaming::TemporaryCpu>,
    detailed:Option<crate::detailed::State>,
    van:Option<crate::van::Assets>,
    traffic_assets:Option<crate::traffic::assets::Assets>,
    material_draws:Option<sop_render::diagnostics::DrawStats>,
    game: Game,
    avatar: PoseEvaluator,
    car: PoseEvaluator,
    accumulator: f64,
    frame_control:frame::State,
    frames: u64,
    steps: u64,
    backend: String,
    unavailable_frames: u8,
    session: crate::session::Session,
    audio: crate::audio::Audio,
    /// The page's retained planar PCM array for `audio_render`.
    audio_block: Option<js_sys::Float32Array>,
    /// The page's retained Source Ambience target array (`audio_ambience`).
    audio_world: Option<js_sys::Float64Array>,
    /// Source car radio: the shared controller on the page's audio context
    /// (`crate::radio`; `radio.mjs` is its media adapter).
    radio: crate::radio::Radio,
    /// Throttle of the latest fixed step's actual merged controls (Source
    /// Sound.update reads the driving input once per render update).
    audio_throttle: f64,
    haptic_impact: f64,
    horn_gameplay: sop_app::road_horn::State,
    pad: sop_app::gamepad::State,
    jump_pending: bool,
    touch: sop_app::touch::Raw,
    overhead_zoom: sop_app::overhead_zoom::State,
    last_camera: Option<sop_core::Camera>,
    /// Shared Source Settings rows; loaded by `settings_start` after create.
    settings: Option<crate::settings::Settings<WebStorage>>,
    controls_help:Option<Box<crate::controls_help::State>>,
    /// Source first-person lens on foot (shared EyeCamera + WalkingGait).
    eye: crate::eye::Eye,
    /// Seated first person: the native in-cab eye on the body actually drawn.
    cockpit: crate::cockpit::Cockpit,
    /// Source minimap; only the streamed Source world knows its streets.
    minimap: Option<crate::minimap::Minimap>,
    /// The current renderer has the shared minimap's R8 road-mask capability.
    minimap_capable: bool,
    /// Page devicePixelRatio (Source caps it at 2 for the minimap).
    pixel_ratio: f32,
    /// Source map pick, Satnav, Shift preference, ribbon and indicators over
    /// the City's actual roads (Traffic profile only; else unsupported).
    directions: Option<Box<crate::directions::Directions>>,
    resolution:sop_render::render_resolution::Resolution,
    image_quality:sop_render::texture_resolution::ImageQuality,
}

#[wasm_bindgen]
impl WebGame {
    /// Fetch actual bounded Újezd data and canonical actor assets, then prepare
    /// the same retained renderer used by native. No JavaScript game mirror.
    pub async fn create(
        canvas: web_sys::HtmlCanvasElement,
        data: String,
        assets: String,
        backend: String,
        day: i32,
        seconds: f64,
        season: f64,
    ) -> Result<WebGame, JsValue> {
        let session = crate::session::Session::new(day, seconds, season).map_err(js_error)?;
        Self::prepare(canvas, data, assets, backend, session, Profile::Base,ColdEffects::default())
            .await
            .map_err(js_error)
    }

    /// Opt-in real Source geometry streamed through the shared tile cache.
    pub async fn create_source(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64)->Result<WebGame,JsValue> {
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Source,ColdEffects::default()).await.map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Existing Source constructor plus one optional requested post dependency")]
    pub async fn create_source_materials(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,ao:Option<String>,mist:Option<String>)->Result<WebGame,JsValue>{
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Materials,ColdEffects::new(ao,mist)).await.map_err(js_error)
    }
    pub fn install_meshopt_decoder(decoder:js_sys::Function)->Result<(),JsValue>{
        sop_world::models::meshopt_browser::install(decoder).map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Existing Source constructor plus one optional requested post dependency")]
    pub async fn create_source_detailed(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,ao:Option<String>,mist:Option<String>)->Result<WebGame,JsValue>{
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Detailed,ColdEffects::new(ao,mist)).await.map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Explicit opt-in Source profile flags; existing B1 constructors stay compatible")]
    pub async fn create_source_rapier(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,materials:bool,detailed:bool,ao:Option<String>,mist:Option<String>,start:Option<String>)->Result<WebGame,JsValue>{
        ensure_browser_profile(materials,detailed).map_err(js_error)?;
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Rapier{materials,detailed},ColdEffects{start,..ColdEffects::new(ao,mist)}).await.map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Existing Source constructor plus one optional requested post dependency")]
    pub async fn create_source_van(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,ao:Option<String>,mist:Option<String>)->Result<WebGame,JsValue>{
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Van,ColdEffects::new(ao,mist)).await.map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Existing Source constructor plus one optional requested post dependency")]
    pub async fn create_source_ordinary(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,ao:Option<String>,mist:Option<String>)->Result<WebGame,JsValue>{
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Ordinary,ColdEffects::new(ao,mist)).await.map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Explicit selected formed family; existing browser constructors stay compatible")]
    pub async fn create_source_formed(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,class:String,ao:Option<String>,mist:Option<String>)->Result<WebGame,JsValue>{
        let request=match class.as_str(){"sedan"=>crate::van::Request::Sedan,"coupe"=>crate::van::Request::Coupe,_=>return Err(js_error("actual selected formed class required"))};
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Formed(request),ColdEffects::new(ao,mist)).await.map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Explicit selected Source bus family; existing browser constructors stay compatible")]
    pub async fn create_source_bus(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,class:String,ao:Option<String>,mist:Option<String>)->Result<WebGame,JsValue>{
        let request=match class.as_str(){"bus"=>crate::van::Request::Bus,"minibus"=>crate::van::Request::Minibus,_=>return Err(js_error("actual selected bus class required"))};
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Bus(request),ColdEffects::new(ao,mist)).await.map_err(js_error)
    }
    #[allow(clippy::too_many_arguments,reason="Existing Source constructor plus one optional requested post dependency")]
    pub async fn create_source_traffic(canvas:web_sys::HtmlCanvasElement,data:String,assets:String,backend:String,day:i32,seconds:f64,season:f64,ao:Option<String>,mist:Option<String>,start:Option<String>)->Result<WebGame,JsValue>{
        let session=crate::session::Session::new(day,seconds,season).map_err(js_error)?;
        Self::prepare(canvas,data,assets,backend,session,Profile::Traffic,ColdEffects{start,..ColdEffects::new(ao,mist)}).await.map_err(js_error)
    }
    /// Called only by the existing drained graphics hold. Preference publication
    /// follows successful same-device post+target publication, never preparation.
    pub async fn prepare_pending_ambient(&mut self,cancel:Option<js_sys::Object>)->Result<(),JsValue>{
        let level=self.settings.as_ref().and_then(|s|s.pending_ambient()).ok_or_else(||js_error("no pending Source shading request"))?;
        let result=self.upgrade_ambient(cancel.as_ref()).await;
        if let Some(settings)=self.settings.as_mut(){settings.finish_ambient(level,result.is_ok());}
        result.map_err(js_error)
    }
    pub fn cancel_pending_ambient(&mut self){if let Some(settings)=self.settings.as_mut()&&let Some(level)=settings.pending_ambient(){settings.finish_ambient(level,false);}}
    pub async fn prepare_pending_shadows(&mut self,cancel:Option<js_sys::Object>)->Result<(),JsValue>{
        let edit=self.settings.as_ref().and_then(|s|s.pending_shadow()).ok_or_else(||js_error("no pending Source shadow request"))?;
        let result=self.change_shadows(edit,cancel.as_ref()).await;
        if let Some(settings)=self.settings.as_mut(){settings.finish_shadow(edit,result.is_ok());}
        result.map_err(js_error)
    }
    pub fn cancel_pending_shadows(&mut self){if let Some(settings)=self.settings.as_mut()&&let Some(edit)=settings.pending_shadow(){settings.finish_shadow(edit,false);}}
    pub async fn prepare_pending_sharpness(&mut self,cancel:Option<js_sys::Object>)->Result<(),JsValue>{
        let chip=self.settings.as_ref().and_then(|s|s.pending_sharpness()).ok_or_else(||js_error("no pending Source Sharpness request"))?;
        let result=self.change_sharpness(chip,cancel.as_ref()).await;
        if let Some(settings)=self.settings.as_mut(){settings.finish_sharpness(chip,result.is_ok());}result.map_err(js_error)
    }
    pub fn cancel_pending_sharpness(&mut self){if let Some(settings)=self.settings.as_mut()&&let Some(chip)=settings.pending_sharpness(){settings.finish_sharpness(chip,false);}}
    pub async fn resize_materials(&mut self,width:u32,height:u32)->Result<(),JsValue>{
        if !self.materials{return Err(js_error("Source material profile absent"));}
        let gpu=self.gpu.as_mut().ok_or_else(||js_error("Source renderer unavailable"))?;
        let source=self.source.as_ref().ok_or_else(||js_error("Source material scope absent"))?;
        gpu.resize_materials([width,height],&self.canvas,self.resolution,&source.cache,None).await.map_err(js_error)
    }
    pub fn source_job(&mut self)->Result<Option<crate::source::SourceJob>,JsValue> {
        // A visible minimap whose rebuild was deferred for room gets the next
        // frame before optional prefetch takes the room again (one look).
        let hold=self.minimap.as_ref().is_some_and(|m|m.waiting_for_room());
        if let Some(s)=self.source.as_ref().filter(|s|s.ground_reclaim_pending())&&let Some(volume)=self.volume.as_mut(){
            volume.release_resident_proofs(crate::mist_volume::Sources{cache:&s.cache,index:&s.index,coverage:&s.coverage,inputs:&s.sources,traffic:s.grounds.as_ref(),weather:s.weather_grounds.as_ref()});
        }
        if let (Some(source),Some(gpu))=(self.source.as_mut(),self.gpu.as_mut()){source.upload_bus_captions(&mut gpu.renderer).map_err(js_error)?;}
        self.source.as_mut().map_or(Ok(None),|s|s.job(hold,self.gpu.as_ref().map(|g|&g.renderer))).context("Source owned job admission phase").map_err(js_error)
    }
    /// Preparation port for the later scheduled-Tram host. This requests only
    /// immutable definitions; it neither enables nor claims a runnable tram.
    pub fn source_tram_catalogue_prepare(&mut self)->Result<bool,JsValue>{
        self.source.as_mut().ok_or_else(||js_error("actual Source profile absent"))?.request_tram_catalogue().map_err(js_error)
    }
    pub fn source_finish(&mut self,result:crate::source::SourceResult)->Result<(),JsValue> {
        self.source.as_mut().ok_or_else(||js_error("Source profile absent"))?.finish(result,self.gpu.as_mut().map(|g|&mut g.renderer)).context("Source owned job completion phase").map_err(js_error)?;
        if let (Some(source),Some(gpu))=(self.source.as_mut(),self.gpu.as_mut()){source.upload_bus_captions(&mut gpu.renderer).map_err(js_error)?;}Ok(())
    }

    pub fn source_restore_request(&mut self,raw:&str)->Result<(),JsValue>{
        let arrival=if self.traffic_assets.is_some(){
            let source=self.source.as_ref().ok_or_else(||js_error("actual Source arrival owner"))?;
            if source.arrival.is_some()||source.arrival_request.is_some(){return Err(js_error("one Source arrival is already preparing"));}
            Some(crate::source::arrival::Request::reserve(&source.cache,raw,&self.mvp).map_err(js_error)?)
        }else{None};
        // Reject unsupported saved consumers before funding or requesting pages.
        let owned=if let Some(assets)=self.van.as_ref(){self.session.prepare_restore_with_request(&self.mvp,raw,assets.request()).map_err(js_error)?.2}else{self.session.prepare_restore(&self.mvp,raw).map_err(js_error)?;false};
        self.cancel_cycle_command().map_err(js_error)?;
        let source=self.source.as_mut().ok_or_else(||js_error("Source profile absent"))?;
        source.restore_request(raw,owned).map_err(js_error)?;
        source.arrival_request=arrival;source.arrival_error=None;Ok(())
    }
    pub fn source_restore_ready(&mut self)->Result<bool,JsValue> {
        let source=self.source.as_mut().ok_or_else(||js_error("Source profile absent"))?;
        if let Some(error)=&source.arrival_error{return Err(js_error(error));}
        if let Some(a)=&source.arrival{return Ok(a.ready);}
        if !source.restore_ready(){return Ok(false);}
        if let Some(request)=source.arrival_request.take(){self.prepare_traffic_arrival(request).map_err(js_error)?;return Ok(false);}
        Ok(true)
    }
    pub fn source_slot_raw(&self,slot:&str)->Result<String,JsValue>{
        slot_key(slot).map_err(js_error)?;
        storage().map_err(js_error)?.get_item(&sop_app::persistence::key(slot))?.ok_or_else(||js_error("save slot not found"))
    }
    pub fn source_restore_cancel(&mut self){if let Some(source)=self.source.as_mut(){source.restore_cancel();}}
    pub fn arriving(&self)->bool{self.source.as_ref().is_some_and(|s|s.arrival_request.is_some()||s.arrival.is_some()||s.traffic.as_ref().is_some_and(|c|!c.ready()))}
    pub fn source_density_ready(&self)->bool{self.source.as_ref().is_some_and(|s|s.density.as_ref().is_some_and(|d|d.owns(&s.index)))}
    pub fn source_random_draws(&self)->u64{self.session.random.draws()}
    pub fn arrival_state(&self)->Result<String,JsValue>{
        let value=self.source.as_ref().map(|s|serde_json::json!({"loading":self.arriving(),"replacement":s.arrival_request.is_some()||s.arrival.is_some(),"footfall":s.density.is_some(),"error":s.arrival_error.as_ref().or(s.density_error()),"city":s.arrival.as_ref().map(|a|a.city.arrival_status()).or_else(||s.traffic.as_ref().map(|c|c.arrival_status()))}));
        serde_json::to_string(&value).map_err(js_error)
    }
    pub fn source_cancel(&mut self){if let Some(source)=self.source.as_mut(){source.cancel();}}
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        self.configure(width, height).map_err(js_error)
    }

    pub fn pause(&mut self, paused: bool)->Result<(),JsValue> {
        self.interrupt_control_frame().map_err(js_error)?;
        // Resuming closes Settings; a focus/visibility hold keeps it open.
        if !paused && let Some(s) = self.settings.as_mut() {
            s.close();
        }
        // Likewise the map (Source: the game waits while it is up).
        if !paused && let Some(d) = self.directions.as_deref_mut() && d.map.active() {
            let _ = d.map.action(crate::directions::Action::Close);
        }
        self.game.paused = paused;
        self.audio.clear();
        self.haptic_impact = 0.;
        self.horn_gameplay.release();
        if paused {self.pad.focus_lost();} else {self.pad.suspend();}
        self.jump_pending = false;
        self.touch = Default::default();
        // Native pause/focus transitions release the held horn.
        self.horn(false);Ok(())
    }

    /// Browser device sampling is an adapter; the native host uses this same
    /// bounded Source state machine, including focus and held-button latches.
    pub fn gamepad(&mut self, raw: &str, focused: bool, dt: f64) -> Result<String, JsValue> {
        if raw.len() > 1024 {return Err(js_error("bounded standard gamepad sample"));}
        let raw: Option<sop_app::gamepad::Raw> = serde_json::from_str(raw).map_err(js_error)?;
        let frame = self.pad.poll(
            raw,
            focused,
            self.game.paused,
            self.game.view != View::Overhead,
            dt,
        );
        if focused && !self.game.paused && self.game.view != View::Overhead {
            // Source lookAround: on foot in first person, Look sensitivity.
            let scale = self.look_scale();
            self.game.orbit(
                self.game.orbit_yaw - frame.look_degrees[0].to_radians() * scale,
                self.game.orbit_pitch - frame.look_degrees[1].to_radians() * scale,
            );
        }
        if focused && !self.game.paused && self.overhead() {
            self.overhead_zoom.pad(frame.zoom).map_err(js_error)?;
        }
        // Source gamepad.ts dispatches button 3 (Y) as KeyQ down/up: the
        // same ordinary action as the keyboard, including gameplay and tick.
        let mut horn_tick=false;
        for c in frame.changes().filter(|c| c.key == sop_app::gamepad::KeyCode::KeyQ) {
            horn_tick |= self.horn(c.down);
        }
        for c in frame.changes().filter(|c|c.key==sop_app::gamepad::KeyCode::KeyX&&c.down){let _=c;self.beacon();}
        let changes: Vec<_> = frame
            .changes()
            .map(|c| serde_json::json!({"key":c.key,"down":c.down}))
            .collect();
        serde_json::to_string(&serde_json::json!({"horn_tick":horn_tick,"changes":changes,"look":frame.look_degrees,"zoom":frame.zoom,"used":frame.used,"connected":self.pad.connected(),"using":self.pad.using_pad()})).map_err(js_error)
    }

    /// Camera input only; the same Source policy serves the native host.
    pub fn overhead(&self) -> bool { self.game.view == View::Overhead }

    pub fn zoom_by(&mut self, factor:f64) -> Result<bool,JsValue> {
        if !factor.is_finite() || factor<=0. {return Err(js_error("invalid zoom factor"));}
        if self.game.paused || !self.overhead() || self.graphics_lost() {return Ok(false);}
        self.overhead_zoom.pad(factor).map_err(js_error)
    }

    pub fn wheel(&mut self, delta_y:f64) -> Result<bool,JsValue> {
        if !delta_y.is_finite() {return Err(js_error("invalid wheel delta"));}
        if self.game.paused || !self.overhead() || self.graphics_lost() {return Ok(false);}
        self.overhead_zoom.wheel(delta_y).map_err(js_error)
    }

    pub fn gamepad_suspend(&mut self) {
        self.pad.focus_lost();
        self.jump_pending = false;
        self.touch = Default::default();
        self.horn(false);
    }

    pub fn touch_state(&mut self, x:f64, y:f64, pedal:f64, brake:bool, stick_only:bool) -> Result<(),JsValue> {
        let raw=sop_app::touch::Raw{x,y,pedal,brake,stick_only};
        if !raw.valid() { return Err(js_error("invalid bounded touch intent")); }
        self.touch=if self.game.paused {Default::default()} else {raw};
        Ok(())
    }

    pub fn beacon_available(&self)->bool{self.game.driving&&sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)&&self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref()).is_some_and(|o|o.player.source_police_taken())}
    pub fn beacon(&mut self)->bool{
        if self.game.paused||self.game.boarding.active()||!self.game.driving||self.game.car.burnt==Some(true)||!sop_core::traffic::CityVehicle::supported_police_body(&self.game.car){return false;}
        let ready=self.source.as_ref().is_some_and(|s|s.arrival.is_none()&&s.traffic.as_ref().is_some_and(|c|c.ready()&&!c.held)&&s.physics.as_ref().is_some_and(|p|!p.scene.r2_pending_contacts()&&p.owner.as_ref().is_some_and(|o|o.player.source_police_taken())));
        if !ready{return false;}
        use sop_core::driving::Beacon;self.game.car.beacon=Some(match self.game.car.beacon.unwrap_or(Beacon::Lights){Beacon::Lights=>Beacon::Siren,Beacon::Siren=>Beacon::Off,Beacon::Off=>Beacon::Lights});true
    }
    pub fn driving(&self) -> bool { self.game.driving }
    pub fn controls_help_card(&mut self)->Result<String,JsValue>{
        use sop_app::controls_help::{Context,Mode};
        if self.arriving(){return Err(js_error("Controls await the arriving player"));}
        let mode=if !self.game.driving{Mode::Foot}else{match self.game.car.kind(){sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)=>Mode::Bike,sop_core::driving::VehicleKind::TwoWheel(_)=>Mode::Moto,_=>Mode::Car}};
        let context=Context{mode,lang:self.language(),streaming:self.source.is_some()&&self.directions.is_some(),photo:false,jobs:false,radio:self.game.car.two_wheel().is_none()};
        let street=self.game.view!=View::Overhead;
        let beacon=self.game.driving&&sop_core::traffic::CityVehicle::supported_police_body(&self.game.car);
        if self.controls_help.as_ref().is_none_or(|h|!h.matches(context,street,beacon)){
            let next=crate::controls_help::State::new(context,street,beacon,self.source.as_ref().map(|s|&s.cache)).map_err(js_error)?;
            self.controls_help=Some(Box::new(next));
        }
        Ok(self.controls_help.as_ref().expect("prepared card").json())
    }
    pub fn controls_help_close(&mut self){self.controls_help=None;}
    pub fn paused(&self) -> bool { self.game.paused }

    pub fn keyboard_used(&mut self) {
        self.pad.keyboard_used();
    }

    pub fn jump(&mut self) {
        if self.metro_active(){return;}
        if self.source.as_ref().and_then(|s|s.traffic.as_ref()).and_then(|c|c.buses.as_ref()).is_some_and(|b|b.active()||b.owner.board.selected.is_some()){return;}
        if !self.game.paused && !self.game.driving {
            self.jump_pending = true;
        }
    }

    /// Source `honk(on)`: one press (`true`) or release edge of the ordinary
    /// Q key or the touch Horn button. Your own horn, or a bicycle's bell,
    /// for the actual controlled body. Returns the immediate Source tick,
    /// independently of audio activation, mute or device availability.
    pub fn horn(&mut self, on: bool) -> bool {
        let epoch=self.source.as_ref().and_then(|s|s.physics.as_ref()).map_or(0,|p|p.epoch);
        let active=self.game.driving&&!self.game.paused&&!self.arriving();
        let tick=self.horn_gameplay.input(epoch,on,active);
        self.audio.horn(on, &self.game);
        tick
    }

    /// Page context state: running context with play not held, the Source
    /// sound preference, the decoded door/footfall recording lengths and the
    /// output readiness (0 ready, 1 awaiting a gesture, 2 loading, 3 failed).
    pub fn audio_state(&mut self, running: bool, on: bool, door_seconds: f64, feet_seconds: f64, output: u8) -> Result<(), JsValue> {
        self.audio.state(running, on, door_seconds, feet_seconds, self.game.paused, output).map_err(js_error)
    }
    /// Source loadFootfall for the city ambience: footfall.json, the encoded
    /// footfall.png (its profile is qualified in Rust) and the browser's
    /// decoded RGBA pixels at the PNG's own size; paid from the Source cache.
    pub fn audio_density(&mut self, meta: &[u8], png: &[u8], rgba: &[u8]) -> Result<(), JsValue> {
        self.audio.density(self.source.as_ref().map(|s| &s.cache), meta, png, rgba).map_err(js_error)
    }
    /// The page decoded the seven Source ambience loops for audio context
    /// `generation` (frame counts, Source order). Returns the Source start
    /// offsets in seconds; refused unless every length is the qualified one.
    pub fn audio_ambience_attach(&mut self, generation: u32, frames: &[u32]) -> Result<js_sys::Float64Array, JsValue> {
        let offsets = self.audio.ambience_attach(generation, frames).map_err(js_error)?;
        Ok(js_sys::Float64Array::from(&offsets[..]))
    }
    /// The page's context (and with it the loops) closed.
    pub fn audio_ambience_detach(&mut self) {
        self.audio.ambience_detach();
    }
    /// The latest Source Ambience targets in one retained array: sequence
    /// (0 = none yet), seven gains, seven lowpass cutoffs (Source order).
    pub fn audio_ambience(&mut self) -> js_sys::Float64Array {
        let mut words = [0.; crate::world_audio::TARGET_WORDS];
        self.audio.ambience_targets(&mut words);
        let out = self.audio_world.get_or_insert_with(|| js_sys::Float64Array::new_with_length(crate::world_audio::TARGET_WORDS as u32));
        out.copy_from(&words);
        out.clone()
    }
    pub fn take_audio(&mut self) -> Result<String, JsValue> {
        self.audio.take().map_err(js_error)
    }
    /// Build the shared Source engine/tyre/crash graph once for a running
    /// context at the native rate, paid from the Source cache first. Returns
    /// the fixed block layout the page plays.
    pub fn audio_prepare(&mut self, rate: f64) -> Result<String, JsValue> {
        self.audio.prepare(self.source.as_ref().map(|s| &s.cache), rate).map_err(js_error)?;
        if self.audio_block.is_none() {
            self.audio_block = Some(js_sys::Float32Array::new_with_length((crate::foreground_audio::CHANNELS * crate::foreground_audio::BLOCK) as u32));
        }
        serde_json::to_string(&serde_json::json!({"rate":crate::foreground_audio::RATE,"block":crate::foreground_audio::BLOCK,"channels":crate::foreground_audio::CHANNELS})).map_err(js_error)
    }
    /// Source-compatible stored sound preferences for the page's output graph:
    /// `sound` on/off, `mix` bus volumes (Source bus names) and `anc`.
    pub fn audio_preferences(&self) -> Result<String, JsValue> {
        let a = self.settings.as_ref().map(|s| s.audio().clone());
        let json = a.map_or(serde_json::Value::Null, |a| {
            let volumes: serde_json::Map<_, _> = sop_app::persistence::preferences::BUSES.iter().map(|b| (b.as_str().to_owned(), serde_json::json!(a.volume(*b)))).collect();
            serde_json::json!({"on":a.on,"volumes":volumes,"anc":a.anc})
        });
        serde_json::to_string(&json).map_err(js_error)
    }
    /// Source M / Sound button: toggles and stores `sound` through the shared
    /// preferences (before Settings start, nothing is stored). Returns the
    /// new state.
    pub fn audio_toggle(&mut self) -> bool {
        let on = match self.settings.as_mut() {
            Some(s) => s.toggle_sound(),
            None => !self.audio.on(),
        };
        if !on {
            self.audio.clear();
        }
        on
    }
    /// One decoded Source crash recording (mono, 44.1 kHz) by Source name.
    pub fn audio_recording(&mut self, name: &str, pcm: &[f32]) -> Result<(), JsValue> {
        self.audio.attach(name, pcm).map_err(js_error)
    }
    /// Render the next planar block into the one retained page array (no
    /// allocation on either side). Refused while held.
    pub fn audio_render(&mut self, frames: u32) -> Result<js_sys::Float32Array, JsValue> {
        let out = self.audio_block.clone().ok_or_else(|| js_error("foreground audio block absent"))?;
        let block = self.audio.render(frames as usize).map_err(js_error)?;
        out.copy_from(block);
        Ok(out)
    }
    /// Source Sound.start's Radio for page audio context `generation` (the
    /// page calls this once per context, after the shared graph prepared):
    /// paid from the Source cache, Source radio intent and radio-preferences
    /// read, initial streaming applied. Returns the authentic station table.
    pub fn radio_attach(&mut self, generation: u32, time: f64, running: bool) -> Result<String, JsValue> {
        let streaming = running && self.audio.on() && self.radio_volume() > 0.;
        let mut store = WebStorage(storage().ok());
        let table = self.radio.attach(self.source.as_ref().map(|s| &s.cache), generation, time, streaming, &mut store, &mut math_random).map_err(js_error)?;
        self.sync_radio_settings();
        serde_json::to_string(&table).map_err(js_error)
    }
    /// The page closed context `generation` and every radio element of it.
    pub fn radio_detach(&mut self, generation: u32) {
        self.radio.detach(generation);
        self.sync_radio_settings();
    }
    /// Once per render frame of context `generation` at its `time`: Source
    /// Sound.update's setStreaming/update with the actual occupied car, then
    /// main.ts warm where this host has the complete near-car query. Returns
    /// the effects for the page and its HUD state `[shown, station index]`.
    pub fn radio_frame(&mut self, generation: u32, time: f64, dt: f64, running: bool) -> Result<String, JsValue> {
        let four_wheel = self.game.car.two_wheel().is_none();
        let source_key=self.radio_car_key();
        let retired=self.radio.full().then(||self.radio.retirable().find(|key|self.radio_car(*key).is_none())).flatten();
        let key=if self.game.driving&&four_wheel&&self.radio.tuned().is_some(){self.radio.reference(source_key,retired).map_err(js_error)?}else{0};
        let frame = crate::radio::Frame {
            page: generation, time, dt:if self.game.paused{0.}else{dt}, running,
            on: self.audio.on(),
            volume: self.radio_volume(),
            driving: self.game.driving,
            four_wheel,
            key,
            near: self.radio_near(),
        };
        let mut store = WebStorage(storage().ok());
        self.radio.frame(frame, &mut store, &mut math_random).map_err(js_error)?;
        self.sync_radio_settings();
        let shown = self.radio.tuned().is_some() && self.game.driving && four_wheel;
        serde_json::to_string(&serde_json::json!({"e":self.radio.take(),"h":[shown,self.radio.station_index()]})).map_err(js_error)
    }
    /// A page media event (`radio.mjs` EVENT) for the element stamped with
    /// context generation, radio controller identity and stream generation.
    /// Stale stamps are counted and ignored. Returns the resulting effects.
    pub fn radio_media(&mut self, generation: u32, context: f64, stream: f64, event: u8, time: f64) -> Result<String, JsValue> {
        let whole = |v: f64| (v.is_finite() && v >= 0. && v.fract() == 0. && v <= 9_007_199_254_740_992.).then_some(v as u64);
        let (Some(context), Some(stream)) = (whole(context), whole(stream)) else { return Err(js_error("invalid radio media stamp")) };
        let mut store = WebStorage(storage().ok());
        self.radio.media(generation, context as usize, stream, event, time, &mut store, &mut math_random).map_err(js_error)?;
        self.sync_radio_settings();
        serde_json::to_string(&self.radio.take()).map_err(js_error)
    }
    /// Source radio controls (R / left stick click: `next`; the HUD's
    /// `prev`, `next`, `pick` with a station index or -1, `set` with 1/0),
    /// only in a car with sound started and play running. Returns whether it
    /// applied, the tuned station name (null: off) and the effects.
    pub fn radio_command(&mut self, command: &str, value: i32, time: f64) -> Result<String, JsValue> {
        let command = match command {
            "next" => sop_app::sound::radio::Command::Next,
            "prev" => sop_app::sound::radio::Command::Prev,
            "pick" => sop_app::sound::radio::Command::Pick(value),
            "set" => sop_app::sound::radio::Command::Set(value != 0),
            _ => return Err(js_error("unknown radio command")),
        };
        let applies = self.radio.tuned().is_some() && self.game.driving && !self.game.paused && self.game.car.two_wheel().is_none();
        if applies {
            let mut store = WebStorage(storage().ok());
            self.radio.command(command, Some(time), &mut store, &mut math_random).map_err(js_error)?;
            self.sync_radio_settings();
        }
        serde_json::to_string(&serde_json::json!({"applied":applies,"station":self.radio.station().map(|s|s.name),"index":self.radio.station_index(),"e":self.radio.take()})).map_err(js_error)
    }
    /// Actual controlled-car collision/landing strength, independent of sound.
    /// Coalesce the at-most-eight fixed steps; consuming it never advances play.
    pub fn take_haptic_impact(&mut self) -> f64 {
        std::mem::take(&mut self.haptic_impact)
    }

    pub fn interact(&mut self) -> bool {
        if self.source.as_ref().is_some_and(|s|s.recovery.state.frozen>0.||s.recovery.state.wasted_t>0.||s.traffic.as_ref().and_then(|c|c.wanted.police()).is_some_and(|p|p.arrest.active())){return false;}
        if self.source.as_ref().and_then(|s|s.physics.as_ref()).is_some_and(|p|!p.credit_ready()){return false;}
        if self.metro_active(){return self.metro_input("confirm",false).unwrap_or(false); }
        match self.try_bus_interact(){Ok(Some(changed))=>return changed,Ok(None)=>{},Err(error)=>{web_sys::console::error_1(&js_error(error));return false;}}
        match self.try_metro_entry(){Ok(true)=>return true,Ok(false)=>{},Err(error)=>{web_sys::console::error_1(&js_error(error));return false;}}
        if self.game.paused {
            return false;
        }
        let Some(source)=self.source.as_mut()else{return self.game.interact(self.mvp.world.as_ref());};
        if let Some(city)=source.traffic.as_mut(){
            if !city.ready(){return false;}
            let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
            let mut original_exit=None;
            let result=(||{let physics=source.physics.as_mut().context("actual Traffic Scene")?;let roads=self.van.as_ref().context("actual Traffic road bank")?;let gpu=self.gpu.as_ref().context("actual Traffic renderer")?;city.interact(physics,&self.mvp,&mut self.game,&ground,roads,&gpu.renderer,&mut self.session.random,&mut original_exit)})();
            if result.is_ok() && let Some(impact)=original_exit {
                if impact.hurt_points>0. && let Err(error)=source.hurt_foot(&mut self.game,&mut self.session.progress,impact.hurt_points,&mut self.session.random){
                    web_sys::console::error_1(&js_error(error));
                    return false;
                }
                self.haptic_impact=self.haptic_impact.max(impact.shake);
            }
            if result.is_ok()&&let Some(outcome)=source.physics.as_mut().and_then(|p|p.owner.as_mut()).and_then(|o|o.outcome.take()){if let Err(error)=source.hurt_foot(&mut self.game,&mut self.session.progress,outcome.hurt_points,&mut self.session.random){web_sys::console::error_1(&js_error(error));return false;}self.haptic_impact=self.haptic_impact.max(outcome.shake);outcome.after_hurt(&mut self.game);}
            return match result{Ok(changed)=>changed,Err(e)=>{web_sys::console::error_1(&js_error(e));false}};
        }
        let ground=sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage};
        if let Some(owner)=source.physics.as_mut().and_then(|p|p.owner.as_mut()){
            let result=self.van.as_ref().zip(self.gpu.as_ref()).ok_or_else(||anyhow::anyhow!("Van E requires actual source resources")).and_then(|(a,g)|owner.interact(&mut self.game,&ground,a,&g.renderer));
            match result{Ok(changed)=>{if let Some(outcome)=owner.outcome.take(){if let Err(error)=source.hurt_foot(&mut self.game,&mut self.session.progress,outcome.hurt_points,&mut self.session.random){web_sys::console::error_1(&js_error(error));return false;}let shake=outcome.shake;outcome.after_hurt(&mut self.game);self.haptic_impact=self.haptic_impact.max(shake);}changed},Err(e)=>{web_sys::console::error_1(&js_error(e));false}}
        }else{self.game.interact(&ground)}
    }

    pub fn view(&mut self, view: &str) -> Result<(), JsValue> {
        self.game.view = match view {
            "third" => View::Third,
            "eye" => View::Eye,
            "overhead" => View::Overhead,
            _ => return Err(js_error("unknown camera view")),
        };
        Ok(())
    }

    /// Loads the Source preferences the browser uses (language, camera choice,
    /// stored Display/Controls values) and applies a stored camera choice.
    /// Query values are passed by the page; nothing is written at start.
    pub fn settings_start(
        &mut self,
        lang_query: Option<String>,
        host_language: &str,
        vr: bool,
        tps: bool,
        fps: bool,
    ) -> Result<String, JsValue> {
        if self.settings.is_some() {
            return Err(js_error("settings already started"));
        }
        let store = storage().ok();
        let persistent = store.is_some();
        let settings = crate::settings::Settings::load(
            WebStorage(store),
            persistent,
            lang_query.as_deref(),
            host_language,
            sop_app::persistence::preferences::ViewFlags { vr, tps, fps },
        );
        if let Some(view) = settings.startup_view()
            && self.xr_graphics.is_none()
        {
            self.game.view = view;
        }
        self.settings = Some(settings);
        self.settings_state()
    }
    /// Source Escape: pause by opening Settings. The page owns the pause call.
    pub fn settings_open(&mut self) -> Result<String, JsValue> {
        if !self.game.paused {
            return Err(js_error("settings open over a paused game"));
        }
        self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?.open();
        self.settings_state()
    }
    /// Leave Settings entirely (resume, headset); the page then resumes play.
    pub fn settings_close(&mut self) -> bool {
        self.settings.as_mut().is_some_and(|s| s.close())
    }
    /// Escape/B inside Settings: a nested page (First-person controls,
    /// Graphics) goes back to the main page; the main page closes. Returns
    /// the state; when it is closed the page resumes play.
    pub fn settings_back(&mut self) -> Result<String, JsValue> {
        self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?.back();
        self.settings_state()
    }
    pub fn settings_input(&mut self, key: &str) -> Result<String, JsValue> {
        let key = crate::settings::key(key).ok_or_else(|| js_error("unknown settings key"))?;
        let available = self.settings_view_available();
        let minimap = self.minimap_supported();
        let post_ready=self.source_glow_ready();
        let motion_ready=self.source_motion_ready();
        let ambient_ready=self.source_ambient_ready();
        let textures_ready=self.texture_setting_available();let active_half=Some(self.image_quality.half());
        let sharpness_ready=self.sharpness_ready();let sharpness_fixed=self.resolution.fixed_ratio().is_some();
        let shadows_ready=self.shadows_ready();
        let (population,population_gate)=self.population_state();
        let settings = self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?;
        settings.set_textures_ready(textures_ready,active_half);settings.set_sharpness_ready(sharpness_ready,sharpness_fixed);
        settings.set_population(population,population_gate);
        if !self.game.paused || !settings.is_open() {
            return Err(js_error("settings are not open"));
        }
        settings.set_shadow_ready(shadows_ready,self.shadow_quality);
        settings.set_glow_ready(post_ready,self.post_asked);settings.set_motion_ready(motion_ready,self.blur_asked_off);settings.set_ambient_ready(ambient_ready,self.post_request.asked);
        let weather = sop_app::weather_settings::current(&self.session.progress.weather);
        let applied = settings.input(key, self.game.view, available, minimap, weather);
        if let Some(view) = applied.view {
            // Same camera change as the page's V key.
            self.game.view = view;
        }
        // Source settings.ts Weather row -> the one Core Weather (gradual;
        // the paused game holds it until the next simulation step).
        if let Some(choice) = applied.weather {
            sop_app::weather_settings::apply(&mut self.session.progress.weather, choice);
        }
        if applied.audio && !settings.audio().on {
            self.audio.clear();
        }
        if let Some(edit)=applied.population{self.apply_population(edit);}
        self.apply_radio_request();
        self.settings_state()
    }
    /// Keyboard text while the People/Moving cars Other field is focused:
    /// digits, `.` or Czech `,`. Consumed here; it never reaches gameplay.
    pub fn settings_text(&mut self,text:&str)->Result<String,JsValue>{
        if text.len()>8{return Err(js_error("bounded numeric settings text"));}
        let settings=self.settings.as_mut().ok_or_else(||js_error("settings not started"))?;
        if !self.game.paused||!settings.population_entry_active(){return Err(js_error("numeric Other field is not focused"));}
        settings.population_text(text);
        self.settings_state()
    }
    pub fn settings_backspace(&mut self)->Result<String,JsValue>{
        let settings=self.settings.as_mut().ok_or_else(||js_error("settings not started"))?;
        if !self.game.paused||!settings.population_entry_active(){return Err(js_error("numeric Other field is not focused"));}
        settings.population_backspace();
        self.settings_state()
    }
    /// Pointer/touch selects main-page row `index`; an open Other field is
    /// cancelled, never stepped or applied by the selection.
    pub fn settings_pointer(&mut self,index:u32)->Result<String,JsValue>{
        let settings=self.settings.as_mut().ok_or_else(||js_error("settings not started"))?;
        if !self.game.paused||!settings.is_open(){return Err(js_error("settings are not open"));}
        settings.pointer_focus(index as usize);
        self.settings_state()
    }
    /// The Source tab list: `game` (Settings > Game, Weather), `main` or
    /// `sound` (Settings > Sound).
    pub fn settings_page(&mut self, page: &str) -> Result<String, JsValue> {
        let tab = crate::settings::Tab::parse(page).ok_or_else(|| js_error("unknown settings page"))?;
        let settings = self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?;
        if !self.game.paused || !settings.is_open() {
            return Err(js_error("settings are not open"));
        }
        settings.page(tab);
        self.settings_state()
    }
    /// Pointer/touch on a Sound control (`sound`, `radio`, `anc`, `mix.<bus>`)
    /// with its value (`on`/`off`, or the slider's percent).
    pub fn settings_sound(&mut self, row: &str, value: &str) -> Result<String, JsValue> {
        let row = sop_app::sound_settings::Row::parse(row).ok_or_else(|| js_error("unknown sound control"))?;
        if value.len() > 32 {
            return Err(js_error("bounded sound control value"));
        }
        let settings = self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?;
        if !self.game.paused || !settings.is_open() {
            return Err(js_error("settings are not open"));
        }
        if settings.set_sound(row, value) && !settings.audio().on {
            self.audio.clear();
        }
        self.apply_radio_request();
        self.settings_state()
    }
    /// The actual Source Sound > Radio settings policy. Preparation reserves
    /// its codec/old+new credit; edits preflight the live controller before
    /// writing the shared Source preference and notifying that owner once.
    pub fn settings_radio_policy(&mut self, command:&str, index:u8, value:u8)->Result<String,JsValue>{
        use sop_app::persistence::radio_preferences::{Change,Distribution,STATION_IDS};
        let settings=self.settings.as_ref().ok_or_else(||js_error("settings not started"))?;
        if !(self.game.paused&&settings.is_open()&&settings.tab()==crate::settings::Tab::Sound){return Err(js_error("radio policy requires open Sound settings"));}
        let mut store=WebStorage(storage().ok());
        let cache=self.source.as_ref().map(|s|&s.cache);
        match command{
            "prepare"=>self.radio.prepare_policy_ui(cache,&store),
            "allowed" if usize::from(index)<STATION_IDS.len()&&value<=1=>self.radio.edit_policy(cache,Change::Allowed{id:STATION_IDS[usize::from(index)],allowed:value==1},&mut store,&mut math_random),
            "distribution" if value<=1=>self.radio.edit_policy(cache,Change::Distribution(if value==1{Distribution::Audience}else{Distribution::Random}),&mut store,&mut math_random),
            _=>return Err(js_error("invalid radio policy control")),
        }.map_err(js_error)?;
        self.sync_radio_settings();
        let state:serde_json::Value=serde_json::from_str(&self.settings_state()?).map_err(js_error)?;
        serde_json::to_string(&serde_json::json!({"state":state,"e":self.radio.take()})).map_err(js_error)
    }
    /// Pointer/touch on a First-person control (`fov`, `sensitivity`,
    /// `motion`): Source slider oninput / select onchange with its value.
    pub fn settings_first_person(&mut self, row: &str, value: &str) -> Result<String, JsValue> {
        let row = crate::settings::first_person_row(row).ok_or_else(|| js_error("unknown first-person control"))?;
        if value.len() > 32 {
            return Err(js_error("bounded first-person control value"));
        }
        let settings = self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?;
        if !self.game.paused || !settings.is_open() {
            return Err(js_error("settings are not open"));
        }
        settings.set_first_person(row, value);
        self.settings_state()
    }
    /// The platform's `prefers-reduced-motion` (None where not reported),
    /// which Source's "Use device setting" walking camera follows.
    pub fn settings_reduced_motion(&mut self, reduced: Option<bool>) -> Result<(), JsValue> {
        self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?.set_reduced_motion(reduced);
        Ok(())
    }
    /// Shared localized rows plus the applied camera, for the accessible panel.
    /// Existing Source ?post=on|off override; unknown values follow the tier.
    /// A one-visit request never writes or replaces a stored preference.
    pub fn source_post_override(&mut self,value:Option<String>)->Result<(),JsValue>{
        self.post_asked=match value.as_deref(){Some("on")=>Some(true),Some("off")=>Some(false),_=>None};
        let shadows_ready=self.shadows_ready();
        if let Some(settings)=self.settings.as_mut(){settings.set_shadow_ready(shadows_ready,self.shadow_quality);}
        let ready=self.source_glow_ready();
        if let Some(settings)=self.settings.as_mut(){settings.set_glow_ready(ready,self.post_asked);}
        Ok(())
    }
    /// Source ?motionblur=off|full, without changing its stored preference.
    pub fn source_motion_override(&mut self,value:Option<String>){self.blur_asked_off=value.as_deref()==Some("off");self.blur_full=value.as_deref()==Some("full");let ready=self.source_motion_ready();if let Some(settings)=self.settings.as_mut(){settings.set_motion_ready(ready,self.blur_asked_off);}}
    pub fn settings_state(&mut self) -> Result<String, JsValue> {
        let shadows_ready=self.shadows_ready();
        let textures_ready=self.texture_setting_available();let active_half=Some(self.image_quality.half());
        let sharpness_ready=self.sharpness_ready();let sharpness_fixed=self.resolution.fixed_ratio().is_some();
        if let Some(settings)=self.settings.as_mut(){settings.set_textures_ready(textures_ready,active_half);settings.set_sharpness_ready(sharpness_ready,sharpness_fixed);settings.set_shadow_ready(shadows_ready,self.shadow_quality);}
        let ready=self.source_glow_ready();
        if let Some(settings)=self.settings.as_mut(){settings.set_glow_ready(ready,self.post_asked);}
        let ambient_ready=self.source_ambient_ready();
        if let Some(settings)=self.settings.as_mut(){settings.set_ambient_ready(ambient_ready,self.post_request.asked);}
        let motion_ready=self.source_motion_ready();
        if let Some(settings)=self.settings.as_mut(){settings.set_motion_ready(motion_ready,self.blur_asked_off);}
        let (population,population_gate)=self.population_state();
        if let Some(settings)=self.settings.as_mut(){settings.set_population(population,population_gate);}
        let available = self.settings_view_available();
        let minimap = self.minimap_supported();
        let view = self.game.view;
        let output = self.audio.output();
        let settings = self.settings.as_mut().ok_or_else(|| js_error("settings not started"))?;
        let mut state = settings.status(minimap);
        let weather = sop_app::weather_settings::current(&self.session.progress.weather);
        state["items"] = if settings.game_open() {
            // The actual admitted material bank supplies falling rain and snow.
            settings.game_items(weather, self.materials&&self.gpu.as_ref().is_some_and(|g|g.renderer.precipitation_ready()))
        } else {
            settings.items(view, available, minimap, output)
        };
        if let Some(target) = self.gpu.as_ref().and_then(|gpu| gpu.target.as_ref())
            && let Some(rows) = state["items"]["rows"].as_array_mut()
            && let Some(row) = rows.iter_mut().find(|r| r["row"] == "Sharpness") {
            let size = target.extent();
            let scale = row["value"].as_str().unwrap_or_default();
            row["value"] = format!("{scale}  {} × {}", size.width(), size.height()).into();
        }
        state["tabs"] = settings.tabs();
        state["weather"] = self.weather_status();
        // The stored Source sound/mix/anc the page's output graph applies.
        state["audio_prefs"] = serde_json::from_str(&self.audio_preferences()?).map_err(js_error)?;
        state["view"] = serde_json::json!(web_view(view));
        state["view_available"] = serde_json::json!(available);
        state["radio_policy"]=self.radio.policy_view();
        serde_json::to_string(&state).map_err(js_error)
    }

    /// Source map/directions facts for the page: whether N/the map button can
    /// open the map (and a plain reason if not), the directions card rows,
    /// the arrival notice and the Shift assist hint. Readonly except for the
    /// shared card text buffers.
    pub fn navigation_state(&mut self) -> Result<String, JsValue> {
        use sop_app::persistence::preferences::Lang;
        let lang=self.language();let cs=lang==Lang::Cs;
        let reason=self.map_unavailable();
        let text=reason.map(|r|match (r,cs){
            ("unsupported",false)=>"The map and directions aren’t available in this version.",
            ("unsupported",true)=>"Mapa a navigace v této verzi nejsou k dispozici.",
            ("loading",false)=>"The map opens once the streets have loaded.",
            ("loading",true)=>"Mapa se otevře, až se načtou ulice.",
            (_,false)=>"The map can’t open right now.",
            (_,true)=>"Mapu teď nejde otevřít.",
        });
        let generation=self.graphics_generation;let elapsed=self.game.elapsed;
        let Some(d)=self.directions.as_deref_mut() else {
            return serde_json::to_string(&serde_json::json!({"map":{"available":false,"reason":reason,"text":text},"label":if cs{"Mapa a navigace (N)"}else{"Map and directions (N)"}})).map_err(js_error);
        };
        let notice=d.satnav.notice(lang,elapsed);
        let drawn_drive=matches!(d.satnav.drawn(),Some(sop_core::satnav::Way::Drive(_)));
        let ribbon_note=(drawn_drive&&!d.ribbon_ready(generation)).then_some(if cs{"Cestu teď nejde ukázat na silnici. Řiď se pokyny."}else{"The way can’t be shown on the road right now. Follow the directions."});
        let assist=d.lane.hint();
        let card:Vec<&str>=d.satnav.rows(&[],lang).iter().map(String::as_str).collect();
        serde_json::to_string(&serde_json::json!({"map":{"available":reason.is_none(),"reason":reason,"text":text,"open":d.map.active()},
            "label":if cs{"Mapa a navigace (N)"}else{"Map and directions (N)"},
            "card":card,"notice":notice,"ribbon_note":ribbon_note,
            "assist":assist.map(|(limit,intent)|serde_json::json!({"limit":limit,"intent":intent,"text":if cs{format!("Asistent {limit} km/h")}else{format!("Lane assist {limit} km/h")}}))})).map_err(js_error)
    }
    /// Source openMap over the page-owned pause (the page pauses first and
    /// restores its own previous pause when the map closes).
    pub fn map_open(&mut self) -> Result<String, JsValue> {
        if let Some(reason)=self.map_unavailable(){return Err(js_error(reason));}
        if !self.game.paused{return Err(js_error("map opens over a paused game"));}
        if self.settings.as_ref().is_some_and(|s|s.is_open()){return Err(js_error("Settings are open"));}
        let me=if self.game.driving{[self.game.car.x,self.game.car.y]}else{[self.game.walker.x,self.game.walker.y]};
        let source=self.source.as_ref().ok_or_else(||js_error("Source profile absent"))?;
        let city=source.traffic.as_ref().ok_or_else(||js_error("city roads absent"))?;
        let d=self.directions.as_deref_mut().ok_or_else(||js_error("unsupported"))?;
        d.satnav.prepare(&source.index,&city.roads).map_err(|e|js_error(format!("map directions: {e:?}")))?;
        let crate::directions::Directions{map,satnav,..}=d;
        map.open(&source.index,&source.cache,me,satnav.goal()).map_err(js_error)?;
        self.map_state()
    }
    /// Map keys/buttons: `close`, `confirm`, `stop`, `left`/`right`/`up`/`down`,
    /// `zoom_in`/`zoom_out`. Confirm with nothing chosen picks the place under
    /// the middle of the map first (keyboard/controller), as the start map does.
    pub fn map_action(&mut self, action: &str) -> Result<String, JsValue> {
        use crate::directions::Action;
        if action.len()>16{return Err(js_error("bounded map action"));}
        let action:Action=serde_json::from_value(serde_json::Value::String(action.to_owned())).map_err(js_error)?;
        let lang=self.language();
        let source=self.source.as_ref().ok_or_else(||js_error("Source profile absent"))?;
        let city=source.traffic.as_ref().ok_or_else(||js_error("city roads absent"))?;
        let d=self.directions.as_deref_mut().ok_or_else(||js_error("unsupported"))?;
        if !d.map.active(){return Err(js_error("map is closed"));}
        if matches!(action,Action::Confirm)&&d.map.selected().is_none()&&!d.map.pending(){
            d.map.pick_centre(&city.roads,&source.coverage,lang).map_err(js_error)?;
        }else{
            let out=d.map.action(action).map_err(js_error)?;
            if let Some(goal)=out.goal{d.satnav.pick(&source.index,&city.roads,goal).map_err(|e|js_error(format!("map selection: {e:?}")))?;}
            else if out.clear{d.satnav.clear();}
        }
        self.map_state()
    }
    /// A click/tap in the page's map canvas, in its CSS pixels and size. Points
    /// are map metres from the same view the page drew (no world scaling).
    pub fn map_pointer(&mut self, x: f64, y: f64, width: f64, height: f64) -> Result<String, JsValue> {
        let lang=self.language();
        let source=self.source.as_ref().ok_or_else(||js_error("Source profile absent"))?;
        let city=source.traffic.as_ref().ok_or_else(||js_error("city roads absent"))?;
        let d=self.directions.as_deref_mut().ok_or_else(||js_error("unsupported"))?;
        d.map.pointer([x,y],[width,height],&city.roads,&source.coverage,lang).map_err(js_error)?;
        self.map_state()
    }
    /// The open map's view for the page (finishes a pick whose streets
    /// arrived and rebuilds the street picture after a pan/zoom).
    pub fn map_state(&mut self) -> Result<String, JsValue> {
        let lang=self.language();
        let walking=self.game.view==View::Eye&&!self.game.driving;
        let (me,heading)=if self.game.driving{([self.game.car.x,self.game.car.y],self.game.car.h)}else{([self.game.walker.x,self.game.walker.y],self.game.walker.h)};
        let Some(d)=self.directions.as_deref_mut() else {return serde_json::to_string(&serde_json::json!({"open":false})).map_err(js_error);};
        if d.map.active()&&let Some(source)=self.source.as_ref()&&let Some(city)=source.traffic.as_ref(){d.map.update(&city.roads,&source.coverage,lang).map_err(js_error)?;}
        let target=d.satnav.target().is_some();
        serde_json::to_string(&d.map.view(lang,walking,me,heading,target)).map_err(js_error)
    }
    /// The accepted street picture as one JS-owned copy (the page asks only
    /// when `picture.revision` changed).
    pub fn map_segments(&self) -> Result<js_sys::Float32Array, JsValue> {
        self.directions.as_deref().ok_or_else(||js_error("unsupported"))?.map.segments().map_err(js_error)
    }
    /// F / "Find a place" on the open map (Native map search, Source dev.ts
    /// lookup). Its owner is funded first; the page then asks `map_search_job`.
    pub fn map_search_open(&mut self) -> Result<String, JsValue> {
        let source=self.source.as_ref().ok_or_else(||js_error("Source profile absent"))?;
        let d=self.directions.as_deref_mut().ok_or_else(||js_error("unsupported"))?;
        d.map.search_open(&source.cache).map_err(js_error)?;
        self.map_state()
    }
    /// The search field's whole text: ordinary typing, IME commits and paste
    /// all reach the same shared parser (the field bounds it to 256 units).
    pub fn map_search_text(&mut self, value: &str) -> Result<String, JsValue> {
        let d=self.directions.as_deref_mut().ok_or_else(||js_error("unsupported"))?;
        if let Some(search)=d.map.search_mut().filter(|s|s.active()){search.set_query(value).map_err(js_error)?;}
        self.map_state()
    }
    /// Search keys/buttons: `close` (back to the map), `submit` (Enter),
    /// `next`/`previous` (arrows, D-pad). A closed search ignores them.
    /// Enter on an address prepares its funded request for the page to start
    /// (`map_search_address_job`), bounded to this map's actual bounds.
    pub fn map_search_action(&mut self, action: &str) -> Result<String, JsValue> {
        let lang=self.language();
        let source=self.source.as_ref().ok_or_else(||js_error("Source profile absent"))?;
        let city=source.traffic.as_ref().ok_or_else(||js_error("city roads absent"))?;
        let d=self.directions.as_deref_mut().ok_or_else(||js_error("unsupported"))?;
        if let Some(search)=d.map.search_mut().filter(|s|s.active()){
            match action{
                "close"=>search.close(),
                "next"=>search.step(true),
                "previous"=>search.step(false),
                "submit"=>if let crate::place_search::Submission::Picked(i)=search.submit(&source.cache,source.index.bbox_wgs84){d.map.search_choose(i,&city.roads,&source.coverage,lang).map_err(js_error)?;},
                _=>return Err(js_error("bounded place search action")),
            }
        }
        self.map_state()
    }
    /// A result row tapped/clicked: selected on the map, not yet navigated to.
    pub fn map_search_choose(&mut self, index: usize) -> Result<String, JsValue> {
        let lang=self.language();
        let source=self.source.as_ref().ok_or_else(||js_error("Source profile absent"))?;
        let city=source.traffic.as_ref().ok_or_else(||js_error("city roads absent"))?;
        let d=self.directions.as_deref_mut().ok_or_else(||js_error("unsupported"))?;
        if d.map.search_active(){d.map.search_choose(index,&city.roads,&source.coverage,lang).map_err(js_error)?;}
        self.map_state()
    }
    /// The area's names read for this opening (once), funded before it
    /// exists; None when nothing is to be read or the Cache refused it.
    pub fn map_search_job(&mut self) -> Result<Option<crate::place_search::PlaceNamesJob>, JsValue> {
        let (Some(source),Some(d))=(self.source.as_ref(),self.directions.as_deref_mut()) else {return Ok(None);};
        let Some(search)=d.map.search_mut() else {return Ok(None);};
        search.names_job(&source.cache,source.asset_base()).map_err(js_error)
    }
    /// Publish (or, if stale, discard) a finished names read.
    pub fn map_search_finish(&mut self, result: crate::place_search::PlaceNamesResult) -> Result<String, JsValue> {
        if let (Some(source),Some(d))=(self.source.as_ref(),self.directions.as_deref_mut())&&let Some(search)=d.map.search_mut(){search.finish(result,&source.cache);}
        self.map_state()
    }
    /// The address request Enter prepared (once); None when there is none.
    /// The page runs it without holding WebGame across the fetch.
    pub fn map_search_address_job(&mut self) -> Option<crate::place_search::PlaceAddressJob> {
        self.directions.as_deref_mut()?.map.search_mut()?.address_job()
    }
    /// Publish (or, if stale or its search is gone, discard) a finished
    /// address request; either way its loan and request slot end here.
    pub fn map_search_address_finish(&mut self, result: crate::place_search::PlaceAddressResult) -> Result<String, JsValue> {
        if let Some(d)=self.directions.as_deref_mut()&&let Some(search)=d.map.search_mut(){search.finish_address(result);}
        self.map_state()
    }

    pub fn orbit(&mut self, yaw: f64, pitch: f64) -> Result<(), JsValue> {
        if self.metro_active(){return Ok(());}
        if !yaw.is_finite() || !pitch.is_finite() {
            return Err(js_error("nonfinite orbit"));
        }
        self.game.orbit(yaw, pitch);
        Ok(())
    }
    /// An ordinary mouse/touch look by these angles (radians), turned by
    /// Source lookAround's Look sensitivity on foot in first person.
    pub fn look(&mut self, yaw: f64, pitch: f64) -> Result<(), JsValue> {
        if self.metro_active(){return Ok(());}
        if !yaw.is_finite() || !pitch.is_finite() {
            return Err(js_error("nonfinite look"));
        }
        let scale = self.look_scale();
        self.game.orbit(self.game.orbit_yaw + yaw * scale, self.game.orbit_pitch + pitch * scale);
        Ok(())
    }
    /// Page devicePixelRatio for the minimap's crisp panel.
    pub fn set_pixel_ratio(&mut self, ratio: f64) -> Result<(), JsValue> {
        if !ratio.is_finite() || ratio <= 0. {
            return Err(js_error("invalid pixel ratio"));
        }
        self.pixel_ratio = ratio.clamp(0.5, 8.) as f32;
        Ok(())
    }

    /// Same fixed 1/60s Core steps under RAF or accelerated correctness control.
    /// At most eight nominal frames /96 Source-scaled world ticks per call.
    /// A held frame retains its original input/debt; explicit pause discards it.
    pub fn frame(
        &mut self,
        dt: f64,
        throttle: f64,
        steer: f64,
        brake: bool,
        run: bool,
        strafe: bool,
    ) -> Result<(), JsValue> {
        self.frame_batch(dt,throttle,steer,brake,run,strafe,1)
    }
    /// Existing practical batching: at most eight nominal/control frames, one
    /// picture/ActorFlight window; every accepted Source world tick stays1/60s.
    pub fn control_frames(&mut self,count:u32,throttle:f64,steer:f64,brake:bool,run:bool,strafe:bool)->Result<(),JsValue>{
        if !(1..=8).contains(&count){return Err(js_error("bounded nominal frame batch"));}
        self.frame_batch(frame::DT,throttle,steer,brake,run,strafe,count)
    }

    pub fn status(&self) -> Result<String, JsValue> {
        self.snapshot().map_err(js_error)
    }

    /// Accepted fixed steps, excluding every held Source prefix/tail. The
    /// ordinary-control observer can count progress without serializing the
    /// entire city or mistaking a rendered readiness hold for simulation time.
    pub fn completed_steps(&self) -> u64 {
        self.steps
    }
    pub fn completed_control_frames(&self)->u64{self.frame_control.completed()}
    pub fn control_frame_pending(&self)->bool{self.frame_control.pending()}
    pub fn frame_receipt(&self)->Result<String,JsValue>{serde_json::to_string(&self.frame_control.receipt()).map_err(js_error)}

    /// Read-only completion polling for the accelerated ordinary-control host.
    /// JS yields between calls; no mutable Rust host borrow crosses that await.
    pub fn actor_queue_ready(&self)->Result<bool,JsValue>{
        let gpu=self.xr_graphics.as_ref().map(|x|x.gpu.as_ref()).or(self.gpu.as_deref()).ok_or_else(||js_error("graphics recovery in progress"))?;
        gpu.renderer.poll_device_loss().map_err(js_error)?;
        Ok(self.source.as_ref().is_none_or(|s|s.actor_frame_ready()))
    }

    pub fn graphics_lost(&self) -> bool {
        if self.gpu.as_ref().is_some_and(|g|g.shadow_failed.is_some()){return true;}
        self.destroyed_by_host
            || self.xr_graphics.as_ref().map(|x|x.gpu.as_ref()).or(self.gpu.as_deref())
                .is_none_or(|g| g.renderer.device_loss().is_lost())
    }
    pub fn destroy_device(&mut self) -> Result<(), JsValue> {
        self.gpu
            .as_ref()
            .ok_or_else(|| js_error("graphics recovery in progress"))?
            .renderer
            .device
            .destroy();
        // The GL backend does not necessarily emit a device-lost callback for
        // explicit destroy. Record that real host action separately.
        self.destroyed_by_host = true;
        Ok(())
    }
    /// Drop GPU resources before requesting a replacement; retain the exact
    /// Game, collision world, model data and authoritative Source baseline.
    pub async fn recover_graphics(&mut self) -> Result<(), JsValue> {
        self.haptic_impact = 0.;
        self.horn_gameplay.release();
        let initial=if self.materials{let mut query=self.game.clone();let camera=query.camera(&crate::source::View::new(self.source.as_ref(),&self.mvp),0.);let camera=if query.view==View::Overhead{self.overhead_zoom.frame(camera).map_err(js_error)?}else{camera};Some((camera,Self::source_input(&self.session,&query)))}else{None};
        if let Some(old) = self.gpu.take() {
            self.previous_loss_callback = old.renderer.device_loss().is_lost();
            old.renderer.device.destroy();
            drop(old);
        }
        // The ribbon/indicator kits died with that renderer; the CPU Satnav,
        // route values, map and blink phase stay (recovery is not a scene).
        if let Some(d)=self.directions.as_deref_mut(){d.graphics_lost();}
        self.interrupt_control_frame().map_err(js_error)?;
        if let Some(source)=self.source.as_mut(){source.reset_render();source.begin_actor_recovery().map_err(js_error)?;}
        let actor_cold=if self.detailed.is_some()||self.source.is_some()&&!self.materials{Some(self.source.as_ref().ok_or_else(||js_error("Source preparation owner absent"))?.actor_preparation_credit().map_err(js_error)?)}else{None};
        let cold=crate::gpu::Cold::new(self.source.is_some(),self.image_quality,self.source.as_ref().map(|s|&s.cache),self.source.as_ref().map_or(sop_render::shadow_quality::Resources{quality:self.shadow_quality,inputs:sop_render::shadow_quality::Inputs::Absent},|s|s.shadow_resources(self.shadow_quality)),self.backend=="webgl2").map_err(js_error)?;
        let mut next = crate::gpu::BrowserGpu::prepare_world(self.canvas.clone(), &self.mvp, &self.backend,cold,self.materials,self.detailed.as_ref(),self.van.as_ref())
            .await
            .map_err(js_error)?;
        if self.source.is_some(){crate::minimap::check_renderer(&next.renderer).map_err(js_error)?;}
        drop(actor_cold);
        if let Some((camera,input))=initial {
            let source=self.source.as_mut().ok_or_else(||js_error("Source material scope"))?;
            // The job was drained before recovery (host.mjs): decode the
            // canonical pixels again for this renderer only.
            source.reload_materials(self.mvp.tunnel_finishes.as_ref().ok_or_else(||js_error("Source tunnel inputs"))?).await.map_err(js_error)?;
            let bytes=0;
            let police=self.traffic_assets.as_ref().map(|t|source.plan_police_gpu(&t.police,&next.renderer)).transpose().map_err(js_error)?.unwrap_or(0);
            let deferred=self.van.as_ref().map(|v|v.deferred_gpu_bytes(&next.renderer)).transpose().map_err(js_error)?.unwrap_or(0)+self.traffic_assets.as_ref().map_or(0,|t|t.gpu)+police;
            let shadow=next.renderer.shadow_resources();
            let _cold=if deferred==0{source.begin_material_gpu(bytes,shadow)}else{source.begin_material_gpu_deferred(bytes,deferred,shadow)}.map_err(js_error)?;
            let _weather_cold=source.precipitation_preparation_credit().map_err(js_error)?;
            let _ao_noise=if self.ambient_prepared{Some(source.ambient_noise_credit().map_err(js_error)?)}else{None};
            let _volume_cold=if self.mist_mode==sop_render::local_mist::Mode::Volume{Some(source.cache.reserve_temporary_cpu(sop_render::local_mist::PORTABLE_PREPARATION_CPU_BYTES).ok_or_else(||js_error("Source volume recovery CPU credit"))?)}else{None};
            next.prepare_materials(crate::gpu::Materials{pixels:source.materials().as_deref().ok_or_else(||js_error("Source material pixels"))?,mvp:&self.mvp,input,camera,ambient:self.ambient_prepared,volume:self.mist_mode==sop_render::local_mist::Mode::Volume,resolution:self.resolution}).await.map_err(js_error)?;
            drop(_ao_noise);
            drop(_weather_cold);
            source.material_ready(bytes).map_err(js_error)?;
            source.check_atmosphere(&next.renderer).map_err(js_error)?;
            drop(_cold);
            source.release_material_pixels().map_err(js_error)?;
            source.admit_actor_gpu().map_err(js_error)?;
            if let Some(v)=self.van.as_ref(){v.prepare_near(&mut next.renderer,&source.cache).await.map_err(js_error)?;}
            if let Some(t)=self.traffic_assets.as_ref(){let _cold=source.actor_preparation_credit().map_err(js_error)?;let city=source.traffic.as_ref().ok_or_else(||js_error("actual traffic graph owner"))?;t.prepare_gpu(&self.mvp,&mut next.renderer,&city.graph,&source.cache,source.police_air_capacity,source.police_people_capacity).await.map_err(js_error)?;}
            // Same funded kits on the replacement renderer (same presentation
            // loan; fresh cold band). The next generation is the one published below.
            let generation=self.graphics_generation+1;
            if let Some(d)=self.directions.as_deref_mut()&&d.gpu_funded()&&d.prepare_gpu(&source.cache,&mut next.renderer,generation).await.is_err(){d.refuse("prepare");}
        }
        if let Some(source)=self.source.as_mut(){source.actors_ready(&next.renderer).map_err(js_error)?;if self.materials{next.prepare_material_target(self.resolution,&source.cache).await.map_err(js_error)?;}source.restore_pages(&mut next.renderer).await.with_context(||format!("cold/recovery Source target owner {}",next.target_admission_owner())).map_err(js_error)?;}
        if let Some(umbrellas)=self.umbrellas.as_ref(){
            let source=self.source.as_ref().ok_or_else(||js_error("Source umbrella recovery Cache"))?;
            let city=source.traffic.as_ref().ok_or_else(||js_error("Source umbrella recovery cohort"))?;
            let _cold=source.cache.reserve_temporary_cpu(sop_render::umbrellas::PORTABLE_PREPARATION_CPU_BYTES).ok_or_else(||js_error("Source umbrella recovery CPU credit"))?;
            next.renderer.prepare_umbrellas(city.crowd.umbrella_capacity(),1).await.map_err(js_error)?;
            umbrellas.reupload(u32::try_from(city.epoch).map_err(js_error)?,&source.index,&next.renderer).map_err(js_error)?;
        }
        if let Some(spray)=self.spray.as_ref(){
            let source=self.source.as_ref().ok_or_else(||js_error("Source spray recovery Cache"))?;
            let _cold=source.cache.reserve_temporary_cpu(sop_render::spray::PORTABLE_PREPARATION_CPU_BYTES).ok_or_else(||js_error("Source spray recovery CPU credit"))?;
            next.renderer.prepare_spray(1).await.map_err(js_error)?;
            // Same current-view camera used for recovered material uniforms;
            // the preceding accepted lens may belong to another view mode.
            let camera=initial.map(|i|i.0).or(self.last_camera).ok_or_else(||js_error("Source spray recovery camera"))?;
            let input=Self::source_input(&self.session,&self.game);
            let sky=input.sky(camera).map_err(js_error)?;
            let epoch=source.physics.as_ref().and_then(|p|p.owner.as_ref()).map_or(0,|o|o.epoch);
            spray.project(&source.index,epoch,&next.renderer,camera,[next.config.width,next.config.height],&sky).map_err(js_error)?;
        }
        if let Some(volume)=self.volume.as_mut(){
            let source=self.source.as_ref().ok_or_else(||js_error("volume recovery Source owner"))?;
            let epoch=source.physics.as_ref().and_then(|p|p.owner.as_ref()).map_or(0,|o|o.epoch);
            volume.reupload(&source.index,epoch,&next.renderer).map_err(js_error)?;
        }
        // The retained minimap picture is redrawn into the new renderer's
        // masks on the next frame; only the capability is re-read here.
        self.minimap_capable = next.renderer.minimap_status().is_some();
        self.gpu = Some(next);
        self.graphics_generation += 1;
        self.unavailable_frames = 0;
        self.destroyed_by_host = false;
        Ok(())
    }

    pub fn export_source(&self, at: f64) -> Result<String, JsValue> {
        let ground=crate::source::View::new(self.source.as_ref(),&self.mvp);
        let owner=self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_deref());
        let data=if owner.is_some(){self.session.capture_with_owner(&self.mvp,&ground,&self.game,at,owner)}else{self.session.capture(&self.mvp,&ground,&self.game,at)}.map_err(js_error)?;
        let data=self.with_traffic_heat(data).map_err(js_error)?;
        let data=self.with_radio(data).map_err(js_error)?;
        sop_app::persistence::encode(&data).map_err(js_error)
    }
    pub fn import_source(&mut self, raw: &str) -> Result<(), JsValue> {
        if self.traffic_assets.is_some(){return self.publish_traffic_arrival(raw).map_err(js_error);}
        let (mut session,mut game,restored)={let ground=crate::source::View::new(self.source.as_ref(),&self.mvp);if let Some(assets)=self.van.as_ref(){self.session.candidate_restore_with_request(&self.mvp,&ground,&self.game,raw,assets.request())}else{self.session.candidate_restore(&self.mvp,&ground,&self.game,raw).map(|(s,g)|(s,g,None))}}.map_err(js_error)?;
        // Source car.radio of the loaded car, checked before any commit.
        let radio_saved=crate::native_saves_radio::read(session.baseline.as_ref().context("imported Source document").map_err(js_error)?).map_err(js_error)?;
        self.cancel_cycle_command().map_err(js_error)?;
        let ground=crate::source::View::new(self.source.as_ref(),&self.mvp);
        // Construct the genuine Original visual seed before the linear Van
        // adoption changes Game.car; the omitted Original remains undrawn.
        let mut seed=if restored.is_some(){Game::default()}else{game.clone()};seed.refresh_support(&ground);
        let mut detailed=crate::detailed::State::new(&self.mvp,&seed).map_err(js_error)?;
        if let Some(state)=detailed.as_mut(){let camera=seed.camera(&ground,0.);state.update(&self.mvp,&seed,&ground,camera,0.,session.progress.clock.night()).map_err(js_error)?;}
        let mut next_city=None;let mut next_grounds=None;
        let mut physics=if let Some(source)=self.source.as_ref() && let Some(current)=source.physics.as_ref(){
            if let Some(old)=source.traffic.as_ref(){
                if old.held||old.take.active()||old.cycle_take.active(){return Err(js_error("Source load waits for the actual Traffic/driver phase"));}
                let epoch=current.epoch.checked_add(1).context("actual candidate epoch overflow").map_err(js_error)?;
                let mut city=crate::traffic::City::new(&source.cache,&source.index,&source.coverage,epoch,old.population()).map_err(js_error)?;
                old.roads.seed_candidate(&source.index,&mut city.roads).map_err(js_error)?;
                let assets=self.traffic_assets.as_ref().ok_or_else(||js_error("actual Traffic CPU resources absent"))?;
                city.view=Some(Box::new(assets.view(&self.mvp,&source.cache).map_err(js_error)?));
                let signals=std::sync::Arc::new(sop_world::signals::Source::decode(source.index.clone(),&assets.signals,&city.graph).map_err(js_error)?);
                city.runtime.traffic.install_signals(signals,&source.index).map_err(js_error)?;
                city.wanted=crate::police::Law::cold(&city.graph,session.baseline.as_ref().context("actual imported Source document").map_err(js_error)?.field_value(&["heat"]).map_err(js_error)?.and_then(|v|v.as_f64()).context("actual saved heat").map_err(js_error)?).map_err(js_error)?;
                city.at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
                let candidate=current.reset_in_city(&source.cache,source.index.clone(),&source.coverage,&mut game,&ground,restored,self.van.as_ref(),&self.mvp,Some((&city.graph,&city.ids))).map_err(js_error)?;
                if game.car.two_wheel().is_some()&&game.driving{city.carried.carry(game.car.courier);}
                next_grounds=Some(crate::source::grounds::State::new(&source.cache,&source.index,epoch,source.order.as_ref()).map_err(js_error)?);next_city=Some(city);Some(candidate)
            }else{Some(current.reset(&source.cache,source.index.clone(),&source.coverage,&mut game,&ground,restored,self.van.as_ref(),&self.mvp).map_err(js_error)?)}
        }else{if restored.is_some(){return Err(js_error("saved road car requires its real Source Scene"));}None};
        if let Some(owner)=physics.as_mut().and_then(|p|p.owner.as_mut()){
            let mut query=game.clone();let camera=query.camera(&ground,0.);
            let gpu=self.gpu.as_ref().ok_or_else(||js_error("Van actual draw owner unavailable"))?;
            let assets=self.van.as_ref().ok_or_else(||js_error("Van actual Source catalogue unavailable"))?;
            owner.picture(assets,&game,&ground,camera,gpu.config.width as f32/gpu.config.height as f32,session.progress.clock.night()).map_err(js_error)?;
            if let Some(state)=detailed.as_mut(){state.update_with_owner(&self.mvp,&game,&ground,camera,0.,session.progress.clock.night(),Some((owner,assets))).map_err(js_error)?;}
        }
        if let Some(city)=next_city.as_mut(){
            let old=self.source.as_mut().and_then(|s|s.traffic.as_mut()).expect("actual old Traffic owner checked");
            city.pictures=old.pictures.take();if let Some(p)=city.pictures.as_mut(){p.reset_scene();}
        }
        // All candidate checks above are complete. Reset only the actual new
        // city namespace; failed/cancelled imports and GPU recovery retain it.
        if let Some(gpu)=self.gpu.as_mut(){gpu.renderer.reset_city_car_scene();gpu.renderer.clear_buses();}
        if let Some(areas)=self.car_areas.as_mut(){areas.reset_scene();}
        if let Some(umbrellas)=self.umbrellas.as_mut(){umbrellas.clear();}
        if let Some(spray)=self.spray.as_mut(){spray.clear();}
        if let Some(mist)=self.mist.as_mut(){mist.clear();}
        if let Some(volume)=self.volume.as_mut(){volume.clear();}
        if let Some(gpu)=&self.gpu{gpu.renderer.clear_umbrellas();gpu.renderer.clear_spray();}
        session.base_car=physics.as_ref().and_then(|p|p.owner.as_ref()).map(|o|(o.epoch,o.player.city_id()));
        self.session=session;self.game=game;self.detailed=detailed;self.post_picture.clear();
        if let Some(source)=self.source.as_mut(){if physics.is_some(){source.cancel();}source.physics=physics;if let Some(city)=next_city{source.traffic=Some(city);source.grounds=next_grounds;}source.reset_recovery_after_scene();}
        if let Some(x)=self.xr_graphics.as_mut(){
            // Source saves replace gameplay, not the live headset/eye owner.
            self.game.view=View::Eye;x.seat_turn=0.;x.driving=self.game.driving;
            x.foot_heading=self.game.walker.h-x.head_heading;
            x.anchor_heading=if x.driving{self.game.car.h-x.head_heading}else{x.foot_heading};
        }
        self.accumulator = 0.;self.frame_control.reset();
        self.pad.focus_lost();
        self.haptic_impact = 0.;
        self.horn_gameplay.release();
        self.jump_pending = false;
        self.touch = Default::default();
        // A loaded game is a new scene for the eye lens and the minimap.
        self.eye.reset();
        self.cockpit.reset();
        // New scene: new event epoch/car lifetimes; the old car's graph and
        // pending one-shots are discarded (native Sound::begin_epoch).
        self.audio.begin_epoch();
        self.radio_scene(radio_saved);
        if let Some(source)=self.source.as_mut(){source.weather_reset().map_err(js_error)?;}
        self.audio_throttle = 0.;
        if let Some(map) = self.minimap.as_mut() {
            map.reset_scene();
        }
        if let (Some(d),Some(source))=(self.directions.as_deref_mut(),self.source.as_ref()){d.reset_scene(&source.index);}
        Ok(())
    }
    pub fn save_slot(&mut self, slot: &str, at: f64) -> Result<String, JsValue> {
        slot_key(slot).map_err(js_error)?;
        let store = storage().map_err(js_error)?;
        let key = sop_app::persistence::key(slot);
        if let Some(old) = store.get_item(&key)?
            && !matches!(
                sop_app::persistence::check(&old, &self.mvp.world.index.area),
                sop_app::persistence::Check::Ok(_)
            )
        {
            return Err(js_error(
                "existing slot is unreadable or belongs to another area; original retained",
            ));
        }
        let data = self
            .session
            .capture_with_owner(&self.mvp, &crate::source::View::new(self.source.as_ref(),&self.mvp), &self.game, at,self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_deref()))
            .map_err(js_error)?;
        let data=self.with_traffic_heat(data).map_err(js_error)?;
        let data=self.with_radio(data).map_err(js_error)?;
        let raw = sop_app::persistence::encode(&data).map_err(js_error)?;
        store.set_item(&key, &raw)?; // Quota/permission errors leave the old value intact.
        self.session.base_car=self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref()).map(|o|(o.epoch,o.player.city_id()));
        self.session.baseline = Some(std::sync::Arc::new(data));self.session.constructor_choice=None;
        Ok(raw)
    }
    pub fn load_slot(&mut self, slot: &str) -> Result<(), JsValue> {
        slot_key(slot).map_err(js_error)?;
        let raw = storage()
            .map_err(js_error)?
            .get_item(&sop_app::persistence::key(slot))?
            .ok_or_else(|| js_error("save slot not found"))?;
        self.import_source(&raw)
    }
}

#[derive(Default)]
struct ColdEffects{ao:Option<String>,mist:sop_render::local_mist::Mode,start:Option<String>}
impl ColdEffects{fn new(ao:Option<String>,mist:Option<String>)->Self{Self{ao,start:None,mist:if mist.as_deref()==Some("volume"){sop_render::local_mist::Mode::Volume}else{sop_render::local_mist::Mode::Sheets}}}}

fn slot_key(slot: &str) -> Result<()> {
    ensure!(
        slot == "auto"
            || slot.strip_prefix("hand:").is_some_and(|s| !s.is_empty()
                && s.len() <= 20
                && s.bytes().all(|c| c.is_ascii_digit())),
        "invalid Source slot"
    );
    Ok(())
}
fn storage() -> Result<web_sys::Storage> {
    web_sys::window()
        .context("no browser window")?
        .local_storage()
        .map_err(|e| anyhow::anyhow!("browser storage: {e:?}"))?
        .context("browser storage unavailable")
}
/// Source localStorage preference access. Every failure is caught by the
/// shared preference reader/writer exactly as Source's try blocks are.
pub(crate) struct WebStorage(pub(crate) Option<web_sys::Storage>);
impl WebStorage {
    fn get(&self) -> Result<&web_sys::Storage, String> {
        self.0.as_ref().ok_or_else(|| "browser storage unavailable".into())
    }
    /// Keep the browser-owned JS string in JS until BOTH UTF-16 and UTF-8
    /// bounds are proven. Storage::get_item would eagerly copy it to Wasm.
    fn bounded_radio_item(&self,key:&str,limit:usize)->std::result::Result<Option<String>,crate::radio::PolicyReadError>{
        use crate::radio::PolicyReadError::{Limit,Unavailable};
        let storage=self.get().map_err(|_|Unavailable)?;
        let get=js_sys::Reflect::get(storage.as_ref(),&JsValue::from_str("getItem")).map_err(|_|Unavailable)?.dyn_into::<js_sys::Function>().map_err(|_|Unavailable)?;
        let value=get.call1(storage.as_ref(),&JsValue::from_str(key)).map_err(|_|Unavailable)?;
        if value.is_null()||value.is_undefined(){return Ok(None);}
        let text=value.dyn_into::<js_sys::JsString>().map_err(|_|Unavailable)?;
        let length=text.length();
        if length as usize>limit{return Err(Limit);}
        let(mut i,mut bytes)=(0,0usize);
        while i<length{
            let unit=text.char_code_at(i)as u16;i+=1;
            bytes+=match unit{
                0..=0x7f=>1,0x80..=0x7ff=>2,
                0xd800..=0xdbff=>{if i==length||!(0xdc00..=0xdfff).contains(&(text.char_code_at(i)as u16)){return Err(Limit);}i+=1;4},
                0xdc00..=0xdfff=>return Err(Limit),_=>3,
            };
            if bytes>limit{return Err(Limit);}
        }
        Ok(Some(String::from(text)))
    }
}
impl crate::radio::PolicyStorage for WebStorage{
    fn read_radio_policy(&self)->std::result::Result<Option<String>,crate::radio::PolicyReadError>{self.bounded_radio_item(sop_app::persistence::radio_preferences::KEY,sop_app::persistence::radio_preferences::MAX_BYTES)}
}
fn storage_error(e: JsValue) -> String {
    format!("browser storage: {e:?}")
}
impl sop_app::persistence::Storage for WebStorage {
    type Error = String;
    fn length(&self) -> Result<usize, String> {
        Ok(self.get()?.length().map_err(storage_error)? as usize)
    }
    fn key(&self, index: usize) -> Result<Option<String>, String> {
        let index = u32::try_from(index).map_err(|e| e.to_string())?;
        self.get()?.key(index).map_err(storage_error)
    }
    fn get_item(&self, key: &str) -> Result<Option<String>, String> {
        if matches!(key,"radio"|"radio-preferences"){
            return self.bounded_radio_item(key,if key=="radio"{8}else{sop_app::persistence::radio_preferences::MAX_BYTES}).map_err(|e|format!("bounded radio storage: {e:?}"));
        }
        self.get()?.get_item(key).map_err(storage_error)
    }
    fn set_item(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.get()?.set_item(key, value).map_err(storage_error)
    }
    fn remove_item(&mut self, key: &str) -> Result<(), String> {
        self.get()?.remove_item(key).map_err(storage_error)
    }
}
/// Source radio station draws: the page's Math.random, as Source
/// selectStation; never the gameplay stream.
fn math_random() -> sop_app::sound::radio::UnitRandom {
    sop_app::sound::radio::UnitRandom::new(js_sys::Math::random()).expect("Math.random is in [0, 1)")
}
/// The page's camera names (host.mjs `views`).
fn web_view(view: View) -> &'static str {
    match view {
        View::Third => "third",
        View::Eye => "eye",
        View::Overhead => "overhead",
    }
}

impl WebGame {
    fn cancel_cycle_command(&mut self)->Result<()>{
        ensure!(self.source.as_ref().and_then(|s|s.physics.as_ref()).is_none_or(|p|p.credit_ready()),"Source command awaits capturing-worker Scene credit");
        if let Some(source)=self.source.as_mut()&&let Some(city)=source.traffic.as_mut(){city.cancel_cycle_command(&source.physics.as_ref().context("same cycle command Scene")?.scene)?;}
        Ok(())
    }

    async fn prepare(
        canvas: web_sys::HtmlCanvasElement,
        data: String,
        assets: String,
        backend: String,
        session: crate::session::Session,
        profile:Profile,
        effects:ColdEffects,
    ) -> Result<Self> {
        let mist_mode=effects.mist;
        let streamed=profile!=Profile::Base;
        let image_quality=crate::textures::at_start(streamed);
        let materials=matches!(profile,Profile::Materials|Profile::Detailed|Profile::Rapier{materials:true,..}|Profile::Van|Profile::Ordinary|Profile::Formed(_)|Profile::Bus(_)|Profile::Traffic);
        ensure!(materials||mist_mode==sop_render::local_mist::Mode::Sheets,"Mist volumes require the Source weather material owner");
        let shadow_quality=if materials{crate::shadows::initial()?}else{Default::default()};
        let post_request=if materials{crate::post::Request::from_source(&WebStorage(storage().ok()),effects.ao.as_deref())}else{Default::default()};
        let start=effects.start;
        drop(effects.ao);
        let physics=matches!(profile,Profile::Rapier{..}|Profile::Van|Profile::Ordinary|Profile::Formed(_)|Profile::Bus(_)|Profile::Traffic);
        let foreground=if matches!(profile,Profile::Detailed|Profile::Rapier{detailed:true,..}|Profile::Van|Profile::Ordinary|Profile::Formed(_)|Profile::Bus(_)|Profile::Traffic){sop_app::mvp::ForegroundRequest::Detailed{character:0}}else{sop_app::mvp::ForegroundRequest::PortableCanonical};
        let assets=FetchAssets(assets);
        let (mut source,mvp)=if streamed {
            let (s,m)=crate::source::State::load(data,&assets,materials,foreground,physics,start.as_deref()).await?;(Some(s),m)
        }else{(None,sop_app::mvp::load(&FetchAssets(data), &assets).await?)};
        // The renderer below creates the shared minimap's retained buffers and
        // masks; prepay them and one Queue staging of its buffers (the masks
        // are render targets, never Queue copies) in the same Source GPU
        // admission before it exists. Base keeps the explicit minimap gate.
        if let Some(state)=source.as_mut(){
            state.charge_presentation_gpu(usize::try_from(sop_render::minimap::GPU_BYTES)?,usize::try_from(sop_render::minimap::QUEUE_BYTES)?,"Source renderer minimap")?;
            if materials{let bytes=usize::try_from(sop_render::precipitation::GPU_BUFFER_BYTES+sop_render::precipitation::GPU_TEXTURE_BYTES)?;state.charge_presentation_gpu(bytes,bytes,"Source rain snow buffers cover and Queue")?;}
            if materials{state.charge_presentation_gpu(usize::try_from(sop_render::source_post::GLOW_GPU_BYTES)?,usize::try_from(sop_render::source_post::GLOW_QUEUE_BYTES)?,"Source glow uniform and rendered-frame Queue")?;}
            if materials&&post_request.level>0{state.charge_presentation_gpu(usize::try_from(sop_render::source_post::AMBIENT_GPU_BYTES)?,usize::try_from(sop_render::source_post::AMBIENT_QUEUE_BYTES)?,"Source AO uniform/noise/frame Queue")?;}
        }
        if mist_mode==sop_render::local_mist::Mode::Volume{
            source.as_mut().context("volume Source Cache")?.enable_weather_volume()?;
            source.as_mut().context("volume Source Cache")?.charge_presentation_gpu(usize::try_from(sop_render::local_mist::GPU_RETAINED_BYTES)?,usize::try_from(sop_render::local_mist::GPU_ALLOWANCE_BYTES-sop_render::local_mist::GPU_RETAINED_BYTES)?,"Source complete local mist current/candidate/cold Queue")?;
        }
        let car_areas=if materials&&mvp.detailed_avatar.is_some()&&profile!=Profile::Traffic{let state=source.as_ref().context("foreground car areas Source owner")?;Some(crate::car_environment::Owner::prepare(&state.cache,&state.index,state.asset_base()).await?)}else{None};
        let road_request=match profile{Profile::Van=>Some(crate::van::Request::Van),Profile::Ordinary=>Some(crate::van::Request::Ordinary),Profile::Traffic=>Some(crate::van::Request::Traffic),Profile::Formed(request)|Profile::Bus(request)=>Some(request),_=>None};
        let mut van=if let Some(request)=road_request{let state=source.as_mut().context("saved road Source scope")?;let data=crate::van::Assets::prepare(&state.cache,&mvp,&assets,request).await?;state.add_actor_gpu(data.gpu_bytes(),data.queue_free_gpu_bytes(),"saved road actual")?;state.install_bus_family(data.bus_family())?;Some(data)}else{None};
        let traffic_assets=if profile==Profile::Traffic{
            // Canonical Source graphics preferences are read ONCE here, before
            // any traffic bank or City exists; later Cities copy their old one.
            let population=crate::traffic::Population::at_start(&sop_app::persistence::graphics::GraphicsPrefs::load(&WebStorage(storage().ok())))?;
            let state=source.as_mut().context("actual traffic Source owner")?;
            let prepared=crate::traffic::assets::Assets::prepare(&state.cache,&mvp,&assets,state.asset_base(),&state.index,population).await?;
            state.add_actor_gpu(prepared.gpu,0,"actual traffic driver/cycle/person banks")?;Some(prepared)
        }else{None};
        if let (Some(roads),Some(traffic))=(van.as_mut(),traffic_assets.as_ref()){roads.bind_police(&traffic.police,&mvp.world.index)?;}
        let mut game=Game::default();
        if let Some(state)=source.as_ref(){
            [game.walker.x,game.walker.y]=state.initial_point;
            game.car=sop_core::driving::Car::new(game.walker.x-1.7,game.walker.y+5.,game.walker.h);
        }
        game.refresh_support(mvp.world.as_ref());
        ensure!(game.step_ready(mvp.world.as_ref(),1./60.),"initial browser collision support absent");
        if let Some(traffic)=traffic_assets.as_ref(){source.as_mut().context("actual traffic Source owner")?.enable_traffic(&mvp,&game,traffic).await?;}
        let(umbrellas,mut umbrella_renderer_cpu)=if let Some(state)=source.as_mut()&&let Some(city)=state.traffic.as_ref(){
            let capacity=city.crowd.umbrella_capacity();
            ensure!(capacity>0&&capacity<=sop_render::umbrellas::MAX_CAPACITY,"actual complete Source umbrella capacity");
            state.charge_presentation_gpu(capacity*160+sop_world::models::umbrellas::GEOMETRY_BYTES,capacity*80,"Source umbrella current/candidate/Queue")?;
            let memory=state.cache.reserve_temporary_cpu(sop_render::umbrellas::retained_cpu_bytes(capacity)+sop_render::umbrellas::PORTABLE_PREPARATION_CPU_BYTES).context("Source umbrella renderer construction CPU credit")?;
            (Some(crate::umbrella_picture::State::new(&state.cache,capacity)?),Some(memory))
        }else{(None,None)};
        if materials{
            source.as_mut().context("Source spray Cache owner")?.charge_presentation_gpu(usize::try_from(sop_render::spray::BUFFER_BYTES)?,usize::try_from(sop_render::spray::GPU_ALLOWANCE_BYTES-sop_render::spray::BUFFER_BYTES)?,"Source spray retained/current/candidate/Queue")?;
        }
        let(mut spray,mut spray_renderer_cpu)=(None,None);
        // Source directions exist only with the City's actual roads. Their
        // ribbon/indicator GPU and headers are prepaid after every existing
        // family; a refusal leaves the feature explained as unavailable.
        let mut directions=if let Some(state)=source.as_mut()&&state.traffic.is_some(){
            let mut d=Box::new(crate::directions::Directions::new(&state.cache)?);
            let cpu=state.cache.reserve_temporary_cpu(crate::directions::RETAINED_CPU);
            let charged=cpu.is_some()&&state.charge_presentation_gpu(usize::try_from(crate::directions::GPU_RESIDENT)?,usize::try_from(crate::directions::GPU_QUEUE)?,"Source Satnav ribbon, indicators and one Queue window").is_ok();
            d.fund(if charged{cpu}else{None});
            Some(d)
        }else{None};
        let mut detailed=crate::detailed::State::new(&mvp,&game)?;
        if let Some(state)=detailed.as_mut(){let camera=game.camera(mvp.world.as_ref(),0.);state.update(&mvp,&game,mvp.world.as_ref(),camera,0.,session.progress.clock.night())?;}
        let actor_cold=if detailed.is_some()||source.is_some()&&!materials{Some(source.as_ref().context("Source preparation owner absent")?.actor_preparation_credit()?)}else{None};
        let resolution=if materials{crate::resolution::initial()?}else{sop_render::render_resolution::Resolution::new(2.,None)?};
        let cold=crate::gpu::Cold::new(streamed,image_quality,source.as_ref().map(|s|&s.cache),sop_render::shadow_quality::Resources{quality:shadow_quality,inputs:sop_render::shadow_quality::Inputs::Absent},backend=="webgl2")?;
        let mut gpu = crate::gpu::BrowserGpu::prepare_world(canvas.clone(), &mvp, &backend,cold,materials,detailed.as_ref(),van.as_ref()).await?;
        if streamed{crate::minimap::check_renderer(&gpu.renderer)?;}
        drop(actor_cold);
        let mut volume_renderer_cpu=None;
        if materials {
            let state=source.as_mut().context("Source material scope")?;
            state.load_materials(&assets,mvp.tunnel_finishes.as_ref().context("Source tunnel inputs")?).await?;
            let bytes=0;
            let police=traffic_assets.as_ref().map(|t|state.plan_police_gpu(&t.police,&gpu.renderer)).transpose()?.unwrap_or(0);
            let deferred=van.as_ref().map(|v|v.deferred_gpu_bytes(&gpu.renderer)).transpose()?.unwrap_or(0)+traffic_assets.as_ref().map_or(0,|t|t.gpu)+police;
            let shadow=gpu.renderer.shadow_resources();
            let _cold=if deferred==0{state.begin_material_gpu(bytes,shadow)}else{state.begin_material_gpu_deferred(bytes,deferred,shadow)}?;
            let mut query=game.clone();query.refresh_support(mvp.world.as_ref());
            let camera=query.camera(mvp.world.as_ref(),0.);
            let input=Self::source_input(&session,&query);
            let _weather_cold=state.precipitation_preparation_credit()?;
            let _ao_noise=if post_request.level>0{Some(state.ambient_noise_credit()?)}else{None};
            if mist_mode==sop_render::local_mist::Mode::Volume{
                volume_renderer_cpu=Some(state.cache.reserve_temporary_cpu(sop_render::local_mist::RETAINED_CPU_BYTES+sop_render::local_mist::PORTABLE_PREPARATION_CPU_BYTES).context("Source volume renderer cold CPU credit")?);
            }
            gpu.prepare_materials(crate::gpu::Materials{pixels:state.materials().as_deref().context("Source material pixels")?,mvp:&mvp,input,camera,ambient:post_request.level>0,volume:mist_mode==sop_render::local_mist::Mode::Volume,resolution}).await?;
            if let Some(loan)=volume_renderer_cpu.as_mut(){loan.shrink_to(sop_render::local_mist::RETAINED_CPU_BYTES)?;}
            drop(_ao_noise);
            drop(_weather_cold);
            state.material_ready(bytes)?;
            state.check_atmosphere(&gpu.renderer)?;
            drop(_cold);
            // Acknowledged on the device: no CPU copy beside the textures.
            state.release_material_pixels()?;
            state.admit_actor_gpu()?;
            if let Some(v)=van.as_ref(){v.prepare_near(&mut gpu.renderer,&state.cache).await?;}
            if let Some(t)=traffic_assets.as_ref(){let _cold=state.actor_preparation_credit()?;let city=state.traffic.as_ref().context("actual traffic graph owner")?;t.prepare_gpu(&mvp,&mut gpu.renderer,&city.graph,&state.cache,state.police_air_capacity,state.police_people_capacity).await?;}
            if let Some(d)=directions.as_deref_mut()&&d.gpu_funded()&&d.prepare_gpu(&state.cache,&mut gpu.renderer,1).await.is_err(){d.refuse("prepare");}
        }
        // Initial page is small and uses the same bounded upload batches. Yield
        // to the browser between them; no Game is published without real floor.
        if let Some(s)=source.as_mut(){s.actors_ready(&gpu.renderer)?;if materials{gpu.prepare_material_target(resolution,&s.cache).await?;}s.restore_pages(&mut gpu.renderer).await.with_context(||format!("cold Source target owner {}",gpu.target_admission_owner()))?;}
        let avatar = mvp.avatar.evaluator();
        let car = mvp.car.evaluator();
        // Paid from the same Source cache before any picture storage exists;
        // the loan lives exactly as long as that storage (also across Source
        // loads and GPU recovery, which keep the CPU picture).
        let minimap = match source.as_ref() {
            Some(state) => Some(crate::minimap::Minimap::new(&state.cache)?),
            None => None,
        };
        if umbrellas.is_some(){
            let capacity=source.as_ref().and_then(|s|s.traffic.as_ref()).context("Source umbrella actual cohort")?.crowd.umbrella_capacity();
            gpu.renderer.prepare_umbrellas(capacity,1).await?;
            umbrella_renderer_cpu.as_mut().context("Source umbrella renderer CPU owner")?.shrink_to(sop_render::umbrellas::retained_cpu_bytes(capacity))?;
        }
        if materials{
            // No spray CPU allocation/cold shader overlap with decoded materials.
            // Full GPU admission above still precedes every renderer allocation.
            let state=source.as_ref().context("Source spray actual Cache")?;
            let mut memory=state.cache.reserve_temporary_cpu(sop_render::spray::RETAINED_CPU_BYTES+sop_render::spray::PORTABLE_PREPARATION_CPU_BYTES).context("Source spray renderer construction CPU credit")?;
            let current=crate::spray::State::new(&state.cache)?;
            gpu.renderer.prepare_spray(1).await?;
            memory.shrink_to(sop_render::spray::RETAINED_CPU_BYTES)?;
            spray=Some(current);spray_renderer_cpu=Some(memory);
        }
        let volume=if mist_mode==sop_render::local_mist::Mode::Volume{Some(crate::mist_volume::State::new(&source.as_ref().context("volume actual Cache")?.cache)?)}else{None};
        let mist=if materials{Some(crate::mist::State::new(&source.as_ref().context("Source mist actual Cache")?.cache)?)}else{None};
        let minimap_capable = gpu.renderer.minimap_status().is_some();
        Ok(Self {
            gpu: Some(gpu),
            canvas,
            graphics_generation: 1,
            destroyed_by_host: false,
            previous_loss_callback: false,
            mvp,
            source,
            materials,shadow_quality,post_asked:None,post_request,ambient_prepared:materials&&post_request.level>0,blur_asked_off:false,blur_full:false,post_picture:Default::default(),car_areas,umbrellas,umbrella_renderer_cpu,spray,spray_renderer_cpu,mist,volume,mist_mode,volume_renderer_cpu,detailed,van,traffic_assets,material_draws:None,
            game,
            avatar,
            car,
            accumulator: 0.,frame_control:Default::default(),
            frames: 0,
            steps: 0,
            backend,
            unavailable_frames: 0,
            session,
            audio: crate::audio::Audio::default(),
            audio_block: None,
            radio: Default::default(),
            audio_world: None,
            audio_throttle: 0.,
            haptic_impact: 0.,
            horn_gameplay: Default::default(),
            pad: sop_app::gamepad::State::default(),
            jump_pending: false,
            touch: Default::default(),
            overhead_zoom: Default::default(),
            last_camera: None,
            xr_graphics: None,
            settings: None,
            controls_help: None,
            eye: Default::default(),
            cockpit: Default::default(),
            minimap,
            minimap_capable,
            pixel_ratio: 1.,directions,resolution,image_quality,
        })
    }
    fn language(&self) -> sop_app::persistence::preferences::Lang {
        self.settings.as_ref().map_or(sop_app::persistence::preferences::Lang::En, |s| s.language())
    }
    /// Why N / the map button cannot open the map now (None: it can).
    /// `unsupported`: this view has no city streets to route on; `loading`:
    /// the city's streets/people are still arriving; `busy`: graphics,
    /// headset or a Source load/arrival hold the game.
    fn map_unavailable(&self) -> Option<&'static str> {
        let Some(city)=self.directions.as_ref().and(self.source.as_ref()).and_then(|s|s.traffic.as_ref()) else {return Some("unsupported");};
        if self.arriving()||!city.ready(){return Some("loading");}
        if self.graphics_lost()||self.xr_graphics.is_some()||city.held{return Some("busy");}
        None
    }
    /// A minimap is drawn: the streamed Source world (its streets) and the
    /// renderer's minimap capability. Otherwise the Settings row is a gate.
    fn minimap_supported(&self) -> bool {
        self.minimap.is_some() && self.minimap_capable
    }
    /// Source minimapOn(); on (Source default) before preferences are read.
    fn minimap_on(&self) -> bool {
        self.settings.as_ref().is_none_or(|s| s.minimap())
    }
    /// Source lookAround scale: Look sensitivity on foot in first person.
    fn look_scale(&self) -> f64 {
        let eye_on_foot = self.game.view == View::Eye && !self.game.driving;
        self.settings.as_ref().map_or(1., |s| {
            sop_app::first_person::look_scale(s.first_person(), eye_on_foot)
        })
    }

    /// An immersive session owns the eye camera; Settings cannot change it.
    fn settings_view_available(&self) -> bool {
        self.xr_graphics.is_none()
    }

    /// Read-only Weather producer/selector facts; never advances anything.
    fn weather_status(&self)->serde_json::Value {
        let session=&self.session;let w=&session.progress.weather;
        serde_json::json!({"choice":sop_app::weather_settings::current(w).id(),"kind":w.kind(),"fixed":w.fixed,"live":w.live,
            "next_at":w.next_at(),"last_at":w.last_at(),"flash_age":w.flash_age(),"lightning_draws":session.lightning_draws,
            "producer":"session.fixed_step","selector":"settings.game.weather",
            // Live following begins only on a Source start screen; this host has none, so no report request exists.
            "live_reports":"unavailable_without_start_screen",
            // Same conditions drive the admitted rain/snow bank; other weather families remain separate readiness gates.
            "precipitation_drawn":self.material_draws.as_ref().is_some_and(|d|d.rain_instances+d.snow_instances>0),
            "precipitation":self.source.as_ref().filter(|_|self.materials).map(|s|s.weather.status(self.material_draws.as_ref(),self.gpu.as_ref().is_some_and(|g|g.renderer.precipitation_ready())))})
    }
    /// Source save `car.radio`: only the actual station the radio owner wrote
    /// for the occupied car lifetime; otherwise the captured value stays.
    fn with_radio(&self,data:sop_app::persistence::SaveData)->Result<sop_app::persistence::SaveData>{
        if !self.game.driving||self.game.car.two_wheel().is_some(){return Ok(data);}
        crate::native_saves_radio::capture(data,self.radio.written(self.radio_car_key()))
    }
    /// A committed load/arrival: old car lifetimes end; the restored car's
    /// Source car.radio seeds its station when the radio owner meets it.
    pub(crate) fn radio_scene(&mut self,saved:crate::native_saves_radio::Remembered){
        self.radio.begin_epoch();
        if self.game.driving{let key=self.radio_car_key();self.radio.restore(key,saved.source_value());}
    }
    /// The occupied car lifetime key (the same key the frame's Sound.update uses).
    fn radio_car_key(&self)->crate::radio::CarKey{
        use sop_app::road_motion::Key;
        let actor=self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref()).and_then(|o|o.player.city_id()).map_or(Key::Foreground,Key::City);
        crate::radio::CarKey{epoch:self.source.as_ref().and_then(|s|s.physics.as_ref()).map_or(self.audio.hatch_key(),|p|p.epoch),actor}
    }
    fn visit_radio_cars<'a>(&'a self,visit:&mut impl FnMut(crate::radio::CarKey,&'a sop_core::driving::Car)){
        use sop_app::road_motion::Key;
        let epoch=self.radio_car_key().epoch;
        let owner=self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref());
        if let Some(owner)=owner{
            if owner.player.original_present(){visit(crate::radio::CarKey{epoch,actor:Key::Foreground},owner.player.original_storage(&self.game).0);}
            if let Some(id)=owner.player.city_id()&&let Some((car,_))=owner.player.body(&self.game,Key::City(id)){visit(crate::radio::CarKey{epoch,actor:Key::City(id)},car);}
            for body in owner.motion.loose(){visit(crate::radio::CarKey{epoch,actor:Key::City(body.vehicle().id())},&body.vehicle().car);}
        }else{visit(crate::radio::CarKey{epoch,actor:Key::Foreground},&self.game.car);}
        if let Some(city)=self.source.as_ref().and_then(|s|s.traffic.as_ref()){
            for agent in city.runtime.traffic.agents(){let v=agent.vehicle();visit(crate::radio::CarKey{epoch,actor:Key::City(v.id())},&v.car);}
        }
    }
    fn radio_car(&self,key:crate::radio::CarKey)->Option<&sop_core::driving::Car>{let mut out=None;self.visit_radio_cars(&mut|k,c|if k==key{out=Some(c)});out}
    /// Source main.ts warm across all actual Original/controlled/loose/Traffic
    /// owners. Linger resolves its own epoch/full ID, never the current car.
    fn radio_near(&self)->Option<crate::radio::Near>{
        let w=&self.game.walker;let point=[w.x,w.y];let mut near=false;
        if !self.game.driving&&w.flight.is_none(){self.visit_radio_cars(&mut|_,car|{
            if !near&&car.two_wheel().is_none()&&car.burnt!=Some(true)&&car.interaction_vehicle().gap(point)<20.{
                // The genuine Source 25m query is a circle bank; long-car
                // endpoints may be near while its model origin is farther.
                near=car.collision_circles().is_ok_and(|c|c.points().iter().any(|p|(p[0]-point[0]).hypot(p[1]-point[1])<=25.+c.radius));
            }
        });}
        let near_linger=self.radio.lingering().and_then(|l|self.radio.source_for_reference(l.key)).and_then(|k|self.radio_car(k)).is_some_and(|car|car.interaction_vehicle().gap(point)<30.);
        Some(crate::radio::Near{near,near_linger})
    }
    /// The stored Source Car radio bus volume (1 before Settings start).
    fn radio_volume(&self)->f64{
        self.settings.as_ref().map_or(1.,|s|s.audio().volume(sop_app::persistence::preferences::Bus::Radio))
    }
    /// Settings > Sound > Car radio follows the owner (Source sound.radioOn).
    fn sync_radio_settings(&mut self){
        let tuned=self.radio.tuned();
        if let Some(s)=self.settings.as_mut(){s.set_radio_owner(tuned);}
    }
    /// A Car radio choice from Settings: Source setRadio -> radio.set(on).
    fn apply_radio_request(&mut self){
        let Some(on)=self.settings.as_mut().and_then(crate::settings::Settings::take_radio_request) else{return};
        let mut store=WebStorage(storage().ok());
        if let Err(e)=self.radio.command(sop_app::sound::radio::Command::Set(on),None,&mut store,&mut math_random){web_sys::console::error_1(&js_error(e));}
        self.sync_radio_settings();
        let outcome=self.radio.persistence();
        if let Some(s)=self.settings.as_mut(){s.observe_radio_save(outcome);}
    }
    /// The actual Source City's accepted population and whether a paused
    /// People/Moving cars scalar may change now. No arrival/load candidate,
    /// Scene credit return or R2 contact batch may be in flight; the City
    /// then asks the shared NativeTraffic/NativeCrowd predicates.
    fn population_state(&self)->(Option<crate::traffic::Population>,Result<(),&'static str>){
        let Some(source)=self.source.as_ref()else{return (None,Err("no Source City"));};
        let Some(city)=source.traffic.as_ref()else{return (None,Err("no Source City"));};
        let gate=if source.arrival_request.is_some()||source.arrival.is_some(){Err("Source arrival in flight")}
            else if !source.physics.as_ref().is_some_and(|p|p.credit_ready()&&!p.scene.r2_pending_contacts()){Err("actual Scene step or credit held")}
            else{city.population_edit_ready()};
        (Some(city.population()),gate)
    }
    /// Paused, quiescent scalar transaction: preflight every live consumer
    /// and the unchanged owner/room, then an infallible City commit and the
    /// canonical caught Source write. No roster, ID, pose, draw or step.
    fn apply_population(&mut self,edit:sop_app::persistence::graphics::PopulationEdit){
        let (_,gate)=self.population_state();
        let Some(settings)=self.settings.as_mut()else{return};
        let source=&mut self.source;
        let request=(||->Result<crate::traffic::PopulationChange>{
            gate.map_err(anyhow::Error::msg)?;
            let next=settings.population_inputs(edit).map_err(anyhow::Error::msg)?;
            let city=source.as_ref().and_then(|s|s.traffic.as_ref()).context("actual Source City")?;
            let factor=match edit.kind{sop_app::persistence::graphics::PopulationKind::Crowd=>next.crowd,sop_app::persistence::graphics::PopulationKind::Traffic=>next.traffic};
            city.preflight_population(edit.kind,factor)
        })();
        match request{
            Ok(change)=>{
                source.as_mut().and_then(|s|s.traffic.as_mut()).expect("preflighted Source City").commit_population(change);
                settings.accept_population(edit);
            }
            Err(_)=>settings.refuse_population(edit.kind),
        }
    }
    fn with_traffic_heat(&self,data:sop_app::persistence::SaveData)->Result<sop_app::persistence::SaveData>{
        if let Some(source)=self.source.as_ref(){ensure!(source.recovery.state.wasted_t<=0.&&!self.session.progress.health.dead(),"Source capture waits for actual recovery/player phase");}
        if let Some(city)=self.source.as_ref().and_then(|s|s.traffic.as_ref()){
            ensure!(!city.held&&!city.take.active()&&!city.cycle_take.active()&&!city.wanted.police().is_some_and(|p|p.arrest.active()||p.pending_take.is_some()),"Source capture waits for actual Police/Traffic/player phase");
            Ok(data.patched([sop_app::persistence::SavePatch::set(&["heat"],serde_json::json!(city.wanted.heat()))])?)
        }else{Ok(data)}
    }
    fn source_glow_ready(&self)->bool{
        self.materials&&!self.graphics_lost()&&self.gpu.as_ref().is_some_and(|g|!g.renderer.device_loss().is_lost()
            &&g.renderer.source_post_ready()&&g.target.as_ref().is_some_and(|t|t.post_ready()))
    }
    fn texture_setting_available(&self)->bool{
        self.source.is_some()&&!self.graphics_lost()&&self.xr_graphics.is_none()&&self.gpu.as_ref().is_some_and(|g|g.renderer.image_quality()==self.image_quality&&(!self.image_quality.half()||g.renderer.picture_status().paid_row_bytes==sop_render::texture_resolution::ROW_BYTES))
    }
    fn texture_resolution_status(&self)->serde_json::Value{
        let gpu=self.gpu.as_deref().or_else(||self.xr_graphics.as_ref().map(|x|x.gpu.as_ref()));let requested=self.settings.as_ref().and_then(|s|s.requested_half());
        serde_json::json!({"live_ready":self.texture_setting_available(),"source_scope":self.source.is_some(),"active":self.image_quality,"page_policy":crate::textures::captured(),"requested_half":requested,
            "next_start":self.source.is_some()&&requested.is_some_and(|half|half!=self.image_quality.half()),"row_cpu_bytes":gpu.map_or(0,|g|g.renderer.picture_status().paid_row_bytes),"images":gpu.map(|g|g.renderer.picture_status())})
    }
    fn shadows_ready(&self)->bool{
        self.materials&&!self.graphics_lost()&&self.source.is_some()
            &&self.gpu.as_ref().is_some_and(|g|g.shadow_failed.is_none()&&g.target.is_some()&&g.renderer.shadow_filter_swap_ready())
    }
    async fn change_shadows(&mut self,edit:sop_app::persistence::graphics::ShadowEdit,cancel:Option<&js_sys::Object>)->Result<()>{
        ensure!(self.game.paused&&self.shadows_ready(),"actual Source shadow owner is busy or unavailable");
        ensure!(!crate::post::cancelled(cancel)?,"Source shadow request cancelled");
        let wanted=self.settings.as_ref().context("same Source shadow panel")?.shadow_input(edit).map_err(anyhow::Error::msg)?;
        let gpu=self.gpu.as_mut().context("Source shadow renderer")?;
        let source=self.source.as_mut().context("same Source shadow Cache")?;
        let previous=gpu.renderer.shadow_resources();
        let wanted_resources=sop_render::shadow_quality::Resources{quality:wanted,inputs:previous.inputs};
        if previous.quality==wanted{return Ok(());}
        let mut credit=crate::shadows::Credit::reserve(source,&gpu.renderer,wanted_resources)?;
        let ready=match gpu.renderer.prepare_shadow_resources(wanted_resources,&source.cache,&credit.cpu,&credit.gpu).await{
            Ok(ready)=>ready,
            Err(error)=>{if sop_render::shadow_quality::unacknowledged(&error){gpu.shadow_failed=Some(credit);}return Err(error);}
        };
        if crate::post::cancelled(cancel)?{drop(ready);anyhow::bail!("Source shadow request cancelled");}
        let transfer=source.shadow_publication(&mut credit.gpu,previous,wanted_resources)?;
        gpu.renderer.shadow_publication(ready)?.publish();transfer.publish();
        source.shadow_published(wanted_resources);self.shadow_quality=wanted;Ok(())
    }
    fn sharpness_ready(&self)->bool{self.materials&&!self.graphics_lost()&&self.source.is_some()&&self.gpu.as_ref().is_some_and(|g|g.target.is_some()&&g.target_credit.is_some()&&g.target_failed_credit.is_none())}
    async fn change_sharpness(&mut self,chip:u8,cancel:Option<&js_sys::Object>)->Result<()>{
        ensure!(self.game.paused&&self.sharpness_ready(),"actual Source target owner is busy or unavailable");
        ensure!(self.resolution.fixed_ratio().is_none(),"world pixel ratio is fixed for this run");
        ensure!(!crate::post::cancelled(cancel)?,"Source Sharpness request cancelled");
        let max=self.settings.as_ref().context("same Sharpness panel")?.sharpness_ratio(chip).map_err(anyhow::Error::msg)?;
        let next=sop_render::render_resolution::Resolution::new(max,self.resolution.fixed_ratio())?.with_scale(sop_app::persistence::graphics::scale_percent(chip));
        let gpu=self.gpu.as_mut().context("actual Sharpness target")?;
        let cache=&self.source.as_ref().context("same Source target Cache")?.cache;
        gpu.resize_materials([gpu.config.width,gpu.config.height],&self.canvas,next,cache,cancel).await?;
        self.resolution=next;Ok(())
    }
    fn resolution_status(&self)->serde_json::Value{
        let gpu=self.gpu.as_ref();serde_json::json!({"max_ratio":self.resolution.max_ratio(),"fixed_ratio":self.resolution.fixed_ratio(),"device_ratio":gpu.map(|g|g.device_ratio),
        "display_extent":gpu.map(|g|[g.config.width,g.config.height]),"render_extent":gpu.and_then(|g|g.target.as_ref()).map(|t|[t.extent().width(),t.extent().height()]),
        "viewport":gpu.and_then(|g|g.target.as_ref()).map(|t|[t.extent().viewport().width(),t.extent().viewport().height()]),
        "current_credit":gpu.and_then(|g|g.target_credit.as_ref()).map(|c|c.bytes()),"unacknowledged_credit":gpu.and_then(|g|g.target_failed_credit.as_ref()).map(|c|c.bytes()),
        "target_owned_gpu_bytes":gpu.and_then(|g|g.target.as_ref()).map(|t|t.resource_bytes()),"live_ready":self.sharpness_ready()})
    }
    async fn upgrade_ambient(&mut self,cancel:Option<&js_sys::Object>)->Result<()>{
        ensure!(!crate::post::cancelled(cancel)?,"Source shading request cancelled");
        ensure!(self.materials&&self.game.paused&&!self.graphics_lost(),"Source shading owner unavailable");
        ensure!(!self.ambient_prepared,"Source shading capability already accepted");
        let gpu=self.gpu.as_mut().context("Source shading renderer")?;
        let source=self.source.as_mut().context("Source shading cache")?;
        let extent=gpu.target.as_ref().context("accepted Source shading target")?.extent();
        let samples=gpu.renderer.source_scene().context("Source shading Scene")?.sample_count();
        gpu.reserve_target(&source.cache,sop_render::source_scene::TargetQuote::new(extent,samples,true,true,false)?)?;
        let(_cpu,mut post_credit)=source.ambient_preparation_credit()?;
        let scene=gpu.renderer.source_scene().context("Source shading Scene")?;
        let ready=gpu.renderer.prepare_source_post(samples,true).await?;
        let target=gpu.renderer.prepare_source_target_with_post(scene,extent,&ready).await?;
        gpu.ack_target(&target).await?;
        if crate::post::cancelled(cancel)?{drop(target);drop(ready);gpu.target_failed_credit=None;anyhow::bail!("Source shading request cancelled");}
        let post_transfer=source.prepare_ambient_publication(&mut post_credit)?;
        let previous=gpu.renderer.replace_source_post(ready)?;
        gpu.publish_target(target);drop(previous);post_transfer.publish();
        self.ambient_prepared=true;Ok(())
    }
    fn source_motion_ready(&self)->bool{self.source_glow_ready()&&self.gpu.as_ref().is_some_and(|g|g.renderer.source_post_motion_ready())}
    fn source_ambient_ready(&self)->bool{self.source_glow_ready()&&self.gpu.as_ref().is_some_and(|g|g.renderer.source_post_ambient_ready()&&g.target.as_ref().is_some_and(|t|t.post_ambient_ready()))}
    fn post_settings(&self)->sop_render::source_post::PostSettings{
        sop_render::source_post::PostSettings{glow:self.post_asked.unwrap_or_else(||self.settings.as_ref().is_none_or(|s|s.glow())),
            motion_blur:self.source_motion_ready()&&!self.blur_asked_off&&self.settings.as_ref().is_none_or(|s|s.motion_blur()),blur_full:self.blur_full,ao_level:self.post_request.asked.unwrap_or_else(||self.settings.as_ref().map_or(self.post_request.level,|s|s.ambient())),..Default::default()}
    }
    fn source_input(session:&crate::session::Session,game:&Game)->sop_render::source_host::Input {
        sop_render::source_host::Input{clock:session.progress.clock.t,season:session.progress.season_day,phase:game.elapsed,weather:session.progress.weather.conditions(),street:game.view!=View::Overhead,show_sky:game.view!=View::Overhead}
    }
    fn configure(&mut self, width: u32, height: u32) -> Result<()> {
        self.gpu
            .as_mut()
            .context("graphics recovery in progress")?
            .resize(width, height)
    }

    fn body_presentation_owner(&self)->frame::BodyOwner{
        let owner=self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref());
        let riding=self.source.as_ref().and_then(|s|s.traffic.as_ref()).and_then(|c|c.buses.as_ref()).filter(|b|b.active()).and_then(|b|b.owner.ride.vehicle);
        frame::BodyOwner{epoch:owner.map_or(0,|o|o.epoch),id:owner.and_then(|o|o.player.city_id()).or(riding).map(|id|id.encoded()),role:if self.game.driving{1}else if riding.is_some(){2}else{0},original:owner.is_none_or(|o|o.player.original_present())}
    }
    fn complete_weather_frame(&mut self,world:f64,real:f64)->Result<()>{
        self.session.weather_tail(world,real)?;
        if self.materials&&let Some(source)=self.source.as_mut(){for dt in frame::nominal_deltas(real){source.weather.advance(dt)?;}}
        Ok(())
    }
    fn interrupt_control_frame(&mut self)->Result<()>{
        let owed=self.frame_control.interrupted(self.steps);
        if owed.world>0.{self.complete_weather_frame(owed.world,owed.view.seconds)?;self.frame_control.defer_view(owed.view.seconds);}
        self.frame_control.discard();self.accumulator=0.;Ok(())
    }
    #[allow(clippy::too_many_arguments,reason="Existing ordinary frame controls plus bounded nominal batching")]
    fn frame_batch(&mut self,dt:f64,throttle:f64,steer:f64,brake:bool,run:bool,strafe:bool,count:u32)->Result<(),JsValue>{
        self.frame_control.begin_call(self.steps,self.accumulator);
        // GLES dispatches completion callbacks while polling. This read-only
        // poll must precede the gate; held frames cannot rely on advance().
        if let Some(gpu)=self.xr_graphics.as_ref().map(|x|x.gpu.as_ref()).or(self.gpu.as_deref()){
            gpu.renderer.poll_device_loss().map_err(js_error)?;
        }
        if let Some(source)=self.source.as_mut(){
            // Caption creation is a cold constructor dependency. Upload only
            // after the real poll above and before this frame mints a fresh
            // Flight; its genuine Queue ACK holds the ordinary frame below.
            if let Some(gpu)=self.xr_graphics.as_mut().map(|x|x.gpu.as_mut()).or(self.gpu.as_deref_mut()){
                source.upload_bus_captions(&mut gpu.renderer).map_err(js_error)?;
            }
            if !source.actor_frame_ready(){if !self.frame_control.pending(){self.accumulator=0.;}self.frame_control.end_call(self.steps,self.accumulator);return Ok(());}
            source.begin_actor_frame().map_err(js_error)?;
        }
        let mut result=Ok(());
        for ordinal in 0..count{
            self.frame_control.begin_call(self.steps,self.accumulator);
            let before=self.frame_control.completed();
            result=self.advance(dt,throttle,steer,brake,run,strafe,ordinal+1==count,ordinal==0).context("Source nominal frame world/picture phase");
            self.frame_control.end_call(self.steps,self.accumulator);
            if result.is_err()||self.frame_control.pending()||self.frame_control.completed()==before{break;}
        }
        if let Some(source)=self.source.as_ref()&&let Some(gpu)=self.xr_graphics.as_ref().map(|x|x.gpu.as_ref()).or(self.gpu.as_deref()){source.submit_actor_frame(&gpu.renderer.queue);}
        result.map_err(js_error)
    }

    #[allow(clippy::too_many_arguments,reason="Existing ordinary frame controls and picture batch boundary")]
    fn advance(
        &mut self,
        dt: f64,
        throttle: f64,
        steer: f64,
        brake: bool,
        run: bool,
        strafe: bool,
        present: bool,
        prepare: bool,
    ) -> Result<()> {
        ensure!(
            dt.is_finite() && (0. ..=8. / 60.).contains(&dt),
            "frame exceeds fixed-step host allowance"
        );
        ensure!(
            throttle.is_finite() && throttle.abs() <= 1. && steer.is_finite() && steer.abs() <= 1.,
            "invalid controls"
        );
        ensure!(!self.destroyed_by_host, "graphics device was destroyed");
        self.xr_graphics.as_ref().map(|x|x.gpu.as_ref()).or(self.gpu.as_deref())
            .context("graphics recovery in progress")?
            .renderer
            .poll_device_loss()?;
        if prepare&&let Some(source)=self.source.as_mut(){
            let gpu=self.xr_graphics.as_mut().map(|x|x.gpu.as_mut()).or(self.gpu.as_deref_mut()).context("Source renderer unavailable")?;
            // Retarget the convenience Mvp owner before its birth page retires.
            let p=if self.game.driving{[self.game.car.x,self.game.car.y]}else{[self.game.walker.x,self.game.walker.y]};
            if let Some(id)=source.coverage.at(p) && source.cache.playable(id) {
                self.mvp.world=source.cache.resident(id).and_then(|r|r.payload.as_ref()).context("Source home payload")?.world.clone();
            }
            source.weather_volume_interest(self.volume.as_ref().and_then(|v|v.interest));
            let conditions=self.session.progress.weather.conditions();source.weather_interest(self.materials&&self.game.view!=View::Overhead&&(conditions.rain>0.01||conditions.snow>0.01));
            // Overhead has a pure current Game camera, independent of chase /
            // cockpit springs or the previous accepted Eye/Third picture.
            let overhead=if self.game.view==View::Overhead{
                let camera=self.game.camera(&crate::source::View::new(Some(source),&self.mvp),0.);
                let aspect=gpu.target.as_ref().map_or(gpu.config.width as f32/gpu.config.height.max(1)as f32,|t|t.extent().aspect());
                self.overhead_zoom.frame(camera).ok().and_then(|c|source.physics.as_ref().and_then(|p|crate::source::render_demand::View::overhead(c,aspect,p.epoch).ok()))
            }else{None};
            source.plan(&self.game,self.last_camera.map(|c|[c.eye[0],-c.eye[2]]),overhead,&mut gpu.renderer)?;
            source.upload(&mut gpu.renderer)?;
        }
        if self.source.as_ref().is_some_and(|s|s.arrival.is_some()){
            if let Err(error)=self.poll_traffic_arrival()&&let Some(source)=self.source.as_mut(){source.arrival_error=Some(format!("{error:#}"));}
            if !self.frame_control.pending(){self.accumulator=0.;}return Ok(());
        }
        if let Some(traffic_assets)=self.traffic_assets.as_ref(){
            let source=self.source.as_mut().context("actual traffic Source owner")?;
            if let Some(field)=source.density.as_ref(){self.audio.bind_source_density(&field.density)?;}
            let camera=match self.last_camera{Some(c)=>c,None=>self.game.camera(&crate::source::View::new(Some(source),&self.mvp),0.)};
            let size=self.gpu.as_ref().context("actual traffic renderer")?;
            let radius=self.overhead_zoom.offscreen_radius(camera.fov,size.config.width.max(1)as f64/size.config.height.max(1)as f64)?;
            let season=sop_core::season::Season::at(self.session.progress.season_day).context("actual traffic season")?;
            if !source.traffic_boot(&self.mvp,&mut self.game,traffic_assets,self.van.as_ref().context("actual traffic road bank")?,&size.renderer,camera,radius,self.session.progress.clock.t,sop_core::crowd::Wardrobe{cold:season.cold,warm:season.shares()[1]},&mut self.session.random)?{source.holds+=1;if !self.frame_control.pending(){self.accumulator=0.;}return Ok(());}
            if source.traffic.as_mut().is_some_and(|c|c.stock.take_picture_reset().is_some()){
                let original=source.physics.as_ref().and_then(|p|p.owner.as_ref()).context("actual cold Original owner")?.player.original_storage(&self.game).0;
                if let Some(d)=self.detailed.as_mut(){d.reset_original(&self.mvp,original)?;}
                self.eye.reset();self.cockpit.reset();self.last_camera=None;
            }
        }
        if let Some(source)=self.source.as_mut(){
            let owner=source.physics.as_ref().and_then(|p|p.owner.as_ref());
            let walker=owner.is_none()||!self.game.driving;
            let car=owner.is_none_or(|o|o.player.current_present());
            let ground=crate::source::View::new(Some(source),&self.mvp);
            if walker&&!sop_core::play::Ground::ready(&ground,self.game.walker.x,self.game.walker.y)||car&&!sop_core::play::Ground::ready(&ground,self.game.car.x,self.game.car.y){source.holds+=1;if !self.frame_control.pending(){self.accumulator=0.;}return Ok(());}
        }
        if self.traffic_assets.is_none() && !self.game.paused && let Some(source)=self.source.as_mut() && let Some(physics)=source.physics.as_mut(){
            let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
            if !physics.ready(&self.game,&ground)?{source.holds+=1;if !self.frame_control.pending(){self.accumulator=0.;}return Ok(());}
        }
        let resuming=self.frame_control.pending();
        let metro_active=if resuming{false}else{self.metro_tick(dt)?};
        if !self.game.paused&&!metro_active {
            if !resuming {
            let will_step=self.accumulator+dt+1e-12>=frame::DT;
            use sop_app::gamepad::KeyCode;
            let raw_controls = Controls {
                throttle: throttle + f64::from(self.pad.key_down(KeyCode::ArrowUp))
                    - f64::from(self.pad.key_down(KeyCode::ArrowDown)),
                steer: steer + f64::from(self.pad.key_down(KeyCode::ArrowLeft)),
                handbrake: self.game.driving && (brake || self.pad.key_down(KeyCode::Space)),
                run: run || self.pad.key_down(KeyCode::ShiftLeft),
                strafe,
                jump: if !will_step||self.source.as_ref().and_then(|s|s.traffic.as_ref()).is_some_and(|c|c.held){false}else{std::mem::take(&mut self.jump_pending)},
                ..Default::default()
            };
            let mut controls=if self.xr_graphics.is_some(){raw_controls}else{self.pad.merge(raw_controls)};
            let car=&self.game.car;
            controls=self.touch.merge(controls,self.game.driving,car.h,car.vx*car.h.cos()+car.vy*car.h.sin());
            controls.throttle = controls.throttle.clamp(-1., 1.);
            controls.steer = controls.steer.clamp(-1., 1.);
            let bus=Controls{throttle,handbrake:brake||self.pad.key_down(KeyCode::Space),run:run||self.pad.key_down(KeyCode::ShiftLeft),..Default::default()};
            self.frame_control.prepare(controls,bus,dt,self.steps)?;
            }
            if !self.frame_control.planned(){
                let bus=self.frame_control.bus_controls()?;let real_dt=self.frame_control.real_dt()?;
                let scale=self.bus_begin_frame(real_dt,bus.throttle,bus.handbrake,bus.run)?.unwrap_or(1.);
                if scale==0.{return Ok(());}
                self.accumulator+=real_dt*scale;self.frame_control.plan(scale,self.accumulator)?;
            }
            while self.accumulator + 1e-12 >= 1. / 60. {
                let ground=crate::source::View::new(self.source.as_ref(),&self.mvp);
                let options=self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref()).map_or(Default::default(),|o|o.player.play_options(Default::default()));
                if !self.game.step_ready_with_options(&ground, 1. / 60.,options) {
                    ensure!(self.source.is_some(),"movement awaits collision support");
                    if let Some(source)=self.source.as_mut(){source.holds+=1;if let Some(p)=source.physics.as_mut(){p.wait=Some("source_ground");}}
                    if !self.frame_control.pending(){self.accumulator=0.;}break;
                }
                // Source walking gait: from distance actually walked this step.
                let retained_foot=self.source.as_ref().and_then(|s|s.traffic.as_ref()).and_then(|c|c.foot_before());
                if retained_foot.is_none(){let riding=self.source.as_ref().and_then(|s|s.traffic.as_ref()).and_then(|c|c.buses.as_ref()).is_some_and(|b|b.active());self.eye.before_step(&self.game,riding);}
                let foot_before=retained_foot.unwrap_or([self.game.walker.x,self.game.walker.y]);
                let mut controls=self.frame_control.controls(self.steps)?;
                if let Some(source)=self.source.as_mut(){
                    let Some(next)=source.foreground_prefix(&mut self.game,&mut self.session.progress,&mut self.session.random,self.steps,controls)?else{source.holds+=1;if !self.frame_control.pending(){self.accumulator=0.;}return Ok(());};controls=next;
                }
                if self.source.as_ref().is_some_and(|s|s.physics.is_some()){
                    let source=self.source.as_mut().context("Source Rapier host owner")?;
                    let w=self.session.progress.weather.conditions();
                    let road=sop_core::vehicle::RoadConditions{wet:w.wet,snow:w.cover,street_snow:1.-w.cleared,driven:self.game.driving};
                    if let Some(traffic)=self.traffic_assets.as_ref(){
                        let camera=self.last_camera.unwrap_or_else(||self.game.camera(&crate::source::View::new(Some(source),&self.mvp),0.));
                        let gpu=self.gpu.as_ref().context("actual traffic renderer")?;
                        let radius=self.overhead_zoom.offscreen_radius(camera.fov,gpu.config.width.max(1)as f64/gpu.config.height.max(1)as f64)?;
                        let season=sop_core::season::Season::at(self.session.progress.season_day).context("actual traffic season")?;
                        let mut clock=self.session.progress.clock;clock.advance(1./60.);
                        let scope=crate::traffic::Scope{epoch:source.physics.as_ref().context("actual traffic Scene")?.epoch,clock:clock.t,camera,radius,wardrobe:sop_core::crowd::Wardrobe{cold:season.cold,warm:season.shares()[1]},foot_before,dim:Self::source_input(&self.session,&self.game).sample()?.0.dark,guns:self.settings.as_ref().map_or(Default::default(),|s|s.gun_difficulty())};
                        // AUDIO ONLY: the City's actual (scene epoch, controller
                        // step_sequence) before this call; read-only.
                        let honk_before=source.traffic.as_ref().map(|c|(c.epoch,c.runtime.traffic.step_sequence()));
                        // Source Shift assist (assist.ts, prefer = satnav.next)
                        // filters ordinary input immediately before the SAME mover.
                        let controls=match (self.directions.as_deref_mut(),source.traffic.as_ref()){
                            (Some(d),Some(city))=>{
                                let body=source.physics.as_ref().and_then(|p|p.owner.as_ref()).and_then(|o|o.player.city_id()).map_or(self.audio.hatch_key(),|id|id.encoded());
                                let crate::directions::Directions{lane,satnav,..}=d;
                                lane.filter_with_satnav(Some((&city.roads,&*source.coverage)),&self.game,body,controls,Some(&*satnav),1.)
                            }
                            _=>controls,
                        };
                        if !source.traffic_step(&self.mvp,&mut self.game,traffic,self.van.as_ref().context("actual road bank")?,controls,road,scope,&mut self.session.random,&mut self.session.progress,&gpu.renderer,&mut self.audio).context("Source actual sole-step/city phase")?{source.holds+=1;if !self.frame_control.pending(){self.accumulator=0.;}return Ok(());}
                        // AUDIO ONLY (Source Traffic.onHonk -> Sound.toot): this
                        // accepted step's own ordered events and pre-controller
                        // origins, borrowed before the next step replaces them,
                        // stamped (City scene epoch, step sequence) and consumed
                        // once at the accepted pose; no topology/RNG/clock change.
                        // Native's once-only phase (`receipt.updated`): only when
                        // THIS accepted call advanced the same City's controller
                        // sequence. An accepted call that ran no controller step
                        // still holds the previous step's events and is not offered
                        // (no duplicate receipt, no step count); held/retried/no-city
                        // paths never reach here. The transport stamp dedupe stays.
                        if let Some(city)=source.traffic.as_ref().filter(|c|honk_before.is_some_and(|(epoch,sequence)|c.epoch==epoch&&c.runtime.traffic.step_sequence()>sequence)){
                            let t=&city.runtime.traffic;
                            let key=source.physics.as_ref().and_then(|p|p.owner.as_ref()).and_then(|o|o.player.city_id()).map_or(self.audio.hatch_key(),|id|id.encoded());
                            let horns=self.audio.honks(sop_app::sound::EventStamp{epoch:city.epoch,sequence:t.step_sequence()},t.events(),t.honk_origins(),t.cycle_honk_origins(),crate::traffic_audio::listener(&self.game,self.last_camera,key));
                            if let Some(s)=self.settings.as_mut(){s.set_horns(horns);}
                        }
                        // Player injuries were consumed once in the retained Source contact phase.
                    }else{
                    let physics=source.physics.as_mut().context("Source Rapier Scene owner")?;
                    let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
                    if !physics.ready(&self.game,&ground)?{source.holds+=1;if !self.frame_control.pending(){self.accumulator=0.;}break;}
                    ensure!(physics.step(&mut self.game,&ground,controls,road)?,"Source Rapier preflight/step disagreement");
                    }
                    let physics=source.physics.as_mut().context("actual completed Scene")?;
                    let ground=crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()};
                    // Bind the step's actual notifications to the occupied body
                    // before any contact/ownership change (native order).
                    let key=physics.owner.as_ref().and_then(|o|o.player.city_id()).map_or(self.audio.hatch_key(),|id|id.encoded());
                    let listener=crate::audio::Audio::listener(&self.game,key,self.last_camera);
                    self.audio.impacts(self.game.take_native_impacts(),key,listener)?;
                    if let Some(owner)=physics.owner.as_mut(){
                        if let Some(outcome)=owner.outcome.take(){
                            if let Some(city)=source.traffic.as_mut(){crate::recovery::hurt_city(&mut source.recovery,&mut self.game,&mut self.session.progress,outcome.hurt_points,&mut city.wanted,&mut||self.session.random.draw())?;}
                            else{crate::recovery::hurt_foot(&mut source.recovery,&mut self.game,&mut self.session.progress,outcome.hurt_points,None,None,&mut||self.session.random.draw())?;}
                            self.haptic_impact=self.haptic_impact.max(outcome.shake);outcome.after_hurt(&mut self.game);
                        }
                        let traffic_events=source.traffic.as_ref().map(|c|c.people.events());
                        let own=if traffic_events.is_none(){owner.self_contacts(&mut self.game,&ground)?}else{[None;16]};
                        for event in own.into_iter().flatten().chain(traffic_events.into_iter().flat_map(|events|events.iter().copied())){match event{
                            sop_app::road_people::Event::PlayerHurt{points}=>{if traffic_events.is_none(){crate::recovery::hurt_foot(&mut source.recovery,&mut self.game,&mut self.session.progress,points,None,None,&mut||self.session.random.draw())?;}},
                            sop_app::road_people::Event::Shake{amount}=>self.haptic_impact=self.haptic_impact.max(amount),
                            sop_app::road_people::Event::PersonCrash{victim,car,point,speed,mass}=>{
                                let car=match car{sop_app::road_motion::Key::Foreground=>self.audio.hatch_key(),sop_app::road_motion::Key::City(id)=>id.encoded()};
                                self.audio.person(car,victim,point,speed,mass,crate::audio::Audio::listener(&self.game,key,self.last_camera))?;
                            }
                        }}
                    }
                }else{
                    let ground=crate::source::View::new(self.source.as_ref(),&self.mvp);self.game.tick(&ground, controls, 1. / 60.);
                    let key=self.audio.hatch_key();
                    self.audio.impacts(self.game.take_native_impacts(),key,crate::audio::Audio::listener(&self.game,key,self.last_camera))?;
                }
                if let Some(source)=self.source.as_mut()&&source.traffic.is_none(){
                    let landing=std::mem::take(&mut self.game.player_outcomes.hurt_points);
                    source.hurt_foot(&mut self.game,&mut self.session.progress,landing,&mut self.session.random)?;
                }
                self.audio_throttle=controls.throttle;
                // Source FPV gait contact -> footfall/landing (sound on only,
                // as native audio_clock.on(); the gait itself always advances).
                if let Some((contact,strength))=self.eye.after_step(&self.game, foot_before, 1. / 60.) && self.audio.on() {
                    let ground=crate::source::View::new(self.source.as_ref(),&self.mvp);
                    let w=self.session.progress.weather.conditions();
                    let footing=crate::audio::footing(&ground,&self.game,w.cover,w.cleared);
                    self.audio.footfall(contact,strength,footing)?;
                }
                if self.game.driving && self.game.last_impact.is_finite() {
                    self.haptic_impact = self.haptic_impact.max(self.game.last_impact);
                }
                // Exact accepted world Clock/wallet tick. Weather has the same
                // completed nominal-frame tail as Source, with separate real dt.
                self.session.advance(1. / 60.)?;
                if let Some(source)=self.source.as_mut()&&let Some(city)=source.traffic.as_mut(){city.finish_tail(&source.index)?;}
                // Source late honk/scareAhead: after this exact completed
                // contacts/Population tail, never on a held/retried prefix.
                let epoch=self.source.as_ref().and_then(|s|s.physics.as_ref()).map_or(0,|p|p.epoch);
                if let Some(pulse)=self.horn_gameplay.advance(epoch,1./60.,&self.game)
                    &&let Some(city)=self.source.as_mut().and_then(|s|s.traffic.as_mut()) {
                    let affected=city.crowd.horn_scare(pulse.point,pulse.radius,&mut||self.session.random.draw())?;
                    self.horn_gameplay.affected(affected);
                }
                // Source satnav.update then blinkers (main.ts order) in this
                // completed step only: never on a held prefix/tail or paused.
                if let Some(d)=self.directions.as_deref_mut()&&let Some(source)=self.source.as_ref()&&let Some(city)=source.traffic.as_ref(){
                    let owner=source.physics.as_ref().and_then(|p|p.owner.as_ref()).map(|o|crate::directions::Owner{epoch:o.epoch,city:o.player.city_id().map(|id|id.encoded())});
                    let ground=crate::source::View::new(Some(source),&self.mvp);
                    d.step(1./60.,&source.index,&city.roads,&source.coverage,&ground,&self.game,owner);
                }
                self.accumulator = (self.accumulator - 1. / 60.).max(0.);
                self.steps += 1;
                let owner=self.body_presentation_owner();self.frame_control.accept_world(owner,frame::DT);
            }
            if self.accumulator+1e-12<frame::DT{
                self.frame_control.end_call(self.steps,self.accumulator);
                let completed=self.frame_control.receipt();
                // Source weather.update(world delta, Clock, real frame delta)
                // follows this entire completed frame, never a partial hold.
                self.complete_weather_frame(completed.world_accepted as f64/60.,completed.real_dt)?;
                self.frame_control.finish(self.steps,self.accumulator)?;
            }
        }else{
            self.frame_control.idle(if self.game.paused{"paused"}else{"metro"},if self.game.paused{0.}else{dt},self.steps,self.accumulator)?;
        }
        if self.frame_control.pending()||self.source.as_ref().and_then(|s|s.traffic.as_ref()).is_some_and(|c|c.held){return Ok(());}
        if !self.game.paused{self.finish_bus_frame()?;}
        self.frame_control.defer_view(self.frame_control.receipt().real_dt);
        if !present{return Ok(());}
        // The one-submission window recurring ribbon/indicator writes are paid for.
        let directions_window=self.source.as_ref().is_some_and(|s|s.actor_frame_open());
        let post=self.post_settings();
        let weather_detail=self.settings.as_ref().is_none_or(crate::settings::Settings::weather_detail);
        let input=Self::source_input(&self.session,&self.game);
        let body_presentation_owner=self.body_presentation_owner();
        let (ground,mut owner,mut weather,mut city,volume_sources,mut metro,recovery_hud)=if let Some(source)=self.source.as_mut(){
            (crate::source::View::Source(crate::source::SourceGround{ground:sop_world::cache_ground::CacheGround{cache:&source.cache,index:&source.index,coverage:&source.coverage},roofs:&source.roofs,sources:&source.sources,grounds:source.grounds.as_ref()}),source.physics.as_mut().and_then(|p|p.owner.as_deref_mut()),Some(&mut *source.weather),source.traffic.as_deref_mut(),source.weather_grounds.as_ref(),source.metro.as_deref_mut(),Some((&mut source.recovery_rows,&source.recovery)))
        }else{(crate::source::View::Legacy(&self.mvp.world),None,None,None,None,None,None)};
        if let Some(owner)=owner.as_deref_mut()
            &&let Some(city)=city.as_deref_mut()
            &&city.bridge.presentation_readiness_owned(&owner.motion,&mut city.runtime.traffic,&owner.player.bodies(&mut self.game),&ground)?==crate::native_motion_bridge::PresentationReadiness::SupportUnavailable{return Ok(());}
        let presentation=self.frame_control.take_presentation(body_presentation_owner);
        let presentation_dt=presentation.world;let view_time=presentation.view;
        if let Some(owner)=owner.as_deref_mut(){
            owner.player.advance_presentation(&mut self.game,presentation.controlled).map_err(|e|anyhow::anyhow!("same controlled cycle visual clock: {e:?}"))?;
        }
        let door_events=if let Some(owner)=owner.as_mut(){owner.player.advance_car_presentation(&mut self.game,presentation.controlled)}else{self.game.advance_presentation(presentation.controlled)};
        let mut extra_doors=[None;2];let mut door_count=0;
        if let Some(owner)=owner.as_mut(){
            if let Some(city)=city.as_deref_mut(){
                let rows=&mut city.pictures.as_mut().context("actual city door staging")?.doors;rows.clear();let mut overflow=false;
                let mut record=|event|{if rows.len()<rows.capacity(){rows.push(event);}else{overflow=true;}};
                owner.player.advance_parked_doors(presentation_dt,&mut record).map_err(|e|anyhow::anyhow!("same parked Original doors: {e:?}"))?;
                owner.motion.advance_loose_doors(presentation_dt,&mut record).map_err(|e|anyhow::anyhow!("same loose city doors: {e:?}"))?;
                ensure!(!overflow,"complete same-primary city door event union");
            }else{
            let mut record=|event|{extra_doors[door_count]=Some(event);door_count+=1;};
            owner.player.advance_parked_doors(presentation_dt,&mut record).map_err(|e|anyhow::anyhow!("same parked Original doors: {e:?}"))?;
            owner.motion.advance_loose_doors(presentation_dt,&mut record).map_err(|e|anyhow::anyhow!("same parked Van doors: {e:?}"))?;
            }
        }
        // Source render-clock audio (native update_audio_frame): the shelter
        // latch for the next contacts (Source sound-receipt passages, roofs
        // from the authenticated Source 3x3 roof cohort; the latch key is the
        // resident roof owners' revision, as native `joined`), then exactly
        // ONE Sound.update with the actual occupied car, render dt and the
        // latest step's throttle.
        let shelter_sample=self.eye.shelter_sample(&self.game).then(||{let w=&self.game.walker;sop_world::sound_surface::PassageSample{x:w.x,y:w.y,mesh_y:sop_core::play::Ground::height(&self.game.walker_support.view(&ground),w.x,w.y)+w.visual_offset(),joined:crate::audio::roof_revision(&ground)}});
        self.audio.refresh_shelter(shelter_sample,|x,y|crate::audio::passage(&ground,x,y),|x,y|crate::audio::roof(&ground,x,y));
        let car_key=owner.as_ref().and_then(|o|o.player.city_id()).map_or(self.audio.hatch_key(),|id|id.encoded());
        // Source honk per-frame rule (a horn held after leaving the vehicle
        // stops), then Settings > Sound's player-horn readiness. Audio only.
        self.audio.horn_frame(&self.game);
        if let Some(s)=self.settings.as_mut(){s.set_player_horn(self.audio.player_horn_ready());s.set_police_audio(self.audio.player_horn_ready()&&city.as_deref().is_some_and(|c|c.wanted.police().is_some()));}
        // Source surfaceT/surfaceUnder at the occupied car from the resident
        // tiles' own street receipts (shared TyreLatch), then the one update.
        self.audio.tyre_material(&ground,&self.game,dt);
        self.audio.foreground(crate::foreground_audio::Frame::from_game(&self.game,self.audio_throttle,car_key,dt),self.session.progress.weather.conditions().wet);
        // Source WeatherSound then city Ambience (native update_audio_frame
        // order, Source world only): the owned Weather with the shelter latch,
        // then the ambience inputs from the resident Source tiles.
        if matches!(ground,crate::source::View::Source(_)) {self.audio.weather(self.session.progress.weather.conditions());}
        self.audio.ambience(dt,&self.game,&self.session.progress,&ground);
        if let Some(police)=city.as_deref().and_then(|c|c.wanted.police()){self.audio.police(&police.owner,&self.game,owner.as_ref().and_then(|o|o.player.city_id()),&ground,self.last_camera)?;}
        // Source passing traffic (same Sound.update, after the Ambience): the
        // actual Traffic agents borrowed for this call, never detached loose
        // cars; unknown (nothing submitted) until the City's genuine
        // constructors finish. The occupied car is excluded by car_key.
        {
            use crate::traffic_audio::{Sources,Unknown};
            let sources=match (&ground,city.as_deref()){
                (crate::source::View::Legacy(_),_)=>Sources::Unavailable(Unknown::LegacyWorld),
                (_,None)=>Sources::Unavailable(Unknown::NoCity),
                (_,Some(c)) if !c.runtime.initialized()=>Sources::Unavailable(Unknown::Initializing),
                (_,Some(c))=>Sources::Known(c.runtime.traffic.agents()),
            };
            let outcome=self.audio.traffic(sources,crate::traffic_audio::listener(&self.game,self.last_camera,car_key));
            // Settings > Sound > Traffic around you shows this actual outcome.
            if let Some(s)=self.settings.as_mut(){s.set_traffic(outcome);}
        }
        // Same one extraction as before; its authenticated controlled pose and
        // body identities are kept for the indicators (Source matrixOf).
        let (frame,bodies) = if let Some(owner)=owner.as_ref(){let b=owner.body_frame(&self.game,&ground,false)?;(b.frame,Some(b))}else{(sop_core::presentation::try_extract(&self.game, &ground)
            .map_err(|e| anyhow::anyhow!("foreground support: {e:?}"))?,None)};
        let immersive=self.xr_graphics.is_some();
        let gpu = self.xr_graphics.as_mut().map(|x|x.gpu.as_mut()).or(self.gpu.as_deref_mut()).context("graphics recovery in progress")?;
        for actor in frame.actors {
            if self.detailed.is_some() && (actor.model==ModelId::Hatchback||self.game.view!=View::Overhead){continue;}
            let a = actor.animation;
            let (slot, bones, sample) = match (actor.model, a.action) {
                (ModelId::Avatar, Some(action)) => (
                    0,
                    [[
                        [1., 0., 0., 0.],
                        [0., 1., 0., 0.],
                        [0., 0., 1., 0.],
                        [0., 0., 0., 1.],
                    ]; 64],
                    self.mvp.avatar.action_sample(ActionSample {
                        clip: action.name.as_str(),
                        time: action.t,
                        from: action.from.map(|c| c.as_str()),
                        from_time: action.ft,
                        weight: action.w,
                    })?,
                ),
                (ModelId::Avatar, None) => (
                    0,
                    *self.mvp.avatar.evaluate(
                        &mut self.avatar,
                        a.elapsed,
                        a.gait_phase,
                        a.walk_blend,
                    )?,
                    BakedSample::default(),
                ),
                (ModelId::Hatchback, _) => (
                    1,
                    *self.mvp.car.evaluate_doors(&mut self.car, a.door_angles)?,
                    BakedSample::default(),
                ),
            };
            gpu.renderer.pose(
                slot,
                &Pose {
                    model: actor.transform.render_matrix(),
                    bones,
                    sample,
                },
            );
        }
        gpu.renderer.world_view(self.game.view!=View::Overhead,if self.game.driving{self.game.car_support.level}else{self.game.walker_support.level}.is_some_and(|l|l<0));
        gpu.renderer.avatar_visible(frame.actors[0].visible);
        gpu.renderer.original_hatch_visible(frame.actors[1].visible);
        gpu.renderer.canopy_pose(frame.canopy)?;
        // Host HTML supplies responsive, accessible input hints. The fixed
        // desktop bitmap instructions otherwise overlap phone controls.
        let language=self.settings.as_ref().map_or(sop_app::persistence::preferences::Lang::En,|s|s.language());
        let rows=recovery_hud.map_or(&[][..],|(rows,recovery)|crate::recovery::rows(rows,recovery,city.as_deref().and_then(|c|c.wanted.police()),language));
        gpu.renderer.hud(rows, gpu.config.width, gpu.config.height);
        // Source minimap.update(dt, minimapOn() && !vr.active, me): the shared
        // picture from the streamed tiles' streets, drawn by the renderer in
        // the display pass. A headset has no minimap; GPU recovery rebuilds
        // the masks from the retained picture.
        if let Some(map) = self.minimap.as_mut()
            && let crate::source::View::Source(streets) = &ground
        {
            // Source also hides it while the big map is up (!mapOpen()).
            let show = self.settings.as_ref().is_none_or(|s| s.minimap()) && !immersive && self.minimap_capable && !self.directions.as_deref().is_some_and(|d|d.map.active());
            let g = &self.game;
            let (x, y, h) = if g.driving { (g.car.x, g.car.y, g.car.h) } else { (g.walker.x, g.walker.y, g.walker.h) };
            // Source minimap.update(..., satnav.drawn(), satnav.target): the
            // goal dot and the same retained route values as the road ribbon.
            let target=self.directions.as_deref().and_then(|d|d.satnav.target());
            for dt in view_time.steps(){map.update(dt, show, sop_app::minimap::Actor { x, y, h }, self.pixel_ratio, target, streets.cache, streets.coverage);}
            if self.minimap_capable && !immersive {
                let route=self.directions.as_deref().and_then(|d|map.sampled_actor().and_then(|a|d.minimap_route([a.x,a.y])));
                let job=self.directions.as_deref().is_some_and(|d|d.job());
                map.draw(&mut gpu.renderer, gpu.config.width, gpu.config.height, route, job);
            }
        }
        let mut view_steps=view_time.steps();
        let mut camera=self.game.camera(&ground,view_steps.next().expect("one real view sample"));
        for dt in view_steps{camera=self.game.camera(&ground,dt);}
        let camera=if self.game.view==View::Overhead {self.overhead_zoom.frame(camera)?} else {camera};
        // Source main.ts first-person lens on foot: the stored Field of view and
        // Walking camera through the shared eye; a headset keeps its own eyes.
        let bus_riding=city.as_deref().and_then(|c|c.buses.as_ref()).is_some_and(|b|b.active());
        let camera = if immersive {
            camera
        } else {
            let (fov, motion) = self.settings.as_ref().map_or((sop_app::persistence::preferences::FirstPersonPrefs::default().fov, true), |s| (s.first_person().fov, s.walking_motion()));
            let aspect = f64::from(gpu.config.width) / f64::from(gpu.config.height.max(1));
            let mut lens=camera;
            for dt in view_time.steps(){lens=match self.eye.frame(&self.game,&ground,dt,aspect,fov,motion,bus_riding){
                Ok(Some(eye))=>eye,Ok(None)=>camera,
                // Missing support retains the existing accepted lens.
                Err(_)=>self.last_camera.unwrap_or(camera),
            };}lens
        };
        let camera=if bus_riding&&self.game.view==View::Third&&!immersive{
            let city=city.as_deref_mut().expect("actual Bus passenger City");let bus=city.buses.as_mut().expect("actual Bus owner");
            let id=bus.owner.ride.vehicle.context("same Bus camera lease")?;
            let v=city.runtime.traffic.vehicle(id).or_else(||owner.as_ref().and_then(|o|o.motion.vehicle(id))).context("same Bus camera body")?;
            let mut followed=camera;for dt in view_time.steps(){followed=match bus.follow.transit_frame(&mut self.game,&ground,crate::native_follow::Transit::Bus(&v.car),Some(followed),dt){Ok(next)=>next,Err(_)=>self.last_camera.unwrap_or(camera)};}followed
        }else{camera};
        // Seated first person (native NativeCockpit): the shared in-cab eye at
        // the actual seat of the body drawn this frame, on that same body
        // transform. The chase camera above keeps its own existing clock, so
        // leaving the cab continues it; no second camera clock exists here.
        let seated = !immersive && self.game.view == View::Eye && self.game.driving && self.game.boarding.play.is_none() && self.game.car.two_wheel().is_none();
        let seat = if !seated {
            None
        } else if let Some(o) = owner.as_deref().filter(|o| o.id.is_some() && o.player.city_id() == o.id) {
            let assets = self.van.as_ref().context("same saved road Source assets absent")?;
            o.seat(assets, &self.mvp, &self.game, &ground, &gpu.renderer)?
        } else {
            use crate::cockpit::{Body, Cabin, Seat};
            // The Original Hatch: its formed cabin exists only with the
            // detailed actors; elsewhere the native rule refuses (chase).
            let hatch = self.mvp.formed_hatch.as_ref().filter(|_| self.detailed.is_some() && gpu.renderer.hatch_active());
            Some(Seat { body: Body::OriginalHatch, cabin: hatch.map_or(Cabin::Unavailable, Cabin::Hatch), transform: frame.actors[1].transform })
        };
        let camera = match self.cockpit.update(&self.game, immersive, seat) {
            crate::cockpit::Decision::Eye(eye) => eye,
            crate::cockpit::Decision::Chase => camera,
            crate::cockpit::Decision::Hold => self.last_camera.unwrap_or(camera),
        };
        let camera=if let Some(metro)=metro.as_deref_mut(){metro.trip.camera(if self.game.paused{0.}else{dt},self.overhead_zoom.factor(),self.game.view!=View::Overhead)?.unwrap_or(camera)}else{camera};
        if let Some(o) = owner.as_deref_mut() {
            o.set_in_cab(self.cockpit.city().is_some_and(|id| Some(id) == o.id));
        }
        // Once, at the same final cockpit camera, before genuine people/rig
        // choice. Never interpret a pending cover as an empty shelter grid.
        if self.materials{let weather=weather.as_deref_mut().context("Source rain snow CPU owner")?;if input.street{weather.prepare(&ground,camera.eye,input.weather)?;}else{weather.coverage_ready=false;}}
        let umbrella_pending=input.street&&input.weather.rain>0.2&&weather.as_deref().is_none_or(|w|!w.coverage_ready||w.pending||w.cover[3]<=0.);
        if owner.is_none(){gpu.renderer.clear_buses();}
        // One authenticated area owner for the SAME accepted body cohort. A
        // held city returned above; no area/pose/ID is advanced by camera-only work.
        {
            let mut areas=if let Some(city)=city.as_deref_mut(){
                Some(city.pictures.as_mut().context("same actual car areas owner")?.areas_for(&self.mvp.world.index)?)
            }else{self.car_areas.as_mut().map(|a|a.areas(&self.mvp.world.index)).transpose()?};
            if let Some(areas)=areas.as_deref_mut(){areas.begin();}
            let mut classify=|key:u64,at:[f64;2],lamps:u32|match areas.as_deref_mut(){Some(a)=>a.pack(key,at,lamps,&ground),None=>Ok(lamps)};
            if let Some(owner)=owner.as_deref_mut(){
                let assets=self.van.as_ref().context("same saved Van Source assets absent")?;
                owner.picture_with_areas(assets,&self.game,&ground,camera,gpu.config.width as f32/gpu.config.height as f32,self.session.progress.clock.night(),&mut classify)?;
                if let Some(state)=self.detailed.as_mut(){state.update_with_areas(&self.mvp,&self.game,&ground,camera,presentation.controlled,self.session.progress.clock.night(),Some((owner,assets)),&mut classify)?;}
            }else if let Some(state)=self.detailed.as_mut(){state.update_with_areas(&self.mvp,&self.game,&ground,camera,presentation_dt,self.session.progress.clock.night(),None,&mut classify)?;}
        }
        let post_sky=self.materials.then(||input.sky(camera)).transpose()?;
        if let Some(owner)=owner.as_deref_mut(){
            let assets=self.van.as_ref().context("same saved Van Source assets absent")?;
            if let Some(state)=self.detailed.as_mut(){state.publish_with_original(&self.mvp,owner.player.original_storage(&self.game).0,&self.game,&mut gpu.renderer)?;}
            let car_conditions=self.session.progress.weather.conditions();
            let car_weather=sop_render::formed_sedan::Weather::new(car_conditions.wet as f32,car_conditions.cover as f32)?;
            if let Some(city)=city.as_deref_mut(){
                if !city.picture(owner,&self.mvp,self.traffic_assets.as_ref().context("actual traffic assets")?,&mut self.game,&ground,camera,gpu.config.width as f32/gpu.config.height as f32,self.session.progress.clock.night(),self.session.progress.clock.t,weather.as_deref().context("actual Police visual clock")?.time,view_time,post_sky.as_ref().context("actual Police shared sky")?,car_weather,&mut gpu.renderer,self.umbrellas.as_ref().map(|current|crate::umbrellas::Input{current,cover:weather.as_deref().expect("material Source weather checked"),rain:input.weather.rain,pending:umbrella_pending})).context("Source actual city picture phase")?{return Ok(());}
            }else{owner.publish(assets,&self.game,camera,gpu.config.width as f32/gpu.config.height as f32,&mut gpu.renderer,car_weather)?;}
        }else if let Some(state)=self.detailed.as_mut(){state.publish(&self.mvp,&self.game,&mut gpu.renderer)?;}
        if !umbrella_pending&&let Some(umbrellas)=self.umbrellas.as_mut()&&let Some(city)=city.as_deref(){
            let cover=weather.as_deref().context("Source umbrella published shelter cover")?;
            let view=city.view.as_ref().context("Source umbrella actual people picture")?;
            umbrellas.prepare_with(&city.crowd,input.weather.rain,input.street,u32::try_from(city.epoch)?,&self.mvp.world.index,&gpu.renderer,&mut|x,y,h|cover.umbrella_sheltered(x,y,h),&mut|id|view.umbrella_hand(id))?;
        }
        let now=js_sys::Date::now()/1000.;
        let mut police_fade=0.;
        if let Some(police)=city.as_deref_mut().and_then(|c|c.wanted.police_mut()){
            police.fade.target(police.arrest.fade,now);police_fade=police.fade.value(now);
            if !police.arrest.visible{gpu.renderer.avatar_visible(false);if self.detailed.is_some(){gpu.renderer.detailed_avatar_visible(false)?;}}
        }
        if bus_riding{gpu.renderer.avatar_visible(false);if self.detailed.is_some(){gpu.renderer.detailed_avatar_visible(false)?;}}
        // After the owned body's own cockpit publication (cleared unless that
        // body is the cab): the Original's glass/SELF only with its cab eye.
        gpu.renderer.set_original_hatch_cockpit(self.cockpit.original())?;
        // Source satnav ribbon then blinkers.update(dt, inCar, signal, carPool):
        // only after every body picture of this frame has published.
        if let Some(d)=self.directions.as_deref_mut()&&let crate::source::View::Source(streets)=&ground{
            use sop_core::traffic::CityVehicle;
            let nav_owner=owner.as_deref().map(|o|crate::directions::Owner{epoch:o.epoch,city:o.player.city_id().map(|id|id.encoded())});
            // Source CarPool.matrixOf: the extraction's controlled transform,
            // only where the bank drawing that body holds exactly that matrix.
            let r=&gpu.renderer;let c=&self.game.car;
            let pose=bodies.and_then(|b|b.controlled.map(|pose|(b,pose))).filter(|_|self.game.driving).and_then(|(b,pose)|{
                let m32=pose.render_matrix();let m64=pose.render_matrix_f64().to_cols_array_2d();
                let drawn=match owner.as_deref().and_then(|o|o.player.city_id()){
                    None=>b.frame.actors[1].visible&&(if r.hatch_active(){r.hatch_pose_ready()&&self.detailed.as_ref().and_then(crate::detailed::State::hatch_pose_model)==Some(m32)}else{self.detailed.is_none()}),
                    Some(id) if c.two_wheel().is_some()=>b.cycle.is_some_and(|m|m.id==id)&&city.as_deref().and_then(|c|c.view.as_ref()).and_then(|v|v.player_picture(r,id))==Some(m32),
                    Some(id) if CityVehicle::supported_ambulance_body(c)=>r.ambulance_body_drawn(id,m32).unwrap_or(false),
                    Some(id) if CityVehicle::supported_fire_body(c)=>r.fire_engine_body_drawn(id,m32).unwrap_or(false),
                    Some(id) if CityVehicle::supported_bus_body(c)=>r.bus_body_model(id.encoded())==Some(m64),
                    Some(id) if CityVehicle::supported_police_body(c)=>r.police_body_drawn(id,m32).unwrap_or(false),
                    Some(id) if CityVehicle::supported_heavy_road_body(c)=>r.heavy_road_body_model(id.encoded())==Some(m64),
                    Some(id) if r.source_hatch_id()==Some(id)=>b.city_four_wheel.is_some_and(|f|f.id==id),
                    Some(id)=>b.city_four_wheel.is_some_and(|f|f.id==id)&&r.near_city_body_drawn(id,m32).unwrap_or(false),
                };
                drawn.then_some(pose)
            });
            let terrain=crate::directions::terrain_stamp(streets.cache);
            d.present(&mut gpu.renderer,streets.cache,streets.coverage,&ground,nav_owner.map_or(0,|o|o.epoch),terrain,self.graphics_generation,directions_window&&!immersive,&self.game,nav_owner,pose);
        }

        if let Some(sky)=&post_sky{
            let context=crate::post::Context{epoch:owner.as_deref().map_or(0,|o|o.epoch),night:sky.lighting.dark,wet:input.weather.wet};
            if !self.post_picture.accept(&self.game,&ground,crate::post::Owners{owner:owner.as_deref(),city:city.as_deref()},post,context)?{return Ok(());}
        }
        let mist_candidate=if let Some(mist)=self.mist.as_mut(){
            let context=crate::mist::Context{epoch:owner.as_deref().map_or(0,|o|o.epoch),view_time,zoom:self.overhead_zoom.factor(),street:input.street,fov:camera.fov,aspect:gpu.config.width as f64/gpu.config.height as f64,time:weather.as_deref().context("mist shared visual clock")?.time,amount:input.weather.mist,detail:weather_detail};
            Some(mist.candidate(&self.game,&ground,&self.mvp.world.index,context)?)
        }else{None};
        if let Some(spray)=self.spray.as_mut(){
            let sky=post_sky.as_ref().context("Source spray same accepted sky")?;
            let now=weather.as_deref().context("Source spray shared visual clock")?.time;
            let epoch=owner.as_deref().map_or(0,|o|o.epoch);
            let context=crate::spray::Context{epoch,now,wet:input.weather.wet,rain:input.weather.rain,camera,extent:[gpu.config.width,gpu.config.height],street:input.street};
            if !spray.accept(&self.game,&ground,crate::post::Owners{owner:owner.as_deref(),city:city.as_deref()},&self.mvp.world.index,context)?{return Ok(());}
            spray.project(&self.mvp.world.index,epoch,&gpu.renderer,camera,[gpu.config.width,gpu.config.height],sky)?;
        }
        if let Some(candidate)=mist_candidate{self.mist.as_mut().expect("actual mist candidate owner").publish(candidate);}
        let epoch=owner.as_deref().map_or(0,|o|o.epoch);
        let mist_origin=self.mist.as_ref().and_then(|m|m.picture(&self.mvp.world.index,epoch));
        let volume_bank=if let Some(volume)=self.volume.as_mut(){
            let crate::source::View::Source(s)=&ground else{anyhow::bail!("volume actual Source providers absent");};
            let sources=crate::mist_volume::Sources{cache:s.cache,index:s.index,coverage:s.coverage,inputs:s.sources,traffic:s.grounds,weather:volume_sources};
            let view=self.mist.as_ref().and_then(|m|m.view(&self.mvp.world.index,epoch)).context("volume accepted Source view")?;
            volume.prepare(sources,epoch,view,weather.as_deref().context("volume existing visual phase")?.time,weather_detail&&input.weather.mist>0.01,&gpu.renderer)?
        }else{None};
        let metro_ride=if let Some(metro)=metro{
            let radius=self.overhead_zoom.offscreen_radius(camera.fov,gpu.config.width.max(1)as f64/gpu.config.height.max(1)as f64)?;
            metro.interest=Some(([camera.eye[0],-camera.eye[2]],radius));
            metro.markers.refresh(&ground,[camera.eye[0],-camera.eye[2]],radius,self.game.view!=View::Overhead,self.settings.as_ref().map_or_else(||sop_app::persistence::graphics::AUTO_TIER.settings().street.few_reach,|s|s.metro_few_reach()))?;
            metro.markers.draw(&mut gpu.renderer,camera,gpu.config.width as f32/gpu.config.height as f32,self.game.view!=View::Overhead,post_sky.as_ref().map_or(0.,|s|s.lighting.dark))?;
            if let Some(frame)=metro.trip.frame()?{let prepared=metro.trip.prepared.as_ref().context("Metro actual ride picture")?;gpu.renderer.update_metro_ride(&prepared.geometry,Some(frame))?;true}else{gpu.renderer.clear_metro_ride();false}
        }else{false};
        self.last_camera=Some(camera);
        if let Some(city)=city{
            self.audio.doors(door_events,&self.game,camera)?;
            for e in &city.pictures.as_ref().context("actual city door staging")?.doors{self.audio.doors_at(&[([e.x,e.y],e.count)],&self.game,camera)?;}
        }else if door_count==0 {self.audio.doors(door_events,&self.game,camera)?;}else{
            let mut doors=[([self.game.car.x,self.game.car.y],door_events);3];
            for(i,event)in extra_doors.into_iter().flatten().enumerate(){doors[i+1]=([event.x,event.y],event.count);}
            self.audio.doors_at(&doors[..door_count+1],&self.game,camera)?;
        }
        if immersive {return Ok(());}
        match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(output)
            | wgpu::CurrentSurfaceTexture::Suboptimal(output) => {
                let view = output.texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(if self.materials{gpu.config.format.remove_srgb_suffix()}else{gpu.renderer.format}),
                    ..Default::default()
                });
                if self.materials {
                    gpu.renderer.stage_car_environment(input.car_environment())?;
                    let weather=weather.context("Source rain snow CPU owner")?;
                    let x=camera.target[0];let y=-camera.target[2];
                    let support=sop_core::play::Ground::terrain_height(&ground,x,y).is_finite().then_some(camera.target[1]);
                    let height=if input.street{100.}else{camera.eye[1]-camera.target[1]};
                    let radius=height*(camera.fov.to_radians()/2.).tan()*1f64.hypot(gpu.config.width as f64/gpu.config.height as f64)+15.;
                    if support.is_none(){weather.pending=true;}
                    self.material_draws=Some(gpu.material_frame(&view,camera,input,weather,support,radius,post,mist_origin,(epoch,volume_bank),self.post_picture.scene().context("actual accepted Source post scene")?,post_sky.as_ref().context("same post/Source sky")?,police_fade,metro_ride)?);
                }else{gpu.renderer.draw_frame(&view,gpu.depth.as_ref().context("legacy depth")?,camera,gpu.config.width,gpu.config.height,None);}
                gpu.renderer.queue.present(output);
                self.frames += 1;
                self.unavailable_frames = 0;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.unavailable_frames = self.unavailable_frames.saturating_add(1);
                ensure!(
                    self.unavailable_frames <= 8,
                    "browser canvas remained unavailable after reconfiguration"
                );
                gpu.surface.configure(&gpu.renderer.device, &gpu.config)
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {}
            wgpu::CurrentSurfaceTexture::Validation => bail!("browser surface validation failed"),
        }
        Ok(())
    }

    fn snapshot(&self) -> Result<String> {
        let mut status=serde_json::json!({"game":self.game,"handling":"physical",
            "backend":self.backend,"overhead_zoom":self.overhead_zoom.factor(),"camera":self.last_camera.map(|c|serde_json::json!({"eye":c.eye,"target":c.target,"up":c.up,"fov":c.fov,"near":c.near})),"frames":self.frames,"fixed_steps":self.steps,"control_frame":self.frame_control.receipt(),
            "width":self.canvas.width(),"height":self.canvas.height(),"graphics":{"generation":self.graphics_generation,"ready":self.gpu.is_some()&&!self.graphics_lost(),"lost":self.graphics_lost(),"destroyed_by_host":self.destroyed_by_host,"callback_observed":self.gpu.as_ref().is_some_and(|g|g.renderer.device_loss().is_lost()),"previous_callback_observed":self.previous_loss_callback},
            "saved_road":self.van.as_ref().map(|a|a.status()),"saved_road_gpu_ready":self.van.as_ref().zip(self.gpu.as_ref()).is_some_and(|(v,g)|v.ready(&g.renderer)),"saved_van":self.van.as_ref().filter(|a|a.request()==crate::van::Request::Van).map(|a|a.status()),"saved_van_gpu_ready":self.van.as_ref().zip(self.gpu.as_ref()).is_some_and(|(v,g)|v.ready(&g.renderer)),"texture_resolution":self.texture_resolution_status(),"resolution":self.resolution_status(),"source_materials":{"requested":self.materials,"ready":self.gpu.as_ref().is_some_and(|g|g.target.is_some()),"draws":self.material_draws,"xr_ready":!self.materials,"road_transport":self.van.as_ref().zip(self.gpu.as_ref()).map(|(_,g)|g.renderer.road_pose_transport()),"road_pose_texture_bytes":self.van.as_ref().zip(self.gpu.as_ref()).map(|(_,g)|g.renderer.retained_road_pose_texture_bytes()),"bus":self.gpu.as_ref().and_then(|g|g.renderer.buses_status()),"passages":self.gpu.as_ref().map(|g|serde_json::json!({"ready":g.renderer.native_passages_ready(),"gpu_bytes":g.renderer.retained_native_passage_gpu_bytes()})),"formed":self.gpu.as_ref().map(|g|serde_json::json!({"sedan":{"ready":g.renderer.formed_sedan_ready(),"instances":g.renderer.formed_sedan_instance_count(),"gpu":g.renderer.retained_formed_sedan_bytes()},"coupe":{"ready":g.renderer.formed_coupe_ready(),"instances":g.renderer.formed_coupe_instance_count(),"gpu":g.renderer.retained_formed_coupe_bytes(),"status":g.renderer.formed_coupe_status()}})),"actor_contract":if self.detailed.is_some(){"detailed"}else{"portable_canonical"},"detailed":self.detailed.as_ref().map(|d|d.status()),"detailed_gpu_ready":self.detailed.as_ref().zip(self.gpu.as_ref()).is_some_and(|(d,g)|d.ready(&g.renderer)),"full_native_parity":false},"streaming":self.source.as_ref().map(|s|s.status()),"cpu_ledger":self.cpu_ledger(),"area":self.mvp.world.index.area,"source_saves_connected":true,"progress":self.session.progress.snapshot(),"weather":self.weather_status(),"audio":self.audio.snapshot(),"horn_gameplay":self.horn_gameplay.status(),"gamepad":{"connected":self.pad.connected(),"using":self.pad.using_pad()},"settings":self.settings.as_ref().map(|s|s.status(self.minimap_supported())),"first_person":self.eye.status(),"cockpit":self.cockpit.status(self.gpu.as_ref().map(|g|g.renderer.cockpit_visibility())),"minimap":{"supported":self.minimap_supported(),"enabled":self.minimap_on(),"capable":self.minimap_capable,"pixel_ratio":self.pixel_ratio,"picture":self.minimap.as_ref().map(|m|m.status(self.gpu.as_ref().map(|g|&g.renderer)))},"xr":self.xr_graphics.as_ref().map(|x|serde_json::json!({"active":true,"eye_frames":x.eye_frames,"width":x.gpu.config.width,"height":x.gpu.config.height}))});
        status["shadows"]=serde_json::json!({"ready":self.shadows_ready(),"current":self.shadow_quality,"resources":self.gpu.as_ref().map(|g|g.renderer.shadow_resources()),"raw_depth_alias":self.backend=="webgl2","recipe_cpu_bytes":self.gpu.as_ref().map_or(0,|g|g.shadow_recipe_cpu_bytes()),"maps":self.gpu.as_ref().and_then(|g|g.renderer.shadow_map_sizes()),"close_texture_bytes":self.gpu.as_ref().and_then(|g|g.renderer.shadow_close_texture_bytes())});
        status["controls_help"]=serde_json::json!({"open":self.controls_help.is_some(),"cpu_bytes":self.controls_help.as_ref().map_or(0,|h|h.bytes())});
        if self.traffic_assets.is_some(){status["traffic_picture"]=self.gpu.as_ref().map(|g|serde_json::json!({"avatars":g.renderer.city_avatar_status(),"avatar_buffers":g.renderer.retained_city_avatar_buffer_bytes(),"avatar_textures":g.renderer.retained_city_avatar_texture_bytes(),"transport":g.renderer.road_pose_transport()})).into();}
        status["mist"]=self.mist.as_ref().map(|m|m.status(&self.mvp.world.index,self.source.as_ref().and_then(|s|s.physics.as_ref()).and_then(|p|p.owner.as_ref()).map_or(0,|o|o.epoch),self.material_draws.as_ref().map_or(0,|d|d.mist_sheets))).into();
        status["mist_mode"]=self.mist_mode.to_string().into();
        status["radio"]=self.radio.status();
        status["directions"]=self.directions.as_ref().map(|d|{let mut v=d.status(self.gpu.as_ref().map(|g|&g.renderer));v["map_unavailable"]=self.map_unavailable().into();v["ribbon_ready"]=d.ribbon_ready(self.graphics_generation).into();v}).into();
        status["mist_volume"]=self.volume.as_ref().zip(self.source.as_ref()).zip(self.gpu.as_ref()).map(|((v,s),gpu)|v.status(crate::mist_volume::Sources{cache:&s.cache,index:&s.index,coverage:&s.coverage,inputs:&s.sources,traffic:s.grounds.as_ref(),weather:s.weather_grounds.as_ref()},&gpu.renderer)).into();
        status["spray"]=serde_json::json!({"requested":self.spray.is_some(),"picture":self.spray.as_ref().map(crate::spray::State::status),"renderer":self.gpu.as_ref().and_then(|g|g.renderer.spray_status())});
        status["umbrellas"]=serde_json::json!({"requested":self.umbrellas.is_some(),"pending":self.umbrellas.is_some()&&self.game.view!=View::Overhead&&self.session.progress.weather.conditions().rain>0.2&&self.source.as_ref().is_none_or(|s|!s.weather.coverage_ready||s.weather.pending||s.weather.cover[3]<=0.),"renderer":self.gpu.as_ref().and_then(|g|g.renderer.umbrella_status()),"picture":self.umbrellas.as_ref().zip(self.source.as_ref()).and_then(|(u,s)|s.traffic.as_ref().and_then(|c|u32::try_from(c.epoch).ok().map(|epoch|u.status(epoch,&s.index,self.last_camera.map(|c|c.eye)))))});
        status["car_environment"]=serde_json::json!({"renderer":self.gpu.as_ref().and_then(|g|g.renderer.car_environment_status()),"foreground":self.car_areas.as_ref().map(crate::car_environment::Owner::status),"traffic":self.source.as_ref().and_then(|s|s.traffic.as_ref()).and_then(|c|c.pictures.as_ref()).map(|p|p.areas.status())});
        status["post"]=serde_json::json!({"requested":self.materials,"ready":self.source_glow_ready(),
            "glow":self.post_settings().glow,"fixed":self.post_asked.is_some(),"motion_blur_supported":self.source_motion_ready(),"motion_asked_off":self.blur_asked_off,"blur_full":self.blur_full,"motion_blur_requested":self.settings.as_ref().is_none_or(|s|s.motion_blur())&&!self.blur_asked_off,"motion_depth":if self.source_motion_ready(){"ready"}else{"unavailable"},"ambient_supported":self.source_glow_ready()&&self.post_request.asked.is_none(),"ambient_ready":self.source_ambient_ready(),"ambient_level":self.post_settings().ao_level,"ambient_asked":self.post_request.asked,"picture":self.post_picture.status(),
            "renderer":self.gpu.as_ref().and_then(|g|g.renderer.source_post_status()),
            "target_texture_bytes":self.gpu.as_ref().and_then(|g|g.target.as_ref()).map_or(0,|t|t.post_texture_bytes()),
            "target_buffer_bytes":if self.materials{sop_render::source_post::BLUR_BUFFER_BYTES}else{0},
            "gpu_uniform":self.gpu.as_ref().and_then(|g|g.renderer.source_post_status()).map_or(0,|p|p.uniform_bytes),"gpu_queue_allowance":if self.materials{sop_render::source_post::GLOW_QUEUE_BYTES+if self.ambient_prepared{sop_render::source_post::AMBIENT_QUEUE_BYTES}else{0}}else{0},
            "cpu_retained":if self.materials{sop_render::source_post::GLOW_CPU_RETAINED_BYTES}else{0},"cpu_cold_allowance":if self.ambient_prepared{sop_render::source_post::AMBIENT_CPU_COLD_BYTES}else{sop_render::source_post::GLOW_CPU_COLD_BYTES}});
        Ok(serde_json::to_string(&status)?)
    }
}

impl WebGame {
    /// The Source cache CPU ledger with this host's named same-cache owners,
    /// each read from its own loan (status numbers, no differences).
    fn cpu_ledger(&self) -> Option<serde_json::Value> {
        let source = self.source.as_ref()?;
        let n = |v: &serde_json::Value| v.as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        let road = self.van.as_ref().map(|a| a.status());
        let road = road.as_ref();
        let owned = source.physics.as_ref().and_then(|p| p.owner.as_ref()).map(|o| o.status());
        let (header, picture) = self.minimap.as_ref().map_or((0, 0), |m| m.cpu_loans());
        // The audio synth loan includes weather and both query buffers. The
        // density has its own permanent loan; count each actual owner once.
        let audio = self.audio.snapshot();
        Some(source.cpu_ledger(&[
            ("foreground_audio", n(&audio["synth"]["cpu_charge"])),
            ("car_radio", self.radio.bytes()),
            ("controls_help",self.controls_help.as_ref().map_or(0,|h|h.bytes())),
            ("tyre_query", n(&audio["tyre"]["cpu_charge"])),
            ("ambience_density", n(&audio["ledger"]["density"])),
            ("road_assets", road.map_or(0, |r| n(&r["retained_cpu"]))),
            ("bus_family", road.map_or(0, |r| n(&r["bus"]["retained_cpu"]))),
            ("formed_family", road.map_or(0, |r| n(&r["formed"]["retained_cpu"]))),
            ("owned_body", owned.as_ref().map_or(0, |o| n(&o["cpu"]))),
            ("traffic_assets",self.traffic_assets.as_ref().map_or(0,|t|t.cpu_bytes())),
            ("actor_queue_callbacks",source.actor_frame_cpu_bytes()),
            ("pipeline_recipes",self.gpu.as_ref().map_or(0,|g|g.shadow_recipe_cpu_bytes())+self.xr_graphics.as_ref().map_or(0,|x|x.gpu.shadow_recipe_cpu_bytes())),
            ("pending_shadow_recipes",self.gpu.as_ref().and_then(|g|g.shadow_failed.as_ref()).map_or(0,|c|c.cpu.bytes())+self.xr_graphics.as_ref().and_then(|x|x.gpu.shadow_failed.as_ref()).map_or(0,|c|c.cpu.bytes())),
            ("texture_rows",self.gpu.as_ref().map_or(0,|g|g.renderer.picture_status().paid_row_bytes)+self.xr_graphics.as_ref().map_or(0,|x|x.gpu.renderer.picture_status().paid_row_bytes)),
            ("source_targets",self.gpu.as_ref().map_or(0,|g|g.target_credit.as_ref().map_or(0,|c|c.bytes().0)+g.target_failed_credit.as_ref().map_or(0,|c|c.bytes().0))),
            ("umbrellas",self.umbrellas.as_ref().map_or(0,crate::umbrella_picture::State::bytes)),
            ("umbrella_renderer",self.umbrella_renderer_cpu.as_ref().map_or(0,sop_world::streaming::TemporaryCpu::bytes)),
            ("spray",self.spray.as_ref().map_or(0,crate::spray::State::bytes)),
            ("spray_renderer",self.spray_renderer_cpu.as_ref().map_or(0,sop_world::streaming::TemporaryCpu::bytes)),
            ("mist",self.mist.as_ref().map_or(0,crate::mist::State::bytes)),
            ("mist_volume_picture",self.volume.as_ref().map_or(0,crate::mist_volume::State::bytes)),
            ("mist_volume_renderer",self.volume_renderer_cpu.as_ref().map_or(0,sop_world::streaming::TemporaryCpu::bytes)),
            ("foreground_car_areas",self.car_areas.as_ref().map_or(0,crate::car_environment::Owner::bytes)),
            ("minimap_header", header),
            ("minimap_picture", picture),
            ("directions", self.directions.as_ref().map_or(0, |d| d.cpu_bytes())),
        ]))
    }
}

fn ensure_browser_profile(materials:bool,detailed:bool)->Result<()>{ensure!(!detailed||materials,"Detailed actors require Source materials");Ok(())}
