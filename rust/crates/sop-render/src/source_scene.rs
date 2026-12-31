//! Explicit opt-in coherent base lighting, not default High/Ultra scene parity.
crate::antialiasing::visit::fields!(ReadySourceScene; world, station_glass, chip_pipeline, area_world, actor, traffic, canopy, tunnel, hatch, avatar, output, present, fade, hud, dome; owner,samples=>{owner.samples=samples;});
#[path="lamp_shadows/posed.rs"]
pub(crate) mod lamp_posed;
#[path="lamp_shadows/window.rs"]
pub(crate) mod window_shadow;
use crate::{
    CameraUniform, Renderer,
    actors::Actor,
    diagnostics::DrawStats,
    grade::GradeUniform,
    lighting::SourceLightingSnapshot,
    shared_atmosphere::{AtmosphereUniform, AtmosphereView},
    shared_lighting::{self, LightingUniform},
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
use sop_core::Camera;
use std::sync::Arc;
use web_time::Instant;
use wgpu::util::DeviceExt;
/// Available only inside the main view. Secondary cameras, depth prepasses
/// and shadow encoders never inherit a street-level occlusion decision.
#[derive(Clone,Copy)]
pub(crate) struct MainView<'a> {
    pub matrix:&'a [[f32;4];4],
    #[cfg(not(target_arch="wasm32"))]
    window:Option<&'a crate::street_visibility::Window>,
}
impl MainView<'_> {
    pub fn hidden(self,bounds:[[f32;3];2])->bool{
        #[cfg(not(target_arch="wasm32"))]
        {self.window.is_some_and(|v|v.hidden(bounds))}
        #[cfg(target_arch="wasm32")]
        {let _=bounds;false}
    }
}
impl DrawStats {
    pub(crate) fn omitted_street_part(&mut self, triangles:u64){
        self.street_occluded+=1;
        self.street_occluded_triangles+=triangles;
    }
}
pub const MAX_TARGET_BYTES: u64 = 128 * 1024 * 1024;
pub const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
// Source surface.ts uses DoubleSide for visible base ground. Preserve its
// underground bore range and explicitly one-sided walls; only select the
// existing back-face-capable picture pipeline for this actual view/role.
/// The ground lies over an eye on the way down to the metro; only its upper side is there to see.
fn from_above(role: sop_world::render_roles::Role) -> bool {
    use sop_world::render_roles::Role::*;
    matches!(role, GroundBase | GroundOverlay | GroundUtility | GroundCourtPaint | GroundRoadPaint | GroundTactile | RoadLanePaint | RoadParkingPaint | RoadArrowPaint)
}
fn ground_base_double(
    role: sop_world::render_roles::Role,
    authored: bool,
    view: (bool, bool),
) -> bool {
    authored || (view == (true, true) && role == sop_world::render_roles::Role::GroundBase)
}
fn elapsed(start: Option<Instant>) -> f64 {
    start.map_or(0., |t| t.elapsed().as_secs_f64() * 1000.)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum SourceProfile {
    BaseLightingNoPost,
    BaseLightingAtmosphereNoPost,
}
/// Explicit retained actor contract; Native callers keep the strict default.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SourceActors {NativeDetailed,PortableCanonical}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Bgra8Unorm,
    Rgba8Unorm,
}
impl OutputFormat {
    pub const fn format(self) -> wgpu::TextureFormat {
        match self {
            Self::Bgra8Unorm => wgpu::TextureFormat::Bgra8Unorm,
            Self::Rgba8Unorm => wgpu::TextureFormat::Rgba8Unorm,
        }
    }
    fn index(self) -> usize {
        match self {
            Self::Bgra8Unorm => 0,
            Self::Rgba8Unorm => 1,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceExtent {
    width: u32,
    height: u32,
    viewport:[u32;2],
}
impl SourceExtent {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        ensure!(
            width > 0 && height > 0,
            "source target extent must be nonzero (skip minimized windows)"
        );
        Ok(Self { width, height,viewport:[width,height] })
    }
    /// Physical output viewport owns camera aspect; render pixels may differ.
    pub const fn with_viewport(mut self,viewport:Self)->Self{self.viewport=[viewport.width,viewport.height];self}
    pub fn viewport(self)->Self{Self{width:self.viewport[0],height:self.viewport[1],viewport:self.viewport}}
    pub fn aspect64(self)->f64{f64::from(self.viewport[0])/f64::from(self.viewport[1])}
    pub fn scaled(self)->bool{[self.width,self.height]!=self.viewport}
    pub fn aspect(self)->f32{self.viewport[0]as f32/self.viewport[1]as f32}
    pub const fn width(self) -> u32 {
        self.width
    }
    pub const fn height(self) -> u32 {
        self.height
    }
}
/// Caller must create this actual non-sRGB view with the declared size/format;
/// wgpu validates the underlying attachment. Native surface/capture owns it.
pub struct OutputAttachment<'a> {
    pub view: &'a wgpu::TextureView,
    pub extent: SourceExtent,
    pub format: OutputFormat,
}
#[derive(Clone, Copy, Debug)]
pub struct SourceFramePacket {
    lighting: LightingUniform,
    grade: GradeUniform,
    background: [f64; 3],
    atmosphere: Option<AtmosphericFrame>,
    native_stone: Option<crate::native_stone::NativeStoneFrame>,
    native_display: Option<crate::native_display::NativeDisplayFrame>,
    roof_clutter_visible: bool,
    native_windows: Option<crate::native_windows::NativeWindowFrame>,
    native_masonry: bool,
    native_metals: bool,
    native_finish: bool,
    native_paint: Option<crate::native_paint::NativePaintInput>,
    native_shop_signs: bool,
    overlays: SourceOverlays,
    metro_ride: bool,
    #[cfg(not(target_arch="wasm32"))]
    all_street_chunks: bool,
    navigation_map:bool,
    native_asphalt: Option<crate::native_asphalt::Input>,
    native_pavement:bool,
    native_passages:bool,
    native_setts:bool,
    land_use:Option<crate::land_use::Input>,
    mapped_fences:Option<crate::mapped_fences::Input>,
    street_vegetation:Option<crate::street_vegetation::Input>,
    static_tram:Option<crate::static_tram::Input>,
    mapped_water:Option<crate::mapped_water::Input>,
    precipitation:Option<crate::precipitation::Input>,
    street_lamps:Option<crate::street_lamps::Input>,
    sun_shadows:Option<crate::sun_shadows::Input>,
    people_simple:bool,
    #[cfg(not(target_arch="wasm32"))]
    car_probe:Option<crate::car_probe::Input>,
    post:Option<crate::source_post::PostFrame>,
    /// Source wet-street mirror (mirror.ts renderMirror) for this camera/extent.
    mirror:Option<crate::source_mirror::MirrorFrame>,
    charles_arches:bool,
    standing_signs:bool,
    charles_statues:(u64,bool),
    charles_stone:Option<crate::charles_stone::Input>,
    /// Source river model mirror (mirror.ts renderRiverMirror) for this frame.
    river_mirror:Option<crate::source_river_mirror::RiverRequest>,
}
/// Native presentation policy after the existing HDR grade/OETF. Photo UI is
/// outside Source's canvas; a clean exported framebuffer includes neither HUD
/// nor minimap. No resource/lighting/shader state is replaced or cleared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SourceOverlays {
    #[default]
    Game,
    PanelOnly,
    None,
}
impl SourceOverlays {
    pub const fn minimap(self) -> bool {
        matches!(self, Self::Game)
    }
    pub const fn hud(self) -> bool {
        !matches!(self, Self::None)
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct AtmosphericFrame {
    pub uniform: AtmosphereUniform,
    pub view: AtmosphereView,
}
impl SourceFramePacket {
    #[cfg(not(target_arch="wasm32"))]
    pub fn with_car_probe(mut self,input:crate::car_probe::Input)->Self{self.car_probe=Some(input);self}
    /// A pending donor keeps completed cubes but must never advance capture.
    #[cfg(not(target_arch="wasm32"))]
    pub fn hold_car_probe(mut self)->Self{self.car_probe=None;self}
    pub fn with_people_shadows(mut self,simple:bool)->Self{self.people_simple=simple;self}
    pub fn with_standing_signs(mut self,enabled:bool)->Self{self.standing_signs=enabled;self}
    pub fn with_charles_stone(mut self,street:bool)->Result<Self>{let cut=self.native_windows.as_ref().context("Charles actual Source cut frame")?.source_cut();self.charles_stone=Some(crate::charles_stone::Input{street,cut});Ok(self)}
    pub fn with_charles_statues(mut self,mask:u64,detail:bool)->Self{self.charles_statues=(mask,detail);self}
    pub fn with_charles_arches(mut self,visible:bool)->Self{self.charles_arches=visible;self}
    pub fn with_native_asphalt(mut self, input: crate::native_asphalt::Input) -> Result<Self> {
        ensure!(self.atmosphere.is_some(), "asphalt requires coherent atmosphere packet");
        self.native_asphalt = Some(input);
        Ok(self)
    }
    pub fn with_sun_shadows(mut self,input:crate::sun_shadows::Input)->Result<Self>{ensure!(self.atmosphere.is_some(),"shadows require same Source atmosphere");self.sun_shadows=Some(input);Ok(self)}
    pub fn with_street_lamps(mut self,input:crate::street_lamps::Input)->Result<Self>{ensure!(self.atmosphere.is_some(),"lamps require actual atmosphere");self.street_lamps=Some(input);Ok(self)}
    pub fn with_precipitation(mut self,input:crate::precipitation::Input)->Result<Self>{ensure!(self.atmosphere.is_some(),"precipitation requires same Source atmosphere");self.precipitation=Some(input);Ok(self)}
    pub fn with_mapped_water(mut self,input:crate::mapped_water::Input)->Result<Self>{ensure!(self.native_asphalt.is_some(),"water requires actual shared weather");self.mapped_water=Some(input);Ok(self)}
    pub fn with_static_tram(mut self,input:crate::static_tram::Input)->Result<Self>{ensure!(self.native_asphalt.is_some()&&self.native_pavement,"tram requires same actual ground/weather resources");ensure!(input.view_ready(),"deck held view unavailable");self.static_tram=Some(input);Ok(self)}
    pub fn with_street_vegetation(mut self,input:crate::street_vegetation::Input)->Self{self.street_vegetation=Some(input);self}
    pub fn with_mapped_fences(mut self,input:crate::mapped_fences::Input)->Self{self.mapped_fences=Some(input);self}
    pub fn with_land_use(mut self,input:crate::land_use::Input)->Result<Self>{ensure!(self.native_asphalt.is_some(),"land requires same actual ground-weather frame");self.land_use=Some(input);Ok(self)}
    pub fn with_native_setts(mut self)->Result<Self>{ensure!(self.native_asphalt.is_some(),"setts requires actual shared ground-weather frame");self.native_setts=true;Ok(self)}
    pub fn with_native_passages(mut self)->Result<Self>{ensure!(self.atmosphere.is_some(),"passages require the same actual atmosphere frame");self.native_passages=true;Ok(self)}
    pub fn with_native_pavement(mut self)->Result<Self>{ensure!(self.native_asphalt.is_some(),"pavement requires same actual ground-weather frame");self.native_pavement=true;Ok(self)}
    pub fn from_snapshot(
        snapshot: &SourceLightingSnapshot,
        look_enabled: bool,
        diagnostic_background_linear: [f64; 3],
    ) -> Result<Self> {
        ensure!(
            diagnostic_background_linear
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=65504.).contains(&v)),
            "diagnostic background must be finite linear HalfFloat-range RGB"
        );
        Ok(Self {
            lighting: LightingUniform::from_snapshot(snapshot)?.with_look(look_enabled),
            grade: GradeUniform::current_from_snapshot(snapshot, look_enabled)?,
            background: diagnostic_background_linear,
            atmosphere: None,
            native_stone: None,
            native_display: None,
            roof_clutter_visible: true,
            native_windows: None,
            native_masonry: false,
            native_metals: false,
            native_finish: false,
            native_paint: None,
            native_shop_signs: false,
            overlays: SourceOverlays::Game,
            metro_ride: false,
            #[cfg(not(target_arch="wasm32"))]
            all_street_chunks: false,
            navigation_map:false,
            native_asphalt: None,
            native_pavement:false,
            native_passages:false,
            native_setts:false,land_use:None,mapped_fences:None,street_vegetation:None,static_tram:None,mapped_water:None,precipitation:None,street_lamps:None,sun_shadows:None,people_simple:false,
            post:None,
            mirror:None,
            #[cfg(not(target_arch="wasm32"))]
            car_probe:None,
            charles_arches:false,standing_signs:false,
            charles_statues:(0,false),
            charles_stone:None,
            river_mirror:None,
        })
    }
    /// Source High/Ultra postprocessing for this exact camera/extent/grade.
    /// Settings with post off leave the packet on the plain grade path. Call
    /// AFTER with_screen_fade (fade is unchanged; it only reads the grade).
    pub fn with_post(
        mut self,
        settings: crate::source_post::PostSettings,
        scene: &crate::source_post::PostScene,
        camera: Camera,
        extent: SourceExtent,
    ) -> Result<Self> {
        if !settings.on() {
            self.post = None;
            return Ok(self);
        }
        // Same f32 aspect rounding as CameraUniform for this target.
        let (projection, view) = camera.matrices(extent.aspect());
        self.post = Some(crate::source_post::PostFrame::new_for_aspect(
            settings,
            scene,
            projection,
            view,
            [extent.width, extent.height],
            f64::from(self.grade.exposure()),extent.aspect64(),
        )?);
        Ok(self)
    }
    pub fn post(&self) -> Option<&crate::source_post::PostFrame> {
        self.post.as_ref()
    }
    /// Source renderMirror for this exact camera and drawing buffer: the camera
    /// reflected in the plane at `ground` (main.ts camGround). The caller has
    /// applied the gate (Full mirror chosen, ground wet > 0.02, ground ready).
    pub fn with_mirror(mut self, camera: Camera, extent: SourceExtent, ground: f64) -> Result<Self> {
        ensure!(self.atmosphere.is_some(), "mirror requires the same Source atmosphere frame");
        // Only the Source ground materials read it; without their frame nothing would.
        if self.native_asphalt.is_none() {
            return Ok(self);
        }
        self.mirror = Some(crate::source_mirror::MirrorFrame::new_for_aspect(
            crate::source_mirror::ViewInput { eye: camera.eye, target: camera.target, up: camera.up, fov: camera.fov, near: camera.near },
            [extent.width, extent.height],
            ground,extent.aspect(),
        )?);
        Ok(self)
    }
    pub fn mirror(&self) -> Option<&crate::source_mirror::MirrorFrame> {
        self.mirror.as_ref()
    }
    /// Source renderRiverMirror for this frame: the caller applied main.ts'
    /// gate and renderRiverMirror's cadence. Only the water reads it, so it
    /// needs this packet's water frame.
    pub fn with_river_mirror(mut self, request: crate::source_river_mirror::RiverRequest) -> Result<Self> {
        ensure!(self.atmosphere.is_some(), "river mirror requires the same Source atmosphere frame");
        ensure!(self.mapped_water.is_some(), "river mirror requires this frame's water");
        self.river_mirror = Some(request);
        Ok(self)
    }
    pub fn river_mirror(&self) -> Option<&crate::source_river_mirror::RiverRequest> {
        self.river_mirror.as_ref()
    }
    /// This packet draws the mapped water (whose shading reads the river mirror).
    pub const fn mapped_water_drawn(&self) -> bool {
        self.mapped_water.is_some()
    }
    pub fn with_overlays(mut self, overlays: SourceOverlays) -> Self {
        self.overlays = overlays;
        self
    }
    pub fn with_screen_fade(mut self,alpha:f32)->Result<Self>{self.grade=self.grade.with_screen_fade(alpha)?;Ok(self)}
    #[cfg(not(target_arch="wasm32"))]
    pub fn with_all_street_chunks(mut self,show:bool)->Self{self.all_street_chunks=show;self}
    pub fn with_navigation_map(mut self,active:bool)->Self{self.navigation_map=active;self}
    pub fn overlays(&self) -> SourceOverlays {
        self.overlays
    }
    pub fn with_metro_ride(mut self, active:bool) -> Self {
        self.metro_ride=active;
        self
    }
    /// Shared lighting/grade/atmosphere packet only. Optional material writes
    /// Asphalt adds48B/one call only with a ready kit+input. Other materials
    /// add192B/two calls for ready stone and32B/one call EACH for display/windows in
    /// DrawStats only when the matching optional packets/kits are used.
    pub const fn upload_bytes(&self) -> u64 {
        if self.atmosphere.is_some() { 480 } else { 176 }
    }
    pub fn from_sky_frame(
        frame: &crate::atmosphere::SourceSkyFrame,
        look_enabled: bool,
        view: AtmosphereView,
    ) -> Result<Self> {
        let mut packet = Self::from_snapshot(
            &frame.lighting,
            look_enabled,
            frame.atmosphere.plain_background,
        )?;
        packet.atmosphere = Some(AtmosphericFrame {
            uniform: AtmosphereUniform::from_sky_frame(frame, view)?,
            view,
        });
        Ok(packet)
    }
    pub(crate) fn atmospheric(&self) -> Option<&AtmosphericFrame> {
        self.atmosphere.as_ref()
    }
    /// One accepted Source recipe, including capture/reflection/probe frames.
    /// Updates the existing material snapshots without resetting any quality,
    /// roof/weather parameters or their shared camera/lighting identities.
    pub fn with_cutaway(mut self,p:sop_core::source_cutaway::Picture)->Result<Self>{
        ensure!(p.valid(),"actual Source cutaway packet");
        let a=self.atmosphere.as_mut().context("Source cutaway atmosphere unavailable")?;
        a.uniform=a.uniform.with_cutaway(p)?;
        self.native_stone=self.native_stone.map(|f|f.with_cut(p.cut));
        self.native_display=self.native_display.map(|f|f.with_cut(p.cut));
        self.native_windows=self.native_windows.map(|f|f.with_cut(p.cut));
        Ok(self)
    }
    /// Native representative material packet from this SAME light/camera state.
    /// Window and capture extents must each build their own coherent packet.
    pub fn with_native_stone(
        mut self,
        camera: Camera,
        extent: SourceExtent,
        wet: f32,
        dirt: bool,
    ) -> Result<Self> {
        let frame = crate::native_stone::NativeStoneFrame::new(
            camera,
            extent.aspect(),
            &self.lighting,
            wet,
            dirt,
        )?;
        self.atmosphere
            .as_ref()
            .context("native stone packet requires atmospheric source profile")?
            .view
            .check_camera(frame.camera(), extent)?;
        self.native_stone = Some(frame.with_cut(self.atmosphere.as_ref().unwrap().uniform.cutaway().cut));
        self.native_display = None;
        self.native_windows = None;
        self.native_masonry = false;
        self.native_metals = false;
        self.native_finish = false;
        self.native_paint = None;
        self.native_shop_signs = false;
        Ok(self)
    }
    pub fn with_native_display(mut self, close_relief: bool) -> Result<Self> {
        self.native_display = Some(crate::native_display::NativeDisplayFrame::new(
            self.native_stone
                .context("display packet requires native stone snapshot")?,
            close_relief,
        ));
        self.native_windows = None;
        self.native_masonry = false;
        self.native_metals = false;
        self.native_finish = false;
        self.native_paint = None;
        self.native_shop_signs = false;
        Ok(self)
    }
    /// Actual cached Source material controls only. Does not rebuild geometry,
    /// allocate resources, alter support or change the accepted light/camera.
    pub fn with_ground_materials(mut self,c:sop_world::ground_quality::Controls)->Self{
        self.lighting=self.lighting.with_look(c.look);self.grade=self.grade.with_look(c.look);
        self.native_stone=self.native_stone.map(|f|f.with_look(c.look));
        self.native_display=self.native_display.map(|f|f.with_ground_controls(c));
        self.native_windows=self.native_windows.map(|f|f.with_ground_controls(c));
        self.native_asphalt=self.native_asphalt.map(|f|f.with_ground_controls(c));
        self
    }
    /// Same accepted Source roof controls; the existing16B roof weather owner
    /// is shared by raw IPR, OSM, optional clutter and SurveyRoof landmarks.
    pub fn with_native_roof_quality(mut self,detail:bool,clutter:bool)->Self{self.roof_clutter_visible=clutter;if let Some(w)=&mut self.native_windows{w.set_roof_quality(detail,clutter);}self}
    /// Street models include the optional close overhead view. Keep the
    /// material flags together on initial, live and captured frames.
    pub fn with_building_view(self,ground:sop_world::ground_quality::Controls,roofs:bool,clutter:bool,models:bool)->Self{
        let mut frame=self.with_ground_materials(ground).with_native_roof_quality(roofs,clutter);
        if let Some(w)=&mut frame.native_windows{w.set_street_facades(models);}
        frame
    }
    pub fn with_native_roof_snow(mut self,snow:f64)->Result<Self>{if let Some(w)=&mut self.native_windows{w.set_roof_snow(snow)?;}Ok(self)}
    pub fn with_native_windows(mut self, room_detail: bool) -> Result<Self> {
        self.native_windows = Some(crate::native_windows::NativeWindowFrame::new(
            self.native_display
                .context("windows require same display snapshot")?,
            room_detail,
        ));
        self.native_masonry = false;
        self.native_metals = false;
        self.native_finish = false;
        self.native_paint = None;
        self.native_shop_signs = false;
        Ok(self)
    }
    pub fn with_native_shop_signs(mut self) -> Result<Self> {
        self.native_windows
            .as_ref()
            .context("shop signs require coherent windows/stone packet")?;
        self.native_shop_signs = true;
        Ok(self)
    }
    pub fn with_native_paint(
        mut self,
        input: crate::native_paint::NativePaintInput,
    ) -> Result<Self> {
        let window = self
            .native_windows
            .as_mut()
            .context("paint requires coherent windows/stone packet")?;
        *window = window.with_bare(input);
        self.native_paint = Some(input);
        Ok(self)
    }
    pub fn native_paint_input(&self) -> Option<crate::native_paint::NativePaintInput> {
        self.native_paint
    }
    pub fn with_native_metals(mut self) -> Result<Self> {
        self.native_windows
            .as_ref()
            .context("metals require coherent windows/stone packet")?;
        self.native_metals = true;
        Ok(self)
    }
    pub fn with_native_finish(mut self) -> Result<Self> {
        self.native_windows
            .as_ref()
            .context("finish require coherent windows/stone packet")?;
        self.native_finish = true;
        Ok(self)
    }
    pub fn with_native_masonry(mut self) -> Result<Self> {
        self.native_windows
            .as_ref()
            .context("masonry requires coherent windows/stone packet")?;
        self.native_masonry = true;
        Ok(self)
    }
    pub fn native_window_frame(&self) -> Option<&crate::native_windows::NativeWindowFrame> {
        self.native_windows.as_ref()
    }
    pub fn native_display_frame(&self) -> Option<&crate::native_display::NativeDisplayFrame> {
        self.native_display.as_ref()
    }
    pub fn native_stone_frame(&self) -> Option<&crate::native_stone::NativeStoneFrame> {
        self.native_stone.as_ref()
    }
    pub fn validate_profile(&self, profile: SourceProfile) -> Result<()> {
        ensure!(
            self.atmosphere.is_some() == (profile == SourceProfile::BaseLightingAtmosphereNoPost),
            "source profile/frame packet kind mismatch"
        );
        Ok(())
    }
}
pub fn validate_target(extent: SourceExtent, limits: &wgpu::Limits) -> Result<u64> {
    validate_target_with_samples(extent, limits, 1)
}
pub fn validate_samples(samples: u32) -> Result<()> {
    ensure!(
        matches!(samples, 1 | 4),
        "source HDR supports explicit1x or4x samples"
    );
    Ok(())
}
/// Target-owned resources only; installed post/mirror pipeline owners are separate.
#[derive(Clone,Copy,Debug)]
pub struct TargetQuote{pub gpu:u64,pub cpu_retained:usize,pub cpu_cold:usize}
impl TargetQuote{
 /// Budget the local resolve pair and the four shared Vulkan allocations once.
 /// Driver-private model memory is outside the game's resource cache.
 pub fn with_nr(self,extent:SourceExtent,required:bool)->Self{
    let mut quote=self.with_canvas(extent,required);
    if required {
        quote.gpu+=nr_texture_bytes(extent);
        #[cfg(windows)]
        {quote.cpu_retained+=crate::dlss_nr::cpu_bytes();}
    }
    quote
 }
 /// A pre-HUD pass needs the encoded canvas even at 1:1 display scale.
 /// Scaled targets already include it in the base quote.
 pub fn with_canvas(mut self, extent:SourceExtent, required:bool)->Self{
    if required && !extent.scaled(){self.gpu+=u64::from(extent.width)*u64::from(extent.height)*4;}
    self
 }
 pub fn new(extent:SourceExtent,samples:u32,post:bool,ambient:bool,mirror:bool)->Result<Self>{
  validate_samples(samples)?;ensure!(!ambient||post,"AO target needs post owner");
  let mut gpu=hdr_target_bytes(extent,samples)?;
  #[cfg(not(target_arch="wasm32"))]
  { gpu+=crate::street_taa::bytes([extent.width,extent.height]); }
  if extent.scaled(){gpu+=u64::from(extent.width)*u64::from(extent.height)*4;}
  if post{gpu+=crate::source_post::post_target_bytes([extent.width,extent.height],ambient)?+crate::source_post::BLUR_BUFFER_BYTES;}
  if mirror{gpu+=crate::source_mirror::target_bytes([extent.width,extent.height],samples)?;}
  let cpu_retained=std::mem::size_of::<ReadySourceTarget>()
   +if cfg!(not(target_arch="wasm32")){2*std::mem::size_of::<usize>()}else{0}
   +if post{(1+2*crate::source_post::BLOOM_MIPS)*std::mem::size_of::<wgpu::Texture>()+2*crate::source_post::BLOOM_MIPS*std::mem::size_of::<wgpu::TextureView>()+crate::source_post::BLUR_PASSES*std::mem::size_of::<wgpu::BindGroup>()}else{0}
   +if mirror{(if samples==1{2}else{4})*std::mem::size_of::<wgpu::Texture>()}else{0};
  let cpu_cold=4*crate::source_shaders::OUTPUT_SCALE_WGSL.len()+if post{crate::source_post::GLOW_TARGET_CPU_COLD_BYTES}else{0}+if mirror&&samples>1{2*std::mem::size_of::<wgpu::Texture>()}else{0};
  Ok(Self{gpu,cpu_retained,cpu_cold})
 }
}
fn nr_texture_bytes(_extent:SourceExtent)->u64{
    #[cfg(windows)]
    {crate::dlss_nr::gpu_bytes(_extent.width,_extent.height)}
    #[cfg(not(windows))]
    {0}
}
fn hdr_target_bytes(extent:SourceExtent,samples:u32)->Result<u64>{
 let bytes=u64::from(extent.width).checked_mul(u64::from(extent.height)).and_then(|v|v.checked_mul(if samples==1{12}else{8+u64::from(samples)*12})).context("source HDR target size overflow")?;
 ensure!(bytes<=MAX_TARGET_BYTES,"source HDR target exceeds128MiB color+depth budget");Ok(bytes)
}
pub fn validate_target_with_samples(
    extent: SourceExtent,
    limits: &wgpu::Limits,
    samples: u32,
) -> Result<u64> {
    validate_samples(samples)?;
    ensure!(
        extent.width <= limits.max_texture_dimension_2d
            && extent.height <= limits.max_texture_dimension_2d
            && limits.max_texture_array_layers >= 1
            && limits.max_color_attachments >= 1
            && limits.max_color_attachment_bytes_per_sample >= 8,
        "source HDR extent/attachment limits unsupported"
    );
    let bytes=hdr_target_bytes(extent,samples)?;
    Ok(bytes)
}
pub fn validate_multisample_formats(
    color: wgpu::TextureFormatFeatures,
    depth: wgpu::TextureFormatFeatures,
    samples: u32,
) -> Result<()> {
    validate_samples(samples)?;
    ensure!(
        color
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
            && depth
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
        "source HDR/depth render attachment support missing"
    );
    ensure!(
        color.flags.sample_count_supported(samples) && depth.flags.sample_count_supported(samples),
        "source HDR/depth sample count unsupported"
    );
    ensure!(
        samples == 1
            || color
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE),
        "source HDR multisample resolve unsupported"
    );
    Ok(())
}
pub fn validate_target_formats(
    color: wgpu::TextureFormatFeatures,
    depth: wgpu::TextureFormatFeatures,
    outputs: [wgpu::TextureFormatFeatures; 2],
) -> Result<()> {
    ensure!(
        color.allowed_usages.contains(
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
        ) && color
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE),
        "RGBA16Float source HDR rendering/blending unavailable"
    );
    ensure!(
        depth
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
        "source Depth32Float unavailable"
    );
    for o in outputs {
        ensure!(
            o.allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
            "source non-sRGB output format unavailable"
        );
    }
    Ok(())
}
pub struct ReadySourceScene {
    renderer: Arc<()>,
    token: Arc<()>,
    generation: u64,
    profile: SourceProfile,
    samples: u32,
    actors:SourceActors,
    _empty_layout: wgpu::BindGroupLayout,
    empty: wgpu::BindGroup,
    world: [crate::antialiasing::Pipeline; 2],
    station_glass: crate::antialiasing::Pipeline,
    chip_pipeline:crate::antialiasing::Pipeline,
    pub(crate) chip_vertices:wgpu::Buffer,
    area_world:[crate::antialiasing::Pipeline;2],
    actor: crate::antialiasing::Pipeline,
    shadow_canopy:wgpu::RenderPipeline,shadow_actor:wgpu::RenderPipeline,shadow_hatch:Option<wgpu::RenderPipeline>,shadow_avatar:Option<[wgpu::RenderPipeline;2]>,shadow_avatar_sun:Option<[wgpu::RenderPipeline;2]>,shadow_traffic:Option<wgpu::RenderPipeline>,
    traffic: Option<crate::antialiasing::Pipeline>,
    canopy: [crate::antialiasing::Pipeline; 2],
    tunnel: [crate::antialiasing::Pipeline; 2],
    hatch: Option<[crate::antialiasing::Pipeline; 2]>,
    avatar: Option<[crate::antialiasing::Pipeline; 2]>,
    output: [crate::antialiasing::Pipeline; 2],
    present:[crate::antialiasing::Pipeline;2],
    fade: [crate::antialiasing::Pipeline; 2],
    hud: [crate::antialiasing::Pipeline; 2],
    output_layout: wgpu::BindGroupLayout,
    grade: wgpu::Buffer,
    atmosphere_token: Option<Arc<()>>,
    dome: Option<crate::antialiasing::Pipeline>,
}
impl ReadySourceScene {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn probe_world_recipe(&self)->&crate::antialiasing::Pipeline{&self.world[0]}
    pub(super) fn city_token(&self) -> &Arc<()> {
        &self.token
    }
    pub const fn actor_contract(&self)->SourceActors {self.actors}
    pub const fn sample_count(&self) -> u32 {
        self.samples
    }
    pub const fn profile(&self) -> SourceProfile {
        self.profile
    }
    pub const fn buffer_bytes(&self) -> u64 {
        48+crate::shelter_chips::BUFFER_BYTES
    }
    pub const fn generation(&self) -> u64 {
        self.generation
    }
    /// The empty bind group for unused groups 1/2 (passes outside this module).
    pub(crate) const fn empty_bind(&self) -> &wgpu::BindGroup {
        &self.empty
    }
    /// The scene's own plain world pipeline (camera, empty, empty, shared
    /// atmosphere), for passes outside this module drawing the same chunks.
    pub(crate) const fn world_pipeline(&self, double: bool) -> &crate::antialiasing::Pipeline {
        &self.world[double as usize]
    }
}
pub struct ReadySourceTarget {
    #[cfg(not(target_arch="wasm32"))]
    temporal: Option<crate::street_taa::Temporal>,
    #[cfg(not(target_arch="wasm32"))]
    solstice: Option<crate::solstice::Gi>,
    #[cfg(not(target_arch="wasm32"))]
    identity:Arc<()>,
    renderer: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    extent: SourceExtent,
    samples: u32,
    bytes: u64,
    _color: wgpu::Texture,
    _depth: wgpu::Texture,
    _multisampled: Option<wgpu::Texture>,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolve: Option<wgpu::TextureView>,
    output: wgpu::BindGroup,
    encoded:Option<(wgpu::Texture,wgpu::TextureView,wgpu::BindGroup)>,
    neural:bool,
    local_mist_depth:Option<wgpu::BindGroup>,
    /// Bloom chain for this exact extent, present when post was installed
    /// before this target was prepared (startup, resize and recovery order).
    post: Option<crate::source_post::PostTargets>,
    /// Wet-street mirror textures (half size) and the ground's binding to them,
    /// present when the mirror owner was installed before this target.
    mirror: Option<crate::source_mirror::MirrorTarget>,
}
/// A paused Native settings transaction retains the SAME already rendered HDR,
/// post and encoded canvas. Only the physical HUD is redrawn while pages stage.
/// The caller prepays this typed handle record; no image/buffer is allocated.
#[cfg(not(target_arch="wasm32"))]
pub struct RetainedSourceDisplay {
    renderer:Arc<()>, scene:Arc<()>, generation:u64,
    target:std::sync::Weak<()>, extent:SourceExtent, post:bool, ambient:bool,
}
impl ReadySourceTarget {
    pub(crate) fn resource_quote(&self)->Result<TargetQuote>{
        Ok(TargetQuote::new(self.extent(),self.sample_count(),self.post_ready(),self.post_ambient_ready(),self.mirror_ready())?
            .with_nr(self.extent(),self.neural))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn retain_display(&self,post:bool,ambient:bool)->RetainedSourceDisplay{
        RetainedSourceDisplay{renderer:self.renderer.clone(),scene:self.scene.clone(),generation:self.generation,
            target:Arc::downgrade(&self.identity),extent:self.extent,post:post&&self.post_ready(),ambient:ambient&&self.post_ambient_ready()}
    }
}
#[cfg(not(target_arch="wasm32"))]
impl Renderer {
    /// The panels and their pictures, over a picture that is already in `output`.
    pub fn draw_hud_over(&self,output:OutputAttachment<'_>,minimap:bool)->Result<()>{
        let source=self.source_scene().context("Source scene absent")?;
        let index=output.format.index();
        let mut encoder=self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("HUD over another scene")});
        let (poster,mission,portraits);
        {
            let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("HUD over another scene"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:output.view,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None,multiview_mask:None});
            if minimap&&let Some(map)=&self.minimap{map.draw(&mut pass,output.format.format());}
            if let Some(hud)=&self.hud{
                hud.draw_controls_behind_dialogue(&mut pass,&source.hud[index]);
            }
            // The title poster, too: a game can start beside a metro entrance.
            let (format,shown)=(output.format.format(),crate::portraits::Output::Source);
            poster=self.start_poster.as_ref().and_then(|b|b.draw(&mut pass,format,shown));
            mission=self.mission_portraits.as_ref().and_then(|p|p.draw(&mut pass,format,shown));
            portraits=self.portraits.as_ref().and_then(|p|p.draw(&mut pass,format,shown));
            if let Some(hud)=&self.hud{
                pass.set_pipeline(&source.hud[index]);pass.set_bind_group(0,&hud.fonts,&[]);pass.set_vertex_buffer(0,hud.vertices.slice(..));pass.draw(0..hud.state.foreground_end(hud.count),0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        if let(Some(b),Some(drawn))=(&self.start_poster,poster){b.submitted(drawn);}
        if let(Some(p),Some(drawn))=(&self.mission_portraits,mission){p.submitted(drawn);}
        if let(Some(p),Some(drawn))=(&self.portraits,portraits){p.submitted(drawn);}
        Ok(())
    }
    pub fn check_retained_source_display(&self,target:&ReadySourceTarget,held:&RetainedSourceDisplay)->Result<()> {
        self.device_loss.poll_and_check(&self.device,&self.lighting_owner)?;
        ensure!(Arc::ptr_eq(&held.renderer,&self.lighting_owner)&&Arc::ptr_eq(&held.renderer,&target.renderer)
            &&Arc::ptr_eq(&held.scene,&target.scene)&&held.generation==target.generation&&held.target.ptr_eq(&Arc::downgrade(&target.identity))
            &&held.extent==target.extent,"retained Source target replaced; accepted preset kept");
        self.check_source_owner(self.source_scene().context("retained Source scene absent")?)?;
        Ok(())
    }
    pub fn draw_retained_source_display(&self,target:&ReadySourceTarget,held:&RetainedSourceDisplay,output:OutputAttachment<'_>)->Result<DrawStats>{
        self.check_retained_source_display(target,held)?;
        ensure!(output.extent==held.extent.viewport()&&output.view.texture().format().remove_srgb_suffix()==output.format.format(),"retained physical viewport changed");
        let source=self.source_scene().unwrap();
        let mut stats=DrawStats::default();
        let mut encoder=self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Source paused preset retained picture and physical HUD")});
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Source accepted canvas / live Settings"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:output.view,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store}})],..Default::default()});
        let index=output.format.index();
        if let Some((_,_,bind))=&target.encoded{
            pass.set_pipeline(&source.present[index]);pass.set_bind_group(0,bind,&[]);pass.draw(0..3,0..1);
        }else if held.post{
            self.source_post.as_ref().context("retained post owner absent")?.draw_output(&mut pass,target.post.as_ref().context("retained post target absent")?,index,held.ambient)?;
        }else{
            pass.set_pipeline(&source.output[index]);pass.set_bind_group(0,&target.output,&[]);pass.draw(0..3,0..1);
        }
        if let Some(map)=&self.minimap{stats.minimap_draws+=map.draw(&mut pass,output.format.format());}
        if let Some(hud)=&self.hud {stats.hud_draws+=hud.draw_controls_behind_dialogue(&mut pass,&source.hud[index]);}
        let poster=self.start_poster.as_ref().and_then(|b|b.draw(&mut pass,output.format.format(),crate::portraits::Output::Source));
        stats.hud_draws+=u64::from(poster.is_some());
        let mission=self.mission_portraits.as_ref().and_then(|p|p.draw(&mut pass,output.format.format(),crate::portraits::Output::Source));
        let portraits=self.portraits.as_ref().and_then(|p|p.draw(&mut pass,output.format.format(),crate::portraits::Output::Source));
        if let Some(hud)=&self.hud{pass.set_pipeline(&source.hud[index]);pass.set_bind_group(0,&hud.fonts,&[]);pass.set_vertex_buffer(0,hud.vertices.slice(..));pass.draw(0..hud.state.foreground_end(hud.count),0..1);stats.hud_draws+=1;}
        drop(pass);
        self.queue.submit([encoder.finish()]);
        if let(Some(p),Some(drawn))=(&self.mission_portraits,mission){p.submitted(drawn);}
        if let(Some(b),Some(drawn))=(&self.start_poster,poster){b.submitted(drawn);}
        if let(Some(p),Some(drawn))=(&self.portraits,portraits){p.submitted(drawn);}
        Ok(stats)
    }
}
impl ReadySourceTarget {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn primary_hdr_readback_supported(&self) -> bool {
        self._color.usage().contains(wgpu::TextureUsages::COPY_SRC)
    }
    pub fn resource_bytes(&self)->u64{self.bytes+self.post_texture_bytes()+self.mirror_texture_bytes()+if self.encoded.is_some(){u64::from(self.extent.width)*u64::from(self.extent.height)*4}else{0}+if self.post.is_some(){crate::source_post::BLUR_BUFFER_BYTES}else{0}+if self.neural{nr_texture_bytes(self.extent)}else{0}}
    /// The finished frame's depth, where a pass may read it: another scene joins the city there.
    pub fn depth(&self) -> Option<(&wgpu::TextureView, u32)> {
        self._depth.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING).then_some((&self.depth, self.samples))
    }
    pub const fn sample_count(&self) -> u32 {
        self.samples
    }
    /// Post-owned bloom (and GTAO) textures, separate from the scene color/depth bytes.
    pub fn post_texture_bytes(&self) -> u64 {
        self.post.as_ref().map_or(0, |p| p.bytes())
    }
    pub fn post_ready(&self) -> bool {
        self.post.is_some()
    }
    /// This target owns a GTAO texture (Source Custom ambient shading).
    pub fn post_ambient_ready(&self) -> bool {
        self.post.as_ref().is_some_and(crate::source_post::PostTargets::ambient_ready)
    }
    pub const fn extent(&self) -> SourceExtent {
        self.extent
    }
    /// This target owns Source wet-street mirror textures.
    pub fn mirror_ready(&self) -> bool {
        self.mirror.is_some()
    }
    pub fn mirror_texture_bytes(&self) -> u64 {
        self.mirror.as_ref().map_or(0, crate::source_mirror::MirrorTarget::bytes)
    }
    pub fn mirror_extent(&self) -> Option<[u32; 2]> {
        self.mirror.as_ref().map(crate::source_mirror::MirrorTarget::extent)
    }
    pub const fn texture_bytes(&self) -> u64 {
        self.bytes
    }
}
struct Pipeline<'a> {
    samples: u32,
    atmosphere: bool,
    vs: &'static str,
    fs: &'static str,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'static>>],
    format: wgpu::TextureFormat,
    topology: wgpu::PrimitiveTopology,
    cull: Option<wgpu::Face>,
    depth: Option<(bool, wgpu::CompareFunction)>,
    bias:wgpu::DepthBiasState,
    blend: Option<wgpu::BlendState>,
}
fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    p: Pipeline<'_>,
) -> crate::antialiasing::Pipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(if p.atmosphere {
            "BaseLightingAtmosphereNoPost exact family layouts"
        } else {
            "BaseLightingNoPost exact family layouts"
        }),
        bind_group_layouts: layouts,
        immediate_size: 0,
    });
    crate::antialiasing::create(device,&wgpu::RenderPipelineDescriptor {
        label: Some(if p.atmosphere {
            "BaseLightingAtmosphereNoPost coherent family"
        } else {
            "BaseLightingNoPost coherent family"
        }),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(p.vs),
            compilation_options: Default::default(),
            buffers: p.buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(p.fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: p.format,
                blend: p.blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: p.topology,
            cull_mode: p.cull,
            ..Default::default()
        },
        depth_stencil: p.depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: p.bias,
        }),
        multisample: wgpu::MultisampleState {
            count: p.samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}
const CHIP_ATTR:[wgpu::VertexAttribute;4]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32];
fn mesh_buffer() -> wgpu::VertexBufferLayout<'static> {
    const ATTR: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
    wgpu::VertexBufferLayout {
        array_stride: 44,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTR,
    }
}
impl Renderer {
    pub(super) fn next_source_generation(&self) -> Result<u64> {
        ensure!(
            self.source_scene.is_none(),
            "deactivate source scene before replacing material/model/layout resources"
        );
        self.source_generation
            .checked_add(1)
            .context("source resource generation exhausted")
    }
    pub fn source_scene(&self) -> Option<&ReadySourceScene> {
        self.source_scene.as_ref()
    }
    pub fn deactivate_source_scene(&mut self) {
        self.street_ironwork=None;self.castle_horizon=None;
        self.furniture_bins = None;
        self.refuse_bins = None;
        self.furniture_benches = None;
        self.shelter_chips=None;
        self.signal_heads = None;
        self.metro_markers = None;
        self.original_hatch_cockpit = false;
        self.clear_formed_sedan();
        self.clear_formed_coupe();
        self.source_scene = None;
    }
    pub fn retained_source_scene_buffer_bytes(&self) -> u64 {
        self.source_scene
            .as_ref()
            .map_or(0, ReadySourceScene::buffer_bytes)
    }
    pub(super) fn check_source_owner(&self, scene: &ReadySourceScene) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.lighting_owner, &scene.renderer)
                && self.source_generation == scene.generation,
            "source scene renderer/generation mismatch"
        );
        if let Some(token) = &scene.atmosphere_token {
            let atmosphere = self
                .shared_atmosphere
                .as_ref()
                .context("source atmosphere no longer installed")?;
            let light = self
                .shared_lighting
                .as_ref()
                .context("source lighting no longer installed")?;
            atmosphere.check(&self.lighting_owner, light.atmosphere_resources().3)?;
            ensure!(
                Arc::ptr_eq(token, &atmosphere.token),
                "source scene atmosphere token mismatch"
            );
        }
        Ok(())
    }
    pub async fn prepare_source_scene(
        &self,
        profile: SourceProfile,
        initial: &SourceFramePacket,
    ) -> Result<ReadySourceScene> {
        self.prepare_source_scene_with_samples(profile, initial, 1)
            .await
    }
    pub async fn prepare_source_scene_with_samples(
        &self,
        profile: SourceProfile,
        initial: &SourceFramePacket,
        samples: u32,
    ) -> Result<ReadySourceScene> {
        self.prepare_source_scene_with_actors(profile,initial,samples,SourceActors::NativeDetailed).await
    }
    pub async fn prepare_source_scene_with_actors(&self,profile:SourceProfile,initial:&SourceFramePacket,samples:u32,actors:SourceActors)->Result<ReadySourceScene>{
        validate_samples(samples)?;
        validate_multisample_formats(
            self.adapter.get_texture_format_features(SCENE_FORMAT),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            samples,
        )?;
        if let Some(kit) = &self.native_stone {
            ensure!(
                kit.sample_count() == samples,
                "native stone/source scene sample count mismatch"
            );
        }
        initial.validate_profile(profile)?;
        shared_lighting::validate_limits(&self.device.limits())?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("source shared lighting not installed")?;
        let atmosphere = if profile == SourceProfile::BaseLightingAtmosphereNoPost {
            crate::shared_atmosphere::validate_limits(&self.device.limits())?;
            let a = self
                .shared_atmosphere
                .as_ref()
                .context("source canonical atmosphere not installed")?;
            a.check(&self.lighting_owner, light.atmosphere_resources().3)?;
            Some(a)
        } else {
            None
        };
        let shared_layout = atmosphere.map_or_else(|| light.layout(), |a| &a.layout);
        // Group 2 of the Original Hatch: the shared car environment.
        let environment = self.car_environment()?;
        let (hatch,avatar)=match actors {
            SourceActors::NativeDetailed=>(Some(self.hatch.as_ref().context("source formed Phong hatch not installed")?),Some(self.detailed_avatar.as_ref().context("source detailed avatar/phone not installed")?)),
            SourceActors::PortableCanonical=>{
                ensure!(self.hatch.is_none()&&self.detailed_avatar.is_none()&&self.actors.len()==2&&self.actors[0].source_actions&&!self.actors[1].source_actions,"portable Source requires the actual canonical avatar/car pair");
                (None,None)
            }
        };
        let canopy = self.canopy.as_ref().context("source canopy not prepared")?;
        let tunnel = self
            .tunnel_materials
            .as_ref()
            .context("source tunnel finishes not prepared")?;
        let actor_layout = self
            .actor_layout
            .as_ref()
            .context("source overhead avatar not prepared")?;
        ensure!(
            (actors==SourceActors::PortableCanonical || self.actors.len() == 1) && self.actors[0].source_actions && self.has_scene_hud(),
            "source profile requires exact overhead avatar/HUD kit; generic fallback car not admitted"
        );
        validate_target_formats(
            self.adapter.get_texture_format_features(SCENE_FORMAT),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            [OutputFormat::Bgra8Unorm, OutputFormat::Rgba8Unorm]
                .map(|f| self.adapter.get_texture_format_features(f.format())),
        )?;
        let mut families = vec![
            Family::World,
            Family::Actor,
            Family::Canopy,
            Family::Tunnel,
            Family::Hatch,
            Family::Avatar,
            Family::Output,
            Family::Hud,
        ];
        if atmosphere.is_some() {
            families.push(Family::Dome);
        }
        let modules = families
            .into_iter()
            .map(|f| {
                let source=if atmosphere.is_some() {
                    source_shaders::atmosphere_shader(f)
                } else {
                    source_shaders::shader(f)
                }?;
                let source=if matches!(f,Family::World){source_shaders::station_glass(source,atmosphere.is_some())}else{source};
                if matches!(f,Family::World) && self.city_cars.is_some(){crate::city_cars::impacts::shader(source)}else if matches!(f,Family::Hatch){crate::hatch::original_body_shader(&source, true)}else if matches!(f,Family::Avatar){let source=crate::avatar::sun_caster(source)?;Ok(format!("{source}\n@fragment fn fs_shadow(in:Output){{let texel=textureSample(color_map,map_sampler,in.uv);let vertex=select(vec4(1.),in.color,material.flags.z>.5);if((material.base*texel*vertex).a<material.surface.z){{discard;}}}}"))}else{Ok(source)}
            })
            .collect::<Result<Vec<_>>>()?;
        let chip_shader=crate::shelter_chips::shader(atmosphere.is_some())?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("source explicit empty slots"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source empty slots"),
            layout: &empty_layout,
            entries: &[],
        });
        let modules: Vec<_> = modules
            .into_iter()
            .map(|source| {
                self.create_car_shader(wgpu::ShaderModuleDescriptor {
                        label: Some(if atmosphere.is_some() {
                            "BaseLightingAtmosphereNoPost source family"
                        } else {
                            "BaseLightingNoPost source family"
                        }),
                        source: wgpu::ShaderSource::Wgsl(source.into()),
                    })
            })
            .collect();
        let build = |module: usize,
                     one: &wgpu::BindGroupLayout,
                     two: &wgpu::BindGroupLayout,
                     vs,
                     fs,
                     buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
                     cull,
                     depth,
                     blend,
                     topology| {
            pipeline(
                &self.device,
                &modules[module],
                &[
                    Some(&self.camera_layout),
                    Some(one),
                    Some(two),
                    Some(shared_layout),
                ],
                Pipeline {
                    samples,
                    atmosphere: atmosphere.is_some(),
                    vs,
                    fs,
                    buffers,
                    format: SCENE_FORMAT,
                    cull,
                    depth: Some(depth),
                    bias:Default::default(),
                    blend,
                    topology,
                },
            )
        };
        let shadow=|module:usize,one:&wgpu::BindGroupLayout,two:&wgpu::BindGroupLayout,vs:&str,buffers:&[Option<wgpu::VertexBufferLayout<'static>>],cull,alpha|crate::sun_shadows::vertex_pipeline(&self.device,&modules[module],&[Some(&self.camera_layout),Some(one),Some(two),Some(shared_layout)],vs,buffers,cull,alpha);
        let shadow_canopy=shadow(2,&canopy.layout,&empty_layout,"vs_main",&[Some(mesh_buffer())],None,None);
        let shadow_actor=shadow(1,actor_layout,&empty_layout,"vs_main",&[Some(Actor::layout())],Some(wgpu::Face::Back),None);
        let shadow_hatch=hatch.map(|hatch|shadow(4,&hatch.layout,&empty_layout,"vs_main",&crate::hatch::vertex_layouts().map(Some),None,None));
        let [shadow_avatar,shadow_avatar_sun]=["vs_body","vs_body_sun"].map(|body|avatar.map(|avatar|[false,true].map(|phone|shadow(5,&avatar.pose_layout,&avatar.material_layout,if phone{"vs_phone"}else{body},&crate::avatar::vertex_layouts().map(Some),phone.then_some(wgpu::Face::Back),if phone{None}else{Some("fs_shadow")}))));
        let shadow_traffic=self.city_cars.as_ref().map(|cars|shadow(0,&cars.impacts.layout,&empty_layout,"vs_traffic",&crate::city_cars::vertex_layouts().map(Some),None,None));
        let triangles = wgpu::PrimitiveTopology::TriangleList;
        let le = wgpu::CompareFunction::LessEqual;
        // Independent, immutable scene recipes share the bounded street compiler.
        // Create the shader and the dynamic buffer on the owner thread. No queue
        // writes or staging resources cross the worker boundary.
        let chip_module=crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor{label:Some("Source lit alpha chips"),source:wgpu::ShaderSource::Wgsl(chip_shader.into())},self.shadow_quality());
        let chip_vertices=self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Source900 cosmetic chip vertices"),size:crate::shelter_chips::BUFFER_BYTES,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let world = |double: bool| {
            build(
                0,
                &empty_layout,
                &empty_layout,
                "vs_main",
                if double { "fs_double_sided" } else { "fs_main" },
                &[Some(mesh_buffer())],
                if double { None } else { Some(wgpu::Face::Back) },
                (true, wgpu::CompareFunction::Less),
                None,
                triangles,
            )
        };
        // Native forward adaptation for zero-lift, disjoint authored ground
        // layers: preserve base depth for later genuine contact shade/actors.
        let area_world=|double: bool|pipeline(&self.device,&modules[0],&[Some(&self.camera_layout),Some(&empty_layout),Some(&empty_layout),Some(shared_layout)],Pipeline{samples,atmosphere:atmosphere.is_some(),vs:"vs_main",fs:if double{"fs_double_sided"}else{"fs_main"},buffers:&[Some(mesh_buffer())],format:SCENE_FORMAT,topology:triangles,cull:if double{None}else{Some(wgpu::Face::Back)},depth:Some((false,le)),bias:wgpu::DepthBiasState{constant:-8,slope_scale:-2.,clamp:0.},blend:None});
        let chip_pipeline=||pipeline(&self.device,&chip_module,&[Some(&self.camera_layout),Some(&empty_layout),Some(&empty_layout),Some(shared_layout)],Pipeline{samples,atmosphere:atmosphere.is_some(),vs:"vs_main",fs:"fs_double_sided",buffers:&[Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&CHIP_ATTR})],format:SCENE_FORMAT,topology:triangles,cull:None,depth:Some((true,wgpu::CompareFunction::Less)),bias:Default::default(),blend:Some(wgpu::BlendState::ALPHA_BLENDING)});
        let actor = || build(
            1,
            actor_layout,
            &empty_layout,
            "vs_main",
            "fs_main",
            &[Some(Actor::layout())],
            Some(wgpu::Face::Back),
            (true, wgpu::CompareFunction::Less),
            None,
            triangles,
        );
        let traffic = || self.city_cars.as_ref().map(|cars| {
            build(
                0,
                &cars.impacts.layout,
                &environment.layout,
                "vs_traffic",
                "fs_traffic",
                &crate::city_cars::vertex_layouts().map(Some),
                None,
                (true, le),
                None,
                triangles,
            )
        });
        let canopy_p = |cord: bool| {
            build(
                2,
                &canopy.layout,
                &empty_layout,
                "vs_main",
                if cord { "fs_cords" } else { "fs_wing" },
                &[Some(mesh_buffer())],
                None,
                (true, wgpu::CompareFunction::Less),
                None,
                if cord {
                    wgpu::PrimitiveTopology::LineList
                } else {
                    triangles
                },
            )
        };
        let tunnel_p = |double: bool| {
            build(
                3,
                &tunnel.layout,
                &empty_layout,
                "vs_main",
                "fs_main",
                &[Some(mesh_buffer())],
                if double { None } else { Some(wgpu::Face::Back) },
                (true, wgpu::CompareFunction::Less),
                None,
                triangles,
            )
        };
        let hatch_p = |glass: bool| hatch.map(|hatch| {
            build(
                4,
                &hatch.layout,
                &environment.layout,
                "vs_main",
                if glass { "fs_glazing" } else { "fs_opaque" },
                &crate::hatch::vertex_layouts().map(Some),
                None,
                (!glass, le),
                glass.then_some(wgpu::BlendState::ALPHA_BLENDING),
                triangles,
            )
        });
        let avatar_p = |phone: bool| avatar.map(|avatar| {
            build(
                5,
                &avatar.pose_layout,
                &avatar.material_layout,
                if phone { "vs_phone" } else { "vs_body" },
                if phone { "fs_phone" } else { "fs_body" },
                &crate::avatar::vertex_layouts().map(Some),
                phone.then_some(wgpu::Face::Back),
                (true, le),
                None,
                triangles,
            )
        });
        let dome = || atmosphere.map(|_| {
            build(
                8,
                &empty_layout,
                &empty_layout,
                "vs_main",
                "fs_main",
                &[],
                None,
                (false, wgpu::CompareFunction::Always),
                None,
                triangles,
            )
        });
        use crate::antialiasing::street_variants;
        // Slots are in serial constructor order. Optional kit absence creates
        // no stand-in pipeline, and a pair is installed only as a unit.
        #[cfg(not(target_arch = "wasm32"))]
        type Recipe<'a> = dyn Fn() -> Option<crate::antialiasing::Pipeline> + Sync + 'a;
        #[cfg(target_arch = "wasm32")]
        type Recipe<'a> = dyn Fn() -> Option<crate::antialiasing::Pipeline> + 'a;
        let station=||build(0,&empty_layout,&empty_layout,"vs_main","fs_station",
            &[Some(mesh_buffer())],None,(false,le),Some(wgpu::BlendState::ALPHA_BLENDING),triangles);
        let tasks: [&Recipe<'_>; 17] = [
            &|| Some(world(false)), &|| Some(world(true)),
            &|| Some(area_world(false)), &|| Some(area_world(true)),
            &|| Some(chip_pipeline()), &|| Some(actor()), &traffic,
            &|| Some(canopy_p(false)), &|| Some(canopy_p(true)),
            &|| Some(tunnel_p(false)), &|| Some(tunnel_p(true)),
            &|| hatch_p(false), &|| hatch_p(true),
            &|| avatar_p(false), &|| avatar_p(true), &dome, &|| Some(station()),
        ];
        let (recipes, worker_errors) = street_variants::prepare::<17, _, _>(
            self, |slot| tasks[slot](), street_variants::pop,
        );
        let [Some(front), Some(double), Some(area), Some(area_double), Some(chip_pipeline),
            Some(actor), traffic, Some(wing), Some(cords), Some(tunnel_front),
            Some(tunnel_double), opaque, glass, body, phone, dome, Some(station_glass)] = recipes
        else { unreachable!("required scene recipe missing") };
        let world = [front, double];
        let area_world = [area, area_double];
        let canopy_p = [wing, cords];
        let tunnel_p = [tunnel_front, tunnel_double];
        let hatch_p = opaque.zip(glass).map(|(a, b)| [a, b]);
        let avatar_p = body.zip(phone).map(|(a, b)| [a, b]);
        let output_layout =
            self.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("source HDR grade output"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: wgpu::BufferSize::new(48),
                            },
                            count: None,
                        },
                    ],
                });
        let grade = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("source grade48"),
                contents: initial.grade.bytes(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let output = [OutputFormat::Bgra8Unorm, OutputFormat::Rgba8Unorm].map(|f| {
            pipeline(
                &self.device,
                &modules[6],
                &[Some(&output_layout)],
                Pipeline {
                    samples: 1,
                    atmosphere: atmosphere.is_some(),
                    vs: "vs_main",
                    fs: "fs_main",
                    buffers: &[],
                    format: f.format(),
                    topology: triangles,
                    cull: None,
                    depth: None,
                    bias:Default::default(),
                    blend: None,
                },
            )
        });
        let present=[OutputFormat::Bgra8Unorm,OutputFormat::Rgba8Unorm].map(|f|pipeline(&self.device,&modules[6],&[Some(&output_layout)],Pipeline{samples:1,atmosphere:atmosphere.is_some(),vs:"vs_present",fs:"fs_present",buffers:&[],format:f.format(),topology:triangles,cull:None,depth:None,bias:Default::default(),blend:None}));
        let fade = [OutputFormat::Bgra8Unorm, OutputFormat::Rgba8Unorm].map(|f| {
            pipeline(
                &self.device,
                &modules[6],
                &[Some(&output_layout)],
                Pipeline {
                    samples: 1,
                    atmosphere: atmosphere.is_some(),
                    vs: "vs_main",
                    fs: "fs_fade",
                    buffers: &[],
                    format: f.format(),
                    topology: triangles,
                    cull: None,
                    depth: None,
                    bias:Default::default(),
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                },
            )
        });
        let hud = [OutputFormat::Bgra8Unorm, OutputFormat::Rgba8Unorm].map(|f| {
            pipeline(
                &self.device,
                &modules[7],
                &[Some(&crate::hud::typeface::layout(&self.device))],
                Pipeline {
                    samples: 1,
                    atmosphere: atmosphere.is_some(),
                    vs: "vs_main",
                    fs: "fs_main",
                    buffers: &[Some(mesh_buffer())],
                    format: f.format(),
                    topology: triangles,
                    cull: None,
                    depth: None,
                    bias:Default::default(),
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                },
            )
        });
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        for check in worker_errors { check.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "source family preparation failed: {validation:?} {oom:?}"
        );
        Ok(ReadySourceScene {
            renderer: Arc::clone(&self.lighting_owner),
            token: Arc::new(()),
            generation: self.source_generation,
            profile,
            samples,
            actors,
            _empty_layout: empty_layout,
            empty,
            world,
            station_glass,
            area_world,
            chip_pipeline,chip_vertices,
            actor,shadow_canopy,shadow_actor,shadow_hatch,shadow_avatar,shadow_avatar_sun,shadow_traffic,
            traffic,
            canopy: canopy_p,
            tunnel: tunnel_p,
            hatch: hatch_p,
            avatar: avatar_p,
            output,present,
            fade,
            hud,
            output_layout,
            grade,
            atmosphere_token: atmosphere.map(|a| Arc::clone(&a.token)),
            dome,
        })
    }
    pub fn install_source_scene(&mut self, scene: ReadySourceScene) -> Result<()> {
        self.check_source_owner(&scene)?;
        self.street_ironwork=None;self.castle_horizon=None;
        self.furniture_bins = None;
        self.refuse_bins = None;
        self.furniture_benches = None;
        self.shelter_chips=None;
        self.signal_heads = None;
        self.metro_markers = None;
        self.original_hatch_cockpit = false;
        // Both detailed families are tied to the previous exact scene token.
        self.clear_formed_sedan();
        self.clear_formed_coupe();
        self.source_scene = Some(scene);
        Ok(())
    }
    pub(crate) fn needs_nr_canvas(&self)->bool {
        #[cfg(windows)] { self.dlss_nr.is_some() }
        #[cfg(not(windows))] { false }
    }
    pub fn source_target_quote(&self,extent:SourceExtent)->Result<TargetQuote>{
        let scene=self.source_scene().context("installed Source target scene")?;
        let quote=TargetQuote::new(extent,scene.samples,self.source_post.is_some(),self.source_post_ambient_ready(),self.source_mirror_ready())?;
        Ok(quote.with_nr(extent,self.needs_nr_canvas()))
    }
    pub async fn prepare_source_target(
        &self,
        scene: &ReadySourceScene,
        extent: SourceExtent,
    ) -> Result<ReadySourceTarget> {
        self.prepare_source_target_post(scene,extent,self.source_post.as_ref(),scene.samples,None,false).await
    }
    /// A genuine same-device post candidate without altering the installed kit.
    pub async fn prepare_source_target_with_post(&self,scene:&ReadySourceScene,extent:SourceExtent,post:&crate::source_post::ReadyPost)->Result<ReadySourceTarget>{
        post.check(&self.lighting_owner)?;
        ensure!(post.sample_count()==scene.samples,"candidate post/scene sample count mismatch");
        self.prepare_source_target_post(scene,extent,Some(post),scene.samples,None,false).await
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) async fn prepare_source_target_aa(&self,extent:SourceExtent,samples:u32,post:Option<&crate::source_post::ReadyPost>,volume:Option<&crate::local_mist::AaDepth>)->Result<ReadySourceTarget>{
        let scene=self.source_scene().context("antialiasing current Source scene")?;
        self.prepare_source_target_post(scene,extent,post,samples,volume.map(|v|&v.layout),true).await
    }
    #[allow(clippy::too_many_arguments,reason="one shared texture builder; the AA candidate supplies its actual compatible depth layout")]
    async fn prepare_source_target_post(&self,scene:&ReadySourceScene,extent:SourceExtent,post:Option<&crate::source_post::ReadyPost>,samples:u32,volume_layout:Option<&wgpu::BindGroupLayout>,aa:bool)->Result<ReadySourceTarget>{
        self.check_source_owner(scene)?;
        ensure!(aa||scene.samples==samples,"target/scene samples changed");
        self.check_mirror_target_samples(samples,aa)?;
        TargetPreparation::new(self,scene)?.prepare(extent,samples,post,volume_layout).await?.finish_for(self,scene)
    }
}
/// Only immutable output/depth-layout inputs. No Scene, geometry, target pixels
/// or ground-atlas clone is retained by an asynchronous quality worker.
pub(crate) struct TargetPreparation {
    neural:bool,
    device:wgpu::Device,adapter:wgpu::Adapter,lighting_owner:Arc<()>,scene:Arc<()>,generation:u64,
    output_layout:wgpu::BindGroupLayout,grade:wgpu::Buffer,
    mist:Option<wgpu::BindGroupLayout>,mirror:Option<Arc<()>>,
}
pub(crate) struct PreparedTarget {target:ReadySourceTarget,mirror:Option<crate::source_mirror::TargetPreparation>}
impl TargetPreparation {
    pub(crate) fn new(r:&Renderer,scene:&ReadySourceScene)->Result<Self>{
        r.check_source_owner(scene)?;
        r.check_mirror_target_samples(scene.samples,true)?;
        Ok(Self{device:r.device.clone(),adapter:r.adapter.clone(),lighting_owner:r.lighting_owner.clone(),scene:scene.token.clone(),generation:scene.generation,
            neural:r.needs_nr_canvas(),
            output_layout:scene.output_layout.clone(),grade:scene.grade.clone(),mist:r.precipitation.as_ref().and_then(|p|p.volume.as_ref()).map(|p|p.depth_layout_snapshot()),mirror:r.mirror_target_owner()})
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn borrowed_gpu_bytes(&self)->u64{self.grade.size()}
    pub(crate) async fn prepare(&self,extent:SourceExtent,samples:u32,post:Option<&crate::source_post::ReadyPost>,volume_layout:Option<&wgpu::BindGroupLayout>)->Result<PreparedTarget>{
        let bytes = validate_target_with_samples(extent, &self.device.limits(), samples)?;
        #[cfg(not(target_arch="wasm32"))]
        let bytes = bytes + crate::street_taa::bytes([extent.width, extent.height]);
        validate_multisample_formats(
            self.adapter.get_texture_format_features(SCENE_FORMAT),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            samples,
        )?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let make = |label, format, usage, samples| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: extent.width,
                    height: extent.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = make(
            "source retained HDR scene",
            SCENE_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
                | if !cfg!(target_arch = "wasm32") && self.adapter.get_texture_format_features(SCENE_FORMAT).allowed_usages.contains(wgpu::TextureUsages::COPY_SRC) { wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() },
            1,
        );
        let depth = make(
            "source retained depth",
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | if !cfg!(target_arch="wasm32")||self.mist.is_some()||post.is_some(){wgpu::TextureUsages::TEXTURE_BINDING}else{wgpu::TextureUsages::empty()},
            samples,
        );
        let multisampled = (samples > 1).then(|| {
            make(
                "source retained multisampled HDR",
                SCENE_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
                samples,
            )
        });
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let local_mist_depth=volume_layout.or(self.mist.as_ref()).map(|layout|crate::local_mist::depth_bind(&self.device,layout,&depth_view));
        let render_view = multisampled.as_ref().map_or_else(
            || color_view.clone(),
            |t| t.create_view(&Default::default()),
        );
        let output = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source retained HDR grade bind"),
            layout: &self.output_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.grade.as_entire_binding(),
                },
            ],
        });
        let encoded=if extent.scaled() || self.neural {
            let transfer=if self.neural {wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST}else{wgpu::TextureUsages::empty()};
            let texture=make("Source encoded world canvas",wgpu::TextureFormat::Rgba8Unorm,wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING|transfer,1);
            let view=texture.create_view(&Default::default());
            let bind=self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source world canvas physical display"),layout:&self.output_layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&view)},wgpu::BindGroupEntry{binding:1,resource:self.grade.as_entire_binding()}]});
            Some((texture,view,bind))
        }else{None};
        let post = match post {
            Some(p) => {
                ensure!(p.sample_count() == samples, "post/target sample count mismatch");
                p.check(&self.lighting_owner)?;
                Some(p.prepare_targets(&self.device, [extent.width, extent.height], &color_view, &depth_view, &self.grade, color.usage().contains(wgpu::TextureUsages::COPY_SRC))?)
            }
            None => None,
        };
        #[cfg(not(target_arch="wasm32"))]
        let temporal = crate::graphics_mode::street_taa().then(|| crate::street_taa::Temporal::new(
            &self.device, [extent.width, extent.height], samples, &color_view, &depth_view,
        ));
        #[cfg(not(target_arch="wasm32"))]
        let solstice = (std::env::var("SOP_SOLSTICE_GI").as_deref() == Ok("1")
            && depth.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
            && self.device.limits().max_compute_invocations_per_workgroup >= 64)
            .then(|| crate::solstice::Gi::new(&self.device, [extent.width, extent.height], samples, &depth_view, &color_view));
        let mirror=self.mirror.as_ref().map(|token|crate::source_mirror::TargetPreparation::new(&self.device,token.clone(),[extent.width,extent.height],samples)).transpose()?;
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "source target preparation failed: {validation:?} {oom:?}"
        );
        Ok(PreparedTarget{target:ReadySourceTarget {
            #[cfg(not(target_arch="wasm32"))]
            temporal,
            #[cfg(not(target_arch="wasm32"))]
            solstice,
            #[cfg(not(target_arch="wasm32"))]
            identity:Arc::new(()),
            renderer: Arc::clone(&self.lighting_owner),
            scene: Arc::clone(&self.scene),
            generation: self.generation,
            extent,
            samples,
            bytes,
            _color: color,
            _depth: depth,
            _multisampled: multisampled,
            color: render_view,
            resolve: (samples > 1).then_some(color_view),
            depth: depth_view,
            output,encoded,neural:self.neural,local_mist_depth,post,mirror:None,
        },mirror})
    }
}
impl PreparedTarget {
    fn finish_for(mut self,r:&Renderer,scene:&ReadySourceScene)->Result<ReadySourceTarget>{
        r.check_source_owner(scene)?;
        ensure!(Arc::ptr_eq(&self.target.renderer,&r.lighting_owner)&&Arc::ptr_eq(&self.target.scene,&scene.token)&&self.target.generation==scene.generation,"target preparation owner changed");
        self.target.mirror=self.mirror.map(|mirror|mirror.finish(r)).transpose()?;
        Ok(self.target)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn finish(self,r:&Renderer)->Result<ReadySourceTarget>{self.finish_for(r,r.source_scene().context("target current Scene absent")?)}
}
impl Renderer {
    pub fn draw_source_frame(
        &self,
        target: &ReadySourceTarget,
        output: OutputAttachment<'_>,
        camera: Camera,
        packet: &SourceFramePacket,
    ) -> Result<DrawStats> {
        self.draw_source_frame_staged(target, output, camera, packet, None, #[cfg(not(target_arch="wasm32"))] None)
    }
    /// Optional NativeTimed instrumentation. Does not qualify a benchmark or
    /// change render resources, pass ordering or the unprofiled entry point.
    /// Capture-only full-image scans; no render pass or ordinary per-frame work.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn primary_hdr_capture_plan(&self,target:&ReadySourceTarget,glow_drawn:bool)->Result<crate::source_capture::Plan>{
        let source=self.source_scene.as_ref().context("HDR capture Source scene")?;self.check_source_owner(source)?;
        ensure!(Arc::ptr_eq(&self.lighting_owner,&target.renderer)&&Arc::ptr_eq(&source.token,&target.scene)&&source.generation==target.generation&&source.samples==target.samples,"HDR capture target owner/generation/sample mismatch");
        ensure!(target.primary_hdr_readback_supported(),"HDR capture resolved texture usage");
        let bloom=if glow_drawn{let p=target.post.as_ref().context("HDR capture current bloom absent")?;Some(p.capture_textures()?.0)}else{None};
        crate::source_capture::Plan::new(target.generation,target.samples,[target.extent.width,target.extent.height],target.extent.viewport,bloom)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn copy_primary_hdr_samples(&self,target:&ReadySourceTarget,plan:&crate::source_capture::Plan,encoder:&mut wgpu::CommandEncoder,buffer:&wgpu::Buffer,offset:u64)->Result<()>{
        let actual=self.primary_hdr_capture_plan(target,plan.bloom.is_some())?;
        ensure!(actual.source_generation==plan.source_generation&&actual.samples_per_pixel==plan.samples_per_pixel&&actual.output_extent==plan.output_extent&&actual.primary==plan.primary&&actual.bloom==plan.bloom,"HDR capture planned resource changed");
        ensure!(buffer.usage().contains(wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST)&&offset.is_multiple_of(crate::source_capture::ROW_BYTES as u64)&&offset.checked_add(plan.readback_bytes() as u64).is_some_and(|n|n<=buffer.size()),"HDR capture actual readback bounds");
        let copy=|encoder:&mut wgpu::CommandEncoder,texture:&wgpu::Texture,layout:crate::source_capture::Layout|{encoder.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo{texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},wgpu::TexelCopyBufferInfo{buffer,layout:wgpu::TexelCopyBufferLayout{offset:offset+layout.offset as u64,bytes_per_row:Some(layout.stride),rows_per_image:Some(layout.extent[1])}},wgpu::Extent3d{width:layout.extent[0],height:layout.extent[1],depth_or_array_layers:1});};
        copy(encoder,&target._color,plan.primary);
        if let Some([a,b])=plan.bloom{let(_,textures)=target.post.as_ref().context("HDR capture bloom absent")?.capture_textures()?;copy(encoder,textures[0],a);copy(encoder,textures[1],b);}
        Ok(())
    }
    pub fn draw_source_frame_profiled(
        &self,
        target: &ReadySourceTarget,
        output: OutputAttachment<'_>,
        camera: Camera,
        packet: &SourceFramePacket,
        frame: u64,
    ) -> Result<DrawStats> {
        self.draw_source_frame_staged(target, output, camera, packet, Some(frame), #[cfg(not(target_arch="wasm32"))] None)
    }
    /// Optional extra native staging is consumed only by this draw. A held
    /// picture, validation failure or early return refunds its unused loan.
    pub fn draw_source_frame_staged(
        &self,
        target: &ReadySourceTarget,
        output: OutputAttachment<'_>,
        camera: Camera,
        packet: &SourceFramePacket,
        frame: Option<u64>,
        #[cfg(not(target_arch="wasm32"))] poses: Option<crate::simple_people::PoseLoan>,
    ) -> Result<DrawStats> {
        #[cfg(not(target_arch="wasm32"))]
        let probe_origin=camera.eye;
        let cab_origin=camera.eye;
        let cab_camera=camera;
        let cab_look=(glam::DVec3::from(camera.target)-glam::DVec3::from(camera.eye)).normalize();
        #[cfg(not(target_arch="wasm32"))]
        let world_camera = camera;
        let source = self
            .source_scene
            .as_ref()
            .context("source scene not installed")?;
        self.check_source_owner(source)?;
        self.check_city_avatars_source()?;
        self.check_police_people_source()?;
        self.check_medical_people_source()?;
        self.check_refuse_people_source()?;
        self.check_refuse_bins_source()?;
        self.check_fire_people_source()?;
        if let Some(body)=&self.fire_service{body.check(self)?;}
        if let Some(gear)=&self.fire_gear{gear.check(self)?;}
        if let Some(particles)=&self.fire_particles{particles.check(self)?;}
        if let Some(body)=&self.ambulance_service { body.check(self)?; }
        if packet.metro_ride {
            let ride=self.metro_ride.as_ref().context("Metro picture bank unavailable")?;
            ride.check(self)?;
            ensure!(ride.active(),"Metro picture unavailable");
        }
        ensure!(
            Arc::ptr_eq(&self.lighting_owner, &target.renderer)
                && Arc::ptr_eq(&source.token, &target.scene)
                && source.generation == target.generation,
            "source target owner/generation mismatch"
        );
        ensure!(
            source.samples == target.samples,
            "source target/scene sample mismatch"
        );
        ensure!(
            output.extent == target.extent.viewport(),
            "source output/target physical viewport mismatch"
        );
        let texture = output.view.texture();
        if packet.navigation_map && packet.overlays.hud() && let Some(map)=&self.navigation_map {
            let(bytes,calls)=map.extent(&self.queue,output.extent.width,output.extent.height)?;
            let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;
        }
        ensure!(
            texture.width() == output.extent.width
                && texture.height() == output.extent.height
                && texture.format().remove_srgb_suffix() == output.format.format()
                && texture
                    .usage()
                    .contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
            "source output texture size/base format/usage mismatch"
        );
        let start = self.profiling.then(Instant::now);
        let mut stats = DrawStats::default();
        #[cfg(not(target_arch="wasm32"))]
        let visibility = self.street_visibility.as_ref()
            .filter(|_| self.ground_picture_street && !self.world_view.1 && !packet.metro_ride && !packet.all_street_chunks
                && packet.atmospheric().is_some_and(|a|a.uniform.cutaway().cut[3]<=0.))
            .and_then(|state| state.usable(&self.pages,camera.eye));
        #[cfg(not(target_arch="wasm32"))]
        { stats.street_sweep_ms=visibility.map(|w|w.ms); }
        let camera = CameraUniform::new(
            camera,
            target.extent.aspect(),
        );
        let main_view=MainView {
            matrix:&camera.view_projection,
            #[cfg(not(target_arch="wasm32"))]
            window:visibility,
        };
        self.check_near_city_cars_source(&camera)?;
        self.check_police_cars_source(&camera)?;
        self.check_furniture_bins_source(&camera)?;
        self.check_furniture_benches_source(&camera)?;
        self.check_shelter_chips(&camera)?;
        self.check_signal_heads_source(&camera)?;
        self.check_cockpit_visibility(true)?;
        self.check_formed_sedan_source(&camera)?;
        self.check_formed_coupe_source(&camera)?;
        self.check_near_city_drivers_source()?;
        self.check_city_cycles_source()?;
        self.check_simple_people_source()?;
        #[cfg(not(target_arch="wasm32"))]
        ensure!(!packet.people_simple||self.simple_people.as_ref().is_none_or(|p|p.simple_shadow_ready()),"Source FigureKit stand-in not prepared");
        self.check_ground_bags_source()?;
        self.check_trams_source()?;
        self.check_buses_source()?;self.check_heavy_road_source()?;
        self.check_funicular_source()?;
        self.check_ferry_service_source()?;
        if let Some(air)=&self.police_air{air.check(self)?;}
        if packet.charles_arches{self.charles_arches.as_ref().context("Charles frame requires ready asset")?.check(self)?;}
        if packet.standing_signs{self.road_signs.as_ref().context("Source sign packet needs actual family")?.check(self)?;}
        if packet.charles_stone.is_some(){self.charles_stone.as_ref().context("Charles stone source owner")?.check(self)?;}
        if packet.charles_statues.0!=0{self.charles_statues.as_ref().context("Charles statue frame requires ready current owner")?.check(self)?;packet.native_windows.as_ref().context("statue actual furniture cut frame")?.check(&camera,&packet.lighting)?;}
        self.check_river_boats_source()?;
        self.check_stop_signs_source(&camera)?;
        self.check_metro_markers_source(&camera)?;
        self.check_native_wires_source()?;
        self.flush_native_wire_poles()?;
        self.flush_street_lamp_posts()?;
        {let(bytes,calls)=self.flush_standing_trees()?;let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}
        packet.validate_profile(source.profile)?;
        if let Some(atmospheric) = packet.atmospheric() {
            atmospheric.view.check_camera(&camera, target.extent)?;
            self.shadow_resources().inputs.check(packet.sun_shadows.is_some(),packet.street_lamps.is_some())?;
            if let Some(shadow)=packet.sun_shadows {shadow.check(&camera)?;}
            if let Some(lamp)=packet.street_lamps&&lamp.uniform.shadow[0]>0.5{self.check_street_lamp_shadows(lamp.uniform.shadow[0])?;}
        }
        if let Some(frame) = &packet.native_stone {
            frame.check(&camera, &packet.lighting)?;
        }
        if let Some(frame) = &packet.native_display {
            frame.check(&camera, &packet.lighting)?;
            frame.check_stone(
                packet
                    .native_stone
                    .as_ref()
                    .context("display missing same stone snapshot")?,
            )?;
        }
        if let Some(frame) = &packet.native_windows {
            frame.check(&camera, &packet.lighting)?;
            frame.check_display(
                packet
                    .native_display
                    .as_ref()
                    .context("windows missing same display snapshot")?,
            )?;
        }
        if let Some(cars) = &self.city_cars {
            ensure!(
                source.traffic.is_some(),
                "source city car pipeline not prepared"
            );
            cars.check_camera(&camera)?;
        }
        let stone = if let (Some(kit), Some(frame)) = (&self.native_stone, &packet.native_stone) {
            let atmosphere = self
                .shared_atmosphere
                .as_ref()
                .context("native stone atmosphere removed")?;
            kit.check(&self.lighting_owner, &atmosphere.token)?;
            ensure!(
                kit.sample_count() == source.samples,
                "native stone/source draw sample count mismatch"
            );
            Some((kit, frame, &atmosphere.token))
        } else {
            None
        };
        let display = if let (Some(kit), Some(frame), Some((stone, _, token))) =
            (&self.native_display, &packet.native_display, stone)
        {
            kit.check(&self.lighting_owner, token, stone)?;
            Some((kit, frame, stone))
        } else {
            None
        };
        let windows =
            if let (Some(kit), Some(frame), Some((display, _, stone_kit)), Some((_, _, token))) =
                (&self.native_windows, &packet.native_windows, display, stone)
            {
                kit.check(&self.lighting_owner, token, stone_kit, display)?;
                Some((kit, frame, stone_kit))
            } else {
                None
            };
        let masonry = if packet.native_masonry {
            if let (
                Some(kit),
                Some((windows, _, stone_kit)),
                Some((display, _, _)),
                Some((_, _, token)),
            ) = (&self.native_masonry, windows, display, stone)
            {
                kit.check(&self.lighting_owner, token, stone_kit, display, windows)?;
                Some((kit, stone_kit))
            } else {
                None
            }
        } else {
            None
        };
        let metals = if packet.native_metals {
            if let (
                Some(kit),
                Some((windows, _, stone_kit)),
                Some((display, _, _)),
                Some((_, _, token)),
            ) = (&self.native_metals, windows, display, stone)
            {
                kit.check(&self.lighting_owner, token, stone_kit, display, windows)?;
                Some((kit, stone_kit, windows))
            } else {
                None
            }
        } else {
            None
        };
        let finish = if packet.native_finish {
            if let (
                Some(kit),
                Some((windows, _, stone_kit)),
                Some((display, _, _)),
                Some((_, _, token)),
            ) = (&self.native_finish, windows, display, stone)
            {
                kit.check(&self.lighting_owner, token, stone_kit, display, windows)?;
                Some((kit, stone_kit, windows))
            } else {
                None
            }
        } else {
            None
        };
        let foot_shade = if let (Some(kit), Some((windows, _, stone_kit)), Some((_, _, shared))) =
            (&self.foot_shade, windows, stone)
        {
            kit.check(&self.lighting_owner, shared, stone_kit, windows)?;
            Some((kit, stone_kit, windows))
        } else {
            None
        };
        let shop_signs = if packet.native_shop_signs {
            if let (
                Some(kit),
                Some((windows, _, stone_kit)),
                Some((display, _, _)),
                Some((_, _, token)),
            ) = (&self.native_shop_signs, windows, display, stone)
            {
                kit.check(&self.lighting_owner, token, stone_kit, display, windows)?;
                Some((kit, stone_kit))
            } else {
                None
            }
        } else {
            None
        };
        let paint = if packet.native_paint.is_some() {
            if let (
                Some(kit),
                Some((windows, _, stone_kit)),
                Some((display, _, _)),
                Some((_, _, token)),
            ) = (&self.native_paint, windows, display, stone)
            {
                kit.check(&self.lighting_owner, token, stone_kit, display, windows)?;
                Some((kit, stone_kit, windows))
            } else {
                None
            }
        } else {
            None
        };
        let asphalt=if let (Some(kit),Some(input))=(&self.native_asphalt,packet.native_asphalt){
            let atmosphere=self.shared_atmosphere.as_ref().context("asphalt atmosphere absent")?;
            kit.check(&self.lighting_owner,&atmosphere.token,source.samples)?;
            Some((kit,input))
        }else{None};
        let pavement=if packet.native_pavement&&asphalt.is_some(){if let Some(kit)=&self.native_pavement{let shared=self.shared_atmosphere.as_ref().context("pavement atmosphere absent")?;kit.check(&self.lighting_owner,&shared.token,source.samples)?;Some(kit)}else{None}}else{None};
        let passages=if packet.native_passages{if let Some(kit)=&self.native_passages{let shared=self.shared_atmosphere.as_ref().context("passage atmosphere absent")?;kit.check(&self.lighting_owner,&shared.token,source.samples)?;Some(kit)}else{None}}else{None};
        ensure!(passages.is_some()||!self.pages.values().filter(|p|p.ready).flat_map(|p|&p.chunks).any(|c|matches!(c.material,sop_world::MaterialFamily::Passage(_))),"passage geometry requires its complete actual material frame");
        let setts=if packet.native_setts&&asphalt.is_some(){if let Some(kit)=&self.native_setts{let shared=self.shared_atmosphere.as_ref().context("setts atmosphere absent")?;kit.check(&self.lighting_owner,&shared.token,source.samples)?;Some(kit)}else{None}}else{None};
        let static_tram=if packet.static_tram.is_some()&&asphalt.is_some()&&pavement.is_some(){self.static_tram.as_ref()}else{None};
        if let Some(kit)=static_tram{kit.check(self)?;}
        let landmarks=self.pages.values().any(|p|p.ready&&!p.landmarks.is_empty());
        let landmark_kit=if landmarks {
            let kit=self.native_landmarks.as_ref().context("authored landmark pipeline missing")?;
            kit.check(self)?;
            windows.context("authored landmark requires the shared window frame")?;
            for model in self.pages.values().filter(|p|p.ready).flat_map(|p|&p.landmarks){model.check()?;}
            Some(kit)
        }else{None};
        let water=packet.mapped_water.and(self.mapped_water.as_ref());
        if let Some(kit)=water{kit.check(self)?;}
        let fences=packet.mapped_fences.and(self.mapped_fences.as_ref());
        if let Some(kit)=fences{kit.check(self)?;}
        let land_use=if packet.land_use.is_some()&&asphalt.is_some(){self.land_use.as_ref()}else{None};
        if let Some(kit)=land_use{kit.check(self)?;}
        if let Some(input)=packet.precipitation {input.check(&camera,target.extent)?;self.precipitation.as_ref().context("precipitation requested without GPU bank")?.check(self)?;}
        if packet.street_lamps.is_some(){self.street_lamps.as_ref().context("lamp GPU bank missing")?.check(self)?;}
        let post = match packet.post.as_ref() {
            Some(frame) => {
                let p = self.source_post.as_ref().context("Source post requested without installed post pipelines")?;
                p.check(&self.lighting_owner)?;
                ensure!(p.sample_count() == source.samples, "post/scene sample count mismatch");
                let t = target.post.as_ref().context("Source post requested but this target has no bloom resources")?;
                p.check_targets(t, [target.extent.width, target.extent.height])?;
                p.check_frame(t, frame)?;
                Some((p, t, frame))
            }
            None => None,
        };
        // Source renderMirror: owner, this target's textures and the same extent,
        // the ground's frame (with the lamps' actual `on`) built before any write.
        let mirror = match packet.mirror.as_ref() {
            Some(frame) => {
                let m = self.source_mirror.as_ref().context("Source mirror requested without its installed owner")?;
                m.check(&self.lighting_owner)?;
                ensure!(m.sample_count() == source.samples, "mirror/scene sample count mismatch");
                ensure!(source.atmosphere_token.is_some() && self.shared_atmosphere.is_some(), "mirror requires the coherent atmosphere scene");
                let t = target.mirror.as_ref().context("Source mirror requested but this target has no mirror textures")?;
                m.check_target(t, frame)?;
                ensure!(self.ground_mirror.is_some(), "mirror requested without the ground hook");
                let lamp_on = packet.street_lamps.map_or(0., |l| l.uniform.control[1]);
                let ground = crate::source_mirror::GroundMirrorUniform::drawn(frame, lamp_on)?;
                Some((m, t, frame, ground))
            }
            None => None,
        };
        // Source renderRiverMirror: the owner, the same samples and the water
        // that reads it. Redrawn when asked, or when the water's sink holds
        // another picture than this request's (a capture drew in between, or a
        // sink made fresh by recovery); else the last picture stands.
        let river = match packet.river_mirror.as_ref() {
            Some(request) => {
                let r = self.source_river.as_ref().context("Source river mirror requested without its installed owner")?;
                r.check(&self.lighting_owner)?;
                ensure!(r.sample_count() == source.samples, "river mirror/scene sample count mismatch");
                ensure!(source.atmosphere_token.is_some() && self.shared_atmosphere.is_some(), "river mirror requires the coherent atmosphere scene");
                let kit = water.context("Source river mirror requested without the water that reads it")?;
                let redraw = request.redraw || kit.river().serial() != request.serial;
                Some((r, kit, request, redraw))
            }
            None => None,
        };
        // The reflected StoneTransforms/signal View (families that project
        // through their own uniforms), built and bound before any write.
        let mirror_families = match mirror {
            Some((m, _, frame, _)) => Some(m.prepare_families(&self.device, frame, stone.map(|(kit, f, _)| (kit, f)), self.signal_heads.as_ref())?),
            None => None,
        };
        // Every Source ground material binds the ground hook at group 2: this
        // target's drawn mirror, or the "off" binding (Source MIRROR = 0).
        let ground_bind = if water.is_some() || asphalt.is_some() || land_use.is_some() || packet.charles_stone.is_some() {
            let g = self.ground_mirror.as_ref().context("Source ground materials without their mirror hook")?;
            Some(mirror.map_or(&g.off, |(_, t, _, _)| &t.ground))
        } else {
            None
        };
        // All owner/token/profile/output/camera checks precede query reservation
        // and uniform writes. Keep the shared ring locked through submission/map.
        let mut timer_guard =
            (self.profiling && frame.is_some()).then(|| self.timer.lock().unwrap());
        let mut timer = timer_guard.as_mut().and_then(|guard| guard.as_mut());
        let slot = timer.as_mut().and_then(|t| t.acquire_source());
        self.queue
            .write_buffer(&self.camera, 0, bytemuck::bytes_of(&camera));
        stats.upload_bytes += std::mem::size_of_val(&camera) as u64;
        stats.upload_calls += 1;
        self.lighting_uniform(&packet.lighting)?;
        if let Some(input)=packet.charles_stone{self.charles_stone.as_ref().unwrap().upload(&self.queue,input,&mut stats);}
        if packet.charles_statues.0!=0{let f=packet.native_windows.as_ref().context("statue actual furniture cut frame")?;self.charles_statues.as_ref().unwrap().upload_cut(&self.queue,f.source_cut());stats.upload_bytes+=16;stats.upload_calls+=1;}
        if landmark_kit.is_some(){
            for model in self.pages.values().filter(|p|p.ready).flat_map(|p|&p.landmarks){
                model.update_dial(&self.queue,packet.lighting.dial_minute(),&mut stats);
            }
        }

        ensure!(asphalt.is_some()||!self.pages.values().filter(|p|p.ready).flat_map(|p|&p.chunks).any(|c|matches!(c.material,sop_world::MaterialFamily::CourtPaint|sop_world::MaterialFamily::ZebraPaint|sop_world::MaterialFamily::TactileStuds|sop_world::MaterialFamily::TactileRibs|sop_world::MaterialFamily::LanePaint|sop_world::MaterialFamily::ParkingPaint|sop_world::MaterialFamily::HatchPaint|sop_world::MaterialFamily::TaperPaint|sop_world::MaterialFamily::CyclePaint|sop_world::MaterialFamily::ArrowPaint)),"paint/tactile require the actual shared ground material frame");
        if let Some((kit,input))=asphalt{kit.upload(&self.queue,input,camera.eye,target.extent.height,self.from_stairs,&mut stats);}
        if let (Some(kit),Some(input))=(static_tram,packet.static_tram){kit.upload(&self.queue,input,&mut stats);input.record_view(&mut stats);}
        if let (Some(kit),Some(input))=(water,packet.mapped_water){kit.upload(&self.queue,input,packet.grade.exposure(),&mut stats);}
        // The water's RIVER_MIRROR uniform (this request's retained frame, or
        // "off" once), and the river camera only when it draws: its own buffer.
        let mut river_upload=(0u64,0u64);
        if let Some(kit)=water{let u=river.map(|(_,_,request,_)|request.frame.uniform());let bytes=kit.river().upload(&self.queue,u.as_ref());river_upload.0+=bytes;river_upload.1+=u64::from(bytes>0);}
        if let Some((r,_,request,true))=river{river_upload.0+=r.upload(&self.queue,&request.frame);river_upload.1+=1;}
        stats.upload_bytes+=river_upload.0;stats.upload_calls+=river_upload.1;
        if let (Some(kit),Some(input))=(fences,packet.mapped_fences){kit.upload(&self.queue,input,&mut stats);}
        if let Some(input)=packet.street_vegetation{self.upload_street_vegetation_frame(input)?;stats.upload_bytes+=48;stats.upload_calls+=1;}
        if let (Some(kit),Some(input))=(land_use,packet.land_use){kit.upload(&self.queue,input,packet.grade.exposure(),&mut stats);}
        if let Some(input)=packet.precipitation.and_then(|p|p.volume){
            ensure!(target.local_mist_depth.is_some(),"mist sampled-depth target unavailable");
            let volume_upload=self.precipitation.as_ref().and_then(|p|p.volume.as_ref()).context("mist depth capability absent")?.flush(self,input)?;
            stats.upload_bytes += volume_upload.0;
            stats.upload_calls += volume_upload.1;
        }
        if let Some(input)=packet.precipitation {self.precipitation.as_ref().unwrap().upload(&self.queue,input);stats.upload_bytes+=crate::precipitation::FRAME_UPLOAD_BYTES;stats.upload_calls+=2;}
        let castle_upload=self.flush_castle_horizon()?;stats.upload_bytes+=castle_upload.0;stats.upload_calls+=castle_upload.1;
        let ironwork_upload=self.flush_street_ironwork(&camera)?;stats.upload_bytes+=ironwork_upload.0;stats.upload_calls+=ironwork_upload.1;
        self.queue
            .write_buffer(&source.grade, 0, packet.grade.bytes());
        stats.upload_bytes += packet.grade.bytes().len() as u64;
        stats.upload_calls += 1;
        if let Some((p, _, frame)) = post {
            stats.upload_bytes += p.upload(&self.queue, frame);
            stats.upload_calls += 1 + u64::from(frame.ambient.is_some());
        }
        // The reflected camera has its own buffer: the scene camera written
        // above is never rewritten between the mirror and the scene passes.
        if let Some((m, _, frame, ground)) = mirror {
            stats.upload_bytes += m.upload(&self.queue, frame) + self.upload_ground_mirror(&ground);
            stats.upload_calls += 2;
            if let Some(u) = &mirror_families {
                let mirror_family_upload = m.upload_families(&self.queue, u);
                stats.upload_bytes += mirror_family_upload.0;
                stats.upload_calls += mirror_family_upload.1;
            }
        }
        if let Some(atmospheric) = packet.atmospheric() {
            self.queue.write_buffer(
                &self.shared_atmosphere.as_ref().unwrap().uniform,
                0,
                atmospheric.uniform.bytes(),
            );
            stats.upload_bytes += atmospheric.uniform.bytes().len() as u64;
            stats.upload_calls += 1;
        }
        if let Some((kit, frame, token)) = stone {
            kit.upload_tracked(&self.queue, &self.lighting_owner, token, frame, &mut stats)?;
        }
        if let Some((kit, frame, _)) = display {
            kit.upload(&self.queue, frame, &mut stats);
        }
        if let Some((kit, frame, _)) = windows {
            kit.upload(&self.queue, frame, &mut stats);
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some(if packet.atmospheric().is_some() {
                    "BaseLightingAtmosphereNoPost frame"
                } else {
                    "BaseLightingNoPost frame"
                }),
            });
        if let (Some(t), Some(i)) = (timer.as_ref(), slot) {
            t.source_marker(i, &mut encoder, crate::diagnostics::SourceMarker::Start);
        }
        {let(bytes,calls)=self.flush_chimney_smoke(&camera)?;let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}
        {let(bytes,calls)=self.flush_spray(&camera)?;let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}
        if packet.lighting.look(){let(bytes,calls)=self.flush_car_shade(packet.atmospheric().map_or([0.;4],|a|a.uniform.cutaway().dig))?;stats.upload_bytes+=bytes;stats.upload_calls+=calls;}
        // Source streaks: only the list staged for exactly this camera, and
        // only with the lamps' frame (their LAMP_ON) in this packet.
        let(light_fx_counts,bytes,calls)=self.flush_light_fx(&camera,packet.street_lamps.is_some())?;stats.upload_bytes+=bytes;stats.upload_calls+=calls;
        // Source blinkers: at most one staged 96B write, before this frame's submit.
        let steering=self.flush_steer_guide();
        if steering{
            stats.upload_bytes+=crate::navigation_indicators::steer_guide::BYTES;
            stats.upload_calls+=1;
        }
        let road_markers = self.flush_road_markers();
        if road_markers {
            stats.upload_bytes += crate::navigation_indicators::UNIFORM_BYTES;
            stats.upload_calls += 1;
        }
        let(indicators_drawn,walker_ring,bytes,calls)=self.flush_navigation_indicators();stats.upload_bytes+=bytes;stats.upload_calls+=calls;
        let streak_count = if source.atmosphere_token.is_some() && self.shared_atmosphere.is_some() {
            let (n,bytes,calls) = self.flush_source_streaks(&mut encoder, &camera, packet.street_lamps.is_some())?;
            stats.upload_bytes += bytes;
            stats.upload_calls += calls;
            n
        } else { 0 };
        #[cfg(not(target_arch="wasm32"))]
        {let(bytes,calls)=self.flush_birds();let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}
        #[cfg(not(target_arch="wasm32"))]
        {let(bytes,calls)=self.flush_terraces();let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}
        {let(bytes,calls)=self.flush_umbrellas();let mut uploads=self.uploads.lock().unwrap();uploads.0+=bytes;uploads.1+=calls;}
        {let(bytes,calls)=self.flush_street_lamp_shadows();stats.upload_bytes+=bytes;stats.upload_calls+=calls;}
        {let mut u=packet.street_lamps.map_or(crate::street_lamps::Uniform::default(),|i|i.uniform);self.encode_lamp_close(&mut encoder,packet,&mut u,&mut stats)?;if let Some(shared)=&self.shared_atmosphere{self.queue.write_buffer(&shared.lamps.uniform,0,bytemuck::bytes_of(&u));stats.upload_bytes+=crate::street_lamps::UNIFORM_BYTES;stats.upload_calls+=1;}}
        if packet.street_lamps.is_some(){self.street_lamps.as_ref().unwrap().pools(self,&mut encoder);stats.street_lamp_map_passes=2;}
        if packet.street_lamps.is_some_and(|i| i.uniform.selected[3] >= 60) {
            self.encode_window_shadow(&mut encoder, &mut stats)?;
        }
        if let (Some(t), Some(i)) = (timer.as_ref(), slot) {
            t.source_marker(i, &mut encoder, crate::diagnostics::SourceMarker::River);
        }
        // main.ts: river, car probe and wet street all see the previous sun map.
        // A replaced map or invalidated caster set has no previous pair.
        if let Some(shared) = &self.shared_atmosphere
            && shared.sun_shadows.last.lock().unwrap().is_none()
        {
            encoder.clear_buffer(&shared.sun_shadows.uniform, 0, None);
        }
        match river {
            Some((r, kit, request, true)) => {
                self.encode_river_mirror(&mut encoder, source, r, kit.river(), &request.frame, packet.street_lamps.is_some(), packet.charles_arches, packet.charles_statues,packet.charles_stone.is_some_and(|i|i.street), &mut stats)?;
                kit.river().set_serial(request.serial);
            }
            Some((_, _, _, false)) => stats.river_mirror_reused = 1,
            None => {}
        }
        if let (Some(t), Some(i)) = (timer.as_ref(), slot) {
            t.source_marker(i, &mut encoder, crate::diagnostics::SourceMarker::Probe);
        }
        #[cfg(not(target_arch="wasm32"))]
        let probe_advance=self.encode_car_probe(&mut encoder,source,packet,probe_origin,MirrorFacades{stone,display,windows,masonry,metals,finish,paint,shop_signs},&mut stats)?;
        if let (Some(t), Some(i)) = (timer.as_ref(), slot) {
            t.source_marker(i, &mut encoder, crate::diagnostics::SourceMarker::Street);
        }
        let mirror_driver_instances=if let (Some((m, mt, frame, _)), Some(families)) = (mirror, mirror_families.as_ref()) {
            self.encode_mirror(&mut encoder, source, m, mt, frame, families, packet, MirrorFacades { stone, display, windows, masonry, metals, finish, paint, shop_signs }, &mut stats)?
        }else{0};
        if let (Some(t), Some(i)) = (timer.as_ref(), slot) {
            t.source_marker(i, &mut encoder, crate::diagnostics::SourceMarker::Sun);
        }
        let rear_views = if let Some(tram) = self.tram_service.as_ref()
            && let Some(cab) = tram.cab_view(cab_origin)
            && !packet.navigation_map
            && let Some(plan) = tram.cab_plan(cab,cab_look,cab_camera.fov)
        {
            let mirrors = &tram.mirrors;
            let mut targets = mirrors.targets(&self.device, source.sample_count());
            let views=targets.as_mut().unwrap();
            let (projection,view)=cab_camera.matrices(output.extent.aspect());
            let strip=views.update(&plan,cab_origin,projection*view,&self.queue,&mirrors.screens);
            let shared = &self.shared_atmosphere.as_ref().context("15T atmosphere")?.bind;
            for (i,(target,strip)) in plan.display.projections(strip).enumerate() {
                let side=&views.sides[target];
                let frame=plan.project(cab_origin,target,strip,views.extent);
                let m = &mirrors.cameras[i];
                let families = m.prepare_families(&self.device,&frame,stone.map(|(kit,f,_)|(kit,f)),self.signal_heads.as_ref())?;
                m.upload(&self.queue,&frame);
                m.upload_families(&self.queue,&families);
                self.encode_secondary(&mut encoder,source,m,SecondaryTarget{
                    cab:true, strip, colour:&side.colour, resolve:side.resolve.as_ref(), depth:&views.depth, shared,
                    #[cfg(not(target_arch="wasm32"))] probe:None,
                },&frame,&families,packet,MirrorFacades{stone,display,windows,masonry,metals,finish,paint,shop_signs},&mut DrawStats::default())?;
            }
            Some((mirrors,targets))
        } else {None};
        let sun_start = self.profiling.then(Instant::now);
        self.encode_sun_shadows(&mut encoder,packet,&mut stats)?;
        stats.sun_shadow_encode_ms = elapsed(sun_start);
        // Keep the city and actors in one ordered submission. A small scene
        // or a busy worker takes the original single-pass path.
        #[cfg(windows)]
        let mut city = if self.capabilities.backend == wgpu::Backend::Dx12
            && self.pages.len() >= 8 && self.diagnostic_repeat == 1
        {
            self.city_finish.checkout()
        } else {
            None
        };
        #[cfg(windows)]
        let split_city = city.is_some();
        #[cfg(not(windows))]
        let split_city = false;
        {
            let bg = packet.background;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if packet.atmospheric().is_some() {
                    "source linear HDR dome opaque then transparent"
                } else {
                    "source linear HDR opaque then transparent"
                }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.color,
                    depth_slice: None,
                    resolve_target: if split_city { None } else { target.resolve.as_ref() },
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: bg[0],
                            g: bg[1],
                            b: bg[2],
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: timer
                    .as_ref()
                    .and_then(|t| slot.map(|i| {
                        let mut writes = t.writes(i, false);
                        if split_city {
                            writes.end_of_pass_write_index = None;
                        }
                        writes
                    })),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_bind_group(1, &source.empty, &[]);
            pass.set_bind_group(2, &source.empty, &[]);
            pass.set_bind_group(
                3,
                if source.atmosphere_token.is_some() {
                    &self.shared_atmosphere.as_ref().unwrap().bind
                } else {
                    self.shared_lighting.as_ref().unwrap().bind_group()
                },
                &[],
            );
            if packet.atmospheric().is_some_and(|a| a.uniform.show_dome()) {
                pass.set_pipeline(source.dome.as_ref().unwrap());
                pass.draw(0..3, 0..1);
                stats.background_draws += 1;
            }
            let world_start = self.profiling.then(Instant::now);
            let mut station_panes=Vec::new();let mut shop_glass=Vec::new();
            for _ in 0..self.diagnostic_repeat {
                station_panes.clear();shop_glass.clear();
                // customLandmark.FRONT_FIRST precedes the coarse ground cover.
                // The tube and its overhead-only cap stay in the normal pass.
                if let Some(kit)=landmark_kit {
                    pass.set_bind_group(2,&self.car_environment()?.bind,&[]);
                    kit.draw(&mut pass,self.pages.values().filter(|p|p.renderable()).flat_map(|p|&p.landmarks),
                        main_view,(self.ground_picture_street,self.world_view.1,true),&mut stats);
                    pass.set_bind_group(1,&source.empty,&[]);
                    pass.set_bind_group(2,&source.empty,&[]);
                }
                if let (Some(kit),Some(input))=(water,packet.mapped_water){kit.draw_ground_depth(&mut pass,&self.pages,camera.view_projection,input,land_use.is_some(),&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
                pass.set_pipeline(&source.world[0]);
                pass.set_bind_group(1, &source.empty, &[]);
                for (b, count) in &self.vertices {
                    pass.set_vertex_buffer(0, b.slice(..));
                    pass.draw(0..*count, 0..1);
                    stats.world_draws += 1;
                    stats.world_chunks += 1;
                    stats.triangles += u64::from(*count) / 3;
                }
                if let Some(kit) = land_use {
                    if let Some(g)=ground_bind{pass.set_bind_group(2,g,&[]);stats.ground_mirror_binds+=u64::from(mirror.is_some());}
                    // surface.ts draws all street ground depth before any
                    // colour. Keep the weir replacement paired with its own
                    // depth pass and use only its retained outside triangles.
                    use crate::land_use::Wall;
                    if self.ground_depth_view || post.is_some_and(|(_,_,frame)|frame.ambient.is_some()) {
                        kit.draw_step_walls(&mut pass,&self.pages,main_view,self.world_view,&mut stats,Wall::Behind);
                        for (ticket,page) in self.pages.iter().filter(|(_,p)|p.renderable()&&p.land_source) {
                            let pair=water.and_then(|w|packet.mapped_water.and_then(|input|w.active_pair(*ticket,page,input)));
                            kit.bind_street_depth(&mut pass,page,self.from_stairs);
                            #[cfg(not(target_arch="wasm32"))]
                            let mut depth_batch = crate::pages::PrimaryBatch::default();
                            for (id,c) in page.role_chunks(sop_world::render_roles::Role::GroundBase) {
                                if !c.visibility.visible(self.world_view.0,self.world_view.1){continue;}
                                let mut bounds=c.bounds;
                                for p in &mut bounds{p[1]-=0.3;}
                                if !c.visible_at(bounds,camera.view_projection){continue;}
                                #[cfg(not(target_arch="wasm32"))]
                                if main_view.hidden(bounds){continue;}
                                if let Some(pair)=pair {pair.draw_outside(&mut pass,id,c,&mut stats);}else{
                                    #[cfg(not(target_arch="wasm32"))]
                                    depth_batch.draw(&mut pass, c, 0, &mut stats);
                                    #[cfg(target_arch="wasm32")]
                                    {
                                        pass.set_vertex_buffer(0,c.vertices());
                                        pass.set_index_buffer(c.indices(),wgpu::IndexFormat::Uint32);
                                        pass.draw_indexed(0..c.count,0,0..1);
                                        stats.world_draws+=1;
                                    }
                                    stats.triangles+=u64::from(c.count)/3;
                                }
                            }
                            #[cfg(not(target_arch="wasm32"))]
                            depth_batch.flush(&mut pass);
                        }
                    }
                    kit.draw_step_walls(&mut pass,&self.pages,main_view,self.world_view,&mut stats,Wall::Back);
                #[cfg(not(target_arch="wasm32"))]
                let mut base_batch = crate::pages::PrimaryBatch::default();
                #[cfg(not(target_arch="wasm32"))]
                let mut base_state = None;
                    for (ticket,page) in self.pages.iter().filter(|(_,p)| p.renderable() && p.land_source) {
                        let pair=water.and_then(|w|packet.mapped_water.and_then(|input|w.active_pair(*ticket,page,input)));
                        for (chunk_id,chunk) in page.role_chunks(sop_world::render_roles::Role::GroundBase) {
                            stats.world_chunks += 1;
                        if matches!(chunk.material,sop_world::MaterialFamily::Passage(_))&&!self.world_view.0{stats.world_hidden+=1;continue;}
                            if !chunk.visibility.visible(self.world_view.0, self.world_view.1) {
                                stats.world_hidden += 1;
                                continue;
                            }
                            if !chunk.visible(camera.view_projection) {
                                stats.world_culled += 1;
                                continue;
                            }
                            #[cfg(not(target_arch="wasm32"))]
                            if main_view.hidden(chunk.bounds) {
                                stats.world_culled+=1;
                                stats.omitted_street_part(u64::from(chunk.count)/3);
                                continue;
                            }
                            let double=ground_base_double(chunk.role,chunk.double_sided && !(self.from_stairs && from_above(chunk.role)),(self.ground_picture_street,self.world_view.1));
                            #[cfg(not(target_arch="wasm32"))]
                        if base_state != Some(double) {
                            base_batch.flush(&mut pass);
                            kit.bind_base(&mut pass, double);
                            base_state = Some(double);
                        }
                        #[cfg(target_arch="wasm32")]
                        kit.bind_base(&mut pass, double);
                            if double&&!chunk.double_sided {stats.underground_ground_base_draws+=1;}
                            if let Some(pair) = pair {
                            // Water trims use their own local indices and vertex origin.
                            #[cfg(not(target_arch="wasm32"))]
                            {
                                base_batch.flush(&mut pass);
                                base_batch = Default::default();
                            }
                            pair.draw_outside(&mut pass, chunk_id, chunk, &mut stats);
                        } else {
                            #[cfg(not(target_arch="wasm32"))]
                            base_batch.draw(&mut pass, chunk, 0, &mut stats);
                            #[cfg(target_arch="wasm32")]
                            {
                                pass.set_vertex_buffer(0, chunk.vertices());
                                pass.set_index_buffer(chunk.indices(), wgpu::IndexFormat::Uint32);
                                pass.draw_indexed(0..chunk.count, 0, 0..1);
                            }
                            stats.land_use_base_draws += 1;
                            #[cfg(target_arch="wasm32")]
                            { stats.world_draws += 1; }
                            stats.triangles += u64::from(chunk.count) / 3;
                            }
                            if packet.atmospheric().is_some_and(|a|a.uniform.cutaway().cut[3]>0.){
                                #[cfg(not(target_arch="wasm32"))]
                                {
                                    base_batch.flush(&mut pass);
                                    base_batch = Default::default();
                                    base_state = None;
                                }
                                kit.bind_reveal_base(&mut pass);
                                if let Some(pair)=pair{pair.draw_outside(&mut pass,chunk_id,chunk,&mut stats);}else{
                                    pass.set_vertex_buffer(0,chunk.vertices());pass.set_index_buffer(chunk.indices(),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..chunk.count,0,0..1);
                                    stats.land_use_base_draws+=1;stats.world_draws+=1;stats.triangles+=u64::from(chunk.count)/3;
                                }
                            }
                        }
                    }
                    #[cfg(not(target_arch="wasm32"))]
                    base_batch.flush(&mut pass);
                    if let (Some(w),Some(input))=(water,packet.mapped_water){w.draw_ground_colour(&mut pass,&self.pages,camera.view_projection,input,kit,&mut stats);}
                    kit.draw(&mut pass, &self.pages, main_view, self.world_view, &mut stats,crate::land_use::Stage::Early(asphalt.context("land requires asphalt")?.0));
                    if let (Some(kit),Some(input))=(water,packet.mapped_water){kit.draw(&mut pass,&self.pages,camera.view_projection,input,land_use.is_some(),(ground_bind.context("water ground mirror")?,mirror.is_some()),&mut stats);}
                    pass.set_bind_group(2,ground_bind.context("land wall ground mirror")?,&[]);
                    kit.draw_step_walls(&mut pass,&self.pages,main_view,self.world_view,&mut stats,Wall::Face);
                    kit.draw_step_walls(&mut pass,&self.pages,main_view,self.world_view,&mut stats,Wall::Panel);
                    if !self.ground_picture_street {kit.draw_overhead_depth(&mut pass,&self.pages,camera.view_projection,&mut stats);}
                    pass.set_pipeline(&source.world[0]);
                    pass.set_bind_group(1, &source.empty, &[]);
                    pass.set_bind_group(2, &source.empty, &[]);
                }
                if let (Some(kit),Some(input))=(fences,packet.mapped_fences){
                    kit.draw(&mut pass,&self.pages,camera,input,main_view,&mut stats);
                    pass.set_pipeline(&source.world[0]);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
                }
                // ground.ts: the joint gutter/oil shade lies on asphalt but
                // under lane, parking and zebra paint on every visible page.
                let split=cfg!(not(target_arch="wasm32"))&&land_use.is_some()&&ground_bind.is_some();
                let bridges=split && self.pages.values().any(|page|page.renderable()&&page.primary_heads[2]!=0);
                for phase in 0..=if split {3}else{0}{
                if phase==2 && !bridges {continue;}
                if phase!=0{
                    if let (Some(kit),Some(ground))=(land_use,ground_bind){
                        use crate::land_use::{Stage,Phase};
                        match phase {
                            1=>kit.draw(&mut pass,&self.pages,main_view,self.world_view,&mut stats,Stage::Late(ground,mirror.is_some(),Phase::Wear)),
                            2=>{
                                pass.set_bind_group(2,ground,&[]);
                                kit.draw_bridge_shadows(&mut pass,&self.pages,main_view,self.world_view,&mut stats);
                            }
                            #[cfg(not(target_arch="wasm32"))]
                            3=>{
                                kit.draw(&mut pass,&self.pages,main_view,self.world_view,&mut stats,Stage::Late(ground,mirror.is_some(),Phase::Station));
                                kit.draw(&mut pass,&self.pages,main_view,self.world_view,&mut stats,Stage::Late(ground,mirror.is_some(),Phase::Funicular));
                            }
                            _=>unreachable!(),
                        }
                    }
                    pass.set_pipeline(&source.world[0]);
                    pass.set_bind_group(1,&source.empty,&[]);
                    pass.set_bind_group(2,&source.empty,&[]);
                }
                let mut material_state = (sop_world::MaterialFamily::FlatLit, false);
                let mut first_instance = 0u32;
                #[cfg(not(target_arch="wasm32"))]
                let mut batch = crate::pages::PrimaryBatch::default();
                for page in self.pages.values().filter(|p|p.renderable()) {
                    #[cfg(not(target_arch="wasm32"))]
                    let outside = (!split || page.primary_heads[phase] != 0)
                        && page.primary_outside(camera.view_projection);
                    #[cfg(target_arch="wasm32")]
                    let outside = false;
                    for chunk in page.primary_chunks(split.then_some(phase)) {
                        use sop_world::render_roles::Role;
                        if fences.is_some()&&page.fence_source&&chunk.role==sop_world::render_roles::Role::MappedFence{continue;}
                        if land_use.is_some()&&page.land_source&&matches!(chunk.role,Role::GroundBase|Role::StepWall|Role::StonePanel|Role::GroundCourtPaint){continue;}
                        stats.world_chunks += 1;
                        if !chunk
                            .visibility
                            .visible(self.world_view.0, self.world_view.1)
                        {
                            stats.world_hidden += 1;
                            continue;
                        }
                        // Keep role filtering and visibility accounting in draw order.
                        if outside {
                            stats.world_chunk_tests_saved += 1;
                            stats.world_culled += 1;
                            continue;
                        }
                        if !chunk.visible(camera.view_projection) {
                            stats.world_culled += 1;
                            continue;
                        }
                        #[cfg(not(target_arch="wasm32"))]
                        if main_view.hidden(chunk.bounds) {
                            stats.world_culled+=1;
                            stats.omitted_street_part(u64::from(chunk.count)/3);
                            continue;
                        }
                        if chunk.role==Role::StationGlass{
                            station_panes.push(chunk);
                            continue;
                        }
                        let double=ground_base_double(chunk.role,chunk.double_sided && !(self.from_stairs && from_above(chunk.role)),(self.ground_picture_street,self.world_view.1));
                        let state = (chunk.material, double);
                        if state != material_state {
                            #[cfg(not(target_arch="wasm32"))]
                            batch.flush(&mut pass);
                            first_instance = 0;
                            let road_finish=land_use.zip(crate::land_use::road_slot(chunk.material));
                            if let Some((kit,slot))=road_finish{kit.bind_road(&mut pass,slot);}
                            else if let sop_world::MaterialFamily::Passage(finish)=chunk.material{passages.context("passage material frame unavailable")?.bind(&mut pass,finish);}
                            else if chunk.material==sop_world::MaterialFamily::CharlesStone&&packet.charles_stone.is_some_and(|i|i.street){self.charles_stone.as_ref().unwrap().bind(&mut pass,double,source.samples,ground_bind.context("Charles actual ground hook")?);}
                            else if chunk.material==sop_world::MaterialFamily::Pavement && let Some(kit)=pavement {kit.bind(&mut pass,double);}
                            else if matches!(chunk.material,sop_world::MaterialFamily::Setts|sop_world::MaterialFamily::AreaSetts)&&let Some(kit)=setts{kit.bind(&mut pass,double,chunk.material==sop_world::MaterialFamily::AreaSetts);}
                            else if matches!(chunk.material,sop_world::MaterialFamily::KerbStone|sop_world::MaterialFamily::GraniteTread|sop_world::MaterialFamily::LegacyBridge|sop_world::MaterialFamily::Asphalt|sop_world::MaterialFamily::AreaAsphalt|sop_world::MaterialFamily::ShelteredAsphalt|sop_world::MaterialFamily::CourtPaint|sop_world::MaterialFamily::ZebraPaint|sop_world::MaterialFamily::TactileStuds|sop_world::MaterialFamily::TactileRibs|sop_world::MaterialFamily::LanePaint|sop_world::MaterialFamily::ParkingPaint|sop_world::MaterialFamily::HatchPaint|sop_world::MaterialFamily::TaperPaint|sop_world::MaterialFamily::CyclePaint|sop_world::MaterialFamily::ArrowPaint) && let Some((kit,_))=asphalt{
                                first_instance = kit.bind_for(&mut pass,double,chunk.material);
                            } else if matches!(chunk.material,sop_world::MaterialFamily::CharlesStone|sop_world::MaterialFamily::FlatLit|sop_world::MaterialFamily::KerbStone|sop_world::MaterialFamily::GraniteTread|sop_world::MaterialFamily::LegacyBridge|sop_world::MaterialFamily::Asphalt|sop_world::MaterialFamily::Pavement|sop_world::MaterialFamily::Setts|sop_world::MaterialFamily::AreaAsphalt|sop_world::MaterialFamily::AreaSetts|sop_world::MaterialFamily::ShelteredAsphalt|sop_world::MaterialFamily::CourtPaint|sop_world::MaterialFamily::ZebraPaint|sop_world::MaterialFamily::TactileStuds|sop_world::MaterialFamily::TactileRibs|sop_world::MaterialFamily::LanePaint|sop_world::MaterialFamily::ParkingPaint|sop_world::MaterialFamily::HatchPaint|sop_world::MaterialFamily::TaperPaint|sop_world::MaterialFamily::CyclePaint|sop_world::MaterialFamily::ArrowPaint|sop_world::MaterialFamily::Dirt|sop_world::MaterialFamily::PathMosaic|sop_world::MaterialFamily::BedLawn|sop_world::MaterialFamily::TramBallast|sop_world::MaterialFamily::AreaFlatLit) {
                                pass.set_pipeline(if matches!(chunk.material,sop_world::MaterialFamily::AreaAsphalt|sop_world::MaterialFamily::AreaSetts|sop_world::MaterialFamily::AreaFlatLit){&source.area_world[usize::from(double)]}else{&source.world[usize::from(double)]});
                                pass.set_bind_group(1, &source.empty, &[]);
                            } else {
                                pass.set_pipeline(&source.tunnel[usize::from(double)]);
                                pass.set_bind_group(
                                    1,
                                    self.tunnel_materials.as_ref().unwrap().bind(chunk.material),
                                    &[],
                                );
                            }
                            // Source ground materials read the wet mirror at group 2; every
                            // other family here keeps its empty group 2.
                            let ground_kit=road_finish.is_some()||(chunk.material==sop_world::MaterialFamily::CharlesStone&&packet.charles_stone.is_some_and(|i|i.street))||(chunk.material==sop_world::MaterialFamily::Pavement&&pavement.is_some())||(matches!(chunk.material,sop_world::MaterialFamily::Setts|sop_world::MaterialFamily::AreaSetts)&&setts.is_some())||(matches!(chunk.material,sop_world::MaterialFamily::KerbStone|sop_world::MaterialFamily::GraniteTread|sop_world::MaterialFamily::LegacyBridge|sop_world::MaterialFamily::Asphalt|sop_world::MaterialFamily::AreaAsphalt|sop_world::MaterialFamily::ShelteredAsphalt|sop_world::MaterialFamily::CourtPaint|sop_world::MaterialFamily::ZebraPaint|sop_world::MaterialFamily::TactileStuds|sop_world::MaterialFamily::TactileRibs|sop_world::MaterialFamily::LanePaint|sop_world::MaterialFamily::ParkingPaint|sop_world::MaterialFamily::HatchPaint|sop_world::MaterialFamily::TaperPaint|sop_world::MaterialFamily::CyclePaint|sop_world::MaterialFamily::ArrowPaint)&&asphalt.is_some());
                            match (ground_kit,ground_bind) {(true,Some(g))=>{pass.set_bind_group(2,g,&[]);stats.ground_mirror_binds+=u64::from(mirror.is_some());}_=>pass.set_bind_group(2,&source.empty,&[])}
                            material_state = state;
                        }
                        #[cfg(not(target_arch="wasm32"))]
                        {
                            batch.draw(&mut pass, chunk, first_instance, &mut stats);
                        }
                        #[cfg(target_arch="wasm32")]
                        {
                            pass.set_vertex_buffer(0, chunk.vertices());
                            pass.set_index_buffer(chunk.indices(), wgpu::IndexFormat::Uint32);
                            pass.draw_indexed(0..chunk.count, 0, first_instance..first_instance+1);
                        }
                        #[cfg(target_arch="wasm32")]
                        { stats.world_draws += 1; }
                        if chunk.material==sop_world::MaterialFamily::KerbStone{if asphalt.is_some(){stats.surface_standard_draws+=1;stats.kerb_stone_draws+=1;stats.kerb_stone_triangles+=u64::from(chunk.count)/3;}else{stats.kerb_stone_fallback_draws+=1;}}
                        if chunk.material==sop_world::MaterialFamily::GraniteTread{if asphalt.is_some(){stats.surface_standard_draws+=1;stats.granite_tread_draws+=1;stats.granite_tread_triangles+=u64::from(chunk.count)/3;}else{stats.granite_tread_fallback_draws+=1;}}
                        if chunk.material==sop_world::MaterialFamily::CharlesStone{if packet.charles_stone.is_some_and(|i|i.street){stats.charles_stone_draws+=1;stats.charles_stone_triangles+=u64::from(chunk.count/3);}else{stats.charles_stone_fallback_draws+=1;}}
                        if double&&!chunk.double_sided {stats.underground_ground_base_draws+=1;}
                        if chunk.role==sop_world::render_roles::Role::MappedFence{stats.mapped_fence_fallback_draws+=1;}
                        if matches!(chunk.material,sop_world::MaterialFamily::KerbStone|sop_world::MaterialFamily::GraniteTread|sop_world::MaterialFamily::LegacyBridge|sop_world::MaterialFamily::Asphalt|sop_world::MaterialFamily::AreaAsphalt|sop_world::MaterialFamily::ShelteredAsphalt|sop_world::MaterialFamily::CourtPaint|sop_world::MaterialFamily::ZebraPaint|sop_world::MaterialFamily::TactileStuds|sop_world::MaterialFamily::TactileRibs|sop_world::MaterialFamily::LanePaint|sop_world::MaterialFamily::ParkingPaint|sop_world::MaterialFamily::HatchPaint|sop_world::MaterialFamily::TaperPaint|sop_world::MaterialFamily::CyclePaint|sop_world::MaterialFamily::ArrowPaint){if asphalt.is_some(){stats.world_asphalt_draws+=1;}else{stats.world_asphalt_fallback_draws+=1;}}
                        if chunk.material==sop_world::MaterialFamily::Pavement{if pavement.is_some(){stats.world_pavement_draws+=1;}else{stats.world_pavement_fallback_draws+=1;}}
                        if matches!(chunk.material,sop_world::MaterialFamily::Setts|sop_world::MaterialFamily::AreaSetts){if setts.is_some(){stats.world_setts_draws+=1;}else{stats.world_setts_fallback_draws+=1;}}
                        if chunk.material==sop_world::MaterialFamily::AreaFlatLit&&chunk.role!=sop_world::render_roles::Role::GroundUtility{stats.world_setts_fallback_draws+=1;}
                        if chunk.role==sop_world::render_roles::Role::GroundUtility{stats.utility_draws+=1;stats.utility_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::GroundCourtPaint{stats.court_paint_draws+=1;stats.court_paint_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::GroundRoadPaint{stats.zebra_draws+=1;stats.zebra_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::GardenShed{stats.shed_draws+=1;stats.shed_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::RoadLanePaint{stats.lane_paint_draws+=1;stats.lane_paint_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::RoadParkingPaint{stats.parking_paint_draws+=1;stats.parking_paint_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::RoadArrowPaint{stats.arrow_paint_draws+=1;stats.arrow_paint_triangles+=u64::from(chunk.count)/3;}
                        if chunk.role==sop_world::render_roles::Role::GroundTactile{stats.tactile_draws+=1;stats.tactile_triangles+=u64::from(chunk.count)/3;}
                        stats.triangles += u64::from(chunk.count) / 3;
                    }
                }
                #[cfg(not(target_arch="wasm32"))]
                batch.flush(&mut pass);
                }
                pass.set_bind_group(2, &source.empty, &[]);
                let mut facade_state = None;
                for (chunk,is_board) in self.pages.values().filter(|p|p.renderable()).flat_map(|p|p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts))).map(|c|(c,false)).chain(self.frontage_boards.iter().flat_map(|b|b.parts.iter().map(|p|(&p.chunk,true)))) {
                        stats.world_chunks += 1;
                        if !crate::pages::show_roof_family(chunk.family, packet.roof_clutter_visible) || !chunk
                            .visibility
                            .visible(self.world_view.0, self.world_view.1)
                        {
                            stats.world_hidden += 1;
                            continue;
                        }
                        if !chunk.visible(camera.view_projection) {
                            stats.world_culled += 1;
                            continue;
                        }
                        #[cfg(not(target_arch="wasm32"))]
                        if main_view.hidden(chunk.bounds) {
                            stats.world_culled+=1;
                            stats.omitted_street_part(u64::from(chunk.count)/3);
                            continue;
                        }
                        // One shared shape with an instance for each place: its own buffers and count.
                        if let sop_world::facade_route::FacadeFamily::RoofFitting(kind) = chunk.family {
                            let Some((kit, _, stone)) = windows else { continue };
                            let Some(range) = crate::roof_fittings::level(kind, camera.eye, chunk.bounds) else { continue };
                            let state = (sop_world::facade_route::FacadeFamily::RoofFitting(0), true);
                            if facade_state != Some(state) {
                                kit.bind_fittings(&mut pass, stone);
                                facade_state = Some(state);
                            }
                            let triangles = crate::roof_fittings::draw(&mut pass, chunk, range);
                            stats.world_draws += 1;
                            stats.roof_clutter_draws += 1;
                            stats.roof_clutter_triangles += triangles;
                            stats.triangles += triangles;
                            continue;
                        }
                        let typed = match chunk.family {
                            sop_world::facade_route::FacadeFamily::RoofFitting(_) => false,
                            sop_world::facade_route::FacadeFamily::Stone => stone.is_some(),
                            sop_world::facade_route::FacadeFamily::Display => display.is_some(),
                            sop_world::facade_route::FacadeFamily::Atlas | sop_world::facade_route::FacadeFamily::Shell |sop_world::facade_route::FacadeFamily::Shelter|sop_world::facade_route::FacadeFamily::RoofSurface|sop_world::facade_route::FacadeFamily::RoofClutter|sop_world::facade_route::FacadeFamily::OsmBuilding|sop_world::facade_route::FacadeFamily::FlatEquipment=> windows.is_some(),
                            sop_world::facade_route::FacadeFamily::Masonry => masonry.is_some(),
                            sop_world::facade_route::FacadeFamily::Metal => metals.is_some(),
                            sop_world::facade_route::FacadeFamily::Finish => finish.is_some(),
                            sop_world::facade_route::FacadeFamily::Paint => paint.is_some(),
                            sop_world::facade_route::FacadeFamily::ShopSign => shop_signs.is_some(),
                        };
                        let state = (chunk.family, typed);
                        if facade_state != Some(state) {
                            match chunk.family {
                                sop_world::facade_route::FacadeFamily::Stone if typed => {
                                    stone.unwrap().0.bind(&mut pass)
                                }
                                sop_world::facade_route::FacadeFamily::Display if typed => {
                                    let (kit, _, stone) = display.unwrap();
                                    kit.bind(&mut pass, stone);
                                }
                                sop_world::facade_route::FacadeFamily::Shell |sop_world::facade_route::FacadeFamily::Shelter if typed => {let(kit,_,stone)=windows.unwrap();kit.bind_shell(&mut pass,stone);}
                                sop_world::facade_route::FacadeFamily::RoofSurface|sop_world::facade_route::FacadeFamily::RoofClutter|sop_world::facade_route::FacadeFamily::OsmBuilding|sop_world::facade_route::FacadeFamily::FlatEquipment if typed=>{let(kit,_,stone)=windows.unwrap();kit.bind_roof(&mut pass,stone);}
                                sop_world::facade_route::FacadeFamily::Atlas if typed => {
                                    let (kit, _, stone) = windows.unwrap();
                                    kit.bind(&mut pass, stone);
                                }
                                sop_world::facade_route::FacadeFamily::Masonry if typed => {
                                    let (kit, stone) = masonry.unwrap();
                                    kit.bind(&mut pass, stone);
                                }
                                sop_world::facade_route::FacadeFamily::Metal if typed => {
                                    let (kit, stone, windows) = metals.unwrap();
                                    kit.bind(&mut pass, stone, windows);
                                }
                                sop_world::facade_route::FacadeFamily::Finish if typed => {
                                    let (kit, stone, windows) = finish.unwrap();
                                    kit.bind(&mut pass, stone, windows);
                                }
                                sop_world::facade_route::FacadeFamily::ShopSign if typed => {
                                    let (kit, stone) = shop_signs.unwrap();
                                    kit.bind(&mut pass, stone);
                                }
                                sop_world::facade_route::FacadeFamily::Paint if typed => {
                                    let (kit, stone, windows) = paint.unwrap();
                                    kit.bind(&mut pass, stone, windows);
                                }
                                _ => {
                                    pass.set_pipeline(&source.world[0]);
                                    pass.set_bind_group(1, &source.empty, &[]);
                                    pass.set_bind_group(2, &source.empty, &[]);
                                }
                            }
                            facade_state = Some(state);
                        }
                        if typed && chunk.family == sop_world::facade_route::FacadeFamily::Display {shop_glass.push(chunk);}
                        chunk.draw_for_view(&mut pass, typed, self.world_view.0);
                        stats.world_draws += 1;
                        if is_board {stats.frontage_board_draws+=1;}
                        if chunk.family == sop_world::facade_route::FacadeFamily::Stone {
                            stats.world_stone_draws += 1;
                            stats.world_stone_fallback_draws += u64::from(!typed);
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Display {
                            stats.world_display_draws += 1;
                            stats.world_display_fallback_draws += u64::from(!typed);
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Masonry {
                            stats.world_masonry_draws += 1;
                            stats.world_masonry_fallback_draws += u64::from(!typed);
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Metal {
                            stats.world_metal_draws += 1;
                            stats.world_metal_fallback_draws += u64::from(!typed);
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Finish {
                            stats.world_finish_draws += 1;
                            stats.world_finish_fallback_draws += u64::from(!typed);
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::ShopSign {
                            stats.world_shop_sign_draws += 1;
                            stats.world_shop_sign_fallback_draws += u64::from(!typed);
                        } else if chunk.family == sop_world::facade_route::FacadeFamily::Paint {
                            stats.world_paint_draws += 1;
                            stats.world_paint_fallback_draws += u64::from(!typed);
                        } else if matches!(chunk.family,sop_world::facade_route::FacadeFamily::Shell|sop_world::facade_route::FacadeFamily::OsmBuilding) {
                            stats.world_shell_draws+=1;stats.world_shell_fallback_draws+=u64::from(!typed);
                        } else if chunk.family==sop_world::facade_route::FacadeFamily::FlatEquipment {
                            stats.flat_equipment_draws += 1;
                            stats.flat_equipment_triangles += u64::from(chunk.count) / 3;
                            stats.flat_equipment_fallback_draws += u64::from(!typed);
                        } else if chunk.family==sop_world::facade_route::FacadeFamily::RoofSurface {
                            stats.roof_surface_draws+=1;stats.roof_surface_triangles+=u64::from(chunk.count)/3;
                        } else if chunk.family==sop_world::facade_route::FacadeFamily::RoofClutter {
                            stats.roof_clutter_draws+=1;stats.roof_clutter_triangles+=u64::from(chunk.count)/3;
                        } else if chunk.family==sop_world::facade_route::FacadeFamily::Shelter {
                            stats.stop_shelter_draws+=1;stats.stop_shelter_fallback_draws+=u64::from(!typed);
                        } else {
                            stats.world_atlas_draws += 1;
                            stats.world_atlas_fallback_draws += u64::from(!typed);
                        }
                        stats.triangles += u64::from(chunk.count) / 3;
                }
                if packet.charles_statues.0!=0{self.charles_statues.as_ref().unwrap().draw(&mut pass,crate::charles_statues::Pass{camera:&self.bind,atmosphere:&self.shared_atmosphere.as_ref().unwrap().bind,matrix:camera.view_projection,samples:source.samples,mask:packet.charles_statues.0,detail:packet.charles_statues.1},&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
                if packet.standing_signs&&let Some(signs)=&self.road_signs{signs.draw(&mut pass,&self.bind,&self.shared_atmosphere.as_ref().unwrap().bind,source.samples,false,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
                if packet.charles_arches{self.charles_arches.as_ref().unwrap().draw(&mut pass,&self.bind,&self.shared_atmosphere.as_ref().unwrap().bind,camera.view_projection,source.samples,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}



                if land_use.is_none() && let (Some(kit),Some(input))=(water,packet.mapped_water){kit.draw(&mut pass,&self.pages,camera.view_projection,input,land_use.is_some(),(ground_bind.context("water ground mirror")?,mirror.is_some()),&mut stats);}
                // Continue the rail head and flangeway through zebra and lane paint.
                if let Some(kit)=static_tram{kit.draw(&mut pass,&self.pages,crate::static_tram::View{main:main_view,street:packet.static_tram.is_some_and(|i|i.street()),stone:self.charles_stone.as_ref().filter(|_|packet.charles_stone.is_some()),atmosphere:self.shared_atmosphere.as_ref().unwrap()},&mut stats);}
                #[cfg(not(target_arch="wasm32"))]
                if let (Some(kit),Some(ground))=(land_use,ground_bind){
                    kit.draw(&mut pass,&self.pages,main_view,self.world_view,&mut stats,crate::land_use::Stage::Late(ground,mirror.is_some(),crate::land_use::Phase::Finish));
                }
                if let Some(kit)=landmark_kit{pass.set_bind_group(2,&self.car_environment()?.bind,&[]);kit.draw(&mut pass,self.pages.values().filter(|p|p.renderable()).flat_map(|p|&p.landmarks),main_view,(self.ground_picture_street,self.world_view.1,false),&mut stats);pass.set_bind_group(2,&source.empty,&[]);}
                if let Some(kit)=&self.castle_horizon {pass.set_bind_group(0,&self.bind,&[]);kit.tower(&mut pass,&mut stats,false);pass.set_bind_group(1,&source.empty,&[]);}
                if let (Some(kit),Some(input))=(&self.street_vegetation,packet.street_vegetation){kit.draw(&mut pass,camera,input,main_view,&mut stats);}
                // Every other family retains its original exact group layouts.
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            #[cfg(windows)]
            if let Some(work) = &mut city {
                // Both attachments were stored. Defer MSAA resolve and the
                // closing timestamp until the actors have also been drawn.
                drop(pass);
                let next = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Source actors and post-processing"),
                });
                work.start(std::mem::replace(&mut encoder, next), self.profiling)?;
                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Source actors over stored city"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target.color,
                        depth_slice: None,
                        resolve_target: target.resolve.as_ref(),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &target.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: timer.as_ref().and_then(|t| slot.map(|i| {
                        let mut writes = t.writes(i, false);
                        writes.beginning_of_pass_write_index = None;
                        writes
                    })),
                    ..Default::default()
                });
                pass.set_bind_group(0, &self.bind, &[]);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
                pass.set_bind_group(3, if source.atmosphere_token.is_some() {
                    &self.shared_atmosphere.as_ref().unwrap().bind
                } else {
                    self.shared_lighting.as_ref().unwrap().bind_group()
                }, &[]);
            }
            // Source UNDER is not on MIRROR_LAYER and casts no shadow.
            if packet.lighting.look()&&let Some(shade)=&self.car_shade{shade.draw(&mut pass,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(wires) = &self.native_wires {
                wires.draw(&mut pass, true, camera.view_projection, &mut stats);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(benches) = &self.furniture_benches {benches.draw(&mut pass,&mut stats);if let Some(bins)=&self.furniture_bins{bins.draw_solids(&mut pass,&benches.status(),&mut stats,false);}pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(bins) = &self.furniture_bins {
                bins.draw(&mut pass, &mut stats);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(bins) = &self.refuse_bins {
                bins.draw(&mut pass, &mut stats, false);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if packet.street_lamps.is_some(){self.street_lamps.as_ref().unwrap().draw(&mut pass,&mut stats,false);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(heads) = &self.signal_heads {
                let mut drawn = crate::signal_heads::DrawCounts::default();
                heads.draw(&mut pass, &mut drawn);
                stats.signal_head_draws += drawn.draws;
                stats.signal_head_instances += drawn.heads;
                stats.signal_lamp_instances += drawn.lamps;
                stats.triangles += drawn.triangles;
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            stats.world_encode_ms = elapsed(world_start);
            let actor_start = self.profiling.then(Instant::now);
            if let (Some(t),Some(i))=(timer.as_ref(),slot) { t.weather_marker(i,&mut pass,0); }
            if let Some(p)=&self.umbrellas{pass.set_bind_group(0,&self.bind,&[]);pass.set_bind_group(2,&source.empty,&[]);pass.set_bind_group(3,&self.shared_atmosphere.as_ref().unwrap().bind,&[]);p.draw(&mut pass,&mut stats,false);#[cfg(not(target_arch="wasm32"))] {p.draw_terraces(&mut pass,&mut stats,false,&camera.view_projection);pass.set_bind_group(2,&source.empty,&[]);}}
            if let (Some(t),Some(i))=(timer.as_ref(),slot) { t.weather_marker(i,&mut pass,1); }
            pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
            if let Some(markers) = &self.metro_markers {
                markers.draw(&mut pass, &mut stats, true, false);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(signs) = &self.stop_signs {
                signs.draw(&mut pass, &mut stats, true, false);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(cars) = &self.city_cars {
                pass.set_bind_group(1, &cars.impacts.bind, &[]);
                pass.set_bind_group(2, &self.car_environment()?.bind, &[]);
                cars.draw(&mut pass, source.traffic.as_ref().unwrap(), &mut stats);
                pass.set_bind_group(2,&source.empty,&[]);
                pass.set_bind_group(1,&source.empty,&[]);
            }
            if let Some(cars) = &self.near_city_cars {
                cars.draw(&mut pass, &mut stats, true, false);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(cars) = &self.police_cars {
                cars.draw(&mut pass, &mut stats, true, false);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if self.draw_formed_sedan(&mut pass, &mut stats, false) {
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if self.draw_formed_coupe(&mut pass, &mut stats, false) {
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(buses)=&self.bus_service{buses.draw(&mut pass,&self.car_environment()?.bind,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(p)=&self.heavy_road{p.draw(&mut pass,&self.car_environment()?.bind,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(body)=&self.ambulance_service{body.draw(&mut pass,&self.car_environment()?.bind,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(body)=&self.fire_service{body.draw(&mut pass,&self.car_environment()?.bind,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(trams) = &self.tram_service {
                trams.draw(&mut pass,&self.car_environment()?.bind,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);
                pass.set_bind_group(1,&source.empty,&[]);
                pass.set_bind_group(2,&source.empty,&[]);
            }
            if let Some(f)=&self.funicular{f.draw(&mut pass,&self.car_environment()?.bind,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(f)=&self.ferry_service{f.draw(&mut pass,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(air)=&self.police_air{air.draw(&mut pass,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(f)=&self.river_boats{f.draw(&mut pass,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(drivers) = &self.near_city_drivers {
                drivers.draw(&mut pass, &mut stats, true);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(cycles) = &self.city_cycles {
                cycles.draw(&mut pass, &mut stats, true,Some(&self.car_environment.as_ref().expect("checked cycle environment").bind));
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(people) = &self.simple_people {
                people.draw(&mut pass, &mut stats, true);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(bags) = &self.ground_bags {
                bags.draw(&mut pass, &mut stats, true);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if self.world_view.0&&let Some(kit)=&self.street_ironwork{kit.draw(&mut pass,&mut stats);pass.set_bind_group(1,&source.empty,&[]);}
            if let Some(people) = &self.city_avatars {
                people.draw(&mut pass, &mut stats, true);
                // The next canopy/simple actor family keeps an explicitly
                // empty material slot, unlike the civilian texture material.
                pass.set_bind_group(2, &source.empty, &[]);
            }
            for people in self.police_people.iter().flatten() {
                people.draw(&mut pass, &mut stats, true);
                // The next canopy/simple actor family keeps an explicitly
                // empty material slot, unlike the civilian texture material.
                pass.set_bind_group(2, &source.empty, &[]);
            }
            for people in self.medical_people.iter().flatten() {
                stats.medical_person_instances+=people.status().visible as u64;
                people.draw(&mut pass,&mut stats,true);
                pass.set_bind_group(2,&source.empty,&[]);
            }
            for people in self.refuse_people.iter().flatten() {
                stats.refuse_person_instances+=people.status().visible as u64;
                people.draw(&mut pass,&mut stats,true);
                pass.set_bind_group(2,&source.empty,&[]);
            }
            for people in self.fire_people.iter().flatten() {
                stats.fire_person_instances+=people.status().visible as u64;
                people.draw(&mut pass,&mut stats,true);
                pass.set_bind_group(2,&source.empty,&[]);
            }
            if let Some(gear)=&self.fire_gear{gear.draw(&mut pass,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(canopy) = self.canopy.as_ref().filter(|c| c.visible) {
                pass.set_bind_group(1, &canopy.bind, &[]);
                for (i, b) in [&canopy.wing, &canopy.cords].into_iter().enumerate() {
                    pass.set_pipeline(&source.canopy[i]);
                    pass.set_vertex_buffer(0, b.slice(..));
                    pass.draw(0..if i == 0 { 84 } else { 8 }, 0..1);
                    stats.actor_draws += 1;
                }
                stats.triangles += 28;
            }
            if self.avatar_visible && !self.detailed_avatar_visible && !self.first_person_avatar {
                let actor = &self.actors[0];
                pass.set_pipeline(&source.actor);
                pass.set_bind_group(1, &actor.bind, &[]);
                pass.set_vertex_buffer(0, actor.vertices.slice(..));
                pass.set_index_buffer(actor.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..actor.count, 0, 0..1);
                stats.actor_draws += 1;
                stats.triangles += u64::from(actor.count) / 3;
            }
            if self.detailed_avatar_visible && !self.cockpit_self_hidden() {
                self.detailed_avatar.as_ref().unwrap().draw_with_refs(
                    &mut pass,
                    &mut stats,
                    {let p=source.avatar.as_ref().context("Source detailed avatar pipeline absent")?;[&p[0],&p[1]]},
                    self.first_person_avatar,
                );
            }
            pass.set_bind_group(2, &source.empty, &[]);
            if self.original_hatch_visible {
                if source.actors==SourceActors::PortableCanonical {
                    let actor=&self.actors[1];pass.set_pipeline(&source.actor);pass.set_bind_group(1,&actor.bind,&[]);pass.set_vertex_buffer(0,actor.vertices.slice(..));pass.set_index_buffer(actor.indices.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..actor.count,0,0..1);stats.actor_draws+=1;stats.triangles+=u64::from(actor.count)/3;
                }else{pass.set_bind_group(2,&self.car_environment()?.bind,&[]);self.hatch.as_ref().context("Source formed Hatch owner absent")?.draw_with(&mut pass,false,&mut stats,&source.hatch.as_ref().context("Source formed Hatch pipeline absent")?[0]);}
            }
            if source.actors==SourceActors::NativeDetailed {
                pass.set_bind_group(2,&self.car_environment()?.bind,&[]);
                self.hatch.as_ref().context("Source formed Hatch owner absent")?.draw_secondary_with(&mut pass,false,&mut stats,&source.hatch.as_ref().context("Source formed Hatch pipeline absent")?[0]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            // Source transparent renderOrder -20/-19/-18: after opaque, before glazing.
            if let Some(castle)=&self.castle_horizon{pass.set_bind_group(0,&self.bind,&[]);castle.draw(&mut pass,&mut stats);pass.set_bind_group(1,&source.empty,&[]);}
            if let (false,Some((kit,_,stone)))=(shop_glass.is_empty(),display){
                pass.set_bind_group(0,&self.bind,&[]);
                pass.set_bind_group(3,if source.atmosphere_token.is_some(){&self.shared_atmosphere.as_ref().unwrap().bind}else{self.shared_lighting.as_ref().unwrap().bind_group()},&[]);
                kit.bind_glass(&mut pass,stone);
                for chunk in shop_glass{
                    chunk.draw(&mut pass,true);
                    stats.world_draws+=1;
                    stats.triangles+=u64::from(chunk.count)/3;
                }
                pass.set_bind_group(1,&source.empty,&[]);
                pass.set_bind_group(2,&source.empty,&[]);
            }
            if !station_panes.is_empty(){
                pass.set_pipeline(&source.station_glass);
                pass.set_bind_group(0,&self.bind,&[]);
                pass.set_bind_group(1,&source.empty,&[]);
                pass.set_bind_group(2,&source.empty,&[]);
                pass.set_bind_group(3,if source.atmosphere_token.is_some(){&self.shared_atmosphere.as_ref().unwrap().bind}else{self.shared_lighting.as_ref().unwrap().bind_group()},&[]);
                for pane in station_panes{
                    pass.set_vertex_buffer(0,pane.vertices());
                    pass.set_index_buffer(pane.indices(),wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..pane.count,0,0..1);
                    stats.world_draws+=1;
                    stats.triangles+=u64::from(pane.count)/3;
                }
            }
            if let Some(cars) = &self.near_city_cars {
                cars.draw(&mut pass, &mut stats, true, true);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(cars) = &self.police_cars {
                cars.draw(&mut pass, &mut stats, true, true);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if self.draw_formed_sedan(&mut pass, &mut stats, true) {
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if self.draw_formed_coupe(&mut pass, &mut stats, true) {
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if source.actors==SourceActors::NativeDetailed {
                let hatch=self.hatch.as_ref().context("Source formed Hatch owner absent")?;
                let pipelines=source.hatch.as_ref().context("Source formed Hatch pipeline absent")?;
                pass.set_bind_group(2,&self.car_environment()?.bind,&[]);
                if hatch.secondary_glazing_visible(){hatch.draw_secondary_with(&mut pass,true,&mut stats,&pipelines[1]);}
                if self.original_hatch_visible && !self.original_hatch_cockpit {
                    hatch.draw_with(&mut pass,true,&mut stats,&pipelines[1]);
                }
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(kit)=&self.castle_horizon {pass.set_bind_group(0,&self.bind,&[]);kit.tower(&mut pass,&mut stats,true);pass.set_bind_group(1,&source.empty,&[]);}
            if let Some(markers) = &self.metro_markers {
                markers.draw(&mut pass, &mut stats, true, true);
                pass.set_bind_group(1, &source.empty, &[]);
                pass.set_bind_group(2, &source.empty, &[]);
            }
            if let Some(signs) = &self.stop_signs {
                signs.draw(&mut pass, &mut stats, true, true);
            }
            if steering{self.draw_steer_guide(&mut pass,&mut stats);}
            if let Some(route)=&self.navigation_route { pass.set_bind_group(0,&self.bind,&[]);route.draw(&mut pass,source.samples,&mut stats); }
            if road_markers {
                pass.set_bind_group(0, &self.bind, &[]);
                self.draw_road_markers(&mut pass, &mut stats);
            }
            if indicators_drawn { pass.set_bind_group(0,&self.bind,&[]);self.draw_navigation_indicators(&mut pass,&mut stats); }
            stats.actors_encode_ms = elapsed(actor_start);
            if let Some(trees)=&self.standing_trees{trees.draw_main(&mut pass,&mut stats,main_view);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            let foot_shade_start = self.profiling.then(Instant::now);
            if self.world_view.0 && !self.world_view.1
                && let Some((kit, stone, windows)) = foot_shade
            {
                pass.set_bind_group(3, &self.shared_atmosphere.as_ref().unwrap().bind, &[]);
                kit.draw(&mut pass, stone, windows, main_view, &self.pages, &mut stats);
            }
            stats.foot_shade_encode_ms = elapsed(foot_shade_start);
            // Source skids render at order 1, over decks and below wet reflections.
            if let Some(spray)=&self.spray {
                pass.set_bind_group(0,&self.bind,&[]);
                pass.set_bind_group(2,&source.empty,&[]);
                pass.set_bind_group(3,&self.shared_atmosphere.as_ref().unwrap().bind,&[]);
                spray.draw_skids(&mut pass,&mut stats);
                pass.set_bind_group(1,&source.empty,&[]);
            }
            if walker_ring {
                pass.set_bind_group(0, &self.bind, &[]);
                self.draw_walker_ring(&mut pass, &mut stats);
                pass.set_bind_group(1, &source.empty, &[]);
            }
            // Source streaks (renderOrder 3): additive over the finished opaque
            // ground, before the lamps' panes and glows.
            if streak_count>0&&let Some(streaks)=&self.source_streaks{pass.set_bind_group(0,&self.bind,&[]);pass.set_bind_group(2,&source.empty,&[]);pass.set_bind_group(3,&self.shared_atmosphere.as_ref().unwrap().bind,&[]);streaks.draw(&mut pass,streak_count,&mut stats);pass.set_bind_group(1,&source.empty,&[]);}
            if packet.street_lamps.is_some(){self.street_lamps.as_ref().unwrap().draw(&mut pass,&mut stats,true);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            // signals.ts overview cues: transparent renderOrder5, after opaque/glazing.
            if let Some(heads)=&self.signal_heads{pass.set_bind_group(0,&self.bind,&[]);pass.set_bind_group(3,if source.atmosphere_token.is_some(){&self.shared_atmosphere.as_ref().unwrap().bind}else{self.shared_lighting.as_ref().unwrap().bind_group()},&[]);let mut c=crate::signal_heads::DrawCounts::default();heads.draw_cues(&mut pass,&mut c);stats.signal_head_draws+=c.draws;stats.triangles+=c.triangles;pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if packet.metro_ride && let Some(ride)=&self.metro_ride {
                ride.draw(&mut pass,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);
            }
            // Source unmarked LightFx objects, additive renderOrder6.
            if let Some(fx)=&self.light_fx{pass.set_bind_group(0,&self.bind,&[]);fx.draw(&mut pass,light_fx_counts,&mut stats);pass.set_bind_group(1,&source.empty,&[]);}
            if let Some(chips)=&self.shelter_chips&&chips.count>0{pass.set_pipeline(&source.chip_pipeline);pass.set_bind_group(0,&self.bind,&[]);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);pass.set_bind_group(3,if source.atmosphere_token.is_some(){&self.shared_atmosphere.as_ref().unwrap().bind}else{self.shared_lighting.as_ref().unwrap().bind_group()},&[]);pass.set_vertex_buffer(0,source.chip_vertices.slice(..));pass.draw(0..chips.count,0..1);stats.shelter_crumb_draws+=1;stats.shelter_crumbs+=u64::from(chips.count)/18;stats.triangles+=u64::from(chips.count)/3;}
            if let Some(bins)=&self.furniture_bins{pass.set_bind_group(0,&self.bind,&[]);pass.set_bind_group(3,if source.atmosphere_token.is_some(){&self.shared_atmosphere.as_ref().unwrap().bind}else{self.shared_lighting.as_ref().unwrap().bind_group()},&[]);bins.draw_panes(&mut pass,&mut stats);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
            if let Some(particles)=&self.fire_particles{pass.set_bind_group(0,&self.bind,&[]);particles.draw(&mut pass,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);}
            if let Some(chimney)=&self.chimney_smoke{pass.set_bind_group(0,&self.bind,&[]);pass.set_bind_group(2,&source.empty,&[]);pass.set_bind_group(3,&self.shared_atmosphere.as_ref().unwrap().bind,&[]);chimney.draw(&mut pass,&self.pages,&mut stats);}
            if let (Some(t),Some(i))=(timer.as_ref(),slot) { t.weather_marker(i,&mut pass,2); }
            if let Some(spray)=&self.spray{pass.set_bind_group(0,&self.bind,&[]);pass.set_bind_group(2,&source.empty,&[]);pass.set_bind_group(3,&self.shared_atmosphere.as_ref().unwrap().bind,&[]);spray.draw(&mut pass,&mut stats);}
            if let (Some(t),Some(i))=(timer.as_ref(),slot) { t.weather_marker(i,&mut pass,3); }
            if let Some(input)=packet.precipitation.filter(|p|p.volume.is_none()) {pass.set_bind_group(0,&self.bind,&[]);self.precipitation.as_ref().unwrap().draw(&mut pass,input,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);}
        }
        // The main pass STORED both MSAA color and original depth. The optional
        // volume pass LOADS color, samples stored depth with NO depth attachment,
        // resolves the same color target, then weather LOADS color + original
        // depth. No sampled/attachment alias and no clear or discarded MSAA data.
        if let Some(input)=packet.precipitation.filter(|p|p.volume.is_some()){
            let weather=self.precipitation.as_ref().unwrap();let volume=weather.volume.as_ref().unwrap();
            {
                let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{
                    label:Some("Source local volumes, detached stored depth"),
                    color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&target.color,depth_slice:None,resolve_target:target.resolve.as_ref(),ops:wgpu::Operations{load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],
                    depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None,multiview_mask:None,
                });
                pass.set_bind_group(0,&self.bind,&[]);
                volume.draw(&mut pass,input.volume.unwrap(),target.local_mist_depth.as_ref().unwrap(),&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);
            }
            {
                let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{
                    label:Some("Source precipitation after volumes, preserved opaque depth"),
                    color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&target.color,depth_slice:None,resolve_target:target.resolve.as_ref(),ops:wgpu::Operations{load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],
                    depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:&target.depth,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None,multiview_mask:None,
                });
                pass.set_bind_group(0,&self.bind,&[]);weather.draw(&mut pass,input,&self.shared_atmosphere.as_ref().unwrap().bind,&mut stats);
            }
        }
        // RIVER_MIRROR.waterDrawn for the next frame's gate: the open or still
        // water drew in this scene (surface.ts onBeforeRender of 'water').
        if let Some(w)=&self.mapped_water{w.river().note_water(water.is_some()&&stats.mapped_water_open_draws+stats.mapped_water_quiet_draws>0);}
        #[cfg(not(target_arch="wasm32"))]
        if let Some(gi) = &target.solstice {
            gi.draw(&mut encoder, &self.queue, world_camera, target.extent.aspect(),
                target.resolve.as_ref().unwrap_or(&target.color));
        }
        #[cfg(not(target_arch="wasm32"))]
        if let Some(temporal) = &target.temporal {
            let street = self.ground_picture_street && !packet.metro_ride && !target.neural;
            temporal.draw(&mut encoder, &self.queue, street.then_some(world_camera),
                target.extent.aspect(), target.resolve.as_ref().unwrap_or(&target.color), &mut stats);
        }
        // Source post reads the finished linear HDR scene (after weather/volumes)
        // and its stored depth; the GTAO (Custom ambient shading) reads that
        // final depth, then bloom reads the shaded colour, all before the
        // display pass below.
        if let Some((p, t, frame)) = post {
            if frame.ambient.is_some() {
                p.encode_ambient(&mut encoder, t, &mut stats)?;
            }
            if frame.settings.glow {
                p.encode_bloom(&mut encoder, t, frame.ambient.is_some(), &mut stats)?;
            }
            stats.post_output = 1;
            stats.post_motion_blur = u64::from(frame.blurring);
        }
        let display_start = self.profiling.then(Instant::now);
        if let Some((_,view,_))=&target.encoded{
            let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Source grade/post at world canvas resolution"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:timer.as_ref().and_then(|t|slot.map(|i|{let mut w=t.writes(i,true);w.end_of_pass_write_index=None;w})),occlusion_query_set:None,multiview_mask:None});
            if let Some((p,t,frame))=post{p.draw_output(&mut pass,t,1,frame.ambient.is_some())?;}else{pass.set_pipeline(&source.output[1]);pass.set_bind_group(0,&target.output,&[]);pass.draw(0..3,0..1);}
        }

        // Keep all uploads and pose reservations on the existing world submission.
        // Only the presentation and HUD command buffer waits for the NR result.
        #[cfg(windows)]
        let nr_world = self.dlss_nr.as_ref().and_then(|session|target.encoded.as_ref().map(|(canvas,_,_)|{
            let world=std::mem::replace(&mut encoder,self.device.create_command_encoder(&Default::default()));
            (session,canvas,world.finish())
        }));
        let mut portraits_drawn = None;
        let mut mission_portraits_drawn=None;
        let mut poster_drawn=None;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("source grade one OETF then display HUD"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: timer.as_ref().and_then(|t| slot.map(|i|{let mut w=t.writes(i,true);if target.encoded.is_some(){w.beginning_of_pass_write_index=None;}w})),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let index = output.format.index();
            if let Some((_,_,bind))=&target.encoded{pass.set_pipeline(&source.present[index]);pass.set_bind_group(0,bind,&[]);pass.draw(0..3,0..1);}
            else if let Some((p, t, frame)) = post {
                // Blur -> [shade] -> glow -> one grade/OETF -> vignette; HUD stays display-space.
                p.draw_output(&mut pass, t, index, frame.ambient.is_some())?;
            } else {
                pass.set_pipeline(&source.output[index]);
                pass.set_bind_group(0, &target.output, &[]);
                pass.draw(0..3, 0..1);
            }
            if let Some((mirrors,targets)) = rear_views {
                mirrors.draw(&mut pass,targets.as_ref().unwrap(),output.extent,index);
            }
            if packet.overlays.minimap()
                && let Some(map) = &self.minimap
            {
                stats.minimap_draws += map.draw(&mut pass, output.format.format());
            }
            if packet.navigation_map && packet.overlays.hud() && let Some(map)=&self.navigation_map {
                stats.navigation_map_draws+=map.draw(&mut pass,output.format.format());
            }
            if packet.overlays.hud() && let Some(hud)=&self.hud {
                stats.hud_draws+=hud.draw_controls_behind_dialogue(&mut pass,&source.hud[index]);
            }
            if packet.overlays.hud() && let Some(bank)=&self.start_poster {
                poster_drawn=bank.draw(&mut pass,output.format.format(),crate::portraits::Output::Source);
                stats.hud_draws+=u64::from(poster_drawn.is_some());
            }
            if packet.overlays.hud()&&let Some(pictures)=&self.mission_portraits{
                mission_portraits_drawn=pictures.draw(&mut pass,output.format.format(),crate::portraits::Output::Source);
                stats.hud_draws+=u64::from(mission_portraits_drawn.is_some());
            }
            // Start-screen picker portraits (portraits_gpu): the same bank as
            // the legacy HUD pass, through this UNORM output's own pipeline
            // (shader OETF once), under the text panel.
            if packet.overlays.hud()
                && let Some(portraits) = &self.portraits
            {
                portraits_drawn = portraits.draw(
                    &mut pass,
                    output.format.format(),
                    crate::portraits::Output::Source,
                );
                stats.hud_draws += u64::from(portraits_drawn.is_some());
            }
            if packet.overlays.hud()
                && let Some(hud) = &self.hud
            {
                pass.set_pipeline(&source.hud[index]);pass.set_bind_group(0,&hud.fonts,&[]);
                pass.set_vertex_buffer(0, hud.vertices.slice(..));
                pass.draw(0..hud.state.foreground_end(hud.count), 0..1);
                stats.hud_draws += 1;
            }
            if packet.grade.screen_fade()>0. {
                pass.set_pipeline(&source.fade[index]);pass.set_bind_group(0,&target.output,&[]);pass.draw(0..3,0..1);stats.hud_draws+=1;
            }
        }
        stats.hud_encode_ms = elapsed(display_start);
        if let Some(i) = slot {
            timer.as_ref().unwrap().resolve_source(i, &mut encoder);
        }
        stats.encode_ms = elapsed(start);
        let submit = self.profiling.then(Instant::now);
        #[cfg(not(target_arch="wasm32"))]
        if let (Some(p), Some(a)) = (&self.car_probe, &probe_advance) {
            let (bytes, calls) = p.upload(self, a);
            stats.car_probe_upload_ms = elapsed(submit);
            stats.upload_bytes += bytes;
            stats.upload_calls += calls;
        }
        #[cfg(not(target_arch="wasm32"))]
        let submission = {
            let finish = self.profiling.then(Instant::now);
            let commands = encoder.finish();
            stats.encoder_finish_ms = elapsed(finish);
            #[cfg(windows)]
            let extra = city
                .map(|w| w.receive(&mut stats, self.profiling))
                .transpose()?;
            #[cfg(windows)]
            let submitted = if let Some((session,canvas,world))=nr_world {
                self.submit_with_source_people(poses,extra.into_iter().chain([world]),&mut stats)?;
                if let Ok(mut nr)=session.lock(){nr.process(self,canvas,&target.depth,world_camera,target.extent.aspect());}
                self.queue.submit([commands])
            } else {
                let lists=extra.into_iter().chain([commands]);
                // Preserve the single submission on the normal path.
                self.submit_with_source_people(poses,lists,&mut stats)?
            };
            #[cfg(not(windows))]
            let submitted = self.submit_with_source_people(poses, [commands], &mut stats)?;
            submitted
        };
        #[cfg(target_arch="wasm32")]
        let submission=self.queue.submit([encoder.finish()]);
        if let Some(m)=&self.source_mirror{m.submitted_drivers(mirror_driver_instances);}
        #[cfg(not(target_arch="wasm32"))]
        if let (Some(p),Some(a))=(&self.car_probe,probe_advance){p.submitted(a,submission);}
        #[cfg(target_arch="wasm32")]
        let _=submission;
        if let(Some(pictures),Some(drawn))=(&self.mission_portraits,mission_portraits_drawn){pictures.submitted(drawn);}
        if let(Some(bank),Some(drawn))=(&self.start_poster,poster_drawn){bank.submitted(drawn);}
        if let (Some(portraits), Some(drawn)) = (&self.portraits, portraits_drawn) {
            portraits.submitted(drawn);
        }
        stats.submit_ms = elapsed(submit);
        if let Some(i) = slot {
            timer
                .as_mut()
                .unwrap()
                .map_source(i, frame.unwrap(), source.profile);
        }
        if self.profiling {
            let mut uploads = self.uploads.lock().unwrap();
            // Preserve the writes counted while preparing and encoding this frame.
            // Other producers (including pose delivery) use the shared ledger.
            stats.upload_bytes += uploads.0;
            stats.upload_calls += uploads.1;
            *uploads = (0, 0);
        }
        if let Some(shared) = &self.shared_atmosphere {
            shared.lamps.submitted_indirect.store(
                packet.street_lamps.is_some_and(|lamp| lamp.indirect_active()),
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        stats.total_cpu_ms = elapsed(start);
        Ok(stats)
    }
}


/// The facade material kits the scene pass resolved (and checked) this frame.
#[derive(Clone, Copy)]
pub(crate) struct MirrorFacades<'a> {
    stone: Option<(&'a crate::native_stone::ReadyNativeStone, &'a crate::native_stone::NativeStoneFrame, &'a Arc<()>)>,
    display: Option<(&'a crate::native_display::ReadyNativeDisplay, &'a crate::native_display::NativeDisplayFrame, &'a crate::native_stone::ReadyNativeStone)>,
    windows: Option<(&'a crate::native_windows::ReadyNativeWindow, &'a crate::native_windows::NativeWindowFrame, &'a crate::native_stone::ReadyNativeStone)>,
    masonry: Option<(&'a crate::native_masonry::ReadyNativeMasonry, &'a crate::native_stone::ReadyNativeStone)>,
    metals: Option<(&'a crate::native_metals::ReadyNativeMetals, &'a crate::native_stone::ReadyNativeStone, &'a crate::native_windows::ReadyNativeWindow)>,
    finish: Option<(&'a crate::native_finish::ReadyNativeFinish, &'a crate::native_stone::ReadyNativeStone, &'a crate::native_windows::ReadyNativeWindow)>,
    paint: Option<(&'a crate::native_paint::ReadyNativePaint, &'a crate::native_stone::ReadyNativeStone, &'a crate::native_windows::ReadyNativeWindow)>,
    shop_signs: Option<(&'a crate::native_shop_signs::ReadyNativeShopSigns, &'a crate::native_stone::ReadyNativeStone)>,
}

/// Both passes consume the same Source MIRROR layer and genuine material banks.
/// Tram panes read the prior completed cube pair during capture. A separate
/// face attachment is copied into the working cube after the pass.
struct SecondaryTarget<'a>{
 cab:bool,
 strip:Option<crate::tram_service::mirrors::Strip>,
 colour:&'a wgpu::TextureView,resolve:Option<&'a wgpu::TextureView>,depth:&'a wgpu::TextureView,shared:&'a wgpu::BindGroup,
 #[cfg(not(target_arch="wasm32"))]probe:Option<&'a crate::car_probe::Ready>,
}
impl SecondaryTarget<'_>{
 fn is_probe(&self)->bool{#[cfg(not(target_arch="wasm32"))]{self.probe.is_some()}#[cfg(target_arch="wasm32")]{false}}
 fn draw_lamps<'a>(&'a self,l:&'a crate::street_lamps::Ready,p:&mut wgpu::RenderPass<'a>,d:&mut DrawStats,glass:bool){
  #[cfg(not(target_arch="wasm32"))]
  if let Some(probe)=self.probe{if let Some(rows)=&probe.pipelines.lamps{l.draw_probe(p,d,glass,rows.each_ref().map(|r|&r.one));}return;}
  l.draw_mirrored(p,d,glass);
 }
 fn draw_signals<'a>(&'a self,h:&'a crate::signal_heads::ReadySignalHeads,p:&mut wgpu::RenderPass<'a>,d:&mut crate::signal_heads::DrawCounts,b:&wgpu::BindGroup){
  #[cfg(not(target_arch="wasm32"))]
  if let Some(probe)=self.probe{if let Some(rows)=&probe.pipelines.signals{h.draw_from_with(p,d,b,Some(std::array::from_fn(|i|std::array::from_fn(|j|&rows[i*5+j].one))));}return;}
  h.draw_from(p,d,b);
 }
 fn draw_signal_cues<'a>(&'a self,h:&'a crate::signal_heads::ReadySignalHeads,p:&mut wgpu::RenderPass<'a>,d:&mut crate::signal_heads::DrawCounts,b:&wgpu::BindGroup){
  #[cfg(not(target_arch="wasm32"))]
  if let Some(probe)=self.probe{if let Some(rows)=&probe.pipelines.signals{h.draw_cues_from(p,d,b,Some([&rows[10].one,&rows[11].one]));}return;}
  h.draw_cues_from(p,d,b,None);
 }

 fn draw_trams<'a>(&'a self,t:&'a crate::tram_service::ReadyTrams,environment:&'a wgpu::BindGroup,p:&mut wgpu::RenderPass<'a>,d:&mut DrawStats){
  #[cfg(not(target_arch="wasm32"))]
  if let Some(probe)=self.probe{if let Some(rows)=&probe.pipelines.trams{t.draw_with(p,&probe.capture_environment,self.shared,d,Some(rows.each_ref().map(|r|&r.one)));}return;}
  t.draw(p,environment,self.shared,d);
 }
 fn draw_trees<'a>(&'a self,t:&'a crate::standing_trees::Ready,p:&mut wgpu::RenderPass<'a>,d:&mut DrawStats,vp:&[[f32;4];4]){
  #[cfg(not(target_arch="wasm32"))]
  if let Some(probe)=self.probe{
   if let Some(rows)=&probe.pipelines.trees{t.draw_reflected(p,d,vp,Some(&rows[0].one));}
   return;
  }
  t.draw_reflected(p,d,vp,None);
 }
}

impl Renderer {
 #[cfg(not(target_arch="wasm32"))]
 fn encode_car_probe(&self,encoder:&mut wgpu::CommandEncoder,source:&ReadySourceScene,packet:&SourceFramePacket,origin:[f64;3],kits:MirrorFacades<'_>,stats:&mut DrawStats)->Result<Option<crate::car_probe::Advance>>{
  let Some(probe)=&self.car_probe else{ensure!(!packet.car_probe.is_some_and(|i|i.on),"Source car probe requested before genuine preparation");return Ok(None);};
  probe.check(self)?;
  let mut next=*probe.state.lock().unwrap();
  if !probe.queue_ready(self)?{
   // One namespace-disable write may follow the outstanding full batch. Its
   // uniform is prepaid by the fixed off-binding Queue carve, whose upload was ACKed
   //before full preparation. Further pending frames cannot write again.
   if next.is_reset()&&next.uniform!=*probe.uploaded.lock().unwrap(){return Ok(Some(crate::car_probe::Advance{next,camera:None,families:None,lamp:Default::default(),sun:crate::sun_shadows::Uniform{matrix:[[0.;4];4],control:[0.;4]}}));}
   return Ok(None);
  }
  let camera=match packet.car_probe{Some(input)=>next.next(input,origin)?,None=>{
   if next.uniform==*probe.uploaded.lock().unwrap(){return Ok(None);}None
  }};
  // Capture uses the previous completed sun map. Its private uniform snapshots
  // the matching matrix BEFORE this frame's main sun preparation changes it.
  let atmosphere=self.shared_atmosphere.as_ref().context("Source probe atmosphere")?;
  let sun=atmosphere.sun_shadows.last.lock().unwrap().map_or(crate::sun_shadows::Uniform{matrix:[[0.;4];4],control:[0.;4]},|last|last.uniform);
  let mut lamp=packet.street_lamps.map_or(crate::street_lamps::Uniform::default(),|l|l.uniform);
  // Pools were rendered before this pass. Reuse their colours and ordinary
  // shadows, leaving screen-local posed shadow filtering to the primary view.
  if packet.car_probe.is_some_and(|i|i.local) {
   lamp.roi[3]=0.;
  } else {
   lamp.control[1]=0.;
  }
  let families=if let Some(face)=camera{
   let families=probe.camera.prepare_families(&self.device,&face.frame,kits.stone.map(|(kit,frame,_)|(kit,frame)),self.signal_heads.as_ref())?;
   let shared=probe.shared.lock().map_err(|_|anyhow::anyhow!("Source probe atmosphere bindings poisoned"))?;
   self.encode_secondary(encoder,source,&probe.camera,SecondaryTarget{cab:false,strip:None,colour:&probe.colour,resolve:None,depth:&probe.depth,shared:&shared,probe:Some(probe)},&face.frame,&families,packet,kits,stats)?;
   probe.finish_face(encoder,face.layer);
   Some(families)
  }else{None};
  Ok(Some(crate::car_probe::Advance{next,camera,families,lamp,sun}))
 }
 /// Source renderMirror (mirror.ts drawPlane), encoded before the scene pass:
 /// only what Source marks `mirrored` (MIRROR_LAYER), from the reflected camera
 /// (its own uniform and bind group), into this target's half-size mirror,
 /// cleared transparent with no sky so the ground keeps its sky where nothing
 /// stands. Ground, water, weather, people, furniture, wires and landmarks are
 /// not on that layer. Its draws are counted apart from the scene's.
 ///
 /// Visibility is the mirror's own, never the scene camera's culled sets:
 /// facades are culled by the reflected camera; distant traffic draws every
 /// instance (its unculled caster ranges); near/police cars, services, trams,
 /// two-wheelers, lamps and signals draw every staged instance (their staging
 /// is distance/owner based, not frustum based, as Source's InstancedMeshes
 /// are frustum-culled only as a whole); trees keep Source trees.ts' CPU
 /// selection, which reads only the eye's x/z, the horizontal direction, its
 /// |y| and the field of view, all unchanged by the reflection. Families that
 /// project through their own uniforms (facade StoneTransforms, signal View)
 /// read the reflected copies the mirror owner wrote, never the scene's.
 #[allow(clippy::too_many_arguments, reason = "the scene pass's resolved owners, passed through unchanged")]
 fn encode_mirror(&self,encoder:&mut wgpu::CommandEncoder,source:&ReadySourceScene,m:&crate::source_mirror::ReadyMirror,mt:&crate::source_mirror::MirrorTarget,frame:&crate::source_mirror::MirrorFrame,families:&crate::source_mirror::FamilyUploads,packet:&SourceFramePacket,kits:MirrorFacades<'_>,stats:&mut DrawStats)->Result<u64>{
  let shared=self.shared_atmosphere.as_ref().map(|a|&a.bind).context("mirror shared atmosphere owner absent")?;
  self.encode_secondary(encoder,source,m,SecondaryTarget{cab:false,strip:None,colour:&mt.color,resolve:mt.resolve.as_ref(),depth:&mt.depth,shared,#[cfg(not(target_arch="wasm32"))]probe:None},frame,families,packet,kits,stats)
 }
 #[allow(clippy::too_many_arguments,reason="same checked Source MIRROR layer and dedicated target owners")]
 fn encode_secondary(&self,encoder:&mut wgpu::CommandEncoder,source:&ReadySourceScene,m:&crate::source_mirror::ReadyMirror,secondary:SecondaryTarget<'_>,frame:&crate::source_mirror::MirrorFrame,families:&crate::source_mirror::FamilyUploads,packet:&SourceFramePacket,kits:MirrorFacades<'_>,stats:&mut DrawStats)->Result<u64>{
  let shared=secondary.shared;
  let vp=frame.view_projection;let mut d=DrawStats::default();let(mut facades,mut culled,mut typed_draws)=(0u64,0u64,0u64);
  let MirrorFacades{stone,display,windows,masonry,metals,finish,paint,shop_signs}=kits;
  let binds=m.binds();
  let facade_bind=binds.facade().filter(|_|families.facade_ready());
  let signal_bind=binds.signal().filter(|_|families.signal_ready());
  {let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{
    label:Some(if secondary.is_probe(){"Source car probe: MIRROR layer without car readers"}else{"Source wet-street mirror: MIRROR_LAYER from the reflected camera"}),
    color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:secondary.colour,depth_slice:None,resolve_target:secondary.resolve,ops:wgpu::Operations{load:if secondary.strip.is_some_and(|s|s.preserve){wgpu::LoadOp::Load}else{wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)},store:if secondary.resolve.is_some() && secondary.strip.is_none(){wgpu::StoreOp::Discard}else{wgpu::StoreOp::Store}}})],
    depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:secondary.depth,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Discard}),stencil_ops:None}),
    timestamp_writes:None,occlusion_query_set:None,multiview_mask:None});
  pass.set_bind_group(0,m.camera_bind(),&[]);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);pass.set_bind_group(3,shared,&[]);
  if secondary.cab {
   if let Some(strip)=secondary.strip {
    let [w,h]=frame.extent;
    pass.set_viewport(0.,(strip.row*h) as f32,w as f32,h as f32,0.,1.);
    pass.set_scissor_rect(0,strip.row*h,w,h);
   }
   // Unlike a puddle, a rear view needs both the sky and street. Use
   // the mirror-off material binding to avoid reading the main reflection.
   if packet.atmospheric().is_some_and(|a| a.uniform.show_dome()) && let Some(sky)=&source.dome {
    pass.set_pipeline(sky);
    pass.draw(0..3,0..1);
   }
   if let (Some(asphalt),Some(ground),Some(_))=(&self.native_asphalt,&self.ground_mirror,packet.native_asphalt) {
    use sop_world::{MaterialFamily as M,render_roles::Role};
    pass.set_bind_group(2,&ground.off,&[]);
    let land=self.land_use.as_ref().filter(|_|packet.land_use.is_some());
    let view=MainView{matrix:&vp,#[cfg(not(target_arch="wasm32"))] window:None};
    if let Some(kit)=land {
     kit.draw(&mut pass,&self.pages,view,self.world_view,&mut d,crate::land_use::Stage::Early(asphalt));
    }
    for page in self.pages.values().filter(|p|p.renderable()) {
     for chunk in &page.chunks {
      if !chunk.visible(vp) || !chunk.visibility.visible(self.world_view.0,self.world_view.1) {continue;}
      let mut first=0;
      if chunk.role==Role::GroundBase && let Some(kit)=land {
       kit.bind_base(&mut pass,true);
      } else if let Some((kit,slot))=land.zip(crate::land_use::road_slot(chunk.material)) {
       kit.bind_road(&mut pass,slot);
      } else if chunk.material==M::Pavement && packet.native_pavement && let Some(kit)=&self.native_pavement {
       kit.bind(&mut pass,true);
      } else if matches!(chunk.material,M::Setts|M::AreaSetts) && packet.native_setts && let Some(kit)=&self.native_setts {
       kit.bind(&mut pass,true,chunk.material==M::AreaSetts);
      } else if matches!(chunk.material,M::Asphalt|M::AreaAsphalt|M::ShelteredAsphalt|M::KerbStone|M::ZebraPaint|M::LanePaint) {
       first=asphalt.bind_for(&mut pass,true,chunk.material);
      } else {continue;}
      pass.set_vertex_buffer(0,chunk.vertices());
      pass.set_index_buffer(chunk.indices(),wgpu::IndexFormat::Uint32);
      pass.draw_indexed(0..chunk.count,0,first..first+1);
     }
    }
    // A downward-facing lens sees the steel, the turnout and the
    // platform edge under the nose. Reuse the resident track overlays
    // with this lens's frustum, including the bridge deck masks.
    if let (Some(kit),Some(input),Some(atmosphere)) =
      (&self.static_tram,packet.static_tram,&self.shared_atmosphere) {
     kit.draw(&mut pass,&self.pages,crate::static_tram::View {
      main:view, street:input.street(), atmosphere,
      stone:self.charles_stone.as_ref().filter(|_|packet.charles_stone.is_some()),
     },&mut d);
    }
    pass.set_bind_group(1,&source.empty,&[]);
    pass.set_bind_group(2,&source.empty,&[]);
   }
   if let Some(people)=&self.simple_people { people.draw(&mut pass,&mut d,true); }
   if let Some(people)=&self.city_avatars { people.draw(&mut pass,&mut d,true); }
   pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  }
  // Buildings and walls (tiles.ts, streetFacades.ts, their shop boards): the
  // reflected camera's own culling, so what the scene camera leaves out (above
  // the top of the screen) still shows in the puddles.
  let mut facade_state=None;
  for chunk in self.pages.values().filter(|p|p.ready).flat_map(|p|p.stone.iter().chain(p.close.iter().flat_map(|c|&c.parts))).chain(self.frontage_boards.iter().flat_map(|b|b.parts.iter().map(|p|&p.chunk))){
   if !crate::pages::show_roof_family(chunk.family, packet.roof_clutter_visible) || !chunk.visibility.visible(self.world_view.0,self.world_view.1){continue;}
   if !chunk.visible(vp){culled+=1;continue;}
   use sop_world::facade_route::FacadeFamily as F;
   // Reflections show the city model's own chimneys.
   if matches!(chunk.family,F::RoofFitting(_)){continue;}
   // A typed kit projects through its group-2 StoneTransforms: only with the
   // reflected copy bound, else the plain world material (group 0) draws it.
   let typed=facade_bind.is_some()&&match chunk.family{F::RoofFitting(_)=>false,F::Stone=>stone.is_some(),F::Display=>display.is_some(),F::Atlas|F::Shell|F::Shelter|F::RoofSurface|F::RoofClutter|F::OsmBuilding|F::FlatEquipment=>windows.is_some(),F::Masonry=>masonry.is_some(),F::Metal=>metals.is_some(),F::Finish=>finish.is_some(),F::Paint=>paint.is_some(),F::ShopSign=>shop_signs.is_some()};
   let state=(chunk.family,typed);
   if facade_state!=Some(state){
    // wgpu validates set_pipeline immediately: never bind the scene4x
    // recipe and replace it afterwards inside a single-sample probe pass.
    #[cfg(target_arch="wasm32")]
    let pipeline:Option<&wgpu::RenderPipeline>=None;
    #[cfg(not(target_arch="wasm32"))]
    let pipeline:Option<&wgpu::RenderPipeline>=secondary.probe.map(|probe|{
     let p=&probe.pipelines;if !typed{&p.world.one}else{match chunk.family{
      F::RoofFitting(_)=>&p.world.one,F::Stone=>&p.stone.as_ref().unwrap()[0].one,F::Display=>&p.display.as_ref().unwrap()[0].one,
      F::Shell|F::Shelter=>&p.windows.as_ref().unwrap()[1].one,F::RoofSurface|F::RoofClutter|F::OsmBuilding|F::FlatEquipment=>&p.windows.as_ref().unwrap()[2].one,F::Atlas=>&p.windows.as_ref().unwrap()[0].one,
      F::Masonry=>&p.masonry.as_ref().unwrap()[0].one,F::Metal=>&p.metals.as_ref().unwrap()[0].one,F::Finish=>&p.finish.as_ref().unwrap()[0].one,F::Paint=>&p.paint.as_ref().unwrap()[0].one,F::ShopSign=>&p.shops.as_ref().unwrap()[0].one}}
    });
    match chunk.family{
     F::Stone if typed=>stone.unwrap().0.bind_for_pass(&mut pass,pipeline),
     F::Display if typed=>{let(kit,_,stone)=display.unwrap();kit.bind_for_pass(&mut pass,stone,pipeline);}
     F::Shell|F::Shelter if typed=>{let(kit,_,stone)=windows.unwrap();kit.bind_shell_for_pass(&mut pass,stone,pipeline);}
     F::RoofSurface|F::RoofClutter|F::OsmBuilding|F::FlatEquipment if typed=>{let(kit,_,stone)=windows.unwrap();kit.bind_roof_for_pass(&mut pass,stone,pipeline);}
     F::Atlas if typed=>{let(kit,_,stone)=windows.unwrap();kit.bind_for_pass(&mut pass,stone,pipeline);}
     F::Masonry if typed=>{let(kit,stone)=masonry.unwrap();kit.bind_for_pass(&mut pass,stone,pipeline);}
     F::Metal if typed=>{let(kit,stone,windows)=metals.unwrap();kit.bind_for_pass(&mut pass,stone,windows,pipeline);}
     F::Finish if typed=>{let(kit,stone,windows)=finish.unwrap();kit.bind_for_pass(&mut pass,stone,windows,pipeline);}
     F::ShopSign if typed=>{let(kit,stone)=shop_signs.unwrap();kit.bind_for_pass(&mut pass,stone,pipeline);}
     F::Paint if typed=>{let(kit,stone,windows)=paint.unwrap();kit.bind_for_pass(&mut pass,stone,windows,pipeline);}
     _=>{
      #[cfg(not(target_arch="wasm32"))] pass.set_pipeline(pipeline.unwrap_or(&source.world[0]));
      #[cfg(target_arch="wasm32")] pass.set_pipeline(&source.world[0]);
      pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
     }
    }
    // Every typed bind above ends on the kit's own (scene) transforms.
    if typed&&let Some(b)=facade_bind{pass.set_bind_group(2,b,&[]);}
    facade_state=Some(state);
   }
   chunk.draw_for_view(&mut pass,typed,self.world_view.0);facades+=1;typed_draws+=u64::from(typed);d.triangles+=u64::from(chunk.count)/3;
  }
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  // Lamps (lamps.ts models, close lanterns, knocked posts; no banners or
  // cables) and signals (signals.ts poles/boxes/lamps, reflected View).
  if packet.street_lamps.is_some()&&let Some(l)=&self.street_lamps{secondary.draw_lamps(l,&mut pass,&mut d,false);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if let (Some(heads),Some(b))=(&self.signal_heads,signal_bind){let mut c=crate::signal_heads::DrawCounts::default();secondary.draw_signals(heads,&mut pass,&mut c,b);d.triangles+=c.triangles;if !secondary.is_probe(){stats.mirror_signal_heads=c.heads;}pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  // The reflected camera tests the full retained traffic bank independently.
  if !secondary.is_probe(){
  if let (Some(cars),Some(pipeline))=(&self.city_cars,source.traffic.as_ref()){pass.set_bind_group(2,&self.car_environment()?.bind,&[]);cars.draw_secondary(&mut pass,pipeline,&mut d,vp);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if let Some(cars)=&self.near_city_cars{cars.draw(&mut pass,&mut d,true,false);pass.set_bind_group(2,&source.empty,&[]);}
  if let Some(cars)=&self.police_cars{cars.draw(&mut pass,&mut d,true,false);pass.set_bind_group(2,&source.empty,&[]);}
  if self.draw_formed_sedan(&mut pass,&mut d,false){pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if self.draw_formed_coupe(&mut pass,&mut d,false){pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if let Some(p)=&self.bus_service{p.draw(&mut pass,&self.car_environment()?.bind,shared,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if let Some(p)=&self.heavy_road{p.draw(&mut pass,&self.car_environment()?.bind,shared,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if let Some(p)=&self.ambulance_service{p.draw(&mut pass,&self.car_environment()?.bind,shared,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if let Some(p)=&self.fire_service{p.draw(&mut pass,&self.car_environment()?.bind,shared,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  }
  if let Some(p)=&self.tram_service{secondary.draw_trams(p,&self.car_environment()?.bind,&mut pass,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  // Two-wheelers (CarPool's bikes/motorbikes and their parcels) and cycleCranks.
  if !secondary.is_probe(){
  if let Some(cycles)=&self.city_cycles{cycles.draw(&mut pass,&mut d,true,Some(&self.car_environment.as_ref().expect("checked cycle environment").bind));pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if self.draw_mirror_hatch(&mut pass,source,false,&mut d)?{pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  }
  // CarPool hides frames, wheels and passengers during probe capture.
  // Source's separately mirrored CycleCranks use the same retained transforms.
  #[cfg(not(target_arch="wasm32"))]
  if let (Some(probe),Some(cycles))=(secondary.probe,&self.city_cycles)
    &&let Some([crank])=&probe.pipelines.cranks{
    pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
    cycles.draw_cranks(&mut pass,&mut d,&crank.one);
  }
  // SeatedDrivers meshes join Source MIRROR_LAYER. They reuse the SAME
  // accepted ranges under group0's reflected camera; CarPool.allMeshes hides
  // them from probe capture, just like every other road-car mesh.
  if !secondary.is_probe()&&let Some(drivers)=&self.near_city_drivers{drivers.draw(&mut pass,&mut d,true);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  // Trees (vegetation.ts).
  if let Some(trees)=&self.standing_trees{secondary.draw_trees(trees,&mut pass,&mut d,&vp);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  // Accepted Source overview signal cues also join MIRROR_LAYER. Preserve
  // the primary view's visibility and the probe's private lamp-off uniform.
  if let (Some(heads),Some(b))=(&self.signal_heads,signal_bind){let mut c=crate::signal_heads::DrawCounts::default();secondary.draw_signal_cues(heads,&mut pass,&mut c,b);d.triangles+=c.triangles;pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  // Glazing, then the lamps' panes and upward glows (mirroredGlow), last as in the scene.
  if !secondary.is_probe(){
  if let Some(cars)=&self.near_city_cars{cars.draw(&mut pass,&mut d,true,true);pass.set_bind_group(2,&source.empty,&[]);}
  if let Some(cars)=&self.police_cars{cars.draw(&mut pass,&mut d,true,true);pass.set_bind_group(2,&source.empty,&[]);}
  if self.draw_formed_sedan(&mut pass,&mut d,true){pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if self.draw_formed_coupe(&mut pass,&mut d,true){pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if self.draw_mirror_hatch(&mut pass,source,true,&mut d)?{pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  }
  if packet.street_lamps.is_some()&&let Some(l)=&self.street_lamps{secondary.draw_lamps(l,&mut pass,&mut d,true);}
  }
  if secondary.is_probe(){stats.car_probe_passes+=1;stats.car_probe_facade_draws+=facades;stats.car_probe_triangles+=d.triangles;}else{
  stats.mirror_passes=1;stats.mirror_facade_draws=facades;stats.mirror_culled=culled;stats.mirror_triangles=d.triangles;
  stats.mirror_typed_facade_draws=typed_draws;stats.mirror_lamp_glows=d.street_lamp_glows;stats.mirror_cycle_instances=d.city_cycle_instances;
  }
  Ok(d.near_city_driver_instances)
 }
 /// Same two independent Hatch owners and cockpit masks as the main pass.
 fn draw_mirror_hatch<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,source:&'a ReadySourceScene,glass:bool,d:&mut DrawStats)->Result<bool>{
  let before=d.actor_draws;
  if source.actors==SourceActors::PortableCanonical {
   if self.original_hatch_visible&&!glass {
    let actor=&self.actors[1];pass.set_pipeline(&source.actor);pass.set_bind_group(1,&actor.bind,&[]);pass.set_vertex_buffer(0,actor.vertices.slice(..));pass.set_index_buffer(actor.indices.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..actor.count,0,0..1);d.actor_draws+=1;d.triangles+=u64::from(actor.count)/3;
   }
  }else{
   let hatch=self.hatch.as_ref().context("mirror formed Hatch owner absent")?;
   let pipelines=source.hatch.as_ref().context("mirror formed Hatch pipelines absent")?;
   pass.set_bind_group(2,&self.car_environment()?.bind,&[]);
   if !glass||hatch.secondary_glazing_visible(){hatch.draw_secondary_with(pass,glass,d,&pipelines[usize::from(glass)]);}
   if self.original_hatch_visible&&(!glass||!self.original_hatch_cockpit){hatch.draw_with(pass,glass,d,&pipelines[usize::from(glass)]);}
   pass.set_bind_group(2,&source.empty,&[]);
  }
  Ok(d.actor_draws>before)
 }
}

impl Renderer {
 fn encode_sun_shadows(&self,encoder:&mut wgpu::CommandEncoder,packet:&SourceFramePacket,stats:&mut DrawStats)->Result<()> {
  let Some(shared)=&self.shared_atmosphere else{return Ok(());};let maps=&shared.sun_shadows;
  let Some(mut input)=packet.sun_shadows else{maps.coverage.store(false,std::sync::atomic::Ordering::Relaxed);*maps.last.lock().unwrap()=None;encoder.clear_buffer(&maps.uniform,0,None);return Ok(());};
  input.uniform.set_filter(maps.blur,maps.size);
  // Zero is still the cleared fallback. Publish the filter with the same
  // matrix, bias and texel radius for main, mirror and car probe receivers.
  #[cfg(not(target_arch="wasm32"))]
  { input.uniform.control[3]=crate::sun_shadows::filter_mode(self.shadow_quality.soft,self.world_view.0); }
  // Source PEOPLE_SHADOWS.street follows model detail even when figures
  // are enlarged for an overhead camera (Custom above or tilted Photo).
  input.people_simple=packet.people_simple&&!self.world_view.0;
  maps.coverage.store(input.coverage_ready,std::sync::atomic::Ordering::Relaxed);
  let mut last=maps.last.lock().unwrap();if last.as_ref().is_some_and(|p|crate::sun_shadows::retain_map(p,&input,maps.every_frame)){return Ok(());}*last=Some(input);drop(last);
  self.queue.write_buffer(&maps.next_uniform,0,bytemuck::bytes_of(&input.uniform));
  encoder.copy_buffer_to_buffer(&maps.next_uniform,0,&maps.uniform,0,80);
  self.queue.write_buffer(&maps.camera,0,bytemuck::bytes_of(&input.caster));stats.upload_calls+=2;stats.upload_bytes+=160;
  let source=self.source_scene.as_ref().context("sun shadow Source scene")?;let view=maps.texture.create_view(&Default::default());let mut d=DrawStats::default();
  {let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Source High sun/moon current casters"),depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:&view,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()});
  pass.set_bind_group(0,&maps.camera_bind,&[]);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);pass.set_bind_group(3,&shared.shadow_bind,&[]);
  for page in self.pages.values(){page.draw_sun_shadow(&mut pass,&maps.static_kit,input.uniform.matrix,(self.ground_picture_street,self.world_view.1),packet.roof_clutter_visible,&mut d);}
  if packet.charles_statues.0!=0{self.charles_statues.as_ref().context("Charles statues sun owner")?.draw_sun_shadow(&mut pass,&shared.shadow_bind,input.uniform.matrix,packet.charles_statues.0,packet.charles_statues.1,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if packet.standing_signs&&let Some(signs)=&self.road_signs{signs.draw(&mut pass,&maps.camera_bind,&shared.shadow_bind,1,true,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  if packet.charles_arches{self.charles_arches.as_ref().context("Charles sun caster owner")?.draw_sun_shadow(&mut pass,&shared.shadow_bind,input.uniform.matrix,&mut d);pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(trees)=&self.standing_trees{trees.draw_sun_shadow(&mut pass,&mut d,&input.caster.view_projection);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let (Some(cars),Some(pipeline))=(&self.city_cars,&source.shadow_traffic){cars.draw_secondary(&mut pass,pipeline,&mut d,input.uniform.matrix);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(cars)=&self.near_city_cars{for glass in [false,true]{cars.draw_sun_shadow(&mut pass,&mut d,true,glass);}}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(cars)=&self.police_cars{for glass in [false,true]{cars.draw_sun_shadow(&mut pass,&mut d,true,glass);}}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(s)=&self.formed_sedan{for glass in [false,true]{s.ready.draw_sun_shadow(&mut pass,glass);}}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if self.avatar_visible&&!self.detailed_avatar_visible{let a=&self.actors[0];pass.set_pipeline(&source.shadow_actor);pass.set_bind_group(1,&a.bind,&[]);pass.set_vertex_buffer(0,a.vertices.slice(..));pass.set_index_buffer(a.indices.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..a.count,0,0..1);d.actor_draws+=1;d.triangles+=u64::from(a.count)/3;}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if self.detailed_avatar_visible{self.detailed_avatar.as_ref().context("Source detailed avatar caster absent")?.draw_with(&mut pass,&mut d,source.shadow_avatar_sun.as_ref().context("Source detailed avatar shadow pipeline absent")?);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if source.actors==SourceActors::NativeDetailed&& let Some(h)=&self.hatch{for glass in [false,true]{h.draw_secondary_with(&mut pass,glass,&mut d,source.shadow_hatch.as_ref().context("Source formed Hatch shadow pipeline absent")?);}}
  if self.original_hatch_visible{if source.actors==SourceActors::PortableCanonical{let a=&self.actors[1];pass.set_pipeline(&source.shadow_actor);pass.set_bind_group(1,&a.bind,&[]);pass.set_vertex_buffer(0,a.vertices.slice(..));pass.set_index_buffer(a.indices.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..a.count,0,0..1);d.actor_draws+=1;d.triangles+=u64::from(a.count)/3;}else{let h=self.hatch.as_ref().context("Source formed Hatch caster absent")?;for glass in [false,true]{h.draw_with(&mut pass,glass,&mut d,source.shadow_hatch.as_ref().context("Source formed Hatch shadow pipeline absent")?);}}}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.city_avatars{p.draw_sun_shadow(&mut pass,&mut d,true,false);}
  if let Some(p)=&self.umbrellas{pass.set_bind_group(2,&source.empty,&[]);p.draw(&mut pass,&mut d,true);#[cfg(not(target_arch="wasm32"))] {p.draw_terraces(&mut pass,&mut d,true,&input.caster.view_projection);pass.set_bind_group(2,&source.empty,&[]);}}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  for p in self.police_people.iter().chain(&self.fire_people).chain(&self.medical_people).chain(&self.refuse_people).flatten(){p.draw_sun_shadow(&mut pass,&mut d,true,input.people_simple);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.fire_gear{p.draw_sun_shadow(&mut pass,&shared.shadow_bind,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(c)=self.canopy.as_ref().filter(|c|c.visible){pass.set_pipeline(&source.shadow_canopy);pass.set_bind_group(1,&c.bind,&[]);pass.set_vertex_buffer(0,c.wing.slice(..));pass.draw(0..84,0..1);d.actor_draws+=1;d.triangles+=28;}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.bus_service{p.draw_vehicle_shadow(&mut pass,&self.car_environment()?.bind,&shared.shadow_bind,&mut d, crate::sun_shadows::VehicleShadow::Sun);}
  if let Some(p)=&self.heavy_road{p.draw_vehicle_shadow(&mut pass,&self.car_environment()?.bind,&mut d, crate::sun_shadows::VehicleShadow::Sun);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.tram_service{p.draw_sun_shadow(&mut pass,&self.car_environment()?.bind,&shared.shadow_bind,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.funicular{p.draw_sun_shadow(&mut pass,&self.car_environment()?.bind,&shared.shadow_bind,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.ferry_service{p.draw_sun_shadow(&mut pass,&shared.shadow_bind,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.river_boats{p.draw_sun_shadow(&mut pass,&shared.shadow_bind,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.police_air{p.draw_sun_shadow(&mut pass,&shared.shadow_bind,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.fire_service{p.draw_vehicle_shadow(&mut pass,&self.car_environment()?.bind,&shared.shadow_bind,&mut d, crate::sun_shadows::VehicleShadow::Sun);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);
  if let Some(p)=&self.ambulance_service{p.draw_vehicle_shadow(&mut pass,&self.car_environment()?.bind,&shared.shadow_bind,&mut d, crate::sun_shadows::VehicleShadow::Sun);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let (Some(p),Some(n))=(&self.formed_coupe,&self.near_city_cars)&&n.formed_coupe_active(){for glass in [false,true]{let counts=p.ready.draw_sun_shadow(&mut pass,n,glass);d.actor_draws+=counts.draws;d.triangles+=counts.triangles;}}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.near_city_drivers{p.draw_sun_shadow(&mut pass,&mut d,true);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.city_cycles{p.draw_sun_shadow(&mut pass,&mut d,true,Some(&self.car_environment.as_ref().expect("checked cycle environment").bind));}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.simple_people{p.draw_sun_shadow(&mut pass,&mut d,true,input.people_simple);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.ground_bags{p.draw_sun_shadow(&mut pass,&mut d,true);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.furniture_bins{p.draw_sun_shadow(&mut pass,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.refuse_bins{p.draw(&mut pass,&mut d,true);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.furniture_benches{p.draw_sun_shadow(&mut pass,&mut d);if let Some(bins)=&self.furniture_bins{bins.draw_solids(&mut pass,&p.status(),&mut d,true);}}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.native_wires{p.draw_sun_shadow(&mut pass,true,input.uniform.matrix,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.street_lamps{p.draw_banner_sun_shadow(&mut pass,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.stop_signs{p.draw_sun_shadow(&mut pass,&mut d,true,false);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.metro_markers{p.draw_sun_shadow(&mut pass,&mut d,true,false);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(p)=&self.mapped_fences{p.draw_sun_shadow(&mut pass,&self.pages,input.uniform.matrix,&mut d);}
  pass.set_bind_group(1,&source.empty,&[]);pass.set_bind_group(2,&source.empty,&[]);if let Some(bank)=&self.frontage_boards{for part in &bank.parts{let c=&part.chunk;if !c.visible(input.uniform.matrix){continue;}pass.set_pipeline(maps.static_kit.stone(false));pass.set_vertex_buffer(0,c.vertices.slice(..));pass.set_index_buffer(c.indices.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..c.count,0,0..1);d.world_draws+=1;d.triangles+=u64::from(c.count)/3;}}

  }
  {let mut counts=maps.counts.lock().unwrap();counts[0]=counts[0].saturating_add(1);counts[1]=d.sun_shadow_world_draws+d.sun_shadow_close_draws+d.sun_shadow_landmark_draws+d.world_draws;counts[2]=d.actor_draws;counts[3]=d.sun_shadow_vegetation_draws;counts[4]=d.umbrella_instances;}
  stats.sun_shadow_flat_equipment_draws = d.sun_shadow_flat_equipment_draws;
  stats.sun_shadow_tree_instances = d.sun_shadow_tree_instances;
  stats.sun_shadow_tree_triangles = d.standing_tree_triangles;
  stats.sun_shadow_tree_culled_instances = d.standing_tree_culled_pictures;
  stats.sun_shadow_tree_culled_triangles = d.standing_tree_culled_triangles;
  stats.sun_shadow_stream_reuses=d.sun_shadow_stream_reuses;
  stats.sun_shadow_passes=1;stats.sun_shadow_world_draws=d.sun_shadow_world_draws;stats.sun_shadow_close_draws=d.sun_shadow_close_draws;stats.sun_shadow_landmark_draws=d.sun_shadow_landmark_draws;stats.sun_shadow_actor_draws=d.actor_draws;stats.sun_shadow_vegetation_draws=d.sun_shadow_vegetation_draws;stats.sun_shadow_triangles=d.sun_shadow_triangles+d.triangles;
  Ok(())
 }
}

#[cfg(test)]
mod ground_base_sidedness_tests {
    use super::*;
    use sop_world::render_roles::Role;
    #[test]
    fn source_look_transitions_keep_all_facade_camera_lighting_snapshots_coherent() {
        let camera = sop_core::Camera {
            eye: [2., 1.75, 12.], target: [2., 1.75, 0.],
            up: [0., 1., 0.], fov: 55., near: 0.1,
        };
        let extent = SourceExtent::new(960, 640).unwrap();
        let host = crate::source_host::Input {
            clock: 43200., season: 172., phase: 12.,
            weather: Default::default(), street: true, show_sky: true,
        };
        let sky = host.sky(camera).unwrap();
        let original = crate::source_host::facade_frame(&sky, camera, extent, 0.3).unwrap();
        let check = |packet: &SourceFramePacket, camera: &CameraUniform,
                     lighting: &LightingUniform| {
            packet.native_stone.unwrap().check(camera, lighting).unwrap();
            packet.native_display.unwrap().check(camera, lighting).unwrap();
            packet.native_windows.unwrap().check(camera, lighting).unwrap();
            packet.native_display.unwrap().check_stone(&packet.native_stone.unwrap()).unwrap();
            packet.native_windows.unwrap().check_display(&packet.native_display.unwrap()).unwrap();
        };
        let uniform = CameraUniform::new(camera, extent.aspect());
        for look in [false, true, false, true] {
            let packet = original.with_ground_materials(sop_world::ground_quality::Controls {
                look, ..Default::default()
            });
            check(&packet, &uniform, &packet.lighting);
            assert_eq!(packet.lighting.look(), look);
            assert_eq!(&packet.lighting.bytes()[..12], &original.lighting.bytes()[..12]);
            assert_eq!(&packet.lighting.bytes()[16..], &original.lighting.bytes()[16..]);
            assert_eq!(packet.native_stone.unwrap().transforms().bytes(),
                       original.native_stone.unwrap().transforms().bytes());
            let restored = packet.with_ground_materials(Default::default());
            check(&restored, &uniform, &original.lighting);
            assert_eq!(bytemuck::bytes_of(restored.native_stone.unwrap().material()),
                       bytemuck::bytes_of(original.native_stone.unwrap().material()));
            let foreign_camera = CameraUniform::new(camera, 1.);
            let foreign_lighting = crate::source_host::Input { clock: 0., ..host }
                .sample_with_look(look).unwrap().1;
            assert!(packet.native_stone.unwrap().check(&foreign_camera, &packet.lighting).is_err());
            assert!(packet.native_stone.unwrap().check(&uniform, &foreign_lighting).is_err());
            assert!(packet.native_display.unwrap().check(&uniform, &foreign_lighting).is_err());
            assert!(packet.native_windows.unwrap().check(&uniform, &foreign_lighting).is_err());
        }
        // Cold saved Lowest uses the same accepted Look-off snapshot before any edit.
        let cold_sky = host.sky_with_look(camera, false).unwrap();
        let cold = crate::source_host::facade_frame_with_look(&cold_sky, camera, extent, 0.3, false)
            .unwrap().with_ground_materials(sop_world::ground_quality::Controls {
                look: false, ..Default::default()
            });
        check(&cold, &uniform, &cold.lighting);
    }
    #[test]
    fn underground_base_picture_preserves_explicit_wall_and_bore_policies() {
        assert!(ground_base_double(Role::GroundBase, false, (true, true)));
        for view in [(false, false), (true, false), (false, true)] {
            assert!(!ground_base_double(Role::GroundBase, false, view));
        }
        for role in [Role::Opaque, Role::GroundOverlay, Role::GroundKerb, Role::GroundTread, Role::GroundUtility, Role::GroundCourtPaint, Role::GroundRoadPaint, Role::GroundTactile, Role::RoadLanePaint, Role::RoadParkingPaint, Role::RoadArrowPaint] {
            assert!(!ground_base_double(role, false, (true, true)));
            assert!(ground_base_double(role, true, (true, true)));
        }
        assert!(!sop_world::Visibility { earth_bore: true, ..Default::default() }.visible(true, true));
        assert!(!sop_world::Visibility { above_only: true, ..Default::default() }.visible(true, true));
    }
}
