//! Settings > Graphics on the native host: Source settings.ts Display rows
//! (Graphics, Custom's 'Glow round bright lights' and 'AO', Wet streets,
//! Water, Motion blur when driving) over graphics.ts Graphics.setCustom /
//! setReflections and post.ts setMotionBlur.
//!
//! The stored Source keys live in the shared preference owner
//! (sop_app::persistence::graphics); the effect goes through the canonical
//! owners only: `App::set_post_state` (post chain, glow, one-time AO
//! preparation and rollback) and `App::set_reflections` (street and river
//! mirror preparation/release and rollback). An edit is applied first and
//! written only once its owner accepted it; a refusal puts the previous typed
//! state back, writes nothing and says so on the row. Compatible shadow maps
//! stage through the existing renderer and same Cache GPU loan; current kits
//! remain usable until publication. Manual edits retain the ordinary Settings
//! pause. Admitted Auto prepares one paid asynchronous candidate while the
//! accepted world, controls, clock and physical authority continue normally.
use crate::{App, native_audio_preferences::Persistence, native_post_main::PostState};
use anyhow::{Context,Result};
use sop_app::persistence::graphics::{AUTO_TIER, CustomEdit, Effective, Reflections, ShadowEdit};
use sop_app::settings::{Edit, Graphics, Row};
use sop_render::source_scene::ReadySourceTarget;
mod manual;
mod automatic;
mod auxiliary;
pub(crate) use auxiliary::AuxiliaryCredit;

#[derive(Clone, Copy)]
pub(crate) struct ShadowWait {
    epoch: u32,
    generation: u64,
    change: ShadowEdit,
    row: Row,
}

/// What became of the page's last graphics changes (status and the row note).
/// One retained request plus its admission-time candidate; no per-frame JSON.
pub const INPUT_CPU_BYTES: usize = automatic::CPU_BYTES + manual::CPU_BYTES + 2*std::mem::size_of::<Option<AuxiliaryCredit>>() + std::mem::size_of::<Option<GroundEdit>>() +
    2 * std::mem::size_of::<sop_world::ground_quality::Controls>() + 2 * std::mem::size_of::<Effective>() + std::mem::size_of::<Option<&'static str>>();
#[derive(Clone,Copy,Debug)]
struct GroundEdit { roof:Option<sop_app::persistence::graphics::RoofEdit>, previous_clutter:bool, inputs:Effective, previous:Option<sop_world::ground_quality::Spacing>, fine:u8, epoch:u32, rollback:bool, cancel:bool }
#[derive(Debug)]
pub struct State {
    manual:manual::State,
    automatic:automatic::State,
    pending_ground:Option<GroundEdit>,
    inputs: Effective,
    ground:sop_world::ground_quality::Controls,
    input_error: Option<&'static str>,
    /// The row whose last change an owner refused (kept as before).
    refused: Option<Row>,
    last_error: Option<String>,
    applied: u32,
    refusals: u32,
}
impl Default for State {
    fn default() -> Self {
        Self {
            manual:Default::default(),
            automatic:Default::default(),
            pending_ground:None,
            inputs: AUTO_TIER.settings(),
            ground:Default::default(),
            input_error: None,
            refused: None,
            last_error: None,
            applied: 0,
            refusals: 0,
        }
    }
}
impl State {
    pub(super) fn defer_resize_for_auto(&mut self)->bool{self.automatic.cancel_for_resize()}
    pub(super) fn automatic_notice(&mut self,lang:sop_app::persistence::preferences::Lang, software:bool)->Option<&'static str>{self.automatic.notice(lang, software)}
    pub(super) fn manual_display(&self)->Option<&sop_render::source_scene::RetainedSourceDisplay>{self.manual.request.as_ref().map(|r|&r.display)}
    /// Immutable Source controls for the connected consumers. Unsupported
    /// opaque Custom requests keep the previously admitted controls.
    pub(super) fn population_busy(&self)->bool{self.pending_ground.is_some()}
    pub(super) const fn inputs(&self) -> &Effective {
        &self.inputs
    }
    pub(super) const fn ground(&self)->sop_world::ground_quality::Controls{self.ground}
    /// A canonical preset may also differ from the genuine one-pass2/8 source.
    /// Preserve Custom's explicit descriptor, including its stored default2/8.
    fn stored_ground_target(&self,choice:sop_app::persistence::graphics::Choice)->Option<sop_world::ground_quality::Spacing>{
        let spacing=self.ground.spacing();
        (choice==sop_app::persistence::graphics::Choice::Custom||spacing!=sop_world::ground_quality::Spacing::default()).then_some(spacing)
    }
    pub(super) fn filtering(&self)->sop_render::texture_filtering::Filtering{sop_render::texture_filtering::Filtering::from_source(self.inputs.aniso).expect("accepted finite Source filtering")}
    pub(super) fn shadows(&self) -> sop_render::shadow_quality::Quality {
        shadow_request(self.inputs)
    }
    pub(super) fn read_inputs(&mut self, request: Result<Effective, &'static str>) {
        let request=request.and_then(|inputs|sop_app::persistence::graphics::view_distance_chip(inputs.view).map(|_|inputs).ok_or("Source street view distance unsupported"));
        let request=request.and_then(|inputs|sop_render::antialiasing::Choice::from_source(inputs.samples).map(|_|inputs).map_err(|_|"Source antialiasing request unsupported"));
        let request = request.and_then(|inputs| {
            shadow_request(inputs)
                .validate()
                .map(|()| inputs)
                .map_err(|_| "Source shadow request unsupported")
        });
        let request=request.and_then(|inputs|sop_app::ground_controls::from_effective(&inputs).map(|ground|(inputs,ground)).map_err(|_|"Source ground controls unsupported"));
        match request {
            Ok((inputs,ground)) => {
                self.ground=ground;
                self.inputs = inputs;
                self.input_error = None;
            }
            Err(error) => {
                self.input_error = Some(error);
            }
        }
    }
    pub(super) fn preparing(&mut self){self.refused=None;self.last_error=None;}
    pub(super) fn accepted(&mut self) {
        self.refused = None;
        self.last_error = None;
        self.applied = self.applied.saturating_add(1);
    }
    pub(super) fn refuse(&mut self, row: Row, error: &anyhow::Error) {
        tracing::warn!(?row, error = %format!("{error:#}"), "graphics setting refused; previous kept");
        self.refused = Some(row);
        self.last_error = Some(format!("{error:#}"));
        self.refusals = self.refusals.saturating_add(1);
    }
    /// Leaving Settings forgets a refusal note (the state itself is kept).
    pub(super) fn cancel_ground(&mut self){if let Some(p)=&mut self.pending_ground{p.cancel=true;}}
    pub fn closed(&mut self) {
        // A change kept on closing the whole menu finishes over the held picture.
        if !self.manual.kept() {self.manual.cancel();}
        self.cancel_ground();
        self.refused = None;
    }
}

fn shadow_request(inputs: Effective) -> sop_render::shadow_quality::Quality {
    sop_render::shadow_quality::Quality {
        sun_size: inputs.shadow_size,
        sun_blur: inputs.shadow_blur as f32,
        sun_every_frame: inputs.sun_every_frame,
        lamp_size: inputs.lamp_map,
        lamp_level: inputs.cars,
        soft: inputs.soft_shadows,
    }
}

/// The shared Source id to the renderer's (same three Source strings).
fn render_reflections(r: Reflections) -> sop_render::source_mirror::Reflections {
    sop_render::source_mirror::Reflections::parse(r.as_str()).expect("the same Source ids")
}
fn source_reflections(r: sop_render::source_mirror::Reflections) -> Reflections {
    Reflections::parse(r.as_str()).expect("the same Source ids")
}

impl App {
    fn graphics_light_fx(&mut self,on:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{anyhow::ensure!(self.light_fx_edit_available(),"actual Source LightFx picture is busy or unavailable");let next=self.audio_preferences.graphics().with_light_fx(on).effective().map_err(anyhow::Error::msg)?;let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.lights=old.lights;anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current lights kept");self.stage_light_fx_request(on)?;Ok(next)})();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_light_fx(on);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},Err(error)=>{self.graphics_settings.refuse(Row::LightBeams,&error);None}}
    }
    pub(super) fn canopy_edit_available(&self)->bool{
        if !self.shadow_edit_available()||self.graphics_settings.pending_ground.is_some()||self.camera.is_none(){return false;}
        let(Some(gpu),Some(stream))=(&self.gpu,&self.streaming)else{return false;};
        gpu.renderer.standing_tree_look_ready()&&gpu.renderer.standing_tree_status().is_some_and(|s|s.rebuilds>0)
            &&gpu.renderer.check_standing_tree_canopy(self.graphics_settings.inputs.canopy,self.render_detail(),|visit|{
                for r in stream.cache.residents(){if matches!(r.readiness,sop_world::streaming::Readiness::Coarse|sop_world::streaming::Readiness::Fine)&&let Some(p)=&r.payload{visit(&p.world);}}
            }).is_ok()
    }
    fn graphics_canopy(&mut self,on:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.canopy_edit_available(),"actual Source tree picture is busy or unavailable");
            let next=self.audio_preferences.graphics().with_canopy(on).effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.canopy=old.canopy;
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current canopy kept");
            let cut=self.standing_tree_cut()?;self.update_standing_tree_canopy(cut,on,true)?;Ok(next)
        })();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_canopy(on);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},Err(error)=>{self.graphics_settings.refuse(Row::CanopyLeaves,&error);None}}
    }
    pub(super) fn roof_edit_available(&self)->bool{
        self.material_edit_available()&&self.graphics_settings.pending_ground.is_none()
            &&self.streaming.as_ref().is_some_and(|s|s.roof_clutter_ready())
            &&self.gpu.as_ref().is_some_and(|g|g.renderer.native_landmarks_ready()||self.streaming.as_ref().is_some_and(|s|s.cache.residents().filter(|r|r.required()).all(|r|r.payload.as_ref().is_some_and(|p|p.world.landmarks.replacements.is_empty()))))
    }
    fn graphics_roof(&mut self,change:sop_app::persistence::graphics::RoofEdit)->Option<Persistence>{
        use sop_app::persistence::graphics::RoofEdit;
        let row=match change{RoofEdit::Detail(_)=>Row::RoofDetail,RoofEdit::Clutter(_)=>Row::RoofClutter};
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.roof_edit_available(),"actual Source roof owners are busy or unavailable");
            let next=self.audio_preferences.graphics().with_roof(change).effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;
            match change{RoofEdit::Detail(_)=>compared.roofs=old.roofs,RoofEdit::Clutter(_)=>compared.clutter=old.clutter}
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current roofs kept");Ok(next)
        })();
        match request{
            Ok(inputs)=>match change{
                RoofEdit::Detail(_)=>{let receipt=self.audio_preferences.set_roof(change);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},
                RoofEdit::Clutter(on)=>{
                    let stream=self.streaming.as_mut().expect("validated streaming roof owner");
                    let pending=GroundEdit{roof:Some(change),previous_clutter:stream.roof_clutter_target(),inputs,previous:stream.ground_spacing_target(),fine:0,epoch:self.scene_epoch,rollback:false,cancel:false};
                    stream.set_roof_clutter(self.options.clutter.unwrap_or(on));self.graphics_settings.pending_ground=Some(pending);self.graphics_settings.refused=None;self.graphics_settings.last_error=None;None
                }
            },
            Err(error)=>{self.graphics_settings.refuse(row,&error);None}
        }
    }
    pub(super) fn lamp_shadow_level(&self) -> u8 {
        self.options
            .lamp_shadows
            .unwrap_or(self.graphics_settings.inputs().cars)
    }
    pub(super) fn effective_shadow_quality(&self) -> sop_render::shadow_quality::Quality {
        let mut q = self.graphics_settings.shadows();
        q.lamp_level = self.lamp_shadow_level();
        q
    }
    /// Startup, before the device: the stored Source graphics choice goes to
    /// the owners, which initialize()/GPU recovery prepare from (Source reads
    /// these keys once at start). `--post`/`--ao` stay one-run overrides; a
    /// `--reflections` asked for this run still wins over the stored choice.
    pub(super) fn apply_graphics_preferences(&mut self) -> Result<()> {
        let prefs = self.audio_preferences.graphics();
        let drawn = prefs.drawn();
        let stored = render_reflections(prefs.reflections);
        let inputs = prefs.effective();
        self.graphics_settings.read_inputs(inputs);
        self.set_post_state(PostState {
            tier_glow: drawn.glow,
            ao_level: drawn.ao,
            ..self.post
        })?;
        // No device yet: the typed preference only (set_reflections would also
        // drop this run's `--reflections`, as a later Settings choice does).
        debug_assert!(self.gpu.is_none());
        self.reflections.preference = stored;
        self.apply_motion_blur();
        Ok(())
    }
    /// A Graphics-page edit (Glow, AO, Wet streets). Some(receipt) once the
    /// owner accepted it and the Source key was written; None when refused.
    /// A level or setting is waiting for streets to be prepared again.
    pub(super) fn street_change_pending(&self) -> bool {
        self.manual_quality_pending() || self.auto_quality_pending()
            || self.graphics_settings.pending_ground.is_some() || self.view_distance.pending()
    }
    pub(super) fn graphics_edit(&mut self, edit: Edit) -> Option<Persistence> {
        if let Some(metrics)=self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()){metrics.settle_manual();}
        if self.streaming.as_ref().is_some_and(|s| s.shadow_wait.is_some()) { return None; }
        if let Edit::ManualQuality(choice)=edit{return if choice==sop_app::persistence::graphics::Choice::Auto{self.graphics_auto_quality()}else if self.auto_quality_pending(){None}else{self.graphics_manual_quality(choice)};}
        if self.auto_quality_pending(){return None;}
        if self.manual_quality_pending(){return None;}
        if self.probe_request.pending(){return if matches!(edit,Edit::Probe(false)){self.graphics_car_probe(false)}else{None};}
        if self.graphics_settings.pending_ground.is_some()||self.view_distance.pending(){return None;}
        // Auto can have resources in transition. Freeze its accepted settings together.
        let current = self.audio_preferences.graphics();
        if current.choice != sop_app::persistence::graphics::Choice::Custom
            && current.choice == sop_app::persistence::graphics::Choice::Auto
            && !matches!(edit, Edit::Sharpness(_) | Edit::Water(_) | Edit::Reflections(_) | Edit::StreamingMemory(_)
                | Edit::View(_) | Edit::Statistics(_) | Edit::TouchDrive(_) | Edit::CrashSlowMo(_) | Edit::MotionBlur(_)
                | Edit::Minimap(_) | Edit::Tunnels(_))
            && self.manual_quality_available()
        {
            return self.graphics_custom_recipe(edit);
        }
        match edit {
            Edit::Glow(on) => self.graphics_custom(
                Row::Glow,
                CustomEdit {
                    post: Some(on),
                    ao: None,
                },
            ),
            Edit::Ambient(level) => self.graphics_custom(
                Row::Ambient,
                CustomEdit {
                    post: None,
                    ao: Some(level),
                },
            ),
            Edit::Population(edit)=>self.graphics_population(edit),
            Edit::Roof(change)=>self.graphics_roof(change),
            Edit::Canopy(on)=>self.graphics_canopy(on),
            Edit::LightFx(on)=>self.graphics_light_fx(on),
            Edit::Filtering(chip)=>self.graphics_filtering(chip),
            Edit::Sharpness(chip)=>self.graphics_sharpness(chip),
            Edit::Textures(half)=>self.graphics_textures(half),
            Edit::Probe(on)=>self.graphics_car_probe(on),
            Edit::PeopleShadows(simple)=>self.graphics_people_shadows(simple),
            Edit::Samples(samples)=>self.graphics_antialiasing(samples),
            Edit::StreamingMemory(chip)=> {
                if chip<=4&&self.audio_preferences.graphics().choice==sop_app::persistence::graphics::Choice::Custom&&self.options.rapier_r2{
                    Some(self.audio_preferences.set_streaming_memory(chip))
                }else{None}
            }
            Edit::StreetModels(_)=>self.graphics_custom_recipe(edit),
            Edit::StreetDistance(chip)=>self.graphics_street_distance(chip),
            Edit::GroundFine(fine)=>self.graphics_ground_fine(fine),
            Edit::Above(on)=>self.graphics_above(on),
            Edit::StreetDetail(on)=>self.graphics_street_detail(on),
            Edit::CloseRelief(on)=>self.graphics_close_relief(on),
            Edit::Shadows(change)=>self.graphics_shadows(change),
            Edit::Reflections(r) => self.graphics_reflections(r),
            Edit::Water(on) => {
                let ready = self.options.source_atmosphere
                    && self.gpu.as_ref().is_some_and(|g| {
                        g.water_error.is_none() && g.renderer.mapped_water_ready()
                    });
                if !ready {
                    self.graphics_settings.refuse(
                        Row::Water,
                        &anyhow::anyhow!("actual Source water owner is not ready"),
                    );
                    return None;
                }
                self.graphics_settings.accepted();
                Some(self.audio_preferences.set_water(on))
            }
            Edit::Look(on)=>self.graphics_look(on),
            Edit::ManualQuality(_) | Edit::View(_) | Edit::Statistics(_) | Edit::TouchDrive(_) | Edit::CrashSlowMo(_) | Edit::MotionBlur(_) | Edit::Minimap(_) | Edit::Tunnels(_) => None,
        }
    }
    /// Source setCustom: Custom is chosen (from the level drawn, or the
    /// Custom kept from before, as Source keeps it) and the change merged in.
    /// What that draws goes to the post owner first.
    fn graphics_custom(&mut self, row: Row, change: CustomEdit) -> Option<Persistence> {
        let drawn = self
            .audio_preferences
            .graphics()
            .with_custom(change)
            .drawn();
        let previous = self.post;
        let wanted = PostState {
            tier_glow: drawn.glow,
            ao_level: drawn.ao,
            ..previous
        };
        if let Err(error) = self.set_post_state(wanted) {
            // The owner kept (or restored) its prepared chain and target; its
            // typed state goes back with them.
            self.post = previous;
            self.recover_failed_graphics_candidate();
            self.graphics_settings.refuse(row, &error);
            return None;
        }
        self.graphics_settings.accepted();
        let receipt = self.audio_preferences.set_graphics_custom(change);
        let request = self.audio_preferences.graphics().effective();
        if request.as_ref().is_ok_and(|inputs| {
            self.gpu.as_ref().is_some_and(|g| {
                g.resolution.max_ratio()!=inputs.max_ratio || g.renderer.texture_filtering().scale()!=inputs.aniso || g.renderer.shadow_quality() != {
                    let mut q = shadow_request(*inputs);
                    q.lamp_level = self.options.lamp_shadows.unwrap_or(q.lamp_level);
                    q
                }
            })
        }) {
            // Only these post inputs were actually accepted by their owner.
            self.graphics_settings.inputs.post=drawn.glow;self.graphics_settings.inputs.ao=drawn.ao;
            self.graphics_settings.input_error =
                Some("Source resource change requires a prepared quality transaction");
        } else {
            self.graphics_settings.read_inputs(request);
        }
        self.apply_motion_blur();
        Some(receipt)
    }
    pub(super) fn material_edit_available(&self)->bool{
        self.shadow_edit_available()&&self.gpu.as_ref().is_some_and(|g|g.renderer.native_windows_ready()&&g.renderer.native_asphalt_ready())
    }
    fn graphics_ground_fine(&mut self,fine:u8)->Option<Persistence>{
        if self.graphics_settings.pending_ground.is_some(){return None;}
        let request=(||->Result<GroundEdit>{
            anyhow::ensure!(sop_app::persistence::graphics::GROUND_FINE_CHIPS.contains(&fine)&&self.material_edit_available()&&self.game.paused&&self.pending_restore.is_none()&&self.cold_startup.is_none()&&!self.menu_loading,"actual ground replacement owner is busy or unavailable");
            let stream=self.streaming.as_ref().context("actual streaming ground owner unavailable")?;
            let next=self.audio_preferences.graphics().with_ground_fine(fine).effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.ground_fine=old.ground_fine;
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current ground kept");
            let spacing=sop_app::ground_controls::from_effective(&next)?.spacing();spacing.validate()?;
            Ok(GroundEdit{roof:None,previous_clutter:stream.roof_clutter_target(),inputs:next,previous:stream.ground_spacing_target(),fine,epoch:self.scene_epoch,rollback:false,cancel:false})
        })();
        match request{Ok(p)=>{let target=sop_app::ground_controls::from_effective(&p.inputs).expect("validated ground request").spacing();
            if let Err(e)=self.streaming.as_mut().unwrap().set_ground_spacing(Some(target)){self.graphics_settings.refuse(Row::GroundFine,&e);return None;}
            self.graphics_settings.pending_ground=Some(p);self.graphics_settings.refused=None;self.graphics_settings.last_error=None;None},
            Err(e)=>{self.graphics_settings.refuse(Row::GroundFine,&e);None}}
    }
    /// Existing redraw boundary: only a complete required current cohort writes
    /// Source preferences. Each page was separately funded/published atomically.
    pub(super) fn poll_ground_spacing(&mut self){
        let Some(mut pending)=self.graphics_settings.pending_ground.take()else{return;};
        if pending.epoch!=self.scene_epoch{return;} // Actual scene reset, not GPU loss.
        pending.cancel|=!self.settings_panel.is_open()||self.settings_panel.page()!=if pending.roof.is_some(){sop_app::settings::Page::Roofs}else{sop_app::settings::Page::Materials};
        let Some(stream)=self.streaming.as_mut()else{self.graphics_settings.pending_ground=Some(pending);return;};
        let row=if pending.roof.is_some(){Row::RoofClutter}else{Row::GroundFine};
        if !pending.rollback && (pending.cancel||stream.ground_spacing_failed().is_some()){
            if let Some(error)=stream.ground_spacing_failed(){self.graphics_settings.refuse(row,&anyhow::anyhow!("{error}"));}
            if pending.roof.is_some(){stream.set_roof_clutter(pending.previous_clutter);}else if let Err(error)=stream.set_ground_spacing(pending.previous){self.graphics_settings.refuse(row,&error);}
            pending.rollback=true;
        }
        if !stream.ground_spacing_ready()||(pending.roof.is_some()&&!if pending.rollback{stream.roof_clutter_current()}else{stream.roof_clutter_ready()}){self.graphics_settings.pending_ground=Some(pending);return;}
        if pending.rollback{return;} // Real required pages converged to prior descriptor; no write.
        let receipt=if let Some(change)=pending.roof{self.audio_preferences.set_roof(change)}else{self.audio_preferences.set_ground_fine(pending.fine)};
        self.settings_receipt=Some(receipt);self.graphics_settings.read_inputs(Ok(pending.inputs));self.graphics_settings.accepted();
    }
    /// New actual Source scene/stream owners restore the cached canonical or
    /// Custom ground through the same candidate lane, never relabel old pages.
    pub(super) fn sync_stored_ground_spacing(&mut self){
        if self.manual_quality_pending(){return;}
        if self.graphics_settings.pending_ground.is_some()||self.graphics_settings.input_error.is_some(){return;}
        let target=self.graphics_settings.stored_ground_target(self.audio_preferences.graphics().choice);
        if let Some(stream)=&mut self.streaming {stream.sync_roof_clutter(self.options.clutter.unwrap_or(self.graphics_settings.inputs.clutter));if let Err(error)=stream.sync_ground_spacing(target){self.graphics_settings.refuse(Row::GroundFine,&error);}}
    }
    fn look_consumers_ready(&self)->bool{
        self.options.stream&&self.options.source_atmosphere
            && !self.street_lamps.vehicles.shade_pending()
            && self.gpu.as_ref().is_some_and(|g|g.water_error.is_none()
                &&g.renderer.mapped_water_ready()&&g.renderer.source_look_ready())
            && self.streaming.as_ref().is_some_and(|s|s.car_shade_gpu.as_ref()
                .is_some_and(|p|s.cache.owns_temporary_gpu(p)&&p.bytes()>=sop_render::car_shade::GPU_BYTES))
    }
    fn look_edit_available(&self)->bool{
        self.material_edit_available()&&self.look_consumers_ready()
            && self.graphics_settings.pending_ground.is_none()
            && self.graphics_view_reflections_ready()
    }
    fn graphics_view_reflections_ready(&self)->bool{
        let Some(gpu)=&self.gpu else{return false;};
        let shown=self.reflections.reflections();
        let mirror=!self.reflections.mirror_on()||(gpu.renderer.source_mirror_ready()
            &&gpu.renderer.ground_mirror_ready()&&gpu.source_target.as_ref().is_some_and(ReadySourceTarget::mirror_ready));
        let river=shown==sop_render::source_mirror::Reflections::None||gpu.renderer.source_river_mirror_installed();
        mirror&&river
    }
    fn graphics_look(&mut self,on:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.look_edit_available(),"actual Source Look consumers are busy or unavailable");
            let next=self.audio_preferences.graphics().with_look(on).effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.look=old.look;
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current Look kept");
            sop_app::ground_controls::from_effective(&next)?;Ok(next)
        })();
        match request{Ok(inputs)=>{
            // Every immutable shader/texture bank is already current. This
            // changes one same-frame flag; the old owners remain installed.
            let receipt=self.audio_preferences.set_look(on);
            self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)
        },Err(error)=>{self.graphics_settings.refuse(Row::MaterialLook,&error);None}}
    }
    fn graphics_close_relief(&mut self,on:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.material_edit_available(),"actual Source material owner is busy or unavailable");
            let next=self.audio_preferences.graphics().with_close_relief(on).effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.close_relief=old.close_relief;
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current materials kept");
            sop_app::ground_controls::from_effective(&next)?;Ok(next)
        })();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_close_relief(on);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},
            Err(error)=>{self.graphics_settings.refuse(Row::CloseRelief,&error);None}}
    }
    fn graphics_above(&mut self,on:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.material_edit_available(),"Source material owner is busy or unavailable");
            let next=self.audio_preferences.graphics().with_above(on).effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();
            anyhow::ensure!(Effective{tier:old.tier,..next}==old,"stored Custom requires other unprepared consumers");
            Ok(next)
        })();
        match request {
            Ok(inputs)=>{
                let receipt=self.audio_preferences.set_above(on);
                self.graphics_settings.read_inputs(Ok(inputs));
                self.graphics_settings.accepted();
                Some(receipt)
            }
            Err(error)=>{self.graphics_settings.refuse(Row::Above,&error);None}
        }
    }
    fn graphics_street_detail(&mut self,on:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.street_detail_available(),"actual Source material owner is busy or unavailable");
            anyhow::ensure!(!on||self.streaming.as_ref().and_then(|s|s.street_vegetation.as_ref()).is_some_and(|s|s.error.is_none()),"actual Source street-detail candidate is refused; previous kept");
            let next=self.audio_preferences.graphics().with_street_detail(on).effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.street_detail=old.street_detail;
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current materials kept");
            sop_app::ground_controls::from_effective(&next)?;Ok(next)
        })();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_street_detail(on);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},
            Err(error)=>{self.graphics_settings.refuse(Row::StreetDetail,&error);None}}
    }
    fn texture_resolution_status(&self)->serde_json::Value{serde_json::json!({"live_ready":self.texture_setting_available(),"active":self.image_quality,"requested_half":self.audio_preferences.graphics().texture_choice(),"next_start":self.audio_preferences.graphics().texture_choice().is_some_and(|half|half!=self.image_quality.half()),"row_cpu_bytes":if self.image_quality.half(){sop_render::texture_resolution::ROW_BYTES}else{0},"images":self.gpu.as_ref().map(|g|g.renderer.picture_status())})}
    pub(super) fn texture_setting_available(&self)->bool{self.options.source_atmosphere&&self.game.paused&&!self.initializing&&!self.suspended&&!self.menu_loading&&self.pending_restore.is_none()&&self.menu_candidate.is_none()&&self.cold_startup.is_none()&&self.graphics_settings.pending_ground.is_none()&&self.gpu.as_ref().is_some_and(|g|g.renderer.source_scene().is_some())}
    fn graphics_textures(&mut self,half:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{anyhow::ensure!(self.texture_setting_available(),"Source image setting is busy or unavailable");let next=self.audio_preferences.graphics().with_textures(half).effective().map_err(anyhow::Error::msg)?;let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.half_textures=old.half_textures;anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current pictures kept");Ok(next)})();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_textures(half);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},Err(error)=>{self.graphics_settings.refuse(Row::TextureResolution,&error);None}}
    }
    pub(super) fn sharpness_edit_available(&self)->bool{
        self.options.source_atmosphere&&self.game.paused&&!self.initializing&&!self.suspended&&!self.menu_loading
        &&self.menu_candidate.is_none()&&self.pending_restore.is_none()
        &&(self.cold_startup.is_none() || self.start_quality_boundary() && self.start.screen.graphics_pending())
        &&self.graphics_settings.pending_ground.is_none()&&self.streaming.is_some()
        &&self.window.as_ref().is_some_and(|w|{let s=w.inner_size();s.width>0&&s.height>0})
        &&self.gpu.as_ref().is_some_and(|g|g.source_target.is_some()&&g.target_credit.is_some()&&g.target_failed_credit.is_none())
    }
    pub(crate) fn render_percent(&self) -> Option<u8> {
        sop_app::persistence::graphics::scale_percent(self.audio_preferences.graphics().render_scale)
    }
    fn graphics_sharpness(&mut self,chip:u8)->Option<Persistence>{
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.sharpness_edit_available(),"actual Source target owner is busy or unavailable");
            anyhow::ensure!(self.options.dpr.is_none_or(|r|r==0.),"world pixel ratio is fixed for this run");
            let next=self.audio_preferences.graphics().with_sharpness(chip).map_err(anyhow::Error::msg)?.effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.max_ratio=old.max_ratio;
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current sharpness kept");
            let resolution=sop_render::render_resolution::Resolution::new(next.max_ratio,self.options.dpr)?.with_scale(sop_app::persistence::graphics::scale_percent(chip));
            let gpu=self.gpu.as_mut().context("actual Source target unavailable")?;
            let window=self.window.as_ref().context("actual Sharpness window unavailable")?;
            gpu.resize_resolution(window.inner_size(),&self.runtime,self.streaming.as_ref().map(|s|&s.cache),window.scale_factor(),resolution)?;Ok(next)
        })();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_sharpness(chip);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},
            Err(error)=>{self.graphics_settings.refuse(Row::Sharpness,&error);None}}
    }
    pub(super) fn sharpness_status(&self)->serde_json::Value{
        let gpu=self.gpu.as_ref();serde_json::json!({"max_ratio":self.graphics_settings.inputs.max_ratio,"fixed_ratio":self.options.dpr,"device_ratio":gpu.map(|g|g.device_ratio),
        "display_extent":gpu.map(|g|[g.config.width,g.config.height]),"viewport_matches_window":gpu.zip(self.window.as_ref()).is_some_and(|(g,w)|{let s=w.inner_size();s.width==g.config.width&&s.height==g.config.height}),"render_extent":gpu.and_then(|g|g.source_target.as_ref()).map(|t|[t.extent().width(),t.extent().height()]),
        "current_credit":gpu.and_then(|g|g.target_credit.as_ref()).map(|c|c.bytes()),"unacknowledged_credit":gpu.and_then(|g|g.target_failed_credit.as_ref()).map(|c|c.bytes()),
        "target_owned_gpu_bytes":gpu.and_then(|g|g.source_target.as_ref()).map(|t|t.resource_bytes()),"live_ready":self.sharpness_edit_available()})
    }
    pub(super) fn filtering_edit_available(&self)->bool{
        self.shadow_edit_available()&&self.graphics_settings.pending_ground.is_none()
            &&self.streaming.as_ref().is_some_and(|s|s.filtering_quiescent())
    }
    fn graphics_filtering(&mut self,chip:u8)->Option<Persistence>{
        let request=(||->Result<Effective>{
            anyhow::ensure!(self.filtering_edit_available(),"actual image material owner is busy or unavailable");
            let next=self.audio_preferences.graphics().with_filtering(chip).map_err(anyhow::Error::msg)?.effective().map_err(anyhow::Error::msg)?;
            let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.aniso=old.aniso;
            anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current filtering kept");
            let filtering=sop_render::texture_filtering::Filtering::from_source(next.aniso)?;
            let gpu=self.gpu.as_mut().context("actual filtering renderer unavailable")?;let stream=self.streaming.as_ref().context("actual filtering Cache unavailable")?;
            let quote=gpu.renderer.texture_filtering_invoice(filtering)?;
            let credit=stream.cache.reserve_temporary_cpu(quote.cpu_bytes).context("same-cache complete filtering candidate CPU credit refused")?;
            self.runtime.block_on(gpu.renderer.replace_texture_filtering(filtering,&stream.cache,&credit))?;
            // Every old/new binding and the actual Queue acknowledgement have
            // settled before this same loan drops or any preference is written.
            Ok(next)
        })();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_filtering(chip);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},
            Err(error)=>{self.graphics_settings.refuse(Row::TextureFiltering,&error);None}}
    }
    pub(super) fn people_shadows_edit_available(&self)->bool{self.shadow_edit_available()&&self.graphics_settings.pending_ground.is_none()&&self.gpu.as_ref().is_some_and(|g|g.renderer.people_shadows_ready())}
    fn graphics_people_shadows(&mut self,simple:bool)->Option<Persistence>{
        let request=(||->Result<Effective>{anyhow::ensure!(self.people_shadows_edit_available(),"actual Source people shadow owner is busy or unavailable");let next=self.audio_preferences.graphics().with_people_shadows(simple).effective().map_err(anyhow::Error::msg)?;let old=*self.graphics_settings.inputs();let mut compared=next;compared.tier=old.tier;compared.people_simple=old.people_simple;anyhow::ensure!(compared==old,"stored Custom requires other unprepared consumers; current people shadows kept");Ok(next)})();
        match request{Ok(inputs)=>{let receipt=self.audio_preferences.set_people_shadows(simple);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},Err(error)=>{self.graphics_settings.refuse(Row::PeopleShadows,&error);None}}
    }
    pub(super) fn shadow_edit_available(&self)->bool {
        self.options.source_atmosphere && self.game.paused && !self.initializing && !self.suspended
            && !self.menu_loading && self.menu_candidate.is_none() && self.pending_restore.is_none()
            && self.cold_startup.is_none() && self.streaming.as_ref().is_some_and(|s|
                s.shadow_failed_gpu.is_none() && s.cache.owns_temporary_gpu(&s.shadow_gpu))
            && self.gpu.as_ref().is_some_and(|g|g.renderer.shadow_map_sizes().is_some())
    }
    fn graphics_shadows(&mut self,change:ShadowEdit)->Option<Persistence> {
        let row=match change {ShadowEdit::SunSize(_)=>Row::SunSize,ShadowEdit::Edges{..}=>Row::ShadowEdges,
            ShadowEdit::EveryFrame(_)=>Row::SunUpdates,ShadowEdit::LampSize(_)=>Row::LampSize,ShadowEdit::LampLevel(_)=>Row::LampLevel};
        let request=(||->Result<Option<Effective>>{
            anyhow::ensure!(!matches!(change,ShadowEdit::LampLevel(_))||self.options.lamp_shadows.is_none(),"lamp level is fixed for this run");
            let next=self.audio_preferences.graphics().with_shadow(change).effective().map_err(anyhow::Error::msg)?;
            // Source may retain an older Custom. A shadow edit must not implicitly
            // change any other unprepared resource/population/geometry consumer.
            let old=*self.graphics_settings.inputs();let mut compared=next;
            compared.tier=old.tier;compared.shadow_size=old.shadow_size;compared.shadow_blur=old.shadow_blur;
            compared.sun_every_frame=old.sun_every_frame;compared.lamp_map=old.lamp_map;
            compared.cars=old.cars;compared.soft_shadows=old.soft_shadows;
            anyhow::ensure!(compared==old,"stored Custom also requires other graphics consumers; previous settings kept");
            let mut quality=shadow_request(next);quality.lamp_level=self.options.lamp_shadows.unwrap_or(quality.lamp_level);
            let wait = ShadowWait { epoch: self.scene_epoch, generation: self.generation, change, row };
            Ok(self.replace_shadow_resources(quality, wait)?.then_some(next))
        })();
        match request {Ok(Some(inputs))=>{let receipt=self.audio_preferences.set_shadow(change);self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();Some(receipt)},
            Ok(None)=>{self.graphics_settings.preparing();None},
            Err(error)=>{self.graphics_settings.refuse(row,&error);None}}
    }
    pub(super) fn poll_shadow_edit(&mut self) {
        let Some(stream) = &mut self.streaming else { return };
        let Some(wait) = stream.shadow_wait else { return };
        if wait.epoch != self.scene_epoch || wait.generation != self.generation
            || !self.game.paused || !self.settings_panel.is_open()
            || self.settings_panel.page() != sop_app::settings::Page::Shadows
            || self.settings_panel.selected() != wait.row {
            stream.shadow_wait = None;
            return;
        }
        if stream.retiring_images() { return; }
        stream.shadow_wait = None;
        // Repeat all ownership, Custom compatibility and capacity checks.
        // No setting or preference has changed while the Queue held the loan.
        if let Some(receipt) = self.graphics_shadows(wait.change) {
            self.settings_receipt = Some(receipt);
        }
    }
    fn replace_shadow_resources(&mut self,q:sop_render::shadow_quality::Quality,wait:ShadowWait)->Result<bool> {
        anyhow::ensure!(self.shadow_edit_available(),"actual shadow owner is busy or unavailable");
        q.validate()?;
        let epoch=self.scene_epoch;let generation=self.generation;
        let gpu=self.gpu.as_mut().unwrap();let stream=self.streaming.as_mut().unwrap();
        let retained=usize::try_from(q.gpu_allowance_bytes())?;
        let actual=usize::try_from(gpu.renderer.shadow_replacement_bytes(q)?)?;
        let cpu=stream.cache.reserve_temporary_cpu(gpu.renderer.shadow_replacement_cpu_bytes(q)?).context("same-cache complete shadow pipeline candidate CPU credit refused")?;
        let needed=actual.max(retained.saturating_sub(stream.shadow_gpu.bytes()));
        let Some(mut candidate) = stream.cache.reserve_temporary_gpu(needed) else {
            if self.settings_panel.is_open() && self.settings_panel.page() == sop_app::settings::Page::Shadows
                && self.settings_panel.selected() == wait.row
                && stream.make_shadow_room(&mut gpu.renderer, &self.physics, needed)? {
                stream.shadow_wait = Some(wait);
                return Ok(false);
            }
            anyhow::bail!("same-cache shadow current/candidate GPU credit refused");
        };
        let prepared=match self.runtime.block_on(gpu.renderer.prepare_shadow_maps(q,&stream.cache,&cpu)){
            Ok(ready)=>ready,
            Err(error)=>{
                if sop_render::shadow_quality::unacknowledged(&error){
                    // A timed-out Queue cannot escape via a later map reset.
                    // Retire that actual device while its loan is still charged;
                    // the accepted Source request/CPU Scene and pause survive.
                    stream.shadow_failed_gpu=Some(candidate);
                    let retired=crate::native_gpu_retirement::take(&mut self.gpu,&mut self.generation).expect("GPU generation exhausted");
                    if let Some((_,mut gpu))=retired{gpu.destroy_device();self.retire_car_picture(gpu);}
                    self.streaming.as_mut().unwrap().shadow_failed_gpu=None;
                    self.initialize();
                }
                return Err(error);
            }
        };
        anyhow::ensure!(usize::try_from(prepared.allocated_bytes)?==actual,"shadow candidate allocation invoice changed");
        anyhow::ensure!(epoch==self.scene_epoch&&generation==self.generation,"shadow candidate scene/device retired");
        let publication=gpu.renderer.shadow_publication(prepared)?;
        let transfer=stream.shadow_gpu.prepare_transfer(&mut candidate,retained)?;
        publication.publish(); // drops acknowledged old textures/binds, keeps kit identities
        transfer.publish(); // no fallible operation or reserve gap after publication
        drop(candidate);
        self.street_lamps.input=None; // recompute real lamp snapping/width on the next picture
        Ok(true)
    }
    /// Source setReflections through the mirror/river owner.
    fn graphics_reflections(&mut self, r: Reflections) -> Option<Persistence> {
        let previous = self.reflections;
        if let Err(error) = self.set_reflections(render_reflections(r)) {
            self.reflections = previous;
            self.graphics_settings.refuse(Row::WetStreets, &error);
            return None;
        }
        self.graphics_settings.accepted();
        Some(self.audio_preferences.set_reflections(r))
    }
    /// The Graphics page's view: the stored choice and what the owners are
    /// prepared to draw now (cold device, recovery and refusals included).
    pub(super) fn graphics_view(&self) -> Graphics {
        let prefs = self.audio_preferences.graphics();
        let drawn = prefs.drawn();
        let settings = self.post.settings();
        let gpu = self.gpu.as_ref();
        let renderer = gpu.map(|g| &g.renderer);
        let target = gpu.and_then(|g| g.source_target.as_ref());
        let shown = self.reflections.reflections();
        let mirror = !self.reflections.mirror_on()
            || (renderer.is_some_and(|r| r.source_mirror_ready() && r.ground_mirror_ready())
                && target.is_some_and(ReadySourceTarget::mirror_ready));
        let river = shown == sop_render::source_mirror::Reflections::None
            || renderer.is_some_and(|r| r.source_river_mirror_installed());
        Graphics {
            population:sop_app::settings::Population{crowd_bits:Some(self.population_quality.crowd.factor().to_bits()),traffic_bits:Some(self.population_quality.traffic.to_bits()),room:self.population_quality.crowd.room() as u8,crowd_fixed:self.population_quality.crowd_override},
            applying:self.graphics_settings.manual.applying(),preparing_level:self.manual_quality_pending(),
            level_progress:self.graphics_settings.manual.progress(),
            ground_preparing:self.manual_quality_pending()||self.auto_quality_pending()||self.graphics_settings.pending_ground.is_some()||self.view_distance.pending()||self.probe_request.pending(),probe_preparing:self.probe_request.pending(),
            streaming_memory:self.options.rapier_r2.then_some(self.audio_preferences.streaming_memory),
            street_models:self.graphics_settings.inputs.street.model_chip(),
            street_distance:sop_app::persistence::graphics::view_distance_chip(self.graphics_settings.inputs.view),street_distance_ready:self.street_distance_available(),
            textures_requested_half:prefs.texture_choice(),textures_active_half:Some(self.image_quality.half()),
            probe:if self.probe_request.pending(){Some(true)}else{prefs.effective().ok().map(|e|e.probe)},
            people_simple:prefs.effective().ok().map(|e|e.people_simple),
            samples:prefs.effective().ok().and_then(|e|sop_render::antialiasing::Choice::from_source(e.samples).ok()).map(sop_render::antialiasing::Choice::source_samples),
            sharpness: Some(prefs.render_scale),
            fullscreen: self.window.as_ref().map(|w| w.fullscreen().is_some()),
            render_size: target.map(|t| [t.extent().width(), t.extent().height()]),
            has_preset: prefs.has_preset,
            reload: false,
            sharpness_fixed:self.options.dpr.is_some_and(|r|r!=0.),
            filtering:sop_app::persistence::graphics::filtering_chip(renderer.map_or(self.graphics_settings.inputs.aniso,|r|r.texture_filtering().scale())),
            look_ready:self.look_edit_available(),
            materials:{let c=self.graphics_settings.ground();sop_app::settings::Materials{above:self.audio_preferences.graphics().above(),look:c.look,close_relief:c.close_relief,street_detail:c.street_detail,ground_fine:sop_app::persistence::graphics::ground_fine_chip(c.ground_fine).unwrap_or(0),ground_flat:if c.ground_flat==8.{8}else{0},roofs:self.graphics_settings.inputs.roofs,clutter:self.graphics_settings.inputs.clutter,canopy:self.graphics_settings.inputs.canopy,lights:self.graphics_settings.inputs.lights}},
            shadows: {
                let q=renderer.map_or_else(||self.effective_shadow_quality(),|r|r.shadow_quality());
                sop_app::settings::Shadows{sun_size:q.sun_size,edges:if q.soft&&q.sun_blur==2.{2}else if !q.soft&&q.sun_blur==1.{0}else if !q.soft&&q.sun_blur==2.{1}else{3},every_frame:q.sun_every_frame,lamp_size:q.lamp_size,lamp_level:q.lamp_level,lamp_fixed:self.options.lamp_shadows.is_some()}
            },
            choice: prefs.choice,
            auto_tier: prefs.tier(),
            glow: drawn.glow,
            ambient: drawn.ao,
            // Source shows graphics.reflections: a `?reflections` asked for
            // this run until a choice here replaces it.
            reflections: source_reflections(shown),
            water: prefs.water(),
            glow_fixed: self.post.asked.is_some(),
            ambient_fixed: self.post.ao_asked.is_some(),
            post_on: settings.on(),
            post_ready: renderer.is_some_and(|r| r.source_post_ready())
                && target.is_some_and(ReadySourceTarget::post_ready),
            ambient_ready: renderer.is_some_and(|r| r.source_post_ambient_ready())
                && target.is_some_and(ReadySourceTarget::post_ambient_ready),
            reflections_ready: mirror && river,
            wet: self.progress.weather.conditions().wet > sop_render::source_mirror::WET,
            refused: self.graphics_settings.refused,
        }
    }
    pub(super) fn graphics_status(&self) -> serde_json::Value {
        let prefs = self.audio_preferences.graphics();
        let s = &self.graphics_settings;
        serde_json::json!({
            "page": self.settings_panel.page(),
            "view": self.graphics_view(),
            "stored": {
                "choice": prefs.choice,
                "tier": prefs.tier(),
                "drawn": prefs.drawn(),
                "custom": prefs.custom(),
                "reflections": prefs.reflections,
                "water": prefs.water,
            },
            "source_inputs": s.inputs,
            "source_input_error": s.input_error,
            "material_controls":{"above":self.audio_preferences.graphics().above(),"look":s.ground.look,"close_relief":s.ground.close_relief,"street_detail":s.ground.street_detail,"ground_fine":s.ground.ground_fine,"ground_flat":s.ground.ground_flat,"ready":self.material_edit_available(),"roof_detail":s.inputs.roofs,"roof_clutter":self.options.clutter.unwrap_or(s.inputs.clutter),"roof_clutter_setting":s.inputs.clutter,"roof_quality_ready":self.roof_edit_available(),"canopy":s.inputs.canopy,"canopy_ready":self.canopy_edit_available(),"light_fx_ready":self.light_fx_edit_available(),"spacing_replacement_ready":self.material_edit_available()&&self.streaming.is_some(),"ground_restore_target":s.stored_ground_target(prefs.choice),"ground_replacement":self.streaming.as_ref().map(|s|s.ground_spacing_status()),"ground_edit_pending":s.pending_ground.is_some(),"ground_rollback":s.pending_ground.is_some_and(|p|p.rollback),"surveyed_granite_material_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_asphalt_ready()),"base_kerb_coordinate_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_asphalt_ready()&&g.renderer.world_material_chunks()[29]>0),"street_detail_ready":self.street_detail_available(),"global_look_edit_ready":self.look_edit_available(),"global_look_consumers_ready":self.look_consumers_ready(),"car_shade":self.car_shade_status()},
            "car_probe":{"requested":s.inputs.probe,"content_ready":self.car_probe_content_ready(),"edit_pending":self.probe_request.pending(),"coverage":self.streaming.as_ref().map(|s|s.probe_interest_status(self.scene_epoch)),"live_ready":self.car_probe_edit_available(),"gpu":self.gpu.as_ref().map(|g|g.renderer.car_probe_status()),"browser_supported":false},
            "population":{"crowd_ready":self.population_edit_available(sop_app::persistence::graphics::PopulationKind::Crowd),"traffic_ready":self.population_edit_available(sop_app::persistence::graphics::PopulationKind::Traffic),"crowd_factor":self.population_quality.crowd.factor(),"traffic_factor":self.population_quality.traffic,"constructor_room":self.population_quality.crowd.room(),"logical_capacity":self.population_quality.crowd.capacity(),"simple_capacity":self.population_quality.crowd.capacity()+64+2,"crowd_fixed":self.population_quality.crowd_override,"random_draws":self.random.draws(),"simple_gpu_credit":self.gpu.as_ref().and_then(|g|g.simple_people_credit.as_ref()).map(|p|p.bytes()),"simple_queue_ready":self.gpu.as_ref().map(|g|g.renderer.source_simple_queue_ready()),"browser_supported":false},
            "people_shadows":{"requested_simple":s.inputs.people_simple,"ready":self.people_shadows_edit_available(),"street_forces_full":true,"gpu_allowance_bytes":sop_render::simple_people::SHADOW_GPU_ALLOWANCE_BYTES},
            "shadow_request":s.shadows(),
            "shadow_edit_wait":self.streaming.as_ref().and_then(|stream|stream.shadow_wait.map(|w|w.row)),
            "posed_lamp_resource_extent":self.gpu.as_ref().and_then(|g|g.renderer.street_lamp_close_extent()),
            "shadow_resource_sizes":self.gpu.as_ref().and_then(|g|g.renderer.shadow_map_sizes()),
            "shadow_resource_ready":s.input_error.is_none()&&self.gpu.as_ref().is_some_and(|g|g.renderer.shadow_map_sizes().is_some()&&g.renderer.shadow_quality()==self.effective_shadow_quality()),
            "current_shadow_quality":self.gpu.as_ref().map(|g|g.renderer.shadow_quality()),
            "shadow_level_override":self.options.lamp_shadows,
            "shadow_live_map_swap_ready":self.shadow_edit_available(),
            "shadow_live_filter_swap_ready":self.shadow_edit_available()&&self.gpu.as_ref().is_some_and(|g|g.renderer.shadow_filter_swap_ready()),
            "shadow_gpu_credit":self.streaming.as_ref().map(|s|serde_json::json!({"current":s.shadow_gpu.bytes(),"unacknowledged":s.shadow_failed_gpu.as_ref().map_or(0,|p|p.bytes()),"world_capacity":s.cache.gpu_capacity(),"world_pages":s.cache.counts().gpu_bytes,"external":s.cache.counts().external_gpu_bytes})),
            "whole_preset_ready": self.manual_quality_available()&&!self.manual_quality_pending()&&!self.auto_quality_pending(),
            "manual_preset":self.manual_quality_status(),
            "automatic":self.auto_quality_status(),
            "auto_policy_ready":self.auto_quality_available(),
            "auto_selection_ready":self.auto_quality_selectable(),
            "auto_frame_timing":self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref().map(|m|m.status(
                crate::native_auto_metrics::Context{device:self.generation,scene:self.scene_epoch,viewport:[g.config.width,g.config.height]},
                !self.manual_quality_pending()&&!self.occluded&&!self.suspended&&self.window.as_ref().is_some_and(|w|{let s=w.inner_size();s.width==g.config.width&&s.height==g.config.height})))),
            "connected_tier_consumers": ["paused atomic manual transaction", "current/candidate targets and all installed samples/filter pipelines", "sun/lamps/posed maps", "complete main/probe render interests", "ground and roof replacement", "post/AO", "street detail and visual selection", "Source crowd/traffic factors", "next-start image quality"],
            "input_cpu_bytes": INPUT_CPU_BYTES,
            "texture_resolution":self.texture_resolution_status(),
            "antialiasing":self.antialiasing_status(),
            "resolution":self.sharpness_status(),
            "street_distance":self.street_distance_status(),
            "texture_filtering":self.gpu.as_ref().map(|g|g.renderer.texture_filtering_status()),
            "filtering_live_ready":self.filtering_edit_available(),
            "applied": s.applied,
            "refusals": s.refusals,
            "last_error": s.last_error,
        })
    }
}

#[cfg(test)]
mod ground_target_tests {
    use super::*;
    use sop_app::persistence::graphics::{Choice,Tier};
    use sop_world::ground_quality::Spacing;
    #[test]
    fn cached_tier_ground_uses_real_default_or_explicit_low_spacing() {
        let mut state=State::default();
        for (tier,choice) in [(Tier::Lowest,Choice::Lowest),(Tier::Low,Choice::Low),(Tier::Medium,Choice::Medium),(Tier::High,Choice::High),(Tier::Ultra,Choice::Ultra)] {
            let inputs=tier.settings();
            state.read_inputs(Ok(inputs));
            assert!(state.input_error.is_none());
            let explicit=if inputs.ground_fine==2.&&inputs.ground_flat==8.{None}else{Some(Spacing{fine:inputs.ground_fine,flat:inputs.ground_flat})};
            assert_eq!(state.stored_ground_target(choice),explicit);
            assert_eq!(state.stored_ground_target(Choice::Custom),Some(state.ground.spacing()),"Custom keeps its existing explicit default too");
            assert_eq!(*state.inputs(),inputs,"target selection never edits the other cached consumers");
            // Same saved request after scene/device recreation; no state or clock
            // is minted by deriving the immutable per-epoch target again.
            let mut restored=State::default();restored.read_inputs(Ok(inputs));
            assert_eq!(restored.stored_ground_target(choice),explicit);
        }
        state.read_inputs(Ok(AUTO_TIER.settings()));
        assert_eq!(state.stored_ground_target(Choice::Auto),None);
        let mut custom=AUTO_TIER.settings();custom.ground_fine=1.;state.read_inputs(Ok(custom));
        assert_eq!(state.stored_ground_target(Choice::Custom),Some(Spacing{fine:1.,flat:8.}));
    }
    #[test]
    fn invalid_ground_request_keeps_previous_cached_target_and_refusal() {
        let mut state=State::default();state.read_inputs(Ok(Tier::Low.settings()));
        let accepted=*state.inputs();let target=state.stored_ground_target(Choice::Low);
        let mut bad=accepted;bad.ground_fine=f64::NAN;state.read_inputs(Ok(bad));
        assert!(state.input_error.is_some(),"existing sync guard holds an invalid request");
        assert_eq!(*state.inputs(),accepted);assert_eq!(state.stored_ground_target(Choice::Low),target);
        state.read_inputs(Ok(accepted));assert!(state.input_error.is_none());
        assert_eq!(state.stored_ground_target(Choice::Low),Some(Spacing{fine:4.,flat:8.}));
        assert_eq!(state.stored_ground_target(Choice::Custom),Some(Spacing{fine:4.,flat:8.}));
    }
}
