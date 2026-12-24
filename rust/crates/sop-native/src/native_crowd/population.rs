//! Source's full logical roster and one retained actual scatter choice.
use super::*;
use std::sync::Arc;
use sop_core::crowd::{SpawnAtCursor, SpawnProgress, population::{Action, Pass, Settings}};
pub(super) struct State {
    pub settings: Settings,
    pub wardrobe:Wardrobe,
    pub constructed: usize,
    pub initialized: bool,
    pub pass: Option<Pass>,
    choice: Option<Choice>,
    action:Option<Action>,
    pub needed: Option<[[f64; 2]; 2]>,
    pub wanted: usize,
    pub passes: u64,
    deferred: u64,
    station_recovery_until: u64,
    topology: Option<Arc<crowd::PopulationTopology>>,
}
struct Choice { cursor: SpawnAtCursor, relocate: bool }
type LiveSpot<'a> = (&'a WalkGraph, Option<CityActorId>, crowd::Spot);
impl State {
    pub fn new(settings: Settings) -> Self {
        Self { settings, wardrobe:Default::default(), constructed: 0, initialized: false, pass: None, choice: None, action:None,
            needed: None, wanted: 0, passes: 0, deferred: 0, station_recovery_until: 0, topology: None }
    }
}
impl NativeCrowd {
    /// Reacquire only readiness before the host's sole solve, including retry
    /// after a genuine CPU support owner arrives. No constructor, pose clock,
    /// choices, revision or RNG is advanced by this cache refresh.
    #[cfg(target_arch="wasm32")]
    pub(crate) fn prepare_source_support(&mut self,world:&impl Ground)->Result<(),NetworkError>{
        if self.source_population.is_none(){return Err(NetworkError::Invalid("Source support owner absent"));}
        self.prepared=false;self.prepare_frame(world)
    }
    pub(crate) fn set_source_constructor_topology(&mut self, topology: Arc<crowd::PopulationTopology>) -> Result<(), NetworkError> {
        let state = self.source_population.as_mut().ok_or(NetworkError::Invalid("Source Crowd owner absent"))?;
        if state.constructed != 0 || state.choice.is_some() || state.topology.is_some() {
            return Err(NetworkError::Invalid("Source Crowd constructor already started"));
        }
        state.topology = Some(topology); Ok(())
    }
    pub(crate) fn station_handoff(&mut self, world: &impl Ground) -> Result<(), NetworkError> {
        self.source_empty_scatter(world)?;
        if let Some(state) = self.source_population.as_mut() {
            // Let the normal city-life passes refill the street from resident
            // ground for 30 simulation seconds after a train or metro exit.
            state.station_recovery_until = self.steps.saturating_add(30 * 60);
        }
        Ok(())
    }
    pub(crate) fn source_empty_scatter(&mut self,world:&impl Ground)->Result<(),NetworkError>{let s=self.source_population.as_mut().ok_or(NetworkError::Invalid("Source Crowd owner absent"))?;if s.pass.is_some()||s.choice.is_some()||s.action.is_some(){return Err(NetworkError::Invalid("Source empty scatter phase"));}s.topology=None;s.initialized=true;s.wanted=self.core.people().len();self.prepared=false;self.prepare_frame(world)?;self.refresh(world)?;Ok(())}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn relocating(&self, bounds:[[f64;2];2])->bool{
        self.source_population.as_ref().is_some_and(|s|s.needed==Some(bounds)
            && s.pass.is_some() && s.choice.as_ref().is_some_and(|c|c.relocate))
    }
    pub(crate) fn held_placement(&self, graph: &WalkGraph, bounds: [[f64;2];2]) -> Option<serde_json::Value> {
        let state = self.source_population.as_ref()?;
        if state.needed != Some(bounds) { return None; }
        let choice = state.choice.as_ref()?;
        let (phase, edge, station, retries) = choice.cursor.support_choice()?;
        let at = edge.path().at(station);
        Some(serde_json::json!({
            "phase":phase, "edge":edge.raw().id, "serial":edge.serial().0,
            "station":station, "point":[at.x,at.y], "length":edge.path().length(),
            "owned":graph.owns_edge(edge), "live":graph.edges().iter().any(|e|std::ptr::eq(e.as_ref(),edge)),
            "relocate":choice.relocate, "retries":retries, "work":choice.cursor.work(),
            "constructed":state.constructed, "passes":state.passes
        }))
    }
    pub(crate) fn source_population_status(&self)->Option<serde_json::Value>{self.source_population.as_ref().map(|s|serde_json::json!({"constructor_room":s.settings.room(),"factor":s.settings.factor(),"constructed":s.constructed,"wanted":s.wanted,"initialized":s.initialized,"scatter_passes":s.passes,"ambient_deferred":s.deferred,"scatter_pending":s.pass.is_some()||s.action.is_some()||s.choice.is_some(),"support_region":s.needed,"local_physics_limit":48,"logical_capacity":self.capacity,"namespace_capacity":self.ids.namespace_capacity()}))}
    pub(crate) fn source_wardrobe(&self)->Wardrobe{self.source_population.as_ref().map_or(Default::default(),|s|s.wardrobe)}
    pub(crate) fn source_population_enabled(&self) -> bool { self.source_population.is_some() }
    pub(crate) fn source_scatter_active(&self)->bool { self.source_population.as_ref().is_some_and(|s|s.pass.is_some()||s.action.is_some()) }
    pub(crate) fn source_population_settings(&self)->Option<Settings>{self.source_population.as_ref().map(|s|s.settings)}
    pub(crate) fn preflight_source_factor(&self,factor:f64)->Result<Settings,NetworkError>{
        let s=self.source_population.as_ref().ok_or(NetworkError::Invalid("Source Crowd owner absent"))?;
        if self.fault.is_some() || !self.source_constructors_complete() || !s.initialized || s.pass.is_some() || s.choice.is_some() || s.action.is_some() || s.needed.is_some()
            || self.tours.as_deref().is_some_and(crowd::tours::Tours::pending)
            || self.source_birth_kind().is_some() || self.pending_mission.is_some() || self.ambient_pending.is_some() || self.waiting_spawn.is_some() || self.tram_spawn.is_some() || self.tram_wave.is_some(){return Err(NetworkError::Invalid("Source Crowd density phase held"));}
        s.settings.with_factor(factor).map_err(|_|NetworkError::Invalid("Source Crowd density factor"))
    }
    /// Preflight has proved the same owner at this exclusive paused boundary.
    pub(crate) fn commit_source_factor(&mut self,settings:Settings){
        let s=self.source_population.as_mut().expect("preflight Source Crowd owner");debug_assert_eq!(s.settings.room(),settings.room());s.settings=settings;
    }
    /// Cold constructors own copied logical support, not retained World pages.
    /// Real support is reacquired by the initial scatter and live fixed phases.
    pub(crate) fn source_constructors_complete(&self) -> bool {
        self.source_population.as_ref().is_none_or(|s| s.constructed == s.settings.constructor_count())
    }
    pub(crate) fn source_population_ready(&self) -> bool {
        self.source_population.as_ref().is_none_or(|s| s.initialized && s.pass.is_none() && s.choice.is_none() && s.action.is_none())
    }
    // Only used while constructing a private, unpublished roster. A
    // partial batch refresh may sample old constructor positions, but
    // these walkers must still be relocated before handoff. Incidental
    // overlap with another search cannot pin that page for the whole pass.
    // Keep every visited position (including a suspended choice), plus
    // the actors exempt from relocation, even when held.
    pub(crate) fn scatter_support_positions(&self) -> impl Iterator<Item=[f64;2]> + '_ {
        let prefix = self.source_population.as_ref()
            .filter(|s| !s.initialized)
            .and_then(|s| s.pass.as_ref())
            .and_then(Pass::relocation_prefix)
            .unwrap_or(usize::MAX);
        let mission = self.mission.as_ref().and_then(|m|m.active);
        self.contact_people().enumerate().filter_map(move |(i,(id,p,_))| {
            (i < prefix || p.kept
                || p.state != crowd::State::Walk || Some(id)==mission)
                .then_some([p.x,p.y])
        })
    }
    pub(crate) fn source_support_region(&self) -> Option<[[f64; 2]; 2]> {
        self.source_population.as_ref().and_then(|s| s.needed).or(self.tours_needed)
            .or_else(||self.street_cycles.initial.as_ref()?.pending.as_ref().map(|p|p.bounds()))
    }
    pub(crate) fn make_source_pass(&mut self, graph: &WalkGraph, revision: u64,
        sampler: crowd::population::Sampler, want: usize, only_far: bool, centre: [f64; 2]) -> Result<(), NetworkError> {
        // Destination arrivals can scatter before the ordinary frame sync.
        // Match the sampler's live walk graph before selecting any people.
        // Suspended passes retain their original index and RNG position.
        if !only_far && let Some(state) = self.source_population.as_mut() {
            state.station_recovery_until = 0;
        }
        self.sync_graph(graph, revision)?;
        let pass = Pass::new(graph, &self.core, sampler, want, only_far, centre)?;
        self.begin_source_scatter(pass, want)
    }
    /// Cold Source Crowd constructor BEFORE Traffic/starter/saved-car draws.
    /// A hold retains the original selected edge and private startup RNG cursor.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn construct_source_roster(
        &mut self, graph: &WalkGraph, world: &impl Ground, wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64,
        support: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
        picture: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<bool, NetworkError> {
        let Some(mut state) = self.source_population.take() else { return Ok(true); };
        state.wardrobe=wardrobe;
        let result = (|| {
            while state.constructed < state.settings.constructor_count() {
                if state.choice.is_none() {
                    state.choice = Some(Choice { cursor: self.core.begin_population_constructor_with_topology(graph,
                        state.topology.as_ref().ok_or(NetworkError::Invalid("Source World constructor cohort absent"))?)?, relocate: false });
                }
                if !self.advance_population_choice(&mut state, None, world, world, wardrobe, random, support, picture)? {
                    return Ok(false);
                }
                state.constructed += 1;
            }
            // TypeScript constructs and scatters against the loadNow streets.
            // Retain the same budgeted topology through the initial pass only.
            if std::env::var_os("SOP_INITIAL_STREETS").as_deref() != Some(std::ffi::OsStr::new("1")) {
                state.topology = None;
            }
            Ok(true)
        })();
        self.source_population = Some(state);
        result
    }
    pub(crate) fn begin_source_scatter(&mut self, pass: Pass, wanted: usize) -> Result<(), NetworkError> {
        let state = self.source_population.as_mut().ok_or(NetworkError::Invalid("Source Crowd owner absent"))?;
        if state.pass.is_some() || state.choice.is_some() || state.action.is_some() || state.constructed != state.settings.constructor_count() {
            return Err(NetworkError::Invalid("Source Crowd scatter phase"));
        }
        state.pass = Some(pass); state.wanted = wanted;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance_source_scatter(
        &mut self, graph: &WalkGraph, world: &impl Ground, wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64, offscreen: &mut dyn FnMut([f64; 2]) -> bool,
        support: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
        picture: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<bool, NetworkError> {
        self.advance_scatter_search(graph,world,world,wardrobe,random,offscreen,&mut|b,_|support(b),picture,&|_|false)
    }
    pub(crate) fn advance_scatter_search(
        &mut self, graph:&WalkGraph,world:&impl Ground,search:&impl Ground,wardrobe:Wardrobe,
        random:&mut dyn FnMut()->f64,offscreen:&mut dyn FnMut([f64;2])->bool,
        support:&mut dyn FnMut([[f64;2];2],bool)->bool,picture:&mut dyn FnMut(&Person)->bool,
        attending:&dyn Fn(CityActorId)->bool,
    )->Result<bool,NetworkError>{
        let Some(mut state) = self.source_population.take() else { return Ok(true); };
        let initial = state.topology.clone();
        let mut batch = match &initial {
            Some(initial) => crowd::ScatterBatch::initial(graph, initial),
            None => crowd::ScatterBatch::new(graph),
        };
        // Offscreen maintenance either completes or discards its candidate
        // in this call. The fallback-domain diagnostic explicitly needs the
        // retained cohort, as do the initial and resumable scatter paths.
        let borrow_live = initial.is_none() && state.pass.as_ref().is_some_and(Pass::ambient)
            && !tracing::enabled!(target: "sop_native::people_fallback", tracing::Level::TRACE);
        let mut live: Option<LiveSpot<'_>> = None;
        let result = (|| {
            loop {
                if let Some(remote) = state.choice.as_ref().map(|c| c.relocate)
                    .or_else(|| live.as_ref().map(|(_, actor, _)| actor.is_some())) {
                    let done=if remote {
                        self.advance_population_choice(&mut state,live.take(),world,search,wardrobe,random,&mut|b|support(b,true),picture)?
                    }else{
                        self.advance_population_choice(&mut state,live.take(),world,world,wardrobe,random,&mut|b|support(b,false),picture)?
                    };
                    if !done{return Ok(false)}
                }
                let Some(pass) = state.pass.as_mut() else { return Ok(true); };
                let kept = self.mission.as_ref().and_then(|r| r.active);
                if state.action.is_none() {
                    let mut next = |rng: &mut dyn FnMut() -> f64| {
                        pass.next(&self.core, rng, offscreen, &|id| Some(id) == kept || attending(id))
                    };
                    state.action = Some(if tracing::enabled!(target: "sop_native::people_choices", tracing::Level::TRACE) {
                        let mut draws = Vec::new();
                        let action = next(&mut || {
                            let value = random();
                            draws.push(value.to_bits());
                            value
                        })?;
                        let (kind, actor, spot) = match &action {
                            Action::Relocate(id, spot) => ("move", Some(*id), Some(spot)),
                            Action::Add(spot) => ("add", None, Some(spot)),
                            Action::Retire(id) => ("retire", Some(*id), None),
                            Action::Complete => ("complete", None, None),
                        };
                        let selected = spot.map(|s| (&s.edge.raw().id, s.station.to_bits()));
                        tracing::trace!(target: "sop_native::people_choices", step=self.steps,
                            pass=state.passes, revision=?self.revision, kind, ?actor, ?selected,
                            ?draws, "scatter choice");
                        action
                    } else {
                        next(random)?
                    });
                }
                if let Some(Action::Relocate(_,spot)|Action::Add(spot))=state.action.as_ref(){
                    let p=spot.edge.path().at(spot.station);state.needed=Some([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]);
                }
                match state.action.as_ref().unwrap() {
                    Action::Retire(id) => { if !self.retire(*id) { return Err(NetworkError::Invalid("Source scatter retire full ID")); } }
                    Action::Relocate(id, spot) if borrow_live => live = Some((graph, Some(*id), spot.clone())),
                    Action::Add(spot) if borrow_live => live = Some((graph, None, spot.clone())),
                    Action::Relocate(id, spot) => state.choice = Some(Choice {
                        cursor: batch.begin(&self.core, Some(*id), spot.clone())?, relocate: true }),
                    Action::Add(spot) => state.choice = Some(Choice {
                        cursor: batch.begin(&self.core, None, spot.clone())?, relocate: false }),
                    Action::Complete => {
                        state.action=None; state.pass = None; state.topology = None; state.initialized = true; state.needed = None;
                        state.passes = state.passes.checked_add(1).ok_or(NetworkError::Limit("Source scatter passes"))?;
                        self.prepared = false;
                        self.prepare_frame(search)?;
                        self.refresh(search)?;
                        return Ok(true);
                    }
                }
                state.action=None;
            }
        })();
        self.source_population = Some(state);
        // A scatter may publish several real actors before the NEXT choice
        // waits for Source support. Publish the changed roster's lookup/held/
        // pose caches on that return too, not only on Action::Complete.
        if result.is_ok() && !self.prepared {
            self.prepare_frame(search)?;
            self.refresh(search)?;
        }
        result
    }
    #[allow(clippy::too_many_arguments)]
    fn advance_population_choice(
        &mut self, state: &mut State, live: Option<LiveSpot<'_>>, world: &impl Ground, search:&impl Ground, wardrobe: Wardrobe,
        random: &mut dyn FnMut() -> f64, ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
        picture: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<bool, NetworkError> {
        let relocate = match &live {
            Some((_, actor, _)) => actor.is_some(),
            None => state.choice.as_ref().ok_or(NetworkError::Invalid("Source Crowd chosen cursor absent"))?.relocate,
        };
        let env = NativeEnvironment { ground: search, traffic: None, velocities: None, foreground: None };
        let trace = relocate && state.needed.is_some()
            && tracing::enabled!(target:"sop_native::placement",tracing::Level::TRACE);
        if trace { tracing::trace!(target:"sop_native::placement",bounds=?state.needed,"retry begin"); }
        let fallback = relocate
            && tracing::enabled!(target: "sop_native::people_fallback", tracing::Level::TRACE);
        let ambient = state.pass.as_ref().is_some_and(Pass::ambient);
        let mut accepted_floor = None;
        let advance = |rng: &mut dyn FnMut() -> f64| {
            if ambient {
                let coverage = self.source_coverage()?;
                let mut accept = |p: &Person| {
                    let Some(floor) = super::source_support(world, p, coverage.as_deref())? else {
                        return Ok(false);
                    };
                    if !relocate && !picture(p) { return Ok(false); }
                    accepted_floor = Some(floor);
                    Ok(true)
                };
                if let Some((graph, actor, spot)) = live {
                    return self.core.place_ambient_spot(graph, actor, spot, &env, wardrobe, rng, &mut accept);
                }
                let choice = state.choice.as_mut().expect("checked retained ambient choice");
                return self.core.advance_ambient_cursor(&mut choice.cursor, &env, wardrobe, rng, &mut accept);
            }
            let choice = state.choice.as_mut().expect("checked resumable population choice");
            self.core.advance_spawn_at_cursor(&mut choice.cursor, &env, wardrobe, rng, ready)
        };
        let progress = if fallback || state.pass.is_some()
            && tracing::enabled!(target: "sop_native::people_choices", tracing::Level::TRACE)
        {
            let mut draws = Vec::new();
            let progress = advance(&mut || {
                let value = random();
                draws.push(value.to_bits());
                value
            });
            if fallback && !draws.is_empty() {
                if let Some(choice) = &state.choice
                    && let Some((id, edges)) = choice.cursor.relocation_domain() {
                    // Only PlaceAnywhere consumes draws in a relocation, in
                    // (edge, station) pairs. Replay the reference subtraction
                    // on the held cohort without touching RNG or query state.
                    let total = edges.iter().map(|e| e.path().length()).sum::<f64>();
                    // Read the held cursor, not the current graph. A support
                    // yield can span multiple graph changes. Record the exact
                    // order as consecutive serial runs in bounded chunks.
                    if tracing::enabled!(target: "sop_native::walk_domain", tracing::Level::TRACE) {
                        let mut runs = Vec::with_capacity(64);
                        let mut offset = 0;
                        for span in edges.chunk_by(|a, b| a.serial().0.checked_add(1) == Some(b.serial().0)) {
                            runs.push([span[0].serial().0, span.len() as u64]);
                            offset += span.len();
                            if runs.len() == 64 || offset == edges.len() {
                                tracing::trace!(target: "sop_native::walk_domain",
                                    step=self.steps, pass=state.passes, slot=id.slot(),
                                    generation=id.generation(), offset, ?runs, "walk fallback domain");
                                runs.clear();
                            }
                        }
                    }
                    for pair in draws.chunks_exact(2) {
                        let mut x = f64::from_bits(pair[0]) * total;
                        let ordinal = edges.iter().position(|e| {
                            x -= e.path().length();
                            x < 0.
                        }).unwrap_or(0);
                        if let Some(edge) = edges.get(ordinal) {
                            let station = f64::from_bits(pair[1]) * edge.path().length();
                            let prefix = edges[..ordinal].iter().map(|e| e.path().length()).sum::<f64>();
                            tracing::trace!(target: "sop_native::people_fallback",
                                step=self.steps, pass=state.passes, slot=id.slot(), generation=id.generation(),
                                revision=?self.revision, count=edges.len(), total, ordinal,
                                draw=pair[0], station_draw=pair[1], edge=%edge.raw().id,
                                serial=edge.serial().0, station, prefix, "relocation sample");
                        }
                    }
                    let actual = self.core.people().iter().find(|p| p.id() == id)
                        .filter(|_| choice.cursor.complete()).map(|p| p.person().edge.raw().id.as_str());
                    let held = choice.cursor.support_choice().map(|(phase, e, _, retries)|
                        (phase, e.raw().id.as_str(), retries));
                    tracing::trace!(target: "sop_native::people_fallback",
                        step=self.steps, pass=state.passes, slot=id.slot(), generation=id.generation(),
                        ?actual, ?held, ?progress, "relocation result");
                }
            }
            // Ignore empty polling attempts. Concatenate nonempty chunks up to
            // Ready to compare one choice across different support schedules.
            if !draws.is_empty() || matches!(&progress, Ok(SpawnProgress::Ready)) {
                tracing::trace!(target: "sop_native::people_choices", step=self.steps,
                    pass=state.passes, ?progress, ?draws, "scatter cursor");
            }
            progress
        } else {
            advance(random)
        };
        if trace { tracing::trace!(target:"sop_native::placement","retry end"); }
        if let SpawnProgress::Support(bounds) = progress? {
            // Support yields before the cursor commits a move or a birth.
            // Keep the original actor, discard only this unfinished choice
            // and let a later maintenance pass try again. Never fake a floor.
            if ambient || self.steps < state.station_recovery_until && state.pass.is_some() {
                state.deferred = state.deferred.saturating_add(1);
                state.choice = None;
                state.needed = None;
                return Ok(true);
            }
            state.needed = Some(bounds); return Ok(false);
        }
        if !relocate {
            let p = self.core.pending().ok_or(NetworkError::Invalid("Source Crowd constructed person absent"))?;
            let coverage=self.source_coverage()?;
            // The synchronous Source room constructs logical people without
            // sampling a floor. Scatter/live admission must reacquire it.
            let constructor=state.constructed<state.settings.constructor_count();
            let floor=if ambient { accepted_floor } else if constructor{None}else{super::source_support(world,p,coverage.as_deref())?};
            if !constructor && floor.is_none() && !coverage.as_ref().is_some_and(|c|c.at([p.x,p.y]).is_none()) {
                state.needed=Some([[p.x-8.,p.y-8.],[p.x+8.,p.y+8.]]);return Ok(false);
            }
            let Some(id) = self.core.admit(&self.ids, &mut |p| ambient || picture(p))? else { return Ok(false); };
            self.ambient_actors.push(id);
            let person = self.core.people_mut().last_mut().ok_or(NetworkError::Invalid("Source Crowd publication"))?;
            if person.id() != id { return Err(NetworkError::Invalid("Source Crowd actual publication order")); }
            let held=floor.is_none();
            if let Some(floor)=floor{*person.support_mut()=floor;}else{person.support_mut().height=None;person.support_mut().level=None;}
            self.held[self.core.people().len()-1]=held;
        }
        // Add or relocation changed the same logical owner before a possible
        // later support hold. The next batch publication must rebuild indices
        // and withdraw any stale/unsupported pose through the existing path.
        self.prepared = false;
        state.choice = None; state.needed = None;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Floor;
    impl Ground for Floor {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
    }
    #[test]
    fn maintenance_defers_unloaded_moves_and_births_without_a_region_request() {
        struct Absent;
        impl Ground for Absent {
            fn ready(&self, _:f64, _:f64) -> bool { false }
            fn placement_cell(&self, _:f64, _:f64) -> Option<u8> { None }
            fn height(&self, _:f64, _:f64) -> f64 { panic!("no invented floor") }
            fn solid(&self, _:f64, _:f64) -> bool { true }
        }
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"foot","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,-2],[100,-2]]}
        ])).unwrap()).unwrap();
        let settings = Settings::default();
        let ids = CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let mut c = NativeCrowd::new_source(&graph,ids,8,settings).unwrap();
        let edges = graph.edges();
        c.set_source_constructor_topology(crowd::PopulationTopology::prepare(&graph,edges).unwrap()).unwrap();
        assert!(c.construct_source_roster(&graph,&Floor,Wardrobe::default(),&mut||0.7,&mut |_|true,&mut |_|true).unwrap());
        let sampler = || crowd::population::Sampler::new(&graph,edges,|e|Ok(e.path().length())).unwrap();
        c.make_source_pass(&graph,1,sampler(),1,false,[0.,0.]).unwrap();
        assert!(c.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut||0.7,&mut |_|true,&mut |_|true,&mut |_|true).unwrap());
        let a = &c.core.people()[0];
        let before = (a.id(), a.person().x, a.person().y);
        c.make_source_pass(&graph,1,sampler(),2,true,[500.,0.]).unwrap();
        let mut draws = 0;
        assert!(c.advance_source_scatter(&graph,&Absent,Wardrobe::default(),&mut||{draws+=1;0.3},
            &mut |_|true,&mut |_|panic!("ambient requested a tile"),&mut |_|panic!("unready birth")).unwrap());
        assert!(draws > 0 && draws < 2000);
        assert!(c.source_support_region().is_none() && !c.source_scatter_active());
        assert_eq!(c.core.people().len(),1);
        let a = &c.core.people()[0];
        assert_eq!((a.id(), a.person().x, a.person().y), before);
        assert!(c.core.pending().is_none());
        assert_eq!(c.source_population.as_ref().unwrap().deferred,21);
        c.make_source_pass(&graph,2,sampler(),2,true,[500.,0.]).unwrap();
        assert!(c.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut||0.3,
            &mut |_|true,&mut |_|panic!("whole edge wait"),&mut |_|true).unwrap());
        assert_eq!(c.core.people().len(),2);
        assert_eq!(c.core.people()[0].id(),before.0);
        assert_ne!(c.core.people()[0].person().x,before.1);
        // An ambulance can be responding even when its patient is far outside
        // the view. Neither retire nor move that full ID during maintenance.
        let point = c.core.people()[0].person().x;
        c.make_source_pass(&graph,2,sampler(),1,true,[500.,0.]).unwrap();
        assert!(c.advance_scatter_search(&graph,&Floor,&Floor,Wardrobe::default(),
            &mut ||panic!("protected actor drew a placement"),&mut |_|true,
            &mut |_,_|panic!("protected actor requested terrain"),&mut |_|true,&|id| id==before.0).unwrap());
        assert_eq!(c.core.people().len(),1);
        assert_eq!(c.core.people()[0].id(),before.0);
        assert_eq!(c.core.people()[0].person().x,point);
    }

    #[test]
    fn partial_source_scatter_publishes_full_id_caches_before_next_support_hold() {
        let mut graph=WalkGraph::default();
        let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"foot","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,-2],[100,-2]]}
        ])).unwrap()).unwrap();
        let settings=Settings::default();
        let ids=CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let mut crowd=NativeCrowd::new_source(&graph,ids,8,settings).unwrap();
        let edges=graph.edges();
        crowd.set_source_constructor_topology(crowd::PopulationTopology::prepare(&graph,edges).unwrap()).unwrap();
        assert!(crowd.construct_source_roster(&graph,&Floor,Wardrobe::default(),&mut||0.7,&mut |_|true,&mut |_|true).unwrap());
        assert_eq!(crowd.core.people().len(),settings.constructor_count());
        while let Some(p)=crowd.core.people().first(){let id=p.id();assert!(crowd.retire(id));}
        crowd.source_empty_scatter(&Floor).unwrap();
        let sampler=crowd::population::Sampler::new(&graph,edges,|e|Ok(e.path().length())).unwrap();
        crowd.make_source_pass(&graph,1,sampler,2,false,[0.,0.]).unwrap();
        let offered=Cell::new(false);let draws=Cell::new(0usize);
        let mut random=||{draws.set(draws.get()+1);0.7};
        assert!(!crowd.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut random,&mut |_|true,&mut |_|!offered.get(),&mut |_|{offered.set(true);true}).unwrap());
        assert_eq!(crowd.core.people().len(),1);
        let id=crowd.core.people()[0].id();
        assert_eq!(crowd.contact_people().next().unwrap().0,id);
        let (p,held)=crowd.contact_person(id).expect("new full ID must resolve before next Source support exists");
        assert!(!held&&p.support.height==Some(0.));
        #[cfg(feature="rapier-physics")]
        {
            struct Missing;
            impl Ground for Missing {
                fn height(&self, _:f64, _:f64) -> f64 { panic!("no invented floor") }
                fn solid(&self, _:f64, _:f64) -> bool { false }
                fn ready(&self, _:f64, _:f64) -> bool { false }
            }
            let point = [p.x,p.y];
            let revision = crowd.contact_revision(id);
            let steps = crowd.step_sequence();
            let draws_before = draws.get();
            crowd.prepared = false;
            crowd.prepare_frame(&Missing).unwrap();
            assert!(crowd.contact_person(id).unwrap().1);
            assert!(!crowd.retry_contact_floor(id,point,&Missing).unwrap());
            assert!(crowd.retry_contact_floor(id,[point[0]+1.,point[1]],&Floor).is_err());
            assert!(crowd.contact_person(id).unwrap().1);
            assert!(crowd.retry_contact_floor(id,point,&Floor).unwrap());
            let (same,held) = crowd.contact_person(id).unwrap();
            assert!(!held);
            assert_eq!(same.support.height,Some(0.));
            assert_eq!([same.x,same.y],point);
            assert_eq!(crowd.contact_revision(id),revision);
            assert_eq!(crowd.step_sequence(),steps);
            assert_eq!(draws.get(),draws_before);
        }
        assert_eq!(crowd.poses()[0].id,id);
        assert!(crowd.pre_traffic().iter().any(|p|p.id==id));
        assert!(crowd.source_support_region().is_some());
        let before=draws.get();
        assert!(!crowd.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut random,&mut |_|true,&mut |_|false,&mut |_|true).unwrap());
        assert_eq!(draws.get(),before,"held next choice must not consume new random draws");
        assert!(crowd.contact_person(id).is_some());
        assert!(crowd.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut random,&mut |_|true,&mut |_|true,&mut |_|true).unwrap());
        assert_eq!(crowd.core.people().len(),2);
        for (id,_,_) in crowd.contact_people(){assert!(crowd.contact_person(id).is_some());}
        assert!(crowd.retire(id));assert!(crowd.contact_person(id).is_none());
    }
    #[test]
    fn constructor_positions_do_not_pin_other_walkers_searches() {
        let mut graph=WalkGraph::default();
        let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"foot","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,-2],[100,-2]]}
        ])).unwrap()).unwrap();
        let settings=Settings::default();
        let ids=CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let mut c=NativeCrowd::new_source(&graph,ids,8,settings).unwrap();
        let edges=graph.edges();
        c.set_source_constructor_topology(crowd::PopulationTopology::prepare(&graph,edges).unwrap()).unwrap();
        assert!(c.construct_source_roster(&graph,&Floor,Wardrobe::default(),&mut||0.7,&mut |_|true,&mut |_|true).unwrap());
        let sampler=crowd::population::Sampler::new(&graph,edges,|e|Ok(e.path().length())).unwrap();
        c.make_source_pass(&graph,1,sampler,4,false,[0.,0.]).unwrap();
        assert_eq!(c.scatter_support_positions().count(),0);
        let calls=Cell::new(0);
        let mut random=||{calls.set(calls.get()+1);0.7};
        for _ in 0..2 {
            assert!(!c.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut random,&mut |_|true,&mut |_|false,&mut |_|true).unwrap());
            assert_eq!(c.contact_people().count(),4);
            assert_eq!(c.scatter_support_positions().count(),1);
        }
        let before=calls.get();
        assert!(!c.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut random,&mut |_|true,&mut |_|false,&mut |_|true).unwrap());
        assert_eq!(calls.get(),before);
        assert!(c.advance_source_scatter(&graph,&Floor,Wardrobe::default(),&mut random,&mut |_|true,&mut |_|true,&mut |_|true).unwrap());
        assert_eq!(c.scatter_support_positions().count(),4);
        assert_eq!(c.contact_people().count(),4);
    }

    #[test]
    fn cold_source_room_needs_no_neighbor_floor_and_cannot_publish_unsupported_people() {
        struct Missing;
        impl Ground for Missing {
            fn ready(&self,_:f64,_:f64)->bool {false}
            fn height(&self,_:f64,_:f64)->f64 {panic!("cold constructor must not invent or sample a floor")}
            fn solid(&self,_:f64,_:f64)->bool {true}
        }
        let mut graph=WalkGraph::default();
        let _batch=graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"foot","u":"a","v":"b","hw":"footway","width":4,"pts":[[-400,-480],[-380,-480]]}
        ])).unwrap()).unwrap();
        let settings=Settings::default();let ids=CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let mut crowd=NativeCrowd::new_source(&graph,ids,8,settings).unwrap();
        let path=std::env::var_os("SOP_TEST_UJEZD_DATA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let map=Arc::new(sop_world::MapIndex::decode(&std::fs::read(path.join("index.json")).unwrap()).unwrap());
        let coverage=Arc::new(sop_world::streaming::Coverage::new(&map));
        crowd.set_source_coverage(&coverage,&map).unwrap();
        crowd.set_source_constructor_topology(crowd::PopulationTopology::prepare(&graph,graph.edges()).unwrap()).unwrap();
        let mut draws=0;assert!(crowd.construct_source_roster(&graph,&Missing,Wardrobe::default(),&mut||{draws+=1;0.7},&mut |_|true,&mut |_|true).unwrap());
        assert_eq!(crowd.core.people().len(),2400);assert!(draws>0);
        assert!(crowd.core.people().iter().all(|p|p.person().support.height.is_none()));
        assert!(crowd.source_support_region().is_none(),"no invented neighbor page demand");
        assert!(crowd.construct_source_roster(&graph,&Missing,Wardrobe::default(),&mut||panic!("constructor replay"),&mut |_|true,&mut |_|true).unwrap());
        #[cfg(not(target_arch="wasm32"))]
        assert!(crowd.preflight_source_factor(0.).is_err(),"unpublished initial scatter keeps its actual constructor state");
        crowd.source_empty_scatter(&Missing).unwrap();
        #[cfg(not(target_arch="wasm32"))]
        {let count=crowd.core.people().len();let namespace=crowd.ids.namespace_capacity();let before=draws;
        let next=crowd.preflight_source_factor(0.).unwrap();crowd.commit_source_factor(next);
        assert_eq!(crowd.source_population_settings().unwrap().factor(),0.);assert_eq!(crowd.capacity(),2416);assert_eq!(crowd.core.people().len(),count);assert_eq!(crowd.ids.namespace_capacity(),namespace);assert_eq!(draws,before,"paused scalar commit makes no random draw");}
        assert!(crowd.poses().is_empty());
        let first=crowd.core.people()[0].id();assert!(crowd.contact_person(first).unwrap().1);
        // The SAME logical IDs acquire real support through the ordinary live path.
        // The 2,400 walkers on this 20 m street occupy only a few 128 m boxes.
        struct Decks(Cell<usize>);
        impl Ground for Decks {
            fn height(&self, _: f64, _: f64) -> f64 { 0. }
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn ready_region(&self, _: [[f64; 2]; 2]) -> bool {
                self.0.set(self.0.get() + 1);
                true
            }
            fn level_height(&self, _: f64, _: f64, level: i32) -> f64 {
                if level == 1 { 7. } else { 0. }
            }
        }
        let decks = Decks(Cell::new(0));
        crowd.prepared = false;
        crowd.prepare_frame(&decks).unwrap();
        let checks = decks.0.get();
        assert!((1..=4).contains(&checks), "{checks} region checks");
        crowd.refresh(&decks).unwrap();
        assert_eq!(decks.0.get(), checks * 2, "fresh proof for the next traversal");
        assert_eq!(crowd.poses().len(),2400);assert_eq!(crowd.poses()[0].id,first);
        assert!(crowd.poses().iter().all(|p|!p.held&&p.height==0.));
        assert!(crowd.picture_in_order);
        assert!(crowd.people_dirty);

        let mut walker = crowd.core.people()[0].person().clone();
        let mut floors = FloorPass::new(&decks, Some(&coverage));
        for (level, height) in [(0, 0.), (1, 7.), (0, 0.)] {
            walker.support.hint = Some(sop_core::support::Hint::Number(level));
            let floor = floors.sample(&walker).unwrap().unwrap();
            assert_eq!((floor.level, floor.height), (Some(level), Some(height)));
        }
        assert_eq!(decks.0.get(), checks * 2 + 1);
        // Losing a page immediately holds the occupants, even at unchanged coordinates.
        crowd.prepared = false;
        crowd.prepare_frame(&Missing).unwrap();
        crowd.refresh(&Missing).unwrap();
        assert_eq!(crowd.poses().len(), 2400);
        assert!(crowd.poses().iter().all(|p| p.held && p.height == 0.));
        assert!(crowd.pre_traffic().iter().all(|p| p.vx == 0. && p.vy == 0.));
    }

}
