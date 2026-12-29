//! Paused manual Source tiers, one accepted recipe and one bounded request.
//! Page replacement uses its existing paid lane. Its intermediate pages are
//! hidden by the SAME accepted HDR canvas until commit or complete rollback.
use super::*;
use anyhow::ensure;
use sop_app::persistence::graphics::{Choice,GraphicsPrefs,ManualBoundary};
use sop_render::{manual_quality, render_resolution::Resolution, source_scene::RetainedSourceDisplay};
use sop_world::{ground_quality::Spacing,streaming::TemporaryCpu};
use std::mem::size_of;
mod probe_anchor;
use probe_anchor::ProbeAnchor;

#[derive(Default)]
pub(super) struct State { pub(super) request:Option<Request>, shortcut:Option<Choice>, queued:Option<Choice>, device_failed:bool }
impl std::fmt::Debug for State{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("ManualQuality").field("pending",&self.request.is_some()).finish()}}
pub(super) struct Request {
    pub(super) prefs:GraphicsPrefs, write_custom:bool, row:Row, inputs:Effective, previous:Option<Spacing>, clutter:bool,
    epoch:u32, generation:u64, pub(super) display:RetainedSourceDisplay,
    boundary:ManualBoundary, probe_anchor:Option<ProbeAnchor>,
    rollback:bool, cancel:bool, resume:bool, _cpu:TemporaryCpu,
    begun:std::time::Instant, wait:&'static str, done:u8,
    ahead:sop_render::antialiasing::Ahead, _ahead_cpu:TemporaryCpu,
}
// The preference decoder already bounds Custom to64KiB. Hold old/candidate
// text and typed request/display headers before cloning or retaining a handle.
pub(super) const CPU_BYTES:usize=size_of::<State>();
const REQUEST_BYTES:usize=size_of::<Request>()+2*64*1024+6*size_of::<usize>();
impl State {
    pub(crate) fn cancel(&mut self){if let Some(r)=&mut self.request{r.cancel=true;}}
    /// Not ready yet, and why. Named in the status and once in the log.
    fn hold(&mut self,why:&'static str)->Result<bool>{
        if let Some(r)=&mut self.request&&r.wait!=why{
            r.wait=why;
            tracing::info!(why,elapsed_ms=r.begun.elapsed().as_millis() as u64,"graphics level waits");
        }
        Ok(false)
    }
    /// Per cent prepared of a running level. A rollback isn't one.
    pub(super) fn progress(&self)->Option<u8>{
        self.request.as_ref().filter(|r|r.row==Row::Quality&&!r.cancel&&!r.rollback).map(|r|r.done)
    }
    /// The whole level being prepared or waiting its turn. A rollback has
    /// already given its level up.
    pub(super) fn applying(&self)->Option<Choice>{
        self.queued.or_else(||self.request.as_ref()
            .filter(|r|r.row==Row::Quality&&!r.cancel&&!r.rollback).map(|r|r.prefs.choice))
    }
    pub(super) fn kept(&self)->bool{self.shortcut.is_some()}
    pub(super) fn drop_queued(&mut self)->bool{self.queued.take().is_some()}
}
impl App {
    // G shares the existing paid candidate, retained canvas, readiness,
    // rollback and write-on-publication path. Auto keeps moving after admission.
    pub(crate) fn cycle_graphics(&mut self) {
        if self.game.paused || self.manual_quality_pending() || self.auto_quality_pending()
            || self.graphics_settings.manual.shortcut.is_some() || !self.options.source_atmosphere
            || self.city_continuation.is_some() || self.tram_service.frame_pending()
            || self.pending_restore.is_some() || self.exit_requested { return; }
        let choice=sop_app::settings::next_graphics_choice(self.audio_preferences.graphics().choice);
        self.start_level(choice);
    }
    /// Change the level from play: hold the picture until the new one is ready.
    fn start_level(&mut self,choice:Choice) {
        self.graphics_settings.manual.queued=None;
        self.statistics.setting("Graphics",choice.as_str());
        self.game.paused=true;
        let receipt=if choice==Choice::Auto {
            self.graphics_auto_quality()
        } else {
            self.graphics_manual_quality(choice)
        };
        if let Some(receipt)=receipt { self.settings_receipt=Some(receipt); }
        self.graphics_settings.manual.shortcut=Some(choice);
        if self.manual_quality_pending() {
            self.clear_play_input();
            self.physics.discard_wall_debt();
        } else {
            self.game.paused=false;
        }
        self.finish_graphics_shortcut();
    }
    pub(crate) fn shortcut_holds_picture(&self)->bool {
        self.graphics_settings.manual.shortcut.is_some_and(|choice|choice!=Choice::Auto)
            && self.manual_quality_pending() && !self.pause_menu.is_open()
    }
    /// Apply was pressed. One request covers the whole way to the new level.
    /// If the scene is busy, the level waits here instead of being refused.
    pub(crate) fn apply_level(&mut self,choice:Choice) {
        self.graphics_settings.preparing();
        self.graphics_settings.manual.queued=Some(choice);
        self.poll_queued_level();
    }
    /// Whether every owner can take this level now. Auto can need the
    /// reflection kit, which this prepares.
    fn level_ready(&mut self,choice:Choice)->bool {
        if self.manual_quality_pending()||self.auto_quality_pending() {return false;}
        if choice!=Choice::Auto {return self.manual_quality_available();}
        if !self.auto_quality_selectable() {return false;}
        match self.auto_kit_ready() {
            Ok(ready)=>ready,
            Err(error)=>{
                self.graphics_settings.refuse(Row::Quality,&error);
                self.graphics_settings.manual.queued=None;
                false
            }
        }
    }
    /// The same from play. Starting holds the game first, and the owners only
    /// accept a change while it is held.
    fn level_ready_once_held(&mut self,choice:Choice)->bool {
        let paused=std::mem::replace(&mut self.game.paused,true);
        let ready=self.level_ready(choice);
        self.game.paused=paused;
        ready
    }
    pub(crate) fn poll_queued_level(&mut self) {
        let Some(choice)=self.graphics_settings.manual.queued else {return};
        if self.exit_requested||self.menu_loading||self.start.screen.is_open() {
            self.graphics_settings.manual.queued=None;
            return;
        }
        if self.settings_panel.is_open() {
            if self.level_ready(choice) {
                self.graphics_settings.manual.queued=None;
                if let Some(receipt)=self.graphics_edit(Edit::ManualQuality(choice)) {self.settings_receipt=Some(receipt);}
            }
        } else if !self.pause_menu.is_open()&&!self.game.paused
            &&self.city_continuation.is_none()&&!self.tram_service.frame_pending()&&self.pending_restore.is_none()
            &&self.level_ready_once_held(choice) {
            self.start_level(choice);
        }
        if let Some(window)=&self.window {window.request_redraw();}
    }
    /// Give up a level that is waiting or being prepared. The one in use stays.
    pub(crate) fn cancel_level(&mut self)->bool {
        let waiting=self.graphics_settings.manual.drop_queued();
        let preparing=self.graphics_settings.manual.applying().is_some();
        if preparing {self.graphics_settings.manual.cancel();}
        waiting||preparing
    }
    /// The menu closes while a level or setting is being prepared: finish it over the
    /// held picture, then go on playing.
    pub(crate) fn keep_level_without_menu(&mut self) {
        if let Some(choice)=self.graphics_settings.manual.request.as_ref()
            .filter(|r|!r.cancel&&!r.rollback).map(|r|r.prefs.choice) {
            self.graphics_settings.manual.shortcut=Some(choice);
        }
    }
    pub(crate) fn cancel_graphics_shortcut(&mut self) {
        if self.shortcut_holds_picture() { self.graphics_settings.manual.cancel(); }
    }
    pub(crate) fn finish_graphics_shortcut(&mut self) {
        let Some(choice)=self.graphics_settings.manual.shortcut else { return };
        if self.manual_quality_pending() || self.auto_quality_pending() { return; }
        self.graphics_settings.manual.shortcut=None;
        if choice!=Choice::Auto && !self.pause_menu.is_open() && !self.exit_requested
            && !self.menu_loading && !self.start.screen.is_open() {
            self.game.paused=false;
        }
        let accepted=self.audio_preferences.graphics().choice==choice;
        let label=accepted.then(||sop_app::settings::choice_label(self.graphics_view()));
        self.ticket_notice.graphics(label,self.pause_menu.status().language);
    }
    /// Only the ordinary physical HUD changes over the retained accepted world.
    /// No support/camera/material refresh can publish an intermediate page.
    pub(crate) fn refresh_manual_quality_hud(&mut self){
        let panel=self.pointer_panel();
        let settings=self.settings_panel.is_open().then(||self.settings_snapshot());
        let pause=self.pause_snapshot();
        self.sync_audio_state();
        let Some(gpu)=&mut self.gpu else{return;};
        let layout=if self.start.screen.graphics_pending(){
            let cs=self.start.screen.language()==sop_app::persistence::preferences::Lang::Cs;
            let departure=self.start.screen.departure();
            let rows=self.start.screen.portrait_rows(true);
            gpu.renderer.start_hud_with_duty(self.pad_hints.rows(rows,self.pad.using_pad(),sop_app::start::ROWS-4),gpu.config.width,gpu.config.height,cs,departure)
        }else if self.graphics_settings.manual.shortcut.is_some()&&!self.pause_menu.is_open(){
            let done=self.graphics_settings.manual.progress().unwrap_or(0);
            let line=if self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs {
                format!("PŘÍPRAVA GRAFIKY {done} %    ESC ZRUŠIT")
            }else{
                format!("PREPARING GRAPHICS {done} %    ESC CANCEL")
            };
            gpu.renderer.hud_with_layout(&[line],gpu.config.width,gpu.config.height)
        }else if let Some(settings)=settings{
            let rows=self.settings_panel.rows(settings);
            gpu.renderer.hud_with_layout(self.pad_hints.panel(rows,self.pad.using_pad(),12),gpu.config.width,gpu.config.height)
        }else{
            let rows=self.pause_menu.rows(pause);
            gpu.renderer.hud_with_layout(self.pad_hints.panel(rows,self.pad.using_pad(),2),gpu.config.width,gpu.config.height)
        };
        self.pointer.publish(panel,layout);
    }
    pub(crate) fn manual_quality_status(&self)->serde_json::Value{
        let r=self.graphics_settings.manual.request.as_ref();
        serde_json::json!({"pending":r.is_some(),"accepted_ready":self.manual_quality_accepted_ready(),"next_edit_ready":self.manual_quality_available()&&!self.manual_quality_pending()&&!self.auto_quality_pending(),
            "next_edit_wait":self.manual_quality_next_edit_wait(),"requested":r.map(|r|r.prefs.choice),"waits_for":r.map(|r|r.wait),"done":self.graphics_settings.manual.progress(),"pipelines":r.map(|r|r.ahead.progress()),"queued":self.graphics_settings.manual.queued,"blocked_by":self.manual_quality_block(),"rollback":r.is_some_and(|r|r.rollback),
            "accepted_canvas_current":self.manual_quality_canvas_current(),"request_cpu_bytes":REQUEST_BYTES,
            "retained_auxiliary_credit":self.gpu.as_ref().and_then(|g|g.auxiliary_credit.as_ref()).map(AuxiliaryCredit::bytes),
            "held_request_cpu_bytes":r.map(|r|r._cpu.bytes()),"auto_policy_ready":self.auto_quality_available()})
    }
    /// Accepted recipe readiness is distinct from permission to start ANOTHER
    /// transaction. An off-cone CPU replacement can legitimately keep the latter
    /// closed after every current required owner has published and acknowledged.
    fn manual_quality_accepted_ready(&self)->bool{
        if self.manual_quality_pending()||self.graphics_settings.input_error.is_some()||!self.presentation_frame_ready{return false;}
        let inputs=*self.graphics_settings.inputs();
        let (Some(gpu),Some(stream))=(&self.gpu,&self.streaming)else{return false;};
        let Ok(q)=self.manual_quality_gpu_request(inputs)else{return false;};
        let Some(target)=&gpu.source_target else{return false;};
        gpu.aa_failed_credit.is_none()&&gpu.target_failed_credit.is_none()&&stream.shadow_failed_gpu.is_none()
            &&gpu.target_credit.as_ref().is_some_and(|c|c.owns(&stream.cache)&&c.bytes().1==target.resource_bytes() as usize)
            &&gpu.auxiliary_credit.as_ref().is_some_and(|c|c.owns(&stream.cache)&&gpu.renderer.retained_manual_auxiliary_gpu_bytes().is_ok_and(|bytes|bytes==c.bytes()))
            &&target.extent()==q.extent&&target.sample_count()==q.samples.physical_samples()
            &&gpu.renderer.antialiasing_samples()==Some(q.samples.physical_samples())
            &&gpu.renderer.shadow_quality()==q.shadows&&gpu.renderer.texture_filtering()==q.filtering
            &&(!q.post||gpu.renderer.source_post_ready()&&target.post_ready())
            &&(!q.ambient||gpu.renderer.source_post_ambient_ready()&&target.post_ambient_ready())
            &&self.look_consumers_ready()&&self.graphics_view_reflections_ready()
            &&stream.manual_quality_pages_ready(&gpu.renderer)&&stream.view_distance_ready(&gpu.renderer).unwrap_or(false)
            &&(!inputs.probe||self.car_probe_content_ready())
            &&gpu.renderer.standing_tree_canopy_ready(inputs.canopy,self.render_detail(),|visit|{
                for r in stream.cache.residents(){if matches!(r.readiness,sop_world::streaming::Readiness::Coarse|sop_world::streaming::Readiness::Fine)&&let Some(p)=&r.payload{visit(&p.world);}}
            }).unwrap_or(false)
            &&(!self.options.crowd||self.population_quality.crowd_override||self.population_quality.crowd.factor()==inputs.crowd)
            &&self.population_quality.traffic==inputs.traffic
    }
    fn manual_quality_next_edit_wait(&self)->Option<&'static str>{
        if self.manual_quality_pending(){Some("quality_transaction")}
        else if self.auto_quality_pending(){Some("auto_quality_transition")}
        else if self.streaming.as_ref().is_some_and(|s|!s.filtering_quiescent()){Some("source_page_preparation")}
        else if !self.manual_quality_available(){Some("required_owner")}
        else{None}
    }
    pub(crate) fn manual_quality_pending(&self)->bool{self.graphics_settings.manual.request.is_some()}
    pub(crate) fn manual_quality_target(&self)->Option<Effective>{self.graphics_settings.manual.request.as_ref().filter(|r|!r.rollback&&!r.cancel).map(|r|r.inputs)}
    pub(crate) fn manual_quality_available(&self)->bool{
        self.manual_quality_pending() || self.manual_quality_block().is_none()
    }
    /// What keeps a new level from starting now.
    // A live probe flight delays publication, not this paid intent.
    // Request owns the accepted canvas and drains it in try_publish.
    fn manual_quality_block(&self)->Option<&'static str>{
        [
            (self.streaming.as_ref().is_some_and(|s|s.filtering_quiescent()),"street work"),
            (self.antialiasing_edit_available(),"picture edit"),
            (self.presentation_frame_ready,"picture"),
            (self.look_consumers_ready(),"look"),
            (self.graphics_view_reflections_ready(),"reflections"),
            (self.city_continuation.is_none(),"city step"),
            (self.contact_prefix.is_none(),"contact step"),
            (!self.scene_stop.pending_reset&&!self.scene_stop.holds_picture(),"stopped scene"),
            (self.source_crowd.cold.is_none()&&!self.source_crowd.constructing(),"crowd"),
            (self.quality_population_ready(),"traffic"),
            (self.streaming.as_ref().zip(self.gpu.as_ref()).is_some_and(|(s,g)|s.manual_quality_pages_ready(&g.renderer)),"streets"),
        ].into_iter().find_map(|(ready,what)|(!ready).then_some(what))
    }
    pub(crate) fn hold_manual_quality_pause(&mut self){
        if let Some(r)=&mut self.graphics_settings.manual.request
            &&!self.game.paused{
            // A level kept on closing the menu goes on behind the held picture.
            if self.graphics_settings.manual.shortcut.is_none(){r.resume=true;r.cancel=true;}
            self.game.paused=true;}
    }
    pub(crate) fn cancel_manual_quality_for_resize(&mut self)->bool{
        if self.manual_quality_pending(){self.graphics_settings.manual.cancel();true}else{false}
    }
    pub(crate) fn manual_quality_display(&self)->Option<&RetainedSourceDisplay>{self.graphics_settings.manual.request.as_ref().map(|r|&r.display)}
    pub(crate) fn manual_quality_probe_point(&self)->Option<[f64;2]>{
        let r=self.graphics_settings.manual.request.as_ref()?;let anchor=r.probe_anchor.as_ref()?;
        let (Some(stream),Some(gpu))=(&self.streaming,&self.gpu)else{return None;};
        let viewport=self.window.as_ref().map(|w|{let s=w.inner_size();[s.width,s.height]}).unwrap_or([gpu.config.width,gpu.config.height]);
        anchor.point(stream.index(),r.boundary,ManualBoundary{epoch:self.scene_epoch,device:self.generation,viewport},self.game.paused,self.manual_quality_canvas_current())
    }
    pub(crate) fn manual_quality_canvas_current(&self)->bool{
        match(self.manual_quality_display(),self.gpu.as_ref().and_then(|g|g.source_target.as_ref()),self.gpu.as_ref()){
            (Some(held),Some(target),Some(gpu))=>gpu.renderer.check_retained_source_display(target,held).is_ok(),
            _=>false,
        }
    }
    pub(crate) fn graphics_manual_quality(&mut self,choice:Choice)->Option<Persistence>{
        self.request_quality(choice,None)
    }
    pub(super) fn graphics_custom_recipe(&mut self,edit:Edit)->Option<Persistence>{
        self.request_quality(Choice::Custom,Some(edit))
    }
    fn request_quality(&mut self,choice:Choice,edit:Option<Edit>)->Option<Persistence>{
        let row=if edit.is_some(){self.settings_panel.selected()}else{Row::Quality};
        let candidate=(||->Result<Request>{
            ensure!(!self.manual_quality_pending()&&self.manual_quality_available(),"actual manual Quality owners are busy or unavailable");
            ensure!(choice!=Choice::Auto,"Source Auto performance stepping is not connected");
            #[cfg(feature="rapier-physics")]
            ensure!(self.r2_prefix.is_none(),"held Source contact prefix; accepted quality kept");
            let stream=self.streaming.as_ref().context("manual Quality Source Cache absent")?;
            let cpu=stream.cache.reserve_temporary_cpu(REQUEST_BYTES).context("complete manual Quality request CPU credit")?;
            let current=self.audio_preferences.graphics();
            let prefs=match edit {
                Some(edit)=>edit.custom_candidate(current),
                None if choice == Choice::Custom => self.audio_preferences.saved_quality(),
                None=>current.with_manual_choice(choice),
            }.map_err(anyhow::Error::msg)?;
            let inputs=prefs.effective().map_err(anyhow::Error::msg)?;
            sop_app::ground_controls::from_effective(&inputs)?;
            self.preflight_probe_extent(inputs.probe)?;
            let probe_anchor=if inputs.probe||self.graphics_settings.inputs().probe{Some(ProbeAnchor::new(stream.index(),self.street_lamps.view.context("manual Quality accepted probe camera absent")?.point).context("manual Quality finite accepted probe camera")?)}else{None};
            let gpu=self.gpu.as_ref().context("manual Quality device absent")?;
            let target=gpu.source_target.as_ref().context("manual Quality accepted canvas absent")?;
            let post=self.post.settings();
            let display=target.retain_display(post.on(),post.ao_level>0);
            gpu.renderer.check_retained_source_display(target,&display)?;
            self.preflight_manual_population(inputs)?;
            // Validate adapters/formats before any world descriptor changes.
            let picture=self.manual_quality_gpu_request(inputs)?;
            gpu.renderer.manual_quality_invoice(picture)?;
            let ahead_cpu=stream.cache.reserve_temporary_cpu(gpu.renderer.ahead_cpu_bytes()).context("Quality pipelines CPU credit")?;
            let ahead=gpu.renderer.prepare_ahead(picture);
            Ok(Request{prefs,write_custom:choice == Choice::Custom,row,inputs,previous:stream.ground_spacing_target(),clutter:stream.roof_clutter_target(),epoch:self.scene_epoch,generation:self.generation,
                boundary:ManualBoundary{epoch:self.scene_epoch,device:self.generation,viewport:[gpu.config.width,gpu.config.height]},
                probe_anchor,display,rollback:false,cancel:false,resume:false,_cpu:cpu,begun:std::time::Instant::now(),wait:"streets",done:0,ahead,_ahead_cpu:ahead_cpu})
        })();
        match candidate{
            Ok(r)=>{
                // Auto(High) -> explicit High, or selecting the already drawn
                // manual recipe, needs no duplicate target/maps/page rebuild.
                // Still prove the actual installed sample/filter/map/extent.
                let same=(||->Result<bool>{let q=self.manual_quality_gpu_request(r.inputs)?;let gpu=self.gpu.as_ref().unwrap();
                    Ok(r.inputs==*self.graphics_settings.inputs()&&gpu.renderer.antialiasing_samples()==Some(q.samples.physical_samples())
                        &&gpu.renderer.shadow_quality()==q.shadows&&gpu.renderer.texture_filtering()==q.filtering&&gpu.render_extent()?==q.extent
                        &&(!q.post||gpu.renderer.source_post_ready())&&(!q.ambient||gpu.renderer.source_post_ambient_ready())
                        &&(!r.inputs.probe||self.car_probe_content_ready()))})();
                match same{
                    Ok(true)=>{let crowd=self.preflight_manual_population(r.inputs).expect("same exclusive preflight boundary");
                        return Some(self.publish_manual_quality_scalars(r.prefs,r.write_custom,r.inputs,crowd));},
                    Ok(false)=>{},Err(e)=>{self.graphics_settings.refuse(row,&e);return None;}
                }
                let spacing=sop_app::ground_controls::from_effective(&r.inputs).expect("validated ground").spacing();
                let stream=self.streaming.as_mut().unwrap();
                if let Err(e)=stream.set_ground_spacing((r.prefs.choice==Choice::Custom||spacing!=Spacing::default()).then_some(spacing)){self.graphics_settings.refuse(row,&e);return None;}
                stream.set_roof_clutter(self.options.clutter.unwrap_or(r.inputs.clutter));
                self.graphics_settings.manual.request=Some(r);self.graphics_settings.preparing();
                self.sync_view_distance();self.sync_car_probe_interest();
            }
            Err(e)=>self.graphics_settings.refuse(row,&e),
        }
        None
    }
    fn quality_population_ready(&self) -> bool {
        !self.options.traffic || self.city_traffic.as_ref().is_some_and(|t| t.population_edit_ready())
            || self.start_quality_boundary() && self.start.screen.graphics_pending()
    }
    pub(super) fn commit_quality_population(&mut self, crowd: Option<sop_core::crowd::population::Settings>, traffic: f64) {
        if let Some(settings) = crowd {
            if let Some(live) = &mut self.city_crowd {
                live.commit_source_factor(settings);
            } else {
                debug_assert!(self.start_quality_boundary());
            }
            self.population_quality.crowd = settings;
        }
        self.population_quality.traffic = traffic;
    }
    pub(super) fn preflight_manual_population(&self,inputs:Effective)->Result<Option<sop_core::crowd::population::Settings>>{
        ensure!(self.city_continuation.is_none()&&self.contact_prefix.is_none()&&!self.scene_stop.pending_reset
            &&!self.scene_stop.holds_picture()&&self.source_crowd.cold.is_none()&&!self.source_crowd.constructing()
            &&self.quality_population_ready(),"Source population phase changed; accepted preset kept");
        #[cfg(feature="rapier-physics")]
        ensure!(self.r2_prefix.is_none(),"held Source population contact prefix");
        if self.options.crowd&&!self.population_quality.crowd_override{
            if self.start_quality_boundary() && self.start.screen.graphics_pending() {
                return Ok(Some(self.population_quality.crowd.with_factor(inputs.crowd)
                    .map_err(|e| anyhow::anyhow!("start Crowd factor: {e:?}"))?));
            }
            Ok(Some(self.city_crowd.as_ref().context("actual Source Crowd absent")?.preflight_source_factor(inputs.crowd)?))
        }else{Ok(None)}
    }
    pub(crate) fn manual_quality_gpu_request(&self,inputs:Effective)->Result<manual_quality::Request>{
        let gpu=self.gpu.as_ref().context("manual Quality GPU absent")?;
        let samples = sop_render::antialiasing::Choice::from_source(inputs.samples)?;
        let extent=Resolution::new(inputs.max_ratio,self.options.dpr)?.with_scale(self.render_percent()).native_extent(
            sop_render::source_scene::SourceExtent::new(gpu.config.width,gpu.config.height)?,gpu.device_ratio,samples.physical_samples())?;
        let mut shadows=shadow_request(inputs);shadows.lamp_level=self.options.lamp_shadows.unwrap_or(inputs.cars);
        let post=PostState{tier_glow:inputs.post,ao_level:inputs.ao,..self.post}.settings();
        Ok(manual_quality::Request{samples,extent,shadows,
            filtering:sop_render::texture_filtering::Filtering::from_source(inputs.aniso)?,ambient:post.ao_level>0,post:post.on()})
    }
    pub(crate) fn poll_manual_quality(&mut self){
        let Some(mut r)=self.graphics_settings.manual.request.take()else{return;};
        let row=r.row;
        let launch = self.start.screen.graphics_pending() && self.start_quality_boundary();
        if r.epoch!=self.scene_epoch||r.generation!=self.generation||(self.graphics_settings.manual.shortcut.is_none()&&!self.settings_panel.is_open()&&!launch){r.cancel=true;}
        let Some(stream)=self.streaming.as_mut()else{return;};
        if !r.rollback&&(r.cancel||stream.ground_spacing_failed().is_some()){
            if let Some(error)=stream.ground_spacing_failed(){self.graphics_settings.refuse(row,&anyhow::anyhow!("{error}"));}
            let _=stream.set_ground_spacing(r.previous);stream.set_roof_clutter(r.clutter);r.rollback=true;
        }
        if let Some(gpu)=&self.gpu{
            // The streets take most of the time. Never count back when a
            // street joins the required ones.
            let share=|[ready,all]:[usize;2],most:usize|if all==0{0}else{ready*most/all};
            let done=share(stream.manual_quality_pages(&gpu.renderer),80)+share(r.ahead.progress(),19);
            r.done=r.done.max(done as u8);
        }
        if !self.gpu.as_ref().is_some_and(|g|stream.manual_quality_pages_ready(&g.renderer)){self.graphics_settings.manual.request=Some(r);return;}
        if r.rollback{
            let resume=r.resume;
            self.graphics_settings.manual.request=Some(r);
            match self.prepare_manual_standing_picture(*self.graphics_settings.inputs()){
                Ok(true)=>{},Ok(false)=>return,Err(error)=>{self.graphics_settings.refuse(row,&error);self.recover_failed_graphics_candidate();return;}
            }
            self.graphics_settings.manual.request=None;
            self.sync_view_distance();self.sync_car_probe_interest();
            if let(Some(window),Some(gpu),Some(stream))=(&self.window,&mut self.gpu,&self.streaming)
                &&let Err(e)=gpu.resize(window.inner_size(),&self.runtime,Some(&stream.cache),window.scale_factor()){
                self.graphics_settings.refuse(row,&e);
            }
            if resume&&!self.settings_panel.is_open(){self.game.paused=false;}
            return;
        }
        // Keep desired interests visible to the existing complete-union owner.
        self.graphics_settings.manual.request=Some(r);
        let outcome=self.try_publish_manual_quality();
        if let Err(e)=outcome{
            self.graphics_settings.refuse(row,&e);
            self.graphics_settings.manual.cancel();
            self.recover_failed_graphics_candidate();
        }
    }
    fn try_publish_manual_quality(&mut self)->Result<bool>{
        let inputs=self.manual_quality_target().context("manual Quality request cancelled")?;
        if inputs.probe&&!self.prepare_probe_kit()?{return self.graphics_settings.manual.hold("reflection kit");}
        let gpu=self.gpu.as_ref().context("manual Quality GPU lost")?;
        let stream=self.streaming.as_ref().context("manual Quality Cache lost")?;
        if let Some(error)=stream.view_distance_failure(&gpu.renderer){anyhow::bail!("{error}");}
        if !stream.view_distance_ready(&gpu.renderer)?{return self.graphics_settings.manual.hold("streets in view");}
        if !stream.manual_quality_pages_ready(&gpu.renderer){return self.graphics_settings.manual.hold("streets");}
        if self.graphics_settings.manual.request.as_ref().is_some_and(|r|!r.ahead.ready()){return self.graphics_settings.manual.hold("picture");}
        if inputs.probe{
            let point=self.manual_quality_probe_point().context("manual Quality retained probe camera owner changed")?;
            if !stream.probe_interest_ready(self.scene_epoch,point,gpu.renderer.car_probe_capture_anchor(),&gpu.renderer)?{return self.graphics_settings.manual.hold("reflection streets");}
        }
        if !self.prepare_manual_standing_picture(inputs)?{return self.graphics_settings.manual.hold("trees");}
        let gpu=self.gpu.as_ref().context("manual Quality GPU lost")?;
        let crowd=self.preflight_manual_population(inputs)?;
        // The last accepted frame may still own a probe submission even when
        // the desired tier disables it. Keep the paid canvas/request pending;
        // prepare/check/publish AA only after that actual fence completes.
        if !gpu.renderer.car_probe_queue_ready()?{return self.graphics_settings.manual.hold("reflection picture");}
        let q=self.manual_quality_gpu_request(inputs)?;
        let r=self.graphics_settings.manual.request.as_ref().unwrap();
        r.boundary.check(ManualBoundary{epoch:self.scene_epoch,device:self.generation,viewport:self.window.as_ref().map(|w|{let s=w.inner_size();[s.width,s.height]}).unwrap_or([gpu.config.width,gpu.config.height])},self.game.paused,r.cancel).map_err(anyhow::Error::msg)?;
        gpu.renderer.check_retained_source_display(gpu.source_target.as_ref().context("accepted target lost")?,&r.display)?;
        self.stage_light_fx_request(inputs.lights)?;
        // Held outside the state while the whole App publishes.
        let r=self.graphics_settings.manual.request.take().unwrap();
        let published=Resolution::new(inputs.max_ratio,self.options.dpr).map(|r| r.with_scale(self.render_percent()))
            .and_then(|resolution|self.publish_manual_quality_gpu(q,resolution,Some(&r.ahead)));
        self.graphics_settings.manual.request=Some(r);
        published?;
        // All fallible preparation has completed; no await/RNG/roster changes
        // occur between resource publication, scalar commit and the Source key.
        let r=self.graphics_settings.manual.request.take().unwrap();
        tracing::info!(level=r.prefs.choice.as_str(),elapsed_ms=r.begun.elapsed().as_millis() as u64,"graphics level ready");
        self.settings_receipt=Some(self.publish_manual_quality_scalars(r.prefs,r.write_custom,inputs,crowd));
        self.sync_view_distance();self.sync_car_probe_interest();
        self.street_lamps.input=None;
        Ok(true)
    }
    pub(super) fn publish_manual_quality_scalars(&mut self,prefs:GraphicsPrefs,write_custom:bool,inputs:Effective,crowd:Option<sop_core::crowd::population::Settings>)->Persistence{
        self.commit_quality_population(crowd,inputs.traffic);
        self.post.tier_glow=inputs.post;self.post.ao_level=inputs.ao;
        let receipt=self.audio_preferences.set_manual_quality(prefs,write_custom);
        self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();
        receipt
    }
    pub(crate) fn recover_failed_graphics_candidate(&mut self){
        if self.graphics_settings.manual.device_failed{
            self.graphics_settings.manual.device_failed=false;
            let retired=crate::native_gpu_retirement::take(&mut self.gpu,&mut self.generation).expect("GPU generation exhausted");
            if let Some((_, gpu)) = retired { self.retire_car_picture(gpu); }
            if let Some(stream)=&mut self.streaming{stream.device_reset();}
            self.initialize();
        }
    }
    /// An uncertain standing-picture upload cannot be retried into the SAME
    /// one-prefix Queue allowance. Actual device retirement precedes refunds.
    pub(crate) fn mark_manual_picture_unacknowledged(&mut self){
        if let Some(gpu)=&mut self.gpu{gpu.destroy_device();}
        self.graphics_settings.manual.device_failed=true;
    }
    pub(crate) fn publish_manual_quality_gpu(&mut self,q:manual_quality::Request,resolution:Resolution,ahead:Option<&sop_render::antialiasing::Ahead>)->Result<()> {
        let gpu=self.gpu.as_mut().context("manual Quality GPU absent")?;
        let stream=self.streaming.as_mut().context("manual Quality Cache absent")?;
        ensure!(gpu.aa_failed_credit.is_none()&&gpu.target_failed_credit.is_none()&&stream.shadow_failed_gpu.is_none()
            &&gpu.target_credit.as_ref().is_some_and(|c|c.owns(&stream.cache))
            &&gpu.auxiliary_credit.as_ref().is_some_and(|c|c.owns(&stream.cache)),"uncertain/current graphics ownership; accepted quality kept");
        let bill=gpu.renderer.manual_quality_invoice(q)?;
        let cpu=stream.cache.reserve_temporary_cpu(bill.cpu_bytes).context("complete manual Quality GPU preparation CPU credit")?;
        let mut auxiliary=stream.cache.reserve_temporary_gpu(bill.auxiliary_gpu_bytes).with_context(||format!("manual Quality attachment/Queue overlap: requested {}B, page+external {}B/{}B",bill.auxiliary_gpu_bytes,stream.cache.counts().gpu_bytes+stream.cache.counts().external_gpu_bytes,stream.cache.gpu_capacity()))?;
        let retained=usize::try_from(q.shadows.gpu_allowance_bytes())?;
        let shadow_bytes=bill.shadow_gpu_bytes.max(retained.saturating_sub(stream.shadow_gpu.bytes()));
        let mut shadow=stream.cache.reserve_temporary_gpu(shadow_bytes).with_context(||format!("manual Quality old/candidate shadow maps: requested {shadow_bytes}B, page+external {}B/{}B",stream.cache.counts().gpu_bytes+stream.cache.counts().external_gpu_bytes,stream.cache.gpu_capacity()))?;
        let mut target=crate::native_render_targets::Credit::reserve(&stream.cache,bill.attachments.target)?;
        let ready=match self.runtime.block_on(gpu.renderer.prepare_manual_quality(q,&stream.cache,&cpu,&auxiliary,ahead)){
            Ok(ready)=>ready,
            Err(error)=>{
                // Every uncertain submitted owner is retired with its actual
                // device BEFORE any loan is refunded; accepted prefs survive.
                gpu.destroy_device();
                self.graphics_settings.manual.device_failed=true;
                return Err(error);
            }
        };
        target.prepared(ready.target())?;
        ensure!(ready.retained_auxiliary_gpu_bytes()?==bill.retained_auxiliary_gpu_bytes,"manual Quality actual auxiliary invoice changed");
        gpu.renderer.check_manual_quality(&ready)?;
        let transfer=stream.shadow_gpu.prepare_transfer(&mut shadow,retained)?;
        let auxiliary_transfer=gpu.auxiliary_credit.as_mut().unwrap().transfer(&mut auxiliary,bill.retained_auxiliary_gpu_bytes)?;
        let next=gpu.renderer.publish_manual_quality(ready)?;
        let old=gpu.source_target.replace(next);drop(old);gpu.target_credit=Some(target);
        gpu.resolution=resolution;
        transfer.publish();
        auxiliary_transfer.publish();
        drop(shadow);drop(auxiliary);drop(cpu);
        Ok(())
    }
}
