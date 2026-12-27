//! One paid live Source Auto request. No world freeze or simulation pause.
//! Immutable recipe work runs off the event thread; current/candidate loans
//! stay together through both actual Queue acknowledgements and cancellation.
use super::*;
use anyhow::ensure;
use sop_app::persistence::graphics::{auto::{self,AutoTier,Session,Selection},Choice,Tier};
use sop_render::{antialiasing::{OwnedPrepared,OwnedCandidate,OwnedInvoice},render_resolution::Resolution};
use sop_world::streaming::{TemporaryCpu,TemporaryGpu};
use std::{mem::size_of,sync::Arc,time::Instant};
mod slot;
use slot::Slot;

pub(super) struct State {
    policy:Option<AutoTier>,origin:Instant,timing_epoch:u64,desired:Option<Tier>,
    request:Option<Request>,admitted:Option<(u32,u64)>,resize:bool,
    pub(super) deferred:Option<Box<crate::Event>>,hint:bool,level:bool,level_claimed:bool,hint_claimed:bool,hint_visible:bool,
}
impl Default for State{fn default()->Self{Self{policy:None,origin:Instant::now(),timing_epoch:0,desired:None,request:None,admitted:None,resize:false,deferred:None,hint:false,level:false,level_claimed:false,hint_claimed:false,hint_visible:false}}}
impl std::fmt::Debug for State{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("SourceAuto").field("admitted",&self.admitted).field("desired",&self.desired).field("pending",&self.request.is_some()).finish()}}
pub(super) const CPU_BYTES:usize=size_of::<State>()+auto::STATE_CPU_BYTES+auto::SORT_SCRATCH_BYTES+size_of::<crate::Event>()+sop_app::persistence::graphics::AUTO_SESSION_PREF_CPU_BYTES;
struct Loans {target:crate::native_render_targets::Credit,shadow:TemporaryGpu,auxiliary:TemporaryGpu,borrowed:TemporaryGpu}
enum Finished {Prepared(Box<OwnedPrepared>,Loans),Acknowledged(Box<OwnedCandidate>,Loans),Retired}
struct Retired { _target:Option<sop_render::source_scene::ReadySourceTarget>,_target_credit:Option<crate::native_render_targets::Credit>,_shadow:TemporaryGpu,_auxiliary:TemporaryGpu,_candidate_shadow:TemporaryGpu,_candidate_auxiliary:TemporaryGpu,_borrowed:TemporaryGpu }
struct Request {
    inputs:Effective,selection:Option<Selection>,session:Session,bill:OwnedInvoice,
    slot:Arc<Slot<Result<Finished>>>,boundary:auto::Boundary,cancel:bool,published:bool,
}
// Finite task/control/frame bookkeeping; recipe/shader/target scratch remains
// separately in the actual Renderer/Target invoices, before snapshot creation.
const REQUEST_BYTES:usize=size_of::<Request>()+size_of::<Slot<Result<Finished>>>()+2*size_of::<usize>()+size_of::<crate::Event>()+size_of::<Retired>()+2*size_of::<super::auxiliary::RetirementTransfer<'static>>()
    +2*64*1024+4*1024;
impl State {
    pub(super) fn pending(&self)->bool{self.request.is_some()}
    pub(super) fn target(&self)->Option<Effective>{self.request.as_ref().filter(|r|!r.cancel&&!r.published).map(|r|r.inputs)}
    pub(super) fn notice(&mut self,lang:sop_app::persistence::preferences::Lang,software:bool)->Option<&'static str>{
        if !self.hint{return None;}self.hint_visible=true;
        let i=(self.origin.elapsed().as_secs()/6%4) as usize;
        if software {
            return Some(if lang==sop_app::persistence::preferences::Lang::Cs {[
                "HRU KRESLÍ PROCESOR MÍSTO GRAFICKÉ KARTY",
                "ZKONTROLUJ NASTAVENÍ GRAFICKÉ KARTY PRO HRU",
                "AKTUALIZUJ OVLADAČ GRAFIKY A RESTARTUJ HRU",
                "PAUZA - NASTAVENÍ - ZAVŘÍT ZPRÁVU",
            ][i]}else{[
                "THE GAME IS USING THE CPU INSTEAD OF THE GPU",
                "CHECK WHICH GRAPHICS CARD IS SET FOR THIS GAME",
                "UPDATE THE GRAPHICS DRIVER AND RESTART THE GAME",
                "PAUSE - SETTINGS TO DISMISS THIS NOTICE",
            ][i]});
        }
        if self.level {
            return Some(if lang==sop_app::persistence::preferences::Lang::Cs {[
                "S TÍMHLE NASTAVENÍM GRAFIKY HRA BĚŽÍ POMALU",
                "AUTO SNÍŽÍ GRAFIKU PRO PLYNULOU HRU",
                "PAUZA - NASTAVENÍ - PŘEPNOUT NA AUTO",
                "NEBO NECHAT NASTAVENÍ",
            ][i]}else{[
                "THE GAME RUNS SLOWLY AT THESE GRAPHICS SETTINGS",
                "AUTO LOWERS THEM UNTIL THE GAME RUNS SMOOTHLY",
                "PAUSE - SETTINGS TO SWITCH TO AUTO",
                "OR KEEP THESE SETTINGS",
            ][i]});
        }
        Some(if lang==sop_app::persistence::preferences::Lang::Cs{[
            "POMALE I NA NEJNIZSI GRAFICE - HRA KRESLI CELE MESTO",
            "HRA POTREBUJE POMERNE NOVY POCITAC",
            "ZKUSTE NAPAJENI, ZAVRIT JINE APLIKACE CI MENSI OKNO",
            "PAUZA - NASTAVENÍ - ZAVŘÍT ZPRÁVU",
        ][i]}else{[
            "SLOW EVEN AT LOWEST - THE GAME DRAWS A WHOLE CITY IN 3D",
            "THE GAME NEEDS A FAIRLY RECENT COMPUTER",
            "TRY PLUGGING IN, CLOSING OTHER APPS, OR A SMALLER WINDOW",
            "PAUSE - SETTINGS TO DISMISS THIS NOTICE",
        ][i]})
    }
    fn cancel(&mut self){if let Some(r)=&mut self.request{r.cancel=true;r.slot.cancel.store(true,std::sync::atomic::Ordering::Release);}self.desired=None;self.admitted=None;}
    pub(super) fn cancel_for_resize(&mut self)->bool{if self.pending(){self.cancel();self.resize=true;true}else{false}}
}
impl App {
    pub(crate) fn cancel_start_quality(&mut self) {
        if self.start.screen.graphics_pending() {
            self.graphics_settings.manual.cancel();
            if self.graphics_settings.automatic.request.as_ref().is_some_and(|r| !r.published) {
                self.graphics_settings.automatic.cancel();
            }
        }
    }
    /// A suspended/retired actual device cannot leave borrowed current images
    /// alive in a worker after their installed ledger receipts are refunded.
    pub(crate) fn cancel_auto_quality_for_exit(&mut self){self.graphics_settings.automatic.cancel();}
    pub(crate) fn retire_auto_quality_device(&mut self){if self.auto_quality_pending(){self.graphics_settings.automatic.cancel();if let Some(gpu)=&mut self.gpu{gpu.destroy_device();}}}
    pub(crate) fn hold_auto_cold_recovery(&mut self)->bool{if self.auto_quality_pending(){self.graphics_settings.automatic.cancel();if let Some(window)=&self.window{window.request_redraw();}true}else{false}}
    pub(crate) fn auto_quality_pending(&self)->bool{self.graphics_settings.automatic.pending()}
    pub(crate) fn auto_quality_target(&self)->Option<Effective>{self.graphics_settings.automatic.target()}
    pub(crate) fn cancel_auto_quality_for_resize_or_manual(&mut self)->bool{self.auto_quality_cancel_for_resize()||self.cancel_manual_quality_for_resize()}
    pub(crate) fn auto_quality_cancel_for_resize(&mut self)->bool{self.graphics_settings.defer_resize_for_auto()}
    pub(crate) fn defer_auto_map(&mut self,event:crate::Event)->Option<crate::Event>{
        if self.auto_quality_pending()&&matches!(event,crate::Event::LoadedMvp(..)){
            self.graphics_settings.automatic.cancel();assert!(self.graphics_settings.automatic.deferred.is_none(),"one actual map publication");
            self.graphics_settings.automatic.deferred=Some(Box::new(event));None
        }else{Some(event)}
    }
    pub(crate) fn take_auto_deferred(&mut self)->Option<crate::Event>{if self.auto_quality_pending(){None}else{self.graphics_settings.automatic.deferred.take().map(|e|*e)}}
    fn auto_top(&self)->Tier{if self.gpu.as_ref().is_some_and(|g|g.renderer.device.adapter_info().backend==wgpu::Backend::Gl){Tier::High}else{Tier::Ultra}}
    /// Selection can invoke the existing paid probe producer; policy admission
    /// below still requires its actual completed owner. Cold manual starts must
    /// not hide Auto just because they have never requested an Ultra probe.
    pub(crate) fn auto_quality_selectable(&self)->bool{
        !self.exit_requested&&(self.auto_quality_pending()||self.options.source_atmosphere&&!self.initializing&&!self.suspended&&!self.menu_loading&&self.menu_candidate.is_none()&&self.pending_restore.is_none()
            &&(self.cold_startup.is_none() || self.start_quality_boundary() && self.start.screen.graphics_pending())
            &&self.presentation_frame_ready&&self.graphics_settings.pending_ground.is_none()&&self.graphics_settings.input_error.is_none()
            &&self.look_consumers_ready()&&self.graphics_view_reflections_ready()
            &&self.gpu.as_ref().zip(self.streaming.as_ref()).is_some_and(|(g,s)|g.auto_metrics.is_some()&&g.source_target.is_some()
                &&g.target_failed_credit.is_none()&&g.aa_failed_credit.is_none()&&g.target_credit.as_ref().is_some_and(|c|c.owns(&s.cache))
                &&s.manual_quality_pages_ready(&g.renderer)
                &&(self.auto_top()==Tier::High||g.renderer.car_probe_supported())))
    }
    /// Auto at the top level draws car reflections. Prepare them before the
    /// selection, so the first press of Apply is not refused.
    pub(super) fn auto_kit_ready(&mut self)->Result<bool>{
        if self.auto_top()==Tier::Ultra&&!self.prepare_probe_kit_owner()?{return Ok(false);}
        Ok(self.auto_quality_available())
    }
    pub(crate) fn auto_quality_available(&self)->bool{
        self.auto_quality_selectable()&&(self.auto_top()==Tier::High
            ||self.gpu.as_ref().is_some_and(|g|g.renderer.car_probe_ready()))
    }
    /// User selection only: Settings already paused the game. Prewarming the
    /// genuine Ultra probe here never inserts a pause into an ordinary drive.
    pub(crate) fn graphics_auto_quality(&mut self)->Option<Persistence>{
        let result=(||->Result<Option<Persistence>>{
            ensure!(self.game.paused&&!self.auto_quality_pending()&&!self.manual_quality_pending(),"Auto admission requires the ordinary idle Settings boundary");
            ensure!(self.auto_quality_selectable(),"actual Source Auto selection owners are preparing or unsupported");
            let tier=self.audio_preferences.graphics().tier();
            let tier=if tier==Tier::Ultra&&self.auto_top()!=Tier::Ultra{Tier::High}else{tier};
            self.preflight_probe_extent(tier.settings().probe)?;
            // Pay the bounded preference candidate before Session::select clones it.
            let request_cpu=self.streaming.as_ref().context("Auto Source Cache unavailable")?.cache.reserve_temporary_cpu(REQUEST_BYTES).context("Auto selection CPU credit")?;
            let prefs=self.audio_preferences.graphics();let session=Session::new(prefs,prefs.tier()).map_err(anyhow::Error::msg)?.with_active_images(self.image_quality.half());
            let selection=session.select(prefs,Choice::Auto,self.auto_top()).map_err(anyhow::Error::msg)?;
            let next=selection.session();let inputs=next.effective();self.preflight_manual_population(inputs)?;
            if self.auto_top()==Tier::Ultra{ensure!(self.prepare_probe_kit_owner()?,"actual Auto probe prewarm is preparing");}
            ensure!(self.auto_quality_available(),"complete Source Auto owners are preparing or unsupported");
            if inputs==*self.graphics_settings.inputs(){
                let mut session=next;let receipt=self.audio_preferences.select_auto_session(selection,&mut session);
                self.graphics_settings.read_inputs(Ok(inputs));self.graphics_settings.accepted();self.admit_auto_policy(inputs.tier);return Ok(Some(receipt));
            }
            self.start_auto_quality(inputs,next,Some(selection),Some(request_cpu))?;Ok(None)
        })();
        match result{Ok(receipt)=>receipt,Err(error)=>{self.graphics_settings.refuse(Row::Quality,&error);None}}
    }
    fn admit_auto_policy(&mut self,tier:Tier){
        let top=self.auto_top();let now=self.graphics_settings.automatic.origin.elapsed().as_secs_f64()*1000.;
        let state=&mut self.graphics_settings.automatic;
        let mut policy=state.policy.take().unwrap_or_else(||AutoTier::new(tier,top));policy.enter(tier,now);
        state.policy=Some(policy);state.admitted=Some((self.scene_epoch,self.generation));state.desired=None;
    }
    fn start_auto_quality(&mut self,inputs:Effective,session:Session,selection:Option<Selection>,request_cpu:Option<TemporaryCpu>)->Result<()> {
        ensure!(!self.auto_quality_pending()&&!self.manual_quality_pending(),"one actual graphics candidate");
        self.preflight_probe_extent(inputs.probe)?;
        self.preflight_manual_population(inputs)?;
        let q=self.manual_quality_gpu_request(inputs)?;
        let gpu=self.gpu.as_ref().context("Auto current GPU absent")?;let stream=self.streaming.as_ref().context("Auto Source Cache absent")?;
        ensure!(gpu.target_failed_credit.is_none()&&gpu.aa_failed_credit.is_none()&&stream.shadow_failed_gpu.is_none()
            &&gpu.target_credit.as_ref().is_some_and(|c|c.owns(&stream.cache))&&gpu.auxiliary_credit.as_ref().is_some_and(|c|c.owns(&stream.cache)),"Auto current owners have uncertain acknowledgement");
        let bill=gpu.renderer.owned_quality_invoice(q)?;
        let mut cpu=stream.cache.reserve_temporary_cpu(bill.cpu_bytes.checked_add(if request_cpu.is_some(){0}else{REQUEST_BYTES}).context("Auto CPU request invoice")?).context("complete live Auto CPU credit")?;
        if let Some(mut prepaid)=request_cpu{ensure!(stream.cache.owns_temporary_cpu(&prepaid)&&prepaid.bytes()>=REQUEST_BYTES,"same-cache Auto selection credit");let bytes=prepaid.bytes();prepaid.move_bytes_to(&mut cpu,bytes)?;}
        let auxiliary=stream.cache.reserve_temporary_gpu(bill.quality.auxiliary_gpu_bytes).context("Auto auxiliary/current/Queue overlap")?;
        // Temporary borrowed uniforms retain real funding if their installed
        // Scene/river owner retires while the worker is completing.
        let borrowed=stream.cache.reserve_temporary_gpu(bill.borrowed_gpu_bytes).context("Auto retained grade/river uniform borrow")?;
        let retained=usize::try_from(q.shadows.gpu_allowance_bytes())?;
        let shadow=stream.cache.reserve_temporary_gpu(bill.quality.shadow_gpu_bytes.max(retained.saturating_sub(stream.shadow_gpu.bytes()))).context("Auto current/candidate shadow maps")?;
        let target=crate::native_render_targets::Credit::reserve(&stream.cache,bill.quality.attachments.target)?;
        // Both actual snapshot and actual worker loans exist before any heap
        // recipes/attachments are allocated. The factory checks this SAME Cache.
        let preparation=gpu.renderer.owned_quality_preparation(q,&stream.cache,&cpu,&auxiliary,&borrowed)?;
        let slot=Arc::new(Slot::new(cpu));
        let request=Request{inputs,selection,session,bill,slot:slot.clone(),boundary:auto::Boundary{epoch:self.scene_epoch,device:self.generation,viewport:[gpu.config.width,gpu.config.height]},cancel:false,published:false};
        let loans=Loans{target,shadow,auxiliary,borrowed};
        let runtime=self.runtime.handle().clone();let device=gpu.renderer.device.clone();
        self.runtime.spawn_blocking(move||{
            let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||runtime.block_on(preparation.prepare(&slot.cancel))));
            let result=match result{Ok(result)=>result.map(|p|Finished::Prepared(Box::new(p),loans)),Err(_)=>{device.destroy();Err(anyhow::anyhow!("owned Auto preparation panicked; actual device retired"))}};
            *slot.value.lock().unwrap()=Some(result);
        });
        self.graphics_settings.automatic.request=Some(request);self.graphics_settings.preparing();
        self.sync_view_distance();self.sync_car_probe_interest();
        if self.parking.live.is_some() && self.parking_requested() && !self.settings_panel.is_open()
            && let Some(stream) = &mut self.streaming {
            stream.view_distance.offer_parking_turn(Instant::now());
        }
        Ok(())
    }
    // A paused or scripted frame may be captured before the next redraw.
    // Re-admit only the accepted settings once all new device owners exist.
    // Do not drain timings, change tiers or start a pending transaction here.
    pub(crate) fn admit_ready_auto_policy(&mut self) -> bool {
        if self.audio_preferences.graphics().choice != Choice::Auto {
            return false;
        }
        if self.graphics_settings.automatic.admitted == Some((self.scene_epoch, self.generation)) {
            return true;
        }
        if self.exit_requested || self.cold_startup.is_some() || self.manual_quality_pending()
            || self.auto_quality_pending() || self.graphics_settings.automatic.resize
            || !self.auto_quality_available()
        {
            return false;
        }
        let inputs = *self.graphics_settings.inputs();
        if self.audio_preferences.publish_auto_session(inputs, self.image_quality.half()).is_err() {
            return false;
        }
        self.admit_auto_policy(inputs.tier);
        true
    }

    pub(crate) fn poll_auto_quality(&mut self){
        if self.graphics_settings.automatic.hint_visible && self.settings_panel.is_open() {
            if self.graphics_settings.automatic.level && self.gpu.as_ref().is_some_and(|g|!g.software_graphics)
                && self.audio_preferences.graphics().choice!=Choice::Auto {
                self.settings_panel.offer_auto();
            }
            self.graphics_settings.automatic.hint=false;
            self.graphics_settings.automatic.hint_visible=false;
        }
        if self.manual_quality_pending(){return;}
        if let Some(mut request)=self.graphics_settings.automatic.request.take(){
            if request.boundary.check(auto::Boundary{epoch:self.scene_epoch,device:self.generation,viewport:self.gpu.as_ref().map_or([0,0],|g|[g.config.width,g.config.height])},request.cancel).is_err(){request.cancel=true;}
            let ack=request.slot.value.lock().unwrap().as_ref().is_some_and(|r|matches!(r,Ok(Finished::Acknowledged(..))));
            let probe_ready=if request.inputs.probe&&!request.published{match self.car_probe_content_ready_for_auto(){Ok(ready)=>ready,Err(error)=>{request.cancel=true;self.graphics_settings.refuse(Row::Quality,&error);false}}}else{true};
            if !request.cancel&&ack&&(self.preflight_manual_population(request.inputs).is_err()||!probe_ready){
                self.graphics_settings.automatic.request=Some(request);return;
            }
            if request.cancel{request.slot.cancel.store(true,std::sync::atomic::Ordering::Release);}
            // Preparation/binding ACK can complete between ordinary frames.
            // Probe work submitted by the accepted frame must REALLY finish
            // before either current-image binding or pipeline publication.
            // A busy fence keeps the prepared candidate in its same paid slot.
            let result=match request.slot.take_if(|finished|{
                if request.cancel||!matches!(finished,Ok(Finished::Prepared(..)|Finished::Acknowledged(..))){return Ok(true);}
                self.gpu.as_ref().context("Auto GPU retired before current probe fence")?.renderer.car_probe_queue_ready()
            }){Ok(result)=>result,Err(error)=>Some(Err(error))};
            if let Some(result)=result{
                let outcome=(||->Result<Option<Request>>{
                    let finished=result?;
                    if request.cancel{return Ok(None);}
                    match finished{
                        Finished::Prepared(ready,loans)=>{
                            let gpu=self.gpu.as_ref().context("Auto GPU retired")?;
                            let acknowledgement=(*ready).finish(&gpu.renderer)?;
                            let slot=request.slot.clone();let runtime=self.runtime.handle().clone();let device=gpu.renderer.device.clone();self.runtime.spawn_blocking(move||{
                                let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||runtime.block_on(acknowledgement.acknowledge())));
                                let result=match result{Ok(result)=>result.map(|p|Finished::Acknowledged(Box::new(p),loans)),Err(_)=>{device.destroy();Err(anyhow::anyhow!("Auto binding acknowledgement panicked; actual device retired"))}};
                                *slot.value.lock().unwrap()=Some(result);
                            });
                            Ok(Some(request))
                        }
                        Finished::Retired=>Ok(None),
                        Finished::Acknowledged(ready,mut loans)=>{
                            let crowd=self.preflight_manual_population(request.inputs)?;
                            let q=self.manual_quality_gpu_request(request.inputs)?;
                            let resolution=Resolution::new(request.inputs.max_ratio,self.options.dpr)?.with_scale(self.render_percent());
                            let spacing=sop_app::ground_controls::from_effective(&request.inputs)?.spacing();spacing.validate()?;
                            let mut admitted=self.audio_preferences.graphics().clone();
                            if request.selection.is_none(){admitted.admit_auto_session(request.inputs,self.image_quality.half()).map_err(anyhow::Error::msg)?;}
                            ensure!(!request.inputs.probe||self.car_probe_content_ready_for_auto()?,"actual Auto probe donors are preparing");
                            self.stage_light_fx_request(request.inputs.lights)?;
                            let gpu=self.gpu.as_mut().context("Auto GPU retired")?;let stream=self.streaming.as_mut().context("Auto Cache retired")?;
                            ensure!(loans.target.owns(&stream.cache)&&stream.cache.owns_temporary_cpu(&request.slot._cpu)&&stream.cache.owns_temporary_gpu(&loans.shadow)&&stream.cache.owns_temporary_gpu(&loans.auxiliary)&&stream.cache.owns_temporary_gpu(&loans.borrowed),"Auto candidate Cache replaced");
                            gpu.renderer.check_owned_quality(&ready)?;loans.target.prepared(ready.target())?;
                            ensure!(ready.retained_auxiliary_gpu_bytes()?==request.bill.quality.retained_auxiliary_gpu_bytes,"Auto actual auxiliary invoice");
                            // Split only replaced owners, preserving each unchanged
                            // current resource and every old frame's real credit.
                            let retained=usize::try_from(q.shadows.gpu_allowance_bytes())?;
                            let old_shadow_bytes=request.bill.retired_shadow_gpu_bytes;
                            let old_auxiliary_bytes=request.bill.retired_auxiliary_gpu_bytes;
                            ensure!(stream.cache.owns_temporary_gpu(&stream.shadow_gpu)&&gpu.auxiliary_credit.as_ref().unwrap().owns(&stream.cache),"Auto current retirement ledger");
                            let publication=gpu.renderer.owned_quality_publication(*ready)?;
                            let shadow=super::auxiliary::prepare_retirement_transfer(&mut stream.shadow_gpu,&mut loans.shadow,old_shadow_bytes,retained)?;
                            let auxiliary=super::auxiliary::prepare_retirement_transfer(&mut gpu.auxiliary_credit.as_mut().unwrap().gpu,&mut loans.auxiliary,old_auxiliary_bytes,request.bill.quality.retained_auxiliary_gpu_bytes)?;
                            let(next,retirement)=publication.publish();
                            let old_target=gpu.source_target.replace(next);let old_target_credit=gpu.target_credit.replace(loans.target);
                            gpu.resolution=resolution;let old_shadow=shadow.publish();let old_auxiliary=auxiliary.publish();
                            let retired=Retired{_target:old_target,_target_credit:old_target_credit,_shadow:old_shadow,_auxiliary:old_auxiliary,_candidate_shadow:loans.shadow,_candidate_auxiliary:loans.auxiliary,_borrowed:loans.borrowed};
                            let slot=request.slot.clone();let runtime=self.runtime.handle().clone();let device=gpu.renderer.device.clone();
                            self.runtime.spawn_blocking(move||{
                                let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||runtime.block_on(retirement.acknowledge())));
                                let result=match result{Ok(result)=>result,Err(_)=>{device.destroy();Err(anyhow::anyhow!("Auto old-frame retirement panicked; actual device retired"))}};
                                // The actual resources drop before their old receipts;
                                // no draw can still use them past this real fence.
                                drop(retired);*slot.value.lock().unwrap()=Some(result.map(|()|Finished::Retired));
                            });
                            self.commit_quality_population(crowd,request.inputs.traffic);
                            self.post.tier_glow=request.inputs.post;self.post.ao_level=request.inputs.ao;
                            if let Some(selection)=request.selection.take(){let mut session=request.session;self.settings_receipt=Some(self.audio_preferences.select_auto_session(selection,&mut session));}
                            else{self.audio_preferences.publish_auto_session(request.inputs,self.image_quality.half()).expect("exact Auto session preflight");}
                            self.graphics_settings.read_inputs(Ok(request.inputs));self.graphics_settings.accepted();
                            self.admit_auto_policy(request.inputs.tier);
                            self.streaming.as_mut().unwrap().set_ground_spacing((spacing!=sop_world::ground_quality::Spacing::default()).then_some(spacing)).expect("validated Source spacing");
                            self.streaming.as_mut().unwrap().set_roof_clutter(self.options.clutter.unwrap_or(request.inputs.clutter));
                            self.street_lamps.input=None;request.published=true;Ok(Some(request))
                        }
                    }
                })();
                match outcome{Ok(next)=>self.graphics_settings.automatic.request=next,Err(error)=>{
                    self.graphics_settings.refuse(Row::Quality,&error);self.graphics_settings.automatic.desired=None;
                    // A stale/refused private candidate is acknowledged or its
                    // actual device was destroyed by the owned worker first.
                    if let Some(policy)=&mut self.graphics_settings.automatic.policy{let now=self.graphics_settings.automatic.origin.elapsed().as_secs_f64()*1000.;policy.enter(self.audio_preferences.graphics().tier(),now);}
                }}
                self.sync_view_distance();self.sync_car_probe_interest();
            }else{self.graphics_settings.automatic.request=Some(request);}
        }
        if self.auto_quality_pending(){
            // One transition only. Discard its timing events while retaining
            // genuine scalar diagnostics; settle from actual publication,
            // without overflowing a ring or blocking ordinary Source steps.
            let now=self.graphics_settings.automatic.origin.elapsed().as_secs_f64()*1000.;
            if let Some(policy)=&mut self.graphics_settings.automatic.policy{policy.hold(now,auto::SETTLE_MS);}
            if let Some(metrics)=self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()){metrics.drain(|_,_,_|{});}
            if let Some(window)=&self.window{window.request_redraw();}return;
        }
        if self.exit_requested{return;}
        if self.graphics_settings.automatic.resize{self.graphics_settings.automatic.resize=false;if let(Some(gpu),Some(window),Some(stream))=(&mut self.gpu,&self.window,&self.streaming)&&let Err(error)=gpu.resize(window.inner_size(),&self.runtime,Some(&stream.cache),window.scale_factor()){self.graphics_settings.refuse(Row::Quality,&error);}}
        if self.gpu.is_none()&&!self.initializing&&!self.suspended&&self.graphics_settings.automatic.deferred.is_none(){self.initialize();}
        if self.cold_startup.is_some() {return;}
        if self.audio_preferences.graphics().choice!=Choice::Auto{
            let level=self.graphics_settings.inputs().tier!=Tier::Lowest;
            let state=&mut self.graphics_settings.automatic;
            state.admitted=None;
            state.desired=None;
            if self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()).is_some_and(|m|m.take_slow()) {
                let claimed=if level{&mut state.level_claimed}else{&mut state.hint_claimed};
                if !*claimed {
                    *claimed=true;
                    if self.audio_preferences.claim_auto_slow_hint(level) {
                        state.hint=true;
                        state.level=level;
                        state.hint_visible=false;
                    }
                }
            }
            return;
        }
        if !self.admit_ready_auto_policy() { return; }
        let mut state=std::mem::take(&mut self.graphics_settings.automatic);
        if let(Some(metrics),Some(policy))=(self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()),state.policy.as_mut()){
            let ratio=self.gpu.as_ref().map_or(1.,|g|g.device_ratio);let fixed=self.options.dpr;let origin=state.origin;
            let capped=policy.capped();
            metrics.drain(|epoch,at,event|{let now=at.saturating_duration_since(origin).as_secs_f64()*1000.;if state.timing_epoch!=epoch{state.timing_epoch=epoch;policy.hold(now,auto::WARMUP_MS);}
                match event{crate::native_auto_metrics::Event::Work(ms)=>policy.work(ms,now),crate::native_auto_metrics::Event::Frame{interval_ms,busy}=>{if !busy&&let Some(tier)=policy.record(interval_ms,now,|a,b|auto::same_settings(a,b,true,false,ratio,fixed)){state.desired=Some(tier);}}}
            });
            self.statistics.capped_windows(policy.capped().saturating_sub(capped));
            if policy.hint_due()&&!state.hint_claimed{state.hint_claimed=true;if self.audio_preferences.claim_auto_slow_hint(false){state.level=false;state.hint=true;state.hint_visible=false;}}
        }
        let wanted=state.desired;self.graphics_settings.automatic=state;
        if let Some(tier)=wanted&&self.preflight_manual_population(*self.graphics_settings.inputs()).is_ok(){
            let result=(||->Result<()>{let prefs=self.audio_preferences.graphics();let session=Session::new(prefs,prefs.tier()).map_err(anyhow::Error::msg)?.at_auto_tier(tier).map_err(anyhow::Error::msg)?;self.start_auto_quality(session.effective(),session,None,None)})();
            if let Err(error)=result{self.graphics_settings.refuse(Row::Quality,&error);self.graphics_settings.automatic.desired=None;if let Some(policy)=&mut self.graphics_settings.automatic.policy{let now=self.graphics_settings.automatic.origin.elapsed().as_secs_f64()*1000.;policy.enter(self.audio_preferences.graphics().tier(),now);}}
        }
    }
    fn car_probe_content_ready_for_auto(&self)->Result<bool>{
        let Some(point)=self.street_lamps.view.map(|v|v.point)else{return Ok(false);};
        let(Some(gpu),Some(stream))=(&self.gpu,&self.streaming)else{return Ok(false);};
        stream.probe_interest_ready(self.scene_epoch,point,gpu.renderer.car_probe_capture_anchor(),&gpu.renderer)
    }
    pub(crate) fn auto_quality_status(&self)->serde_json::Value{let s=&self.graphics_settings.automatic;serde_json::json!({"enabled":s.admitted==Some((self.scene_epoch,self.generation))&&self.audio_preferences.graphics().choice==Choice::Auto,"pending":s.request.as_ref().is_some_and(|r|!r.published),"retiring_old_frames":s.request.as_ref().is_some_and(|r|r.published),"accepted":self.audio_preferences.graphics().tier(),"requested":s.target().map(|e|e.tier),"top":self.auto_top(),"hint":s.hint,"cpu_header_bytes":CPU_BYTES,"request_cpu_bytes":REQUEST_BYTES,"capped_windows":s.policy.as_ref().map(AutoTier::capped),"stuck_windows":s.policy.as_ref().map(AutoTier::stuck)})}
}
