//! Full Source Crowd composition. Static Footfall is shared by Metro; actors,
//! exact constructor choices and startup RNG remain scene-owned.
use crate::*;
use sop_core::network::{GraphMemory, WalkGraphIdentity};
use std::sync::{Weak, atomic::{AtomicBool, Ordering}};
#[path = "native_crowd_support.rs"]
pub(super) mod support;
#[path = "native_street_cycles.rs"]
pub(super) mod street_cycles;
#[derive(Clone)]
pub(super) struct FieldKey { serial: u64, epoch: u32, map: Weak<sop_world::MapIndex>, graph: WalkGraphIdentity }
struct FieldPending { key: FieldKey, cancel: Arc<AtomicBool> }
#[derive(Default)]
pub(super) struct State {
    pub field: Option<Arc<native_footfall::Prepared>>,
    pending: Option<FieldPending>,
    serial: u64,
    attempt: Option<(u32, usize)>,
    pub error: Option<String>,
    pub wait: Option<&'static str>,
    pub cold: Option<Box<Cold>>,
    support: Option<support::SupportPins>,
    parking_epoch:Option<u32>,
}
pub(super) struct Cold {
    pub epoch: u32,
    pub buses: Option<Box<native_buses::State>>,
    target: [f64; 2],
    kind: native_startup_stock::Kind,
    map: Weak<sop_world::MapIndex>,
    graph: WalkGraphIdentity,
    pub ids: sop_core::city_identity::CityIds,
    pub random: sop_core::random::SessionRandom,
    pub before: u64,
    pub progress: sop_app::progress::Progress,
    pub trams: Option<native_tram_main::Candidate>,
    pub crowd: native_crowd::NativeCrowd,
    people:Option<native_person_contacts::NativePersonContacts>,
    traffic:Option<native_traffic::NativeTraffic>,
    fresh:Option<Box<Fresh>>,
    _memory: GraphMemory,
}
impl Drop for State { fn drop(&mut self) { if let Some(p) = &self.pending { p.cancel.store(true, Ordering::Release); } } }
impl State {
    /// A true fresh held session has no published old population/support owner.
    /// Retain the immutable footfall bank; authenticate late workers by their
    /// original monotonically increasing key rather than resetting its serial.
    pub(super) fn reset_for_fresh(&mut self) {
        if let Some(p)=self.pending.take(){p.cancel.store(true,Ordering::Release);}
        self.cold=None;self.support=None;self.parking_epoch=None;
        self.attempt=None;self.error=None;self.wait=None;
    }
    pub(super) fn begin_parking_support(&mut self,stream:&Streaming,epoch:u32,homes:&[sop_world::streaming::TileId])->Result<()>{
        if self.support.as_ref().is_some_and(|s|s.matches(epoch,stream.index())){self.parking_epoch=Some(epoch);return Ok(());}
        let mut pins=support::SupportPins::new(epoch,stream.index(),stream.navigation.drive.budget())?;
        pins.capture_cohort(&stream.cache,homes)?;self.support=Some(pins);self.parking_epoch=Some(epoch);Ok(())
    }
    pub(super) fn constructing(&self) -> bool { self.cold.as_ref().is_some_and(|c| !c.crowd.source_constructors_complete()) }
    pub(super) fn sync_support(&mut self, stream: &Streaming, epoch: u32,
        candidate: Option<u32>, region: Option<[[f64; 2]; 2]>) -> Result<&[sop_world::streaming::Ticket]> {
        let constructing = self.constructing();
        let Some(pins) = &mut self.support else { return Ok(&[]); };
        let expected = self.cold.as_ref().map(|c| c.epoch).or(self.parking_epoch).or(candidate)
            .or_else(|| pins.published().then_some(epoch));
        anyhow::ensure!(expected.is_some_and(|e| pins.matches(e, stream.index())),
            "Source bootstrap support scene/map lifetime");
        // Constructor membership stays fixed if Graph credit suspends it.
        // Its missing queries are solid; initial scatter requests real support.
        if constructing || self.parking_epoch.is_some() && self.cold.is_none() {
            if let Some(replacement)=stream.crowd_constructor_replacement().filter(|r|pins.tickets().iter().any(|t|*t==r.old()||*t==r.next())){pins.follow_published(&stream.cache,replacement)?;}
            pins.capture(&stream.cache,&stream.coverage,None)?;
            return Ok(pins.tickets());
        }
        if let Some(replacement) = stream.crowd_constructor_replacement().filter(|r|pins.tickets().iter().any(|t|*t==r.old()||*t==r.next())) {
            pins.follow_published(&stream.cache, replacement)?;
        }
        pins.capture(&stream.cache, &stream.coverage, region)?;
        Ok(pins.tickets())
    }
    pub(super) fn publish_support(&mut self, epoch: u32) -> Result<()> {
        if let Some(pins) = &mut self.support { pins.publish(epoch)?; }
        self.parking_epoch=None;
        Ok(())
    }
    pub(super) fn complete_support(&mut self, epoch: u32) {
        if self.support.as_ref().is_some_and(|s| s.completed(epoch)) { self.support = None; }
    }
    pub(super) fn cancel_unpublished(&mut self) {
        self.cold = None;self.parking_epoch=None;
        if self.support.as_ref().is_some_and(|s| !s.published()) { self.support = None; }
    }
}
impl App {
    pub(super) fn source_crowd_status(&self)->serde_json::Value {
        let world=self.mvp.as_ref().map(|m|GroundView::new(&m.world,self.streaming.as_ref()));
        let candidate=self.menu_candidate.as_ref().map(|c|serde_json::json!({"epoch":c.epoch,"written":c.written,"write_started":c.write_started,"population":c.startup_contacts.as_ref().and_then(|v|v.0.source_population_status()),"traffic":c.traffic.as_ref().map(|t|t.population_status(world.as_ref()))}));
        serde_json::json!({"field_ready":self.source_crowd.field.is_some(),"field_bytes":self.source_crowd.field.as_ref().map(|f|f.retained_bytes()),"loading":self.source_crowd.pending.is_some(),"wait":self.source_crowd.wait,"error":self.source_crowd.error,"bootstrap_support":self.source_crowd.support.as_ref().map(|s|s.tickets()),"cold":self.source_crowd.cold.as_ref().map(|c|serde_json::json!({"epoch":c.epoch,"before":c.before,"draws":c.random.draws(),"constructor_tickets":self.source_crowd.support.as_ref().map(|s|s.tickets()),"population":c.crowd.source_population_status(),"traffic":c.fresh.as_ref().map(|f|f.traffic.population_status(world.as_ref()))})),"candidate":candidate})
    }
    pub(super) fn source_crowd_settings(&self) -> sop_core::crowd::population::Settings {
        self.population_quality.crowd
    }
    pub(super) fn fresh_city_ids(&self, budget: &sop_core::network::GraphBudget) -> Result<sop_core::city_identity::CityIds> {
        if self.parking_requested(){return self.parking.primary_ids().cloned().context("parking actual census namespace not prepared");}
        Ok(sop_core::city_identity::CityIds::new_with_crowd_pool(budget, 1024,
            if self.options.crowd && self.options.stream && !self.options.foundation { self.source_crowd_settings().capacity() } else { 0 })?)
    }
    pub(super) fn prepare_source_footfall(&mut self) {
        if !self.options.crowd || !self.options.stream || self.options.foundation { return; }
        let (Some(stream), Some(_)) = (&self.streaming, &self.mvp) else { return; };
        let nav = &stream.navigation;
        if self.source_crowd.field.as_ref().is_some_and(|f| f.owns(stream.index(), &nav.walk)) { return; }
        self.source_crowd.field = None;
        if stream.index().is_source_anywhere(){
            match native_footfall::Prepared::source_anywhere_absent(stream.index().clone(),&nav.walk){
                Ok(field)=>{self.source_crowd.field=Some(Arc::new(field));self.source_crowd.error=None;self.source_crowd.wait=None;},
                Err(error)=>self.source_crowd.error=Some(format!("{error:#}")),
            }
            return;
        }

        if let Some(p) = &self.metro_trip.prepared && p.footfall.owns(stream.index(), &nav.walk) {
            self.source_crowd.field = Some(p.footfall.clone()); return;
        }
        if self.source_crowd.pending.is_some() || self.source_crowd.error.is_some() { return; }
        let stamp = (self.scene_epoch, nav.drive.budget().usage().bytes);
        if self.source_crowd.attempt == Some(stamp) { return; }
        self.source_crowd.attempt = Some(stamp);
        let work = match native_footfall::Work::reserve(stream.index().clone(), &nav.walk, self.scene_epoch) {
            Ok(work) => work,
            Err(error) => {
                if error.chain().any(|e| matches!(e.downcast_ref::<sop_core::network::NetworkError>(),
                    Some(sop_core::network::NetworkError::Limit("retained graph budget")))) {
                    self.source_crowd.wait = Some("actual Footfall worker credit");
                } else { self.source_crowd.error = Some(format!("{error:#}")); }
                return;
            }
        };
        let epoch=work.epoch();
        self.source_crowd.serial = match self.source_crowd.serial.checked_add(1) { Some(s) => s, None => { self.source_crowd.error = Some("Footfall serial exhausted".into()); return; } };
        let key = FieldKey { serial: self.source_crowd.serial, epoch,
            map: Arc::downgrade(stream.index()), graph: nav.walk.identity() };
        self.source_crowd.pending = Some(FieldPending { key: key.clone(), cancel: work.cancel_flag() });
        self.source_crowd.wait = Some("actual Footfall source preparing");
        let path = self.options.data.clone(); let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = async {
                let assets = assets::Assets::new(&path)?;
                let (work, meta, png) = work.fetch(&assets).await?;
                tokio::task::spawn_blocking(move || work.run(meta, png)).await.context("Footfall worker join")
            }.await;
            let _ = proxy.send_event(Event::CrowdFootfallReady(key, result));
        });
    }
    pub(super) fn source_footfall_ready(&mut self, key: FieldKey, result: Result<native_footfall::Finished>) {
        let current = self.source_crowd.pending.as_ref().is_some_and(|p| p.key.serial == key.serial && p.key.epoch == key.epoch);
        if !current { return; }
        self.source_crowd.pending = None;
        let Some(stream) = &self.streaming else { return; };
        if key.map.upgrade().is_none_or(|m| !Arc::ptr_eq(&m, stream.index()))
            || !stream.navigation.walk.owns_identity(&key.graph) { self.source_crowd.attempt = None; return; }
        match result.and_then(|done| done.publish(key.epoch, stream.index(), &stream.navigation.walk)) {
            Ok(field) => { self.source_crowd.field = Some(field); self.source_crowd.error = None; self.source_crowd.wait = None; }
            Err(error) => { self.source_crowd.error = Some(format!("{error:#}")); }
        }
    }
}
impl Cold {
    pub(super) fn stages_buses(&self) -> bool {
        self.kind == native_startup_stock::Kind::FreshFoot
    }
    pub(super) fn support_region(&self)->Option<[[f64;2];2]>{self.fresh.as_ref().and_then(|f|f.traffic.population_support_region()).or_else(||self.crowd.source_support_region())}
    fn matches(&self, stream: &Streaming, epoch: u32, target: [f64; 2], kind: native_startup_stock::Kind) -> bool {
        self.epoch == epoch && self.target == target && self.kind == kind
            && self.map.upgrade().is_some_and(|m| Arc::ptr_eq(&m, stream.index()))
            && stream.navigation.walk.owns_identity(&self.graph)
    }
}
impl App {
    /// Retain the single private constructor stream between Trams and the
    /// starter/saved-car construction, before any Scene/Game fixed credit.
    pub(super) fn poll_source_constructors(&mut self,epoch:u32,target:[f64;2],kind:native_startup_stock::Kind)->Result<bool>{
        match self.poll_source_constructors_inner(epoch,target,kind){Err(e) if credit_wait(&e)=>{self.source_crowd.wait=Some("actual Source constructor Graph credit");Ok(false)},other=>other}
    }
    fn poll_source_constructors_inner(&mut self, epoch: u32, target: [f64; 2], kind: native_startup_stock::Kind) -> Result<bool> {
        if !self.options.crowd { return Ok(true); }
        if let Some(error) = &self.source_crowd.error { anyhow::bail!("Source Footfall: {error}"); }
        if self.source_crowd.field.is_none() { return Ok(false); }
        let (Some(stream), Some(mvp)) = (&self.streaming, &self.mvp) else { return Ok(false); };
        let pictures = self.cycle_visuals.as_ref().map(|v| (&v.assets.figures, v.assets.owns(&mvp.avatar)))
            .or_else(|| self.people_visuals.as_ref().map(|v| (&v.assets.figures, v.assets.owns(&mvp.avatar))));
        let Some((figures, true)) = pictures else { return Ok(false); };
        anyhow::ensure!(figures.owns(&mvp.avatar), "Source Crowd FigureKit model owner");
        let capacity=self.source_crowd_settings().capacity();
        let names=self.cycle_visuals.as_ref().map(|v|v.people_capacity()).or_else(||self.people_visuals.as_ref().map(|v|v.status().capacity)).unwrap_or(0);
        let pictures_ready=self.gpu.as_ref().is_some_and(|g|(g.renderer.source_simple_residency_bytes().is_none()||g.simple_people_credit.is_some())&&g.renderer.simple_people_owns(&mvp.avatar)&&g.renderer.simple_people_status().is_some_and(|s|s.capacity>=capacity+64+2)&&(!self.options.source_atmosphere||g.renderer.umbrella_status().is_some_and(|s|s.capacity>=capacity)));
        if names<capacity||!pictures_ready{self.source_crowd.wait=Some("actual prepaid Source population picture capacity");return Ok(false);}

        // The sole immutable ConstructorGround consumer cannot run until the
        // parking constructors have finished and their real homes are claimed.
        if self.source_crowd.parking_epoch.is_some()&&!self.parking.constructor_support_ready(stream,epoch)?{
            self.source_crowd.wait=Some("actual completed parking constructor support");return Ok(false);
        }

        if self.source_crowd.cold.as_ref().is_some_and(|c| !c.matches(stream, epoch, target, kind)) {
            self.source_crowd.cold = None;
            self.source_crowd.support = None;
        }
        let homes=self.startup_stock.as_ref().context("Source constructor loadNow scope")?.wanted();
        if self.source_crowd.cold.is_none() {
            let memory = stream.navigation.drive.budget().reserve_memory(std::mem::size_of::<Cold>() + 2 * std::mem::size_of::<usize>())?;
            let (_list,edges)=stream.navigation.constructor_walk(homes)?;
            if edges.is_empty() {anyhow::ensure!(!stream.index().is_source_anywhere(),"Source anywhere completed cohort has no walkable edges");return Ok(false);}
            // Source constructs synchronously against this accepted cohort.
            // Missing neighbors are solid, not new asynchronous tile requests.
            let mut support=if self.source_crowd.parking_epoch==Some(epoch){self.source_crowd.support.take().context("parking constructor support owner absent")?}else{support::SupportPins::new(epoch,stream.index(),stream.navigation.drive.budget())?};
            if self.source_crowd.parking_epoch!=Some(epoch){support.capture_cohort(&stream.cache,homes)?;}
            let ids = self.fresh_city_ids(stream.navigation.drive.budget())?;
            let mut random = self.random;
            let before = random.draws();
            let progress = if kind == native_startup_stock::Kind::FreshFoot { self.progress.clone() }
                else { let now = if let Some(ms)=self.options.test_initial_time_ms.or(self.options.profile_population_time_ms) {self.civil_clock.at_millis(ms)?} else {self.civil_clock.now()?}; self.options.launch.resume_base(now, &self.progress)? };
            let trams = self.construct_tram_candidate(epoch, &progress.clock, &mut random)?;
            let mut people=native_person_contacts::NativePersonContacts::new_population(Default::default(),self.source_crowd_settings().capacity(),stream.navigation.drive.budget())?;
            let mut traffic=native_traffic::NativeTraffic::new(&stream.navigation.drive,ids.clone(),Default::default())?;
            self.parking.bind_queries(stream,epoch,&mut traffic,&mut people)?;
            let mut crowd = native_crowd::NativeCrowd::new_source(&stream.navigation.walk, ids.clone(),
                native_crowd::local_capacity(self.options.trams, self.options.fire_brigade), self.source_crowd_settings())?;
            crowd.set_source_coverage(&stream.coverage,stream.index())?;
            crowd.set_source_constructor_topology(sop_core::crowd::PopulationTopology::prepare(&stream.navigation.walk, &edges)?)?;
            self.source_crowd.support = Some(support);
            self.source_crowd.cold = Some(Box::new(Cold { epoch, buses: None, target, kind, map: Arc::downgrade(stream.index()),
                graph: stream.navigation.walk.identity(), ids, random, before, progress, trams, crowd, people:Some(people), traffic:Some(traffic), fresh:None, _memory: memory }));
        }
        let cold = self.source_crowd.cold.as_mut().unwrap();
        anyhow::ensure!(cold.before == self.random.draws(), "Source constructor stream changed while held");
        let world = streaming::ConstructorGrid(stream);
        let season = sop_core::season::Season::at(cold.progress.season_day).context("Source Crowd season")?;
        let wardrobe = sop_core::crowd::Wardrobe { cold: season.cold, warm: season.shares()[1] };
        let was_constructing = !cold.crowd.source_constructors_complete();
        let pins = self.source_crowd.support.as_mut().context("Source constructor cohort owner")?;
        let constructor_world=pins.constructor_ground(&stream.cache,&stream.coverage,&world)?;
        // people.ts constructs against the current grid: absence is solid, not
        // an instruction to load the randomly chosen neighbor's whole page.
        let ready = cold.crowd.construct_source_roster(&stream.navigation.walk, &constructor_world, wardrobe,
            &mut || cold.random.draw(), &mut |_| true,
            &mut |p| p.appearance.look.hex.iter().all(|&v| v <= 0xffffff))?;
        // Initial scatter starts a different, strict support lifetime. Never
        // clear it on later calls through the already-complete constructor.
        if ready && was_constructing { pins.release_constructor_membership(&stream.cache,stream.index(),epoch)?; }
        self.source_crowd.wait = (!ready).then_some("Source Crowd constructor support preparing");
        Ok(ready)
    }
}

// Retain the exact already-ready chosen region before its Source mutation.
// A false readiness result consumes no pin; current payload/ticket validation,
// bounded CPU membership and checked replacement still belong to SupportPins.
fn accepted_region(stream:&Streaming,world:&GroundView<'_>,pins:&mut Option<&mut support::SupportPins>,error:&mut Option<anyhow::Error>,bounds:[[f64;2];2])->bool{
    if error.is_some()||!world.source_crowd_region_ready(bounds){return false;}
    if let Some(pins)=pins.as_deref_mut()&&let Err(cause)=pins.capture(&stream.cache,&stream.coverage,Some(bounds)){*error=Some(cause);return false;}
    true
}
fn credit_wait(error:&anyhow::Error)->bool {error.chain().any(|e|matches!(e.downcast_ref::<sop_core::network::NetworkError>(),Some(sop_core::network::NetworkError::Limit("retained graph budget"))))}
#[allow(clippy::too_many_arguments)]
pub(super) fn scatter(crowd:&mut native_crowd::NativeCrowd,stream:&Streaming,mvp:&Mvp,field:&native_footfall::Prepared,at:[f64;2],centre:[f64;2],radius:f64,only_far:bool,wardrobe:sop_core::crowd::Wardrobe,random:&mut dyn FnMut()->f64,medical:Option<&crate::native_medical::State>)->Result<bool>{
    match scatter_inner(crowd,stream,mvp,field,at,centre,radius,only_far,wardrobe,random,None,medical){Err(e) if credit_wait(&e)=>Ok(false),other=>other}
}
/// Prepare actual Source tile-near weights in their authored occurrence order.
/// Missing metadata and worker credit remain readiness, never an empty sampler.
#[allow(clippy::too_many_arguments)]
fn scatter_inner(crowd:&mut native_crowd::NativeCrowd,stream:&Streaming,mvp:&Mvp,
    field:&native_footfall::Prepared,at:[f64;2],centre:[f64;2],radius:f64,only_far:bool,
    wardrobe:sop_core::crowd::Wardrobe,random:&mut dyn FnMut()->f64,mut pins:Option<&mut support::SupportPins>,medical:Option<&crate::native_medical::State>)->Result<bool> {
    let Some(settings)=crowd.source_population_settings()else{return Ok(true);};
    let world=GroundView::new(&mvp.world,Some(stream));
    if !crowd.source_scatter_active(){
        use crate::native_onfoot_arrival::{Neighbourhood, Scatter};
        let scope = Neighbourhood {
            nav: &stream.navigation, index: stream.index(), coverage: &stream.coverage,
            district: Some(stream),
        };
        let reach = if only_far { 330_f64.min(radius+90.) } else { 330.*0.6 };
        let (sampler, want) = match scope.scatter(field, at, reach, settings)? {
            Scatter::Waiting(_) => return Ok(only_far),
            Scatter::Empty => { crowd.source_empty_scatter(&world)?; return Ok(true); }
            Scatter::Ready(sampler, want) => (sampler, want),
        };
        crowd.make_source_pass(&stream.navigation.walk,stream.navigation.revision(),sampler,want,only_far,at)?;
    }
    if only_far {
        // Live maintenance is synchronous on the resident world. Never ask
        // the private worker or pin an offscreen edge for a future frame.
        return Ok(crowd.advance_scatter_search(&stream.navigation.walk,&world,&world,
            wardrobe, random, &mut |p| (p[0]-centre[0]).hypot(p[1]-centre[1])>radius,
            &mut |_,_|false, &mut |p|p.appearance.look.hex.iter().all(|&v|v<=0xffffff),
            &|id|medical.is_some_and(|m|m.attending(id)))?);
    }
    let mut support_error=None;
    if let Some(pins)=pins.as_deref_mut(){pins.begin_scatter();}
    let ready=if stream.private_search_active(){
        let search=crate::streaming::placement::Search(stream);
        crowd.advance_scatter_search(&stream.navigation.walk,&world,&search,wardrobe,random,
            &mut|p|(p[0]-centre[0]).hypot(p[1]-centre[1])>radius,
            &mut|bounds,relocate|{
                if relocate && support_error.is_none() && search.ready_for(bounds){
                    if let Some(pins)=pins.as_deref_mut() && let Err(e)=pins.capture(&stream.cache,&stream.coverage,Some(bounds)){
                        support_error=Some(e);return false
                    }
                    tracing::debug!(target:"sop_native::scatter",?bounds,"private search");
                    return true
                }
                accepted_region(stream,&world,&mut pins,&mut support_error,bounds)
            },&mut|p|p.appearance.look.hex.iter().all(|&v|v<=0xffffff),&|_|false)?
    }else{
    crowd.advance_source_scatter(&stream.navigation.walk,&world,wardrobe,random,
        &mut|p|(p[0]-centre[0]).hypot(p[1]-centre[1])>radius,
        &mut|bounds|accepted_region(stream,&world,&mut pins,&mut support_error,bounds),&mut|p|p.appearance.look.hex.iter().all(|&v|v<=0xffffff))?
    };
    if let Some(error)=support_error{return Err(error);}
    if let Some(pins)=pins {
        pins.finish_scatter_batch(&stream.cache,&stream.coverage,crowd.scatter_support_positions())?;
    }
    Ok(ready)
}
// An initial draw is retained across frames. Waiting on the ordinary kit for
// a truck would hold that draw forever, even after the heavy kit is ready.
pub(super) fn vehicle_ready(mvp: &Mvp, cycle_ready: bool, heavy_ready: bool, need: sop_core::traffic::VehicleNeed) -> bool {
    use sop_core::driving::VehicleKind;
    match need.kind {
        VehicleKind::FourWheel(class) if class.heavy_road() => heavy_ready,
        VehicleKind::FourWheel(class) => mvp.traffic_bodies.as_ref().is_some_and(|b| b.get(class).is_some()),
        VehicleKind::TwoWheel(_) => cycle_ready,
    }
}

#[allow(clippy::too_many_arguments)]
fn bootstrap(crowd:&mut native_crowd::NativeCrowd,traffic:&mut native_traffic::NativeTraffic,
    motion:&mut native_motion::NativeMotion,parking:Option<&native_parking_registry::Registry>,trams:Option<&mut native_tram_main::Candidate>,bus:Option<&mut native_buses::State>,at:[f64;2],game:&Game,progress:&sop_app::progress::Progress,
    random:&mut sop_core::random::SessionRandom,stream:&Streaming,mvp:&Mvp,
    field:&native_footfall::Prepared,signals:&Arc<sop_world::signals::Source>,renderer:&sop_render::Renderer,
    cycle_ready:bool,heavy_ready:bool,traffic_requested:bool,traffic_factor:f64,stop_waiting:bool,buses:bool,centre:[f64;2],radius:f64,mut pins:Option<&mut support::SupportPins>)->Result<bool> {
    let graph=&stream.navigation.drive;let world=GroundView::new(&mvp.world,Some(stream));
    // Source builds both populations around standAtStart before resume.
    // The prepared save may already refer to a distant point or a car.
    let season=sop_core::season::Season::at(progress.season_day).context("Source initial Crowd season")?;
    let wardrobe=sop_core::crowd::Wardrobe{cold:season.cold,warm:season.shares()[1]};
    if !traffic.initial_complete(){
        anyhow::ensure!(!crowd.source_population_enabled()||pins.is_some(),"Source initial Traffic support owner absent");
        if !renderer.city_cars_ready()||!renderer.simple_people_ready(){return Ok(false);}
        if !traffic.signal_status().requested{traffic.require_signals();}
        if !traffic.signal_status().ready{traffic.install_signals(signals.clone(),stream.index())?;}
        traffic.set_signal_time(progress.clock.t)?;
        if let Some(trams)=trams{trams.initial_traffic(traffic,graph.budget(),at)?;}
        let mut nearby=sop_world::streaming::NearbyTiles::new(128)?;
        let _edges=graph.budget().reserve_memory(graph.budget().limits().candidates*std::mem::size_of::<Arc<sop_core::network::DriveEdge>>()+64)?;
        let edges=match stream.navigation.traffic_edges(&stream.coverage,at,&mut nearby){Ok(e)=>e,Err(sop_core::network::NetworkError::Invalid("traffic graph receipts unavailable"))=>return Ok(false),Err(e)=>return Err(e.into())};
        if buses {
            let Some(bus) = bus else { return Ok(false); };
            let mut error = None;
            let mut support = |bounds| accepted_region(stream, &world, &mut pins, &mut error, bounds);
            let complete = bus.initial_population(traffic, &stream.navigation, &stream.coverage, &world, renderer, &edges, at, &mut || random.draw(), &mut support)?;
            if let Some(error) = error { return Err(error); }
            if !complete {
                return Ok(false);
            }
        }
        let mut offscreen=|x:f64,y:f64|(x-centre[0]).hypot(y-centre[1])>radius;
        let frame=&mut native_traffic::Frame{game,dt:0.,clock:progress.clock.t,density:native_traffic::Density{graphics:if traffic_requested{traffic_factor}else{0.},country:1.,quiet:false},edges:native_traffic::Candidates::Constructor(&edges, at),offscreen:&mut offscreen,profile:native_traffic::Profile::NativeKnownActors};
        let admission=native_traffic::VehicleAdmission{wardrobe,spare_ejections:crowd.shared_rider_admission(stop_waiting,buses,traffic.mounted_riders()+motion.mounted_riders())};
        let mut ready = |need| vehicle_ready(mvp, cycle_ready, heavy_ready, need);
        let mut rng=||random.draw();
        let mut support_error=None;
        let mut support=|bounds|accepted_region(stream,&world,&mut pins,&mut support_error,bounds);
        let readiness=native_traffic::InitialReadiness{admission,ready:&mut ready,support:&mut support};
        if traffic.initialized(){traffic.resume_supported_initial_vehicles(graph,&world,frame,&mut rng,readiness)?;}else{traffic.initialize_supported_vehicles(graph,&world,frame,&mut rng,readiness)?;}
        if let Some(error)=support_error{return Err(error);}
        if !traffic.initial_complete(){return Ok(false);}
    }
    if !crowd.source_population_ready()
        && !scatter_inner(crowd,stream,mvp,field,at,centre,radius,false,wardrobe,&mut||random.draw(),pins.as_deref_mut(),None)? {
        return Ok(false);
    }
    let mut support_error=None;
    street_cycles::advance(crowd,traffic,motion,stream,&world,
        [(!game.driving).then_some(&game.car),None],parking,at,centre,radius,cycle_ready,
        &mut||random.draw(),Some(&mut|bounds| accepted_region(stream,&world,&mut pins,&mut support_error,bounds)))?;
    if let Some(error)=support_error{return Err(error);}
    Ok(crowd.street_cycles.initial_done)
}

struct Fresh {
    game:Game,player:native_player_vehicle::NativePlayerVehicle,
    traffic:native_traffic::NativeTraffic,
    motion:(native_motion::NativeMotion,native_motion_bridge::NativeMotionBridge),
    contacts:native_motion_bridge::cycles::NativeCycleContacts,
    people:native_person_contacts::NativePersonContacts,
    _memory:GraphMemory,
}
impl App {
    pub(super) fn poll_candidate_population(&mut self)->Result<bool>{match self.poll_candidate_population_inner(){Err(e) if credit_wait(&e)=>{self.source_crowd.wait=Some("actual candidate population Graph credit");Ok(false)},other=>other}}
    fn poll_candidate_population_inner(&mut self)->Result<bool>{
        let Some(c)=self.menu_candidate.as_mut()else{return Ok(true);};
        let Some((crowd,_,_))=c.startup_contacts.as_mut()else{return Ok(true);};
        if !crowd.source_population_enabled(){return Ok(true);}
        if self.options.buses { self.bus_service.check_population(self.gpu.as_deref())?; }
        let (Some(stream),Some(mvp),Some(gpu),Some(camera),Some(window),Some(field),Some(signals))=
            (&self.streaming,&self.mvp,&self.gpu,self.camera,&self.window,&self.source_crowd.field,self.traffic_signals.source())else{return Ok(false);};
        let size=window.inner_size();let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,self.overhead_zoom.offscreen_radius(camera.fov,f64::from(size.width.max(1))/f64::from(size.height.max(1)))?);
        let traffic=c.traffic.as_mut().context("Source candidate actual Traffic absent")?;
        let motion=&mut c.motion.as_mut().context("Source candidate actual Motion absent")?.0;
        let random=&mut c.startup_random.as_mut().context("Source candidate RNG absent")?.1;
        bootstrap(crowd,traffic,motion,self.parking.candidate.as_ref().map(|p|&p.registry),c.trams.as_mut(),c.buses.as_deref_mut(),
            self.startup_stock.as_ref().and_then(|stock|stock.foot()).context("initial population pavement")?,c.prepared.game(),c.prepared.progress(),random,stream,mvp,field,signals,&gpu.renderer,
            self.cycle_visuals.is_some()&&native_cycle_view::Ready::from_renderer(&gpu.renderer).basic(),self.options.rapier_r2 && self.heavy_roads.ready(&gpu.renderer, &stream.cache),self.options.traffic,self.population_quality.traffic,self.options.stop_waiting,self.options.buses,centre,radius,self.source_crowd.support.as_mut())
    }
    pub(super) fn maybe_commit_source_cold_startup(&mut self,target:[f64;2])->Result<()> {
        if self.options.buses && self.source_crowd.cold.is_some() { self.bus_service.check_population(self.gpu.as_deref())?; }
        let Some(mut cold)=self.source_crowd.cold.take()else{return Ok(());};
        let result=(||->Result<bool>{
            let (Some(stream),Some(mvp),Some(gpu),Some(camera),Some(window),Some(field),Some(signals))=
                (&self.streaming,&self.mvp,&self.gpu,self.camera,&self.window,&self.source_crowd.field,self.traffic_signals.source())else{return Ok(false);};
            let world=GroundView::new(&mvp.world,Some(stream));
            if cold.fresh.is_none(){
                let memory=stream.navigation.drive.budget().reserve_memory(std::mem::size_of::<Fresh>()+2*std::mem::size_of::<usize>())?;
                let mut game=Game::default();game.view=self.game.view;
                let stock=self.startup_stock.as_mut().context("Source startup selection absent")?;
                anyhow::ensure!(cold.traffic.is_some()&&cold.people.is_some(),"prepaid Source traffic/contact owners absent");
                let contacts=native_motion_bridge::cycles::NativeCycleContacts::new(stream.navigation.drive.budget())?;

                let mut motion=(native_motion::NativeMotion::with_storage(Default::default(),native_motion::MotionStorage::cache(&stream.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?).map_err(|e|anyhow::anyhow!("Motion: {e:?}"))?,native_motion_bridge::NativeMotionBridge::new(stream.navigation.drive.budget()).map_err(|e|anyhow::anyhow!("Bridge: {e:?}"))?);

                // Every added query/active-owner credit exists before the
                // genuine Hatch and Bike advance this private Source cursor.
                self.parking.initialize_departures(cold.epoch,&mut cold.random)?;
                cold.ids.source_loose_append_room(2)?;
                let mut player=stock.prepare_source(stream.index(),&stream.navigation,(u64::from(self.scene_epoch),target),&mut game,&world,&mut cold.random)?;
                let foot=stock.foot().context("Source foot absent")?;game.walker.x=foot[0];game.walker.y=foot[1];game.walker.h=stock.heading().context("Source heading absent")?;game.refresh_support(&world);
                player.publish_source_original(&mut game,&cold.ids).map_err(|e|anyhow::anyhow!("Source Original membership: {e:?}"))?;
                let starter=native_startup_stock_main::prepare_starter(stock,&stream.navigation,&cold.ids,&world,&mut cold.random)?;
                if let Some(bike)=starter{motion.0.insert_startup_bike(bike,&world).map_err(|r|anyhow::anyhow!("Source startup Bike admission: {:?}",r.error))?;}
                self.parking.omit_startup_overlap(cold.epoch,&player,&game)?;
                cold.fresh=Some(Box::new(Fresh{game,player,traffic:cold.traffic.take().expect("prepaid Traffic owner"),motion,contacts,people:cold.people.take().expect("prepaid contact roster"),_memory:memory}));
            }
            let f=cold.fresh.as_mut().unwrap();let size=window.inner_size();
            let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,self.overhead_zoom.offscreen_radius(camera.fov,f64::from(size.width.max(1))/f64::from(size.height.max(1)))?);
            if !bootstrap(&mut cold.crowd,&mut f.traffic,&mut f.motion.0,self.parking.candidate.as_ref().map(|p|&p.registry),cold.trams.as_mut(),cold.buses.as_deref_mut(),[f.game.walker.x,f.game.walker.y],&f.game,&cold.progress,&mut cold.random,stream,mvp,field,signals,&gpu.renderer,
                self.cycle_visuals.is_some()&&native_cycle_view::Ready::from_renderer(&gpu.renderer).basic(),self.options.rapier_r2 && self.heavy_roads.ready(&gpu.renderer, &stream.cache),self.options.traffic,self.population_quality.traffic,self.options.stop_waiting,self.options.buses,centre,radius,self.source_crowd.support.as_mut())?{return Ok(false);}
            let f=cold.fresh.as_mut().unwrap();
            f.motion.1.refresh_poses_owned_with_cycles(&f.motion.0,&mut f.traffic,&mut f.player.bodies(&mut f.game),&world,&mut f.contacts).map_err(|e|anyhow::anyhow!("Source initial poses: {e:?}"))?;
            Ok(true)
        })();
        match result {
            Ok(true)=>{
                let f=*cold.fresh.take().unwrap();
                let mvp=self.mvp.as_ref().unwrap();
                let poses=presentation::ForegroundPoses::new(mvp,presentation::HatchInput::from_game(&f.game,cold.progress.clock.night()).with_source_paint(f.player.original_paint())?)?;
                let _=poses.avatar_packet(mvp)?;
                if let Some(book)=self.shared_bikes.as_mut(){book.bind_unstarted_city(cold.ids.clone())?;}
                self.game=f.game;self.player_vehicle=f.player;self.city_ids=Some(cold.ids);self.city_traffic=Some(f.traffic);self.city_motion=Some(f.motion);
                self.city_crowd=Some(cold.crowd);self.cycle_contacts=Some(f.contacts);self.person_contacts=Some(f.people);self.random=cold.random;self.progress=cold.progress;
                if let Some(owner) = cold.buses { self.bus_service.owner = Some(*owner); }
                self.tram_service.publish_candidate(cold.trams);self.poses=Some(poses);self.startup_stock.as_mut().unwrap().commit();self.cold_startup=None;self.source_crowd.wait=None;
                self.parking.publish(self.scene_epoch,self.city_ids.as_ref().unwrap(),self.streaming.as_mut())?;self.street_lamps.parking_live_epoch(self.scene_epoch);
                self.source_crowd.publish_support(self.scene_epoch)?;Ok(())
            },
            Err(e) if credit_wait(&e)=>{self.source_crowd.cold=Some(cold);self.source_crowd.wait=Some("actual Source initial scene Graph credit");Ok(())},
            other=>{self.source_crowd.cold=Some(cold);other.map(|_|())}
        }
    }
}
