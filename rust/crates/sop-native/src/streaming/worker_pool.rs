//! Bounded source-preparation loans. Required physics and missing Source
//! constructor support precede optional close work; unrelated unconfigured
//! restore searches do not retain an unused capture reservation.
use sop_world::streaming::{Cache, Replacement, TemporaryCpu};
use std::sync::{Arc, Weak};
const PHYSICS_BYTES: usize = sop_world::tile_job::physics_budget::WORKER_BYTES;

/// Serialize enqueue only. A stale first result still has its ordinary
/// completion, and abandoning this future drops the entire paid packet.
pub(crate) async fn in_ticket_order<T>(packet: T, prior: Option<tokio::task::JoinHandle<()>>) -> T {
    if let Some(first) = prior {
        let _ = first.await;
    }
    packet
}

/// A projection task can occupy the second slot on the first frame of a
/// scatter. Recheck both tickets before attaching a later job. No old loan
/// is transferred. The original task owns it through ordered publication.
pub(super) fn late_floor_pair<T>(
    cache: &Cache<T>,
    first: sop_world::streaming::Ticket,
    second: sop_world::streaming::Ticket,
) -> Option<TemporaryCpu> {
    use sop_world::streaming::Readiness;
    use sop_world::tile_job::physics_budget::WorkerBudget::SourceGround;
    if cache.job_limit() < 2 || cache.counts().pending_jobs != 1 {
        return None;
    }
    for (ticket, state) in [(first, Readiness::Loading), (second, Readiness::Queued)] {
        let row = cache.resident(ticket.tile)?;
        if row.ticket != ticket || row.readiness != state || !row.cpu_required()
            || row.gpu_requested() || row.cpu_rejection.is_some() || row.payload.is_some()
        {
            return None;
        }
    }
    cache.reserve_background_cpu(SourceGround.bytes(), 2 * PHYSICS_BYTES)
}

/// Capture the immutable collision source during the original, already
/// scheduled city build. Use the accepted view radius to the closest point
/// on the tile, never its centre or a body or Scene membership rule.
pub(crate) fn near_source(player: [f64; 2], centre: [f64; 2], side: f64, radius: f64) -> bool {
    let edge = |axis: usize| ((player[axis] - centre[axis]).abs() - 0.5 * side).max(0.);
    side > 0. && radius > 0. && player.into_iter().chain(centre).chain([side,radius]).all(f64::is_finite)
        && edge(0).hypot(edge(1)) <= radius
}

/// A moving view already queues streets outside its render radius. Keep
/// their collision input during that same build, at most one tile farther
/// out. This selects no new tickets and cannot enlarge the required set.
pub(crate) fn driving_source_radius(radius: f64, side: f64, driving: bool) -> f64 {
    if driving && radius.is_finite() && radius > 0. && side.is_finite() && side > 0. {
        radius + side.min(radius)
    } else {
        radius
    }
}

/// Startup neighbours may sit diagonally across the next tile. In motion,
/// extend the funded ring along the car's path by up to half a view radius.
/// This hint never changes physics readiness or the queue.
pub(crate) fn journey_source(
    player: [f64; 2],
    centre: [f64; 2],
    side: f64,
    radius: f64,
    startup: bool,
    velocity: Option<[f64; 2]>,
) -> bool {
    if startup {
        let diagonal = side * std::f64::consts::SQRT_2;
        return near_source(player, centre, side, driving_source_radius(radius, diagonal, true));
    }
    let ring = driving_source_radius(radius, side, velocity.is_some());
    if near_source(player, centre, side, ring) {
        return true;
    }
    journey_point(player, side, radius, velocity)
        .is_some_and(|ahead| near_source(ahead, centre, side, ring))
}

/// Use the same short projection for capturing geometry and preparing
/// collision shapes. Neither pass requests a new page for this point.
pub(crate) fn journey_point(
    player: [f64; 2], side: f64, radius: f64, velocity: Option<[f64; 2]>,
) -> Option<[f64; 2]> {
    let [vx, vy] = velocity?;
    let speed = vx.hypot(vy);
    if !speed.is_finite() || speed <= 0. {
        return None;
    }
    let dt = (side.min(0.5 * radius) / speed).min(12.);
    Some([player[0] + vx * dt, player[1] + vy * dt])
}

/// Private parking neighbours can become live pages long before the player
/// needs their colliders. Extend the existing ring only in the departure
/// direction, without requesting another page or increasing the worker loan.
pub(super) fn departure_source(
    player: [f64; 2], centre: [f64; 2], side: f64, radius: f64, heading: f64,
) -> bool {
    let (sin, cos) = heading.sin_cos();
    let lead = side.min(radius);
    let next = [player[0] + cos * lead, player[1] + sin * lead];
    journey_source(next, centre, side, radius, true, None)
}

/// Upgrade only full loans after normal one/two-job admission. Leave the
/// publication and required-job reserves intact even with both jobs live.
/// A short funded retry must keep its own measured recipe.
pub(crate) fn fund_lookahead<T>(
    cache: &Cache<T>,
    permit: &mut TemporaryCpu,
    recipe: &mut sop_world::tile_job::physics_budget::WorkerBudget,
    full: sop_world::tile_job::physics_budget::WorkerBudget,
    opening_support: bool,
) -> bool {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    if !matches!(full, WorkerBudget::Maximum | WorkerBudget::Generated)
        || !(*recipe == full || *recipe == WorkerBudget::SourceGround)
        || !cache.owns_temporary_cpu(permit) || permit.bytes() < recipe.bytes()
    {
        return false;
    }
    let gap = full.bytes().saturating_sub(permit.bytes());
    if cache.cpu_headroom() < 2 * PHYSICS_BYTES + gap {
        // A single, full-size constructor can retain the collision input
        // inside its own upgraded loan. Leave a whole second worker free
        // during the build and two full workers after maximum publication.
        // Partial retries and donors still require the usual reservation.
        use sop_world::tile_job::physics_budget::RETAINED_BYTES;
        if !opening_support || *recipe != WorkerBudget::SourceGround
            || full != WorkerBudget::Generated || permit.bytes() != recipe.bytes()
            || cache.counts().pending_jobs != 1
            || cache.cpu_headroom() < PHYSICS_BYTES + gap
            || cache.cpu_headroom() + permit.bytes() < 2 * PHYSICS_BYTES + RETAINED_BYTES
        {
            return false;
        }
    }
    if gap != 0 {
        let Some(mut loan) = cache.reserve_temporary_cpu(gap) else { return false; };
        if loan.move_bytes_to(permit, gap).is_err() { return false; }
    }
    *recipe = full;
    true
}

/// One full generated worker can seal both render data and collision input.
/// On a small cache, pay the retained output from that same loan after join.
/// Keep room for a maximum-sized follow-up worker even with a 96 MiB page.
/// Never add a job or turn a smaller constructor/retry into a capture.
pub(super) fn prepaid_capture<T>(
    cache: &Cache<T>,
    permit: &TemporaryCpu,
    budget: sop_world::tile_job::physics_budget::WorkerBudget,
) -> bool {
    use sop_world::tile_job::physics_budget::{RETAINED_BYTES, WorkerBudget};
    budget == WorkerBudget::Generated
        && permit.bytes() == budget.bytes()
        && cache.owns_temporary_cpu(permit)
        && cache.counts().pending_jobs == 1
        && cache.cpu_headroom() >= PHYSICS_BYTES + RETAINED_BYTES - budget.bytes()
}

/// An in-flight job owns its independent loan. Preserve a whole worker
/// for publication even when the direct cook has a much smaller exact
/// bound. Never let the second job cross the active preset's target.
#[cfg(feature="rapier-physics")]
pub(super) fn companion_cook<T>(cache: &Cache<T>, target: usize, other: usize) -> usize {
    companion_budget(cache, target, other, PHYSICS_BYTES)
}

#[cfg(feature="rapier-physics")]
fn companion_budget<T>(cache: &Cache<T>, target: usize, other: usize, reserve: usize) -> usize {
    if other != 1 || cache.job_limit() < 2 || cache.counts().pending_jobs != 1 {
        return 0;
    }
    let headroom = cache.cpu_headroom();
    let used = cache.cpu_limit().saturating_sub(headroom);
    headroom.saturating_sub(reserve)
        .min(target.saturating_sub(used))
        .min(PHYSICS_BYTES)
}

/// A city build must still own its current Loading ticket. No reuse of
/// its pin, including while a cancelled completion is in flight.
#[cfg(feature="rapier-physics")]
pub(super) fn city_companion<T>(
    cache: &Cache<T>,
    ticket: sop_world::streaming::Ticket,
    target: usize,
    other: usize,
) -> usize {
    if cache.resident(ticket.tile).is_some_and(|r| {
        r.ticket == ticket && r.readiness == sop_world::streaming::Readiness::Loading
            && r.cpu_rejection.is_none()
    }) {
        // The current city job already owns its worker. Once joined it
        // transfers its result directly or uses an existing retry permit.
        // Leave the entire ordinary publication allowance for fallback,
        // without reserving a third worker while both slots are occupied.
        companion_budget(cache, target, other, sop_world::tile_job::physics_budget::RETAINED_BYTES)
    } else {
        0
    }
}

/// A second ordinary cook owns its entire reservation. Keep two maximum
/// recipes free for publication overlap and the next required physics job.
pub(crate) fn reserve_companion<T>(
    cache: &Cache<T>,
    first: &TemporaryCpu,
    first_budget: sop_world::tile_job::physics_budget::WorkerBudget,
    second: sop_world::tile_job::physics_budget::WorkerBudget,
) -> Option<TemporaryCpu> {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    let full = |b| matches!(b, WorkerBudget::Maximum | WorkerBudget::Generated | WorkerBudget::SourceGround);
    if !full(first_budget) || !full(second) || !cache.owns_temporary_cpu(first)
        || first.bytes() < first_budget.bytes()
    {
        return None;
    }
    cache.reserve_background_cpu(second.bytes(), 2 * PHYSICS_BYTES)
}

/// Only a real retained fixed phase with paused unpublished parking work
/// yields for an actual queued CPU-only prerequisite. This never changes the
/// global constructor/bootstrap policy or selects a different worker recipe.
pub(crate) fn yield_parking_for_cpu_donor<T>(cache:&Cache<T>,held_fixed:bool,paused_parking:bool)->bool{
    held_fixed&&paused_parking&&cache.residents().any(|r|r.cpu_required()&&!r.gpu_requested()&&r.payload.is_none()&&r.readiness==sop_world::streaming::Readiness::Queued)
}

/// A required generated capture may reuse its actual remaining, still-paid
/// worker. Maximum/facade/coupled recipes never acquire a smaller label.
pub(crate) fn required_worker_budget(
    base:sop_world::tile_job::physics_budget::WorkerBudget, bytes:usize,
)->Option<sop_world::tile_job::physics_budget::WorkerBudget>{
    use sop_world::tile_job::physics_budget::WorkerBudget;
    if bytes>=base.bytes(){return Some(base);}
    match base {WorkerBudget::Generated=>WorkerBudget::generated_within(bytes).ok(),_=>None}
}

/// A joined generated worker may be too small to retain both its output and
/// the next minimum worker. Pay the difference from current free bytes only.
/// The caller still checks all staged cooks and the actual replacement.
pub(crate) fn fund_generated_handoff<T>(
    cache: &Cache<T>,
    permit: &mut TemporaryCpu,
    output: usize,
    base: sop_world::tile_job::physics_budget::WorkerBudget,
) -> anyhow::Result<()> {
    use sop_world::tile_job::physics_budget::{GENERATED_MIN_BYTES, WorkerBudget};
    if base != WorkerBudget::Generated {
        return Ok(());
    }
    anyhow::ensure!(cache.owns_temporary_cpu(permit), "foreign joined worker");
    let remaining = permit
        .bytes()
        .checked_sub(output)
        .ok_or_else(|| anyhow::anyhow!("joined worker does not cover retained tile"))?;
    let gap = GENERATED_MIN_BYTES.saturating_sub(remaining);
    if gap != 0
        && let Some(mut extra) = cache.reserve_temporary_cpu(gap)
    {
        extra.move_bytes_to(permit, gap)?;
    }
    Ok(())
}

/// A measured current-ticket retry owns its output AND its worker at once.
/// Only an exclusive idle loan can shrink; active/lent owners never enter here.
pub(crate) struct SourceRetry {
    pub(crate) worker:TemporaryCpu,
    pub(crate) retained:sop_world::streaming::RetainedPermit,
    pub(crate) budget:sop_world::tile_job::physics_budget::WorkerBudget,
}
fn within(budget:sop_world::tile_job::physics_budget::WorkerBudget,bytes:usize)->Option<sop_world::tile_job::physics_budget::WorkerBudget>{
    use sop_world::tile_job::physics_budget::WorkerBudget;
    match budget {
        WorkerBudget::SourceGround=>WorkerBudget::source_ground_within(bytes).ok(),
        WorkerBudget::Generated=>WorkerBudget::generated_within(bytes).ok(),
        _=>None,
    }
}
/// A required unmeasured input may prepare under its actual available loan.
/// Publication still uses the original full worker/output overlap; failure
/// records the actual retained size for the next exact dual-permit retry.
pub(crate) fn reserve_available_worker<T>(cache:&Cache<T>,budget:sop_world::tile_job::physics_budget::WorkerBudget,
    idle:&mut Option<TemporaryCpu>)->Option<(TemporaryCpu,sop_world::tile_job::physics_budget::WorkerBudget)>{
    if idle.as_ref().is_some_and(|p|!cache.owns_temporary_cpu(p)){return None;}
    let available=cache.cpu_headroom().checked_add(idle.as_ref().map_or(0,TemporaryCpu::bytes))?;
    if available>=budget.bytes(){
        if idle.as_ref().is_some_and(|p|p.bytes()<budget.bytes()){drop(idle.take());}
        return idle.take().or_else(||cache.reserve_temporary_cpu(budget.bytes())).map(|p|(p,budget));
    }
    let bytes=available.min(idle.as_ref().map_or(usize::MAX,TemporaryCpu::bytes));
    let bounded=within(budget,bytes)?;
    idle.take().or_else(||cache.reserve_temporary_cpu(bytes)).map(|p|(p,bounded))
}
/// A required ordinary replacement without donor aliases can run the
/// phase-metered SourceGround recipe after retirement has been paid. Only
/// current headroom is available here, never a loan from the old tile.
pub(crate) fn reserve_plain_ground<T>(
    cache: &Cache<T>,
    ticket: sop_world::streaming::Ticket,
    budget: sop_world::tile_job::physics_budget::WorkerBudget,
    donors: usize,
) -> Option<(TemporaryCpu, sop_world::tile_job::physics_budget::WorkerBudget)> {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    if donors != 0 || budget != WorkerBudget::SourceGround {
        return None;
    }
    let resident = cache.resident(ticket.tile)?;
    if resident.ticket != ticket || !resident.required() || resident.payload.is_none() {
        return None;
    }
    reserve_available_worker(cache, budget, &mut None)
}
/// Only after a ground worker has joined, with no cook and its temporary
/// donor pins dropped. Keep the entire output plus the construction floor
/// when available. The old page and retirement record stay separately paid.
pub(crate) fn finish_plain_ground<T>(
    cache: &Cache<T>,
    permit: &mut TemporaryCpu,
    output: usize,
) -> anyhow::Result<()> {
    use sop_world::tile_job::physics_budget::GENERATED_MIN_BYTES;
    anyhow::ensure!(cache.owns_temporary_cpu(permit), "foreign joined ground worker");
    anyhow::ensure!(output <= permit.bytes(), "ground output exceeds paid worker");
    let keep = output.saturating_add(GENERATED_MIN_BYTES);
    if keep < permit.bytes() {
        permit.shrink_to(keep)?;
    }
    Ok(())
}
pub(crate) fn reserve_measured_retry<T>(cache:&Cache<T>,ticket:sop_world::streaming::Ticket,
    budget:sop_world::tile_job::physics_budget::WorkerBudget,idle:&mut Option<TemporaryCpu>)->Option<SourceRetry>{
    let needed=cache.resident(ticket.tile).filter(|r|r.ticket==ticket)?.cpu_rejection?.needed_bytes;
    if idle.as_ref().is_some_and(|p|!cache.owns_temporary_cpu(p)){return None;}
    let bytes=cache.cpu_headroom().checked_add(idle.as_ref().map_or(0,TemporaryCpu::bytes))?.checked_sub(needed)?.min(budget.bytes()).min(idle.as_ref().map_or(usize::MAX,TemporaryCpu::bytes));
    let budget=within(budget,bytes)?;
    let mut worker=idle.take().or_else(||cache.reserve_temporary_cpu(bytes))?;
    // An undersized old idle owner must not be relabelled as a larger recipe.
    if worker.bytes()<bytes{*idle=Some(worker);return None;}
    worker.shrink_to(bytes).expect("validated exclusive idle shrink");
    let Some(retained)=cache.reserve_retained_retry(ticket)else{*idle=Some(worker);return None;};
    Some(SourceRetry{worker,retained,budget})
}

/// Fresh ordinary Source donors retain the entire rendered publication; only
/// their absent IR Collector differs. Refined/cache/country jobs keep the
/// original recipe. TileBytes additionally authenticates these preconditions.
pub(crate) fn source_budget(source_ground:bool,capture:bool,refined:bool,facade_cache:bool,country:bool)->sop_world::tile_job::physics_budget::WorkerBudget {
    use sop_world::tile_job::physics_budget::WorkerBudget;
    if source_ground&&!capture&&!refined&&!facade_cache&&!country {WorkerBudget::SourceGround}
    else {WorkerBudget::for_facade_cache(facade_cache)}
}

#[derive(Default)]
pub(crate) struct SourceWorkerPool {
    idle: Option<Arc<TemporaryCpu>>,
    optional: Weak<TemporaryCpu>,
    required: bool,
    bootstrap: bool,
    busy: bool,
    constructor: bool,
}
impl SourceWorkerPool {
    pub(crate) fn set_constructor(&mut self,required:bool)->bool {
        let changed=self.constructor!=required;self.constructor=required;
        if !self.priority(){self.release_idle();}changed
    }
    pub(crate) fn constructor_only(&self)->bool {self.constructor&&!self.required}
    pub(crate) fn set_phase(&mut self, required: bool, bootstrap: bool, busy: bool) -> bool {
        let changed = self.required != required || self.bootstrap != bootstrap;
        self.required = required;
        self.bootstrap = bootstrap;
        self.busy = busy;
        if !self.priority() {
            self.release_idle();
        }
        changed
    }
    pub(crate) fn priority(&self) -> bool {
        self.required && !self.bootstrap || self.constructor
    }
    /// A completely funded direct worker already occupies the lane that
    /// residency protects. Count only its exclusive, current permit. Keep
    /// room for a maximum recipe and the full retained output after join.
    pub(crate) fn funded_source<T>(&self, cache: &Cache<T>,
        budget: sop_world::tile_job::physics_budget::WorkerBudget) -> bool {
        use sop_world::tile_job::physics_budget::RETAINED_BYTES;
        self.required && !self.bootstrap && !self.lent()
            && self.idle.as_ref().is_some_and(|p| {
                cache.owns_temporary_cpu(p) && p.bytes() >= budget.bytes()
                    && cache.cpu_headroom() >= RETAINED_BYTES + PHYSICS_BYTES.saturating_sub(p.bytes())
            })
    }
    pub(crate) fn lent(&self) -> bool {
        self.idle.as_ref().is_some_and(|p| Arc::strong_count(p) > 1)
    }
    fn release_idle(&mut self) {
        if !self.lent() {
            self.idle = None;
        }
    }
    // A close facade or parked recipe already owns its complete, separate
    // charge and a job slot. A required Scene cook can use the second slot
    // without borrowing from that job. Leave the loan and its cancellation
    // lifetime alone. Unlike an in-flight city job it cannot require a
    // replacement worker at publication.
    #[cfg(feature = "rapier-physics")]
    pub(super) fn required_beside_optional<T>(&self, cache: &Cache<T>, other: usize) -> usize {
        if other != 1 || cache.job_limit() < 2 || cache.counts().pending_jobs != 0
            || self.bootstrap || self.constructor || self.idle.is_some()
            || !self.optional.upgrade().is_some_and(|p| cache.owns_temporary_cpu(&p))
        {
            return 0;
        }
        // The ordinary required path uses the current hard CPU limit.
        // Each cook must still reserve its whole quote from this cache.
        cache.cpu_headroom().min(PHYSICS_BYTES)
    }

    pub(crate) fn optional_jobs(&self) -> usize {
        usize::from(self.optional.strong_count() > 0)
    }
    #[cfg(test)]
    pub(crate) fn restore<T>(&mut self, cache: &Cache<T>, other_busy: bool) {
        self.restore_with_budget(
            cache,
            other_busy,
            sop_world::tile_job::physics_budget::WorkerBudget::Maximum,
        );
    }
    pub(crate) fn restore_with_budget<T>(
        &mut self,
        cache: &Cache<T>,
        other_busy: bool,
        budget: sop_world::tile_job::physics_budget::WorkerBudget,
    ) {
        // A successful required replacement can hand back the SAME permit,
        // already shrunk by its complete retained output. Preserve this real
        // GeneratedWithin loan; dropping it to retry the unavailable full
        // recipe would recreate the first-tick admission deadlock.
        let reusable=self.required&&!self.bootstrap&&matches!(budget,sop_world::tile_job::physics_budget::WorkerBudget::Generated)&&self.idle.as_ref().is_some_and(|p|
            cache.owns_temporary_cpu(p)&&p.bytes()<=budget.bytes()&&required_worker_budget(budget,p.bytes()).is_some());
        // A constructor can leave a smaller SourceGround loan with a live
        // reader. Once exclusive, top it up only if the entire Generated
        // invoice fits. Otherwise retain the paid bounded worker unchanged.
        if reusable && !self.busy && !other_busy && self.optional_jobs() == 0
            && let Some(worker) = self.idle.as_mut().and_then(Arc::get_mut)
            && let Some(gap) = budget.bytes().checked_sub(worker.bytes()).filter(|n| *n > 0)
            && let Some(mut extra) = cache.reserve_temporary_cpu(gap)
        {
            extra.move_bytes_to(worker, gap).expect("same cache and exact generated worker gap");
        }
        if !reusable && self
            .idle
            .as_ref()
            .is_some_and(|p| p.bytes() != budget.bytes())
            && !self.lent()
        {
            self.idle = None;
        }
        if !self.priority() {
            self.release_idle();
            return;
        }
        if self.idle.is_none() && !self.busy && !other_busy && self.optional_jobs() == 0 {
            self.idle = cache.reserve_temporary_cpu(budget.bytes()).map(Arc::new);
        }
    }
    #[cfg(any(feature = "rapier-physics", test))]
    pub(crate) fn credit(&self) -> Option<&Arc<TemporaryCpu>> {
        self.idle.as_ref()
    }
    /// A completed cook can need its own reservation to publish. Drop
    /// only the pool's handle, never the joining owner's paid credit.
    #[cfg(feature = "rapier-physics")]
    pub(super) fn yield_to_finished(&mut self, loan: &Arc<TemporaryCpu>) {
        if self.idle.as_ref().is_some_and(|p| Arc::ptr_eq(p, loan))
            && Arc::strong_count(loan) == 2 && Arc::weak_count(loan) == 0
        {
            self.idle = None;
        }
    }
    pub(crate) fn take(&mut self) -> Option<TemporaryCpu> {
        match Arc::try_unwrap(self.idle.take()?) {
            Ok(permit) => Some(permit),
            Err(lent) => {
                self.idle = Some(lent);
                None
            }
        }
    }
    /// An already joined replacement owns its own worker permit. If an idle
    /// next-worker reservation was restored meanwhile, release that exact
    /// unshared owner before testing whether the next worker can be funded.
    pub(crate) fn replacement_room<T>(&mut self, cache: &Cache<T>, key: &Replacement, bytes: usize, permit: &TemporaryCpu, room: usize) -> bool {
        if cache.replacement_leaves_temporary_room(key, bytes, permit, room) { return true; }
        drop(self.take());
        cache.replacement_leaves_temporary_room(key, bytes, permit, room)
    }
    pub(crate) fn give_back(&mut self, permit: TemporaryCpu) {
        debug_assert!(self.idle.is_none());
        self.idle = Some(Arc::new(permit));
        if !self.priority() {
            self.release_idle();
        }
    }
    /// Ask only after required planning and actual close row/material preflight.
    /// Arc must enter the inner worker AND its completion; Weak retains the
    /// shared slot after an outer task/caller is cancelled or reset.
    pub(crate) fn reserve_optional<T>(
        &mut self,
        cache: &Cache<T>,
        bytes: usize,
    ) -> Option<Arc<TemporaryCpu>> {
        if self.required
            || self.constructor
            || self.bootstrap
            || self.busy
            || self.lent()
            || self.optional_jobs() != 0
            || bytes > PHYSICS_BYTES
        {
            return None;
        }
        self.release_idle();
        let permit = Arc::new(cache.reserve_temporary_cpu(bytes)?);
        self.optional = Arc::downgrade(&permit);
        Some(permit)
    }
    /// One live recipe can share the two-job cache with an already funded
    /// CPU donor or a verified optional driving job. Never borrow the donor's permit or start a second world.
    /// A retired ticket still consumes its slot until the worker joins.
    pub(crate) fn reserve_parking_beside_donor<T>(
        &mut self,
        cache: &Cache<T>,
        donor: sop_world::streaming::Ticket,
        bytes: usize,
        optional: bool,
    ) -> std::result::Result<Arc<TemporaryCpu>, &'static str> {
        let row = cache.resident(donor.tile).ok_or("donor_absent")?;
        if row.ticket != donor { return Err("donor_replaced"); }
        if row.readiness != sop_world::streaming::Readiness::Loading { return Err("donor_not_loading"); }
        let optional=optional && !row.cpu_required() && row.cpu_rejection.is_none();
        if !optional && !row.cpu_required() { return Err("donor_not_cpu"); }
        if row.required() { return Err("donor_required"); }
        if !optional && row.gpu_requested() { return Err("donor_gpu"); }
        if cache.job_limit() < 2 { return Err("job_limit"); }
        if cache.counts().pending_jobs != 1 { return Err("pending_jobs"); }
        if cache.cpu_headroom() < 2 * PHYSICS_BYTES { return Err("donor_headroom"); }
        if self.bootstrap { return Err("bootstrap"); }
        self.fund_parking(cache, bytes)
    }

    /// Caller verifies the one in-flight ticket is an unrelated optional
    /// decoder. Keep both reservations independent through cancellation.
    pub(crate) fn reserve_parking_beside_decode<T>(
        &mut self, cache: &Cache<T>, bytes: usize,
    ) -> std::result::Result<Arc<TemporaryCpu>, &'static str> {
        if self.bootstrap || !self.busy { return Err("decode_phase"); }
        if cache.job_limit() < 2 || cache.counts().pending_jobs != 1 {
            return Err("decode_slots");
        }
        if cache.cpu_headroom() < 2 * PHYSICS_BYTES { return Err("decode_headroom"); }
        self.fund_parking(cache, bytes)
    }

    /// The normal path waits for the single source lane. Startup parking
    /// remains a prerequisite of population construction during bootstrap.
    pub(crate) fn reserve_parking<T>(&mut self, cache: &Cache<T>, bytes: usize) -> std::result::Result<Arc<TemporaryCpu>, &'static str> {
        if self.busy { return Err("pool_busy"); }
        self.fund_parking(cache, bytes)
    }

    fn fund_parking<T>(&mut self, cache: &Cache<T>, bytes: usize) -> std::result::Result<Arc<TemporaryCpu>, &'static str> {
        if self.required { return Err("required"); }
        if self.constructor { return Err("constructor"); }
        if self.lent() { return Err("lent"); }
        if self.optional_jobs() != 0 { return Err("optional"); }
        if bytes > PHYSICS_BYTES { return Err("quote_limit"); }
        self.release_idle();
        let permit = Arc::new(cache.reserve_temporary_cpu(bytes).ok_or("reserve_cpu")?);
        self.optional = Arc::downgrade(&permit);
        Ok(permit)
    }
    pub(super) fn parking_snapshot(&self) -> (bool, bool, bool, bool, usize, usize) {
        (self.busy, self.required, self.constructor, self.bootstrap, self.lent_bytes(), self.optional_jobs())
    }
    pub(crate) fn idle_bytes(&self) -> usize {
        if self.lent() {
            0
        } else {
            self.idle.as_ref().map_or(0, |p| p.bytes())
        }
    }
    pub(crate) fn lent_bytes(&self) -> usize {
        if self.lent() {
            self.idle.as_ref().map_or(0, |p| p.bytes())
        } else {
            0
        }
    }
    pub(crate) fn optional_bytes(&self) -> usize {
        self.optional.upgrade().map_or(0, |p| p.bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Demand, TileId};
    const MIB: usize = 1024 * 1024;
    #[cfg(feature="rapier-physics")]
    #[test]
    fn only_a_joined_worker_can_take_over_its_pool_loan() {
        let cache = Cache::<()>::new(Budget { tiles: 2, jobs: 2, cpu_bytes: 4096, gpu_bytes: 1 }).unwrap();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(true, false, false);
        pool.give_back(cache.reserve_temporary_cpu(4096).unwrap());
        let other = Arc::new(cache.reserve_temporary_cpu(0).unwrap());
        let mut joined = pool.credit().unwrap().clone();
        pool.yield_to_finished(&other);
        assert!(pool.lent());
        let busy = joined.clone();
        pool.yield_to_finished(&joined);
        assert!(pool.lent());
        drop(busy);
        pool.yield_to_finished(&joined);
        assert!(pool.credit().is_none());
        assert_eq!(Arc::get_mut(&mut joined).unwrap().bytes(), 4096);
        assert_eq!(cache.cpu_headroom(), 0);
        drop(joined);
        assert_eq!(cache.cpu_headroom(), 4096);
    }

    #[cfg(feature="rapier-physics")]
    #[test]
    fn direct_cook_requires_a_live_city_job_and_spare_capacity() {
        let cap = PHYSICS_BYTES * 3;
        for jobs in [1, 2] {
            let mut cache = Cache::new(Budget {tiles:2, jobs, cpu_bytes:cap, gpu_bytes:1}).unwrap();
            let demand = Demand { tile:TileId(55,57), priority:0, required:false,
                cpu_required:false, gpu_requested:true };
            cache.reconcile([demand]).unwrap();
            let old = cache.requests()[0];
            let city = cache.reserve_temporary_cpu(PHYSICS_BYTES).unwrap();
            assert_eq!(city_companion(&cache, old, cap, 1), if jobs == 2 { PHYSICS_BYTES } else { 0 });
            assert_eq!(city_companion(&cache, old, cap, 2), 0);
            assert_eq!(city_companion(&cache, old, 0, 1), 0);
            let extra = cache.reserve_temporary_cpu(1).unwrap();
            assert_eq!(companion_cook(&cache, cap, 1), if jobs == 2 { PHYSICS_BYTES - 1 } else { 0 });
            assert_eq!(city_companion(&cache, old, cap, 1), if jobs == 2 { PHYSICS_BYTES } else { 0 });
            drop(extra);
            // A private upgrade still protects a complete worker.
            let busy = cache.reserve_temporary_cpu(115 * MIB).unwrap();
            assert_eq!(companion_cook(&cache, cap, 1), if jobs == 2 { 269 * MIB } else { 0 });
            drop(busy);
            // Wilsonova at step 1554. Even with the city build active,
            // a 57 MiB cook can own its quote and leave the full 96 MiB.
            let available = 445_534_459;
            let load = cache.reserve_temporary_cpu(cache.cpu_headroom() - available).unwrap();
            let retained = sop_world::tile_job::physics_budget::RETAINED_BYTES;
            let quote = 59_672_442;
            assert!(companion_cook(&cache, cap, 1) < quote);
            assert_eq!(city_companion(&cache, old, cap, 1),
                if jobs == 2 { available - retained } else { 0 });
            let limit = cap - available + quote;
            assert_eq!(city_companion(&cache, old, limit - 1, 1),
                if jobs == 2 { quote - 1 } else { 0 });
            let cook = cache.reserve_temporary_cpu(available - retained).unwrap();
            assert_eq!(city_companion(&cache, old, cap, 1), 0);
            let result = cache.reserve_temporary_cpu(retained).unwrap();
            assert_eq!(cache.cpu_headroom(), 0);
            drop((result, cook, load));
            assert!(cache.finish(old, Ok(((), 32))));
            drop(city);
            assert_eq!(city_companion(&cache, old, cap, 1), 0);
            cache.reconcile([]).unwrap();
            cache.reconcile([demand]).unwrap();
            let current = cache.requests()[0];
            assert_ne!(old, current);
            assert_eq!(city_companion(&cache, old, cap, 1), 0);
            assert_eq!(city_companion(&cache, current, cap, 1), if jobs == 2 { PHYSICS_BYTES } else { 0 });
        }
    }

    #[cfg(feature="rapier-physics")]
    #[test]
    fn visual_replacement_cook_preserves_a_worker_and_real_job_ceiling() {
        let cap = PHYSICS_BYTES * 3 + 32;
        for jobs in [1,2] {
            let mut cache = Cache::new(Budget {tiles:2,jobs,cpu_bytes:cap,gpu_bytes:1}).unwrap();
            cache.reconcile([Demand {tile:TileId(55,57),priority:0,required:true,cpu_required:false,gpu_requested:true}]).unwrap();
            let old=cache.requests()[0];
            assert!(cache.finish(old,Ok(((),32))));
            assert!(cache.coarse_ready(old,0));
            let replacement=cache.begin_replacement(old,0).unwrap();
            let visual=cache.reserve_temporary_cpu(PHYSICS_BYTES).unwrap();
            assert_eq!(companion_cook(&cache,cap,1), if jobs == 2 { PHYSICS_BYTES } else { 0 });
            assert_eq!(companion_cook(&cache,cap,2), 0);
            assert_eq!(companion_cook(&cache,0,1), 0);
            let exact = cap - PHYSICS_BYTES;
            assert_eq!(companion_cook(&cache,exact,1), if jobs == 2 { PHYSICS_BYTES } else { 0 });
            assert_eq!(companion_cook(&cache,exact-1,1), if jobs == 2 { PHYSICS_BYTES - 1 } else { 0 });
            // R744 first completed observations had 698.5 and 767.2 MB
            // under the preset target, with over 5 GB of hard headroom.
            for margin in [698_503_568,767_155_819] {
                assert_eq!(companion_cook(&cache,32+PHYSICS_BYTES+margin,1), if jobs == 2 { PHYSICS_BYTES } else { 0 });
            }
            let pin=cache.reserve_temporary_cpu(PHYSICS_BYTES).unwrap();
            assert_eq!(cache.cpu_headroom(),PHYSICS_BYTES);
            assert_eq!(companion_cook(&cache,cap,1), 0);
            cache.cancel_replacement(&replacement);
            drop(visual);
            assert_eq!(cache.counts().cpu_bytes,32+pin.bytes());
            assert_eq!(companion_cook(&cache,cap,1), 0);
        }
    }
    #[test]
    fn resident_support_counts_only_a_fully_paid_exclusive_worker() {
        use sop_world::tile_job::physics_budget::{WorkerBudget, RETAINED_BYTES};
        let budget = Budget { tiles: 2, jobs: 2,
            cpu_bytes: PHYSICS_BYTES + RETAINED_BYTES, gpu_bytes: 1 };
        let cache = Cache::<()>::new(budget).unwrap();
        let other = Cache::<()>::new(budget).unwrap();
        let mut pool = SourceWorkerPool::default();
        let recipe = WorkerBudget::Generated;
        pool.set_phase(true, false, false);
        pool.restore_with_budget(&cache, false, recipe);
        assert!(pool.funded_source(&cache, recipe));
        assert!(!pool.funded_source(&other, recipe));
        assert!(!pool.funded_source(&cache, WorkerBudget::Maximum));
        let loan = pool.credit().unwrap().clone();
        assert!(!pool.funded_source(&cache, recipe));
        drop(loan);
        let excess = cache.reserve_temporary_cpu(1).unwrap();
        assert!(!pool.funded_source(&cache, recipe));
        drop(excess);
        assert!(pool.funded_source(&cache, recipe));
        pool.set_phase(false, false, false);
        assert!(!pool.funded_source(&cache, recipe));
        assert_eq!(cache.counts().cpu_bytes, 0);
    }
    #[test]
    fn companion_needs_two_full_independent_loans_and_preserves_physics_overlap() {
        use sop_world::tile_job::physics_budget::WorkerBudget::*;
        let budget = Budget { tiles: 2, jobs: 2, cpu_bytes: 3 * PHYSICS_BYTES + SourceGround.bytes(), gpu_bytes: 1 };
        let cache = Cache::<()>::new(budget).unwrap();
        let other = Cache::<()>::new(budget).unwrap();
        let first = cache.reserve_temporary_cpu(SourceGround.bytes()).unwrap();
        assert!(reserve_companion(&other, &first, SourceGround, Maximum).is_none());
        assert!(reserve_companion(&cache, &first, Maximum, Maximum).is_none());
        assert!(reserve_companion(&cache, &first, SourceGroundWithin { bytes: first.bytes() }, Maximum).is_none());
        let one = cache.reserve_temporary_cpu(1).unwrap();
        assert!(reserve_companion(&cache, &first, SourceGround, Maximum).is_none());
        drop(one);
        let second = reserve_companion(&cache, &first, SourceGround, Maximum).unwrap();
        assert_eq!(cache.cpu_headroom(), 2 * PHYSICS_BYTES);
        drop(first);
        assert_eq!(cache.cpu_headroom(), budget.cpu_bytes - Maximum.bytes());
        drop(second);
        assert_eq!(cache.cpu_headroom(), budget.cpu_bytes);
    }
    #[test]
    fn late_pair_requires_current_cpu_only_tickets_and_preserves_two_workers() {
        use sop_world::tile_job::physics_budget::WorkerBudget::SourceGround;
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 2 * (PHYSICS_BYTES + SourceGround.bytes()), gpu_bytes: 1,
        }).unwrap();
        let first = Demand { tile: TileId(60, 61), priority: 0, required: false, cpu_required: true, gpu_requested: false };
        let second = Demand { tile: TileId(61, 61), priority: 1, ..first };
        cache.reconcile([first, second]).unwrap();
        let a = cache.reserve_temporary_cpu(SourceGround.bytes()).unwrap();
        let one = cache.requests_admitted(1, |_, _| true)[0];
        let two = cache.resident(second.tile).unwrap().ticket;
        let byte = cache.reserve_temporary_cpu(1).unwrap();
        assert!(late_floor_pair(&cache, one, two).is_none());
        drop(byte);
        let b = late_floor_pair(&cache, one, two).unwrap();
        assert_eq!(cache.cpu_headroom(), 2 * PHYSICS_BYTES);
        drop(b);
        cache.reconcile([first, Demand { gpu_requested:true, ..second }]).unwrap();
        assert!(late_floor_pair(&cache, one, two).is_none());
        cache.reconcile([second]).unwrap();
        assert!(late_floor_pair(&cache, one, two).is_none());
        drop(a);
    }

    #[tokio::test]
    async fn faster_second_tile_cannot_pass_a_retired_first_or_release_its_loan() {
        use sop_world::tile_job::physics_budget::WorkerBudget::Maximum;
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 4 * PHYSICS_BYTES, gpu_bytes: 1,
        }).unwrap();
        let first = Demand { tile: TileId(60, 63), priority: 0, required: true, cpu_required: false, gpu_requested: true };
        let second = Demand { tile: TileId(60, 59), priority: 1, ..first };
        cache.reconcile([second, first]).unwrap();
        let a = cache.reserve_temporary_cpu(Maximum.bytes()).unwrap();
        let b = reserve_companion(&cache, &a, Maximum, Maximum).unwrap();
        let tickets = cache.requests_admitted(0, |_, _| true);
        let (one, two) = (tickets[0], tickets[1]);
        assert_eq!((one.tile, two.tile), (first.tile, second.tile));
        let (tx, rx) = std::sync::mpsc::channel();
        let slow = tx.clone();
        let gate = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let start = gate.clone();
        let prior = tokio::spawn(async move {
            while !start.load(std::sync::atomic::Ordering::Acquire) {
                tokio::task::yield_now().await;
            }
            slow.send((one, a)).unwrap();
        });
        let fast = tokio::spawn(async move {
            tx.send(in_ticket_order((two, b), Some(prior)).await).unwrap();
        });
        tokio::task::yield_now().await;
        assert!(rx.try_recv().is_err());
        assert_eq!(cache.reconcile([second]).unwrap(), vec![one]);
        assert_eq!(cache.cpu_headroom(), 2 * PHYSICS_BYTES);
        gate.store(true, std::sync::atomic::Ordering::Release);
        fast.await.unwrap();
        let (stale, a) = rx.try_recv().unwrap();
        assert_eq!(stale, one);
        assert!(!cache.finish(stale, Ok(((), 1))));
        drop(a);
        assert_eq!(cache.cpu_headroom(), 3 * PHYSICS_BYTES);
        let (current, b) = rx.try_recv().unwrap();
        assert_eq!(current, two);
        assert!(cache.finish(current, Ok(((), 1))));
        drop(b);
        assert_eq!(cache.counts().stale_results, 1);
        assert_eq!(cache.counts().pending_jobs, 0);
        assert_eq!(cache.cpu_headroom(), 4 * PHYSICS_BYTES - 1);
    }
    #[test]
    fn optional_driving_job_requires_current_ticket_and_independent_credit() {
        let tile = TileId(69, 51);
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(false,false,true);
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 3 * PHYSICS_BYTES, gpu_bytes: 1,
        }).unwrap();
        let row = Demand { tile, priority: 2, required: false, cpu_required: false, gpu_requested: true };
        cache.reconcile([row]).unwrap();
        let original = cache.reserve_temporary_cpu(PHYSICS_BYTES).unwrap();
        let ticket = cache.requests()[0];
        assert_eq!(pool.reserve_parking_beside_donor(&cache,ticket,PHYSICS_BYTES,false).err(),Some("donor_not_cpu"));
        cache.reconcile([Demand { required:true, ..row }]).unwrap();
        assert_eq!(pool.reserve_parking_beside_donor(&cache,ticket,PHYSICS_BYTES,true).err(),Some("donor_required"));
        cache.reconcile([row]).unwrap();
        let recipe = pool.reserve_parking_beside_donor(&cache,ticket,PHYSICS_BYTES,true).unwrap();
        assert_eq!(cache.cpu_headroom(),PHYSICS_BYTES);
        cache.reconcile([row,Demand {tile:TileId(70,51),..row}]).unwrap();
        assert!(cache.requests_with_external_jobs(pool.optional_jobs()).is_empty());
        drop(recipe);
        assert_eq!(original.bytes(),PHYSICS_BYTES);
        assert_eq!(cache.requests().len(),1);
        assert_eq!(pool.reserve_parking_beside_donor(&cache,ticket,PHYSICS_BYTES,true).err(),Some("pending_jobs"));
        cache.reconcile([]).unwrap();
        assert!(pool.reserve_parking_beside_donor(&cache,ticket,PHYSICS_BYTES,true).is_err());
    }
    #[test]
    fn parking_beside_decode_respects_pressure_priority_and_cancellation() {
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(false, false, true);
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 3 * PHYSICS_BYTES + 1, gpu_bytes: 1,
        }).unwrap();
        let tile = TileId(55, 59);
        cache.reconcile([Demand { tile, priority: 0, required: false, cpu_required: true, gpu_requested: false }]).unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 1))));
        let decoder = cache.reserve_temporary_cpu(PHYSICS_BYTES).unwrap();
        assert!(pool.reserve_parking_beside_decode(&cache, 1).is_err());
        let job = cache.begin_replacement(ticket, 0).unwrap();
        let pressure = cache.reserve_temporary_cpu(1).unwrap();
        assert_eq!(pool.reserve_parking_beside_decode(&cache, 1).err(), Some("decode_headroom"));
        drop(pressure);
        pool.set_phase(true, false, true);
        assert!(pool.reserve_parking_beside_decode(&cache, 1).is_err());
        pool.set_phase(false, false, true);
        let parking = pool.reserve_parking_beside_decode(&cache, PHYSICS_BYTES).unwrap();
        assert!(pool.reserve_parking_beside_decode(&cache, 1).is_err());
        assert!(cache.cancel_replacement(&job));
        drop(decoder);
        assert_eq!(cache.cpu_headroom(), 2 * PHYSICS_BYTES);
        drop(parking);
        assert_eq!(cache.cpu_headroom(), 3 * PHYSICS_BYTES);
        assert_eq!(pool.optional_jobs(), 0);
    }
    #[test]
    fn live_parking_and_cpu_donor_remain_independently_funded_until_both_join() {
        let tile = TileId(55, 59);
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(false, false, true);
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 3 * PHYSICS_BYTES, gpu_bytes: 1,
        }).unwrap();
        let row = Demand { tile, priority: 0, required: false, cpu_required: true, gpu_requested: false };
        cache.reconcile([row]).unwrap();
        let donor = cache.reserve_temporary_cpu(PHYSICS_BYTES).unwrap();
        let ticket = cache.requests_admitted(0, |_, _| true)[0];
        let denied = |pool: &mut SourceWorkerPool, cache: &Cache<()>, reason: &str| {
            assert_eq!(pool.reserve_parking_beside_donor(cache, ticket, PHYSICS_BYTES, false).err(), Some(reason));
        };
        assert_eq!(pool.reserve_parking(&cache, 1).err(), Some("pool_busy"));
        let pressure = cache.reserve_temporary_cpu(1).unwrap();
        denied(&mut pool, &cache, "donor_headroom");
        drop(pressure);
        for (required, gpu_requested) in [(true, true), (false, true)] {
            cache.reconcile([Demand { required, gpu_requested, ..row }]).unwrap();
            denied(&mut pool, &cache, if required { "donor_required" } else { "donor_gpu" });
        }
        cache.reconcile([row]).unwrap();
        for (required, bootstrap) in [(true, false), (false, true)] {
            pool.set_phase(required, bootstrap, true);
            denied(&mut pool, &cache, if required { "required" } else { "bootstrap" });
        }
        pool.set_phase(false, false, true);
        pool.set_constructor(true);
        denied(&mut pool, &cache, "constructor");
        pool.set_constructor(false);
        let parking = pool.reserve_parking_beside_donor(&cache, ticket, PHYSICS_BYTES, false).unwrap();
        assert_eq!(cache.cpu_headroom(), PHYSICS_BYTES);
        let joined = parking.clone();
        drop(parking);
        denied(&mut pool, &cache, "donor_headroom");
        cache.reconcile([row, Demand { tile: TileId(55, 60), ..row }]).unwrap();
        assert!(cache.requests_admitted(pool.optional_jobs(), |_, _| true).is_empty());
        drop(joined);
        assert_eq!(pool.optional_jobs(), 0);
        assert_eq!(donor.bytes(), PHYSICS_BYTES);
        cache.reconcile([]).unwrap();
        cache.reconcile([row]).unwrap();
        assert!(pool.reserve_parking_beside_donor(&cache, ticket, PHYSICS_BYTES, false).is_err());
        assert!(!cache.finish(ticket, Ok(((), 1))));
        drop(donor);
        assert_eq!(cache.counts().cpu_bytes, 0);
    }
    #[test]
    fn joined_passage_keeps_output_and_independent_donor_credit() {
        use sop_world::tile_job::physics_budget::GENERATED_MIN_BYTES;
        // Custom St. Nicholas and the full-content Metro checkpoint.
        for (loan, output, free) in [(372_655_816, 59_580_235, 128),
                                     (318_767_104, 88_835_860, 23_594_799)] {
            let budget = Budget { tiles: 2, jobs: 1, cpu_bytes: 2048*MIB, gpu_bytes: 1 };
            let cache = Cache::<()>::new(budget).unwrap();
            let owners = cache.reserve_temporary_cpu(cache.cpu_headroom() - loan - free).unwrap();
            let mut worker = cache.reserve_temporary_cpu(loan).unwrap();
            let before = owners.bytes();
            finish_plain_ground(&cache, &mut worker, output).unwrap();
            assert_eq!(owners.bytes(), before);
            assert_eq!(worker.bytes(), output + GENERATED_MIN_BYTES);
            assert_eq!(cache.cpu_headroom(), free + loan - worker.bytes());
            let lamp = cache.reserve_temporary_cpu(169_184).unwrap();
            assert!(cache.owns_temporary_cpu(&lamp));
        }
    }
    #[test]
    fn joined_plain_ground_preserves_output_and_frees_lamp_credit() {
        use sop_world::tile_job::physics_budget::GENERATED_MIN_BYTES;
        let budget = Budget { tiles: 2, jobs: 1, cpu_bytes: 2048*MIB, gpu_bytes: 1 };
        let cache = Cache::<()>::new(budget).unwrap();
        let foreign = Cache::<()>::new(budget).unwrap();
        let held = cache.reserve_temporary_cpu(cache.cpu_headroom()-308_415_672).unwrap();
        let mut worker = cache.reserve_temporary_cpu(308_415_672).unwrap();
        assert!(cache.reserve_temporary_cpu(169_184).is_none());
        assert!(finish_plain_ground(&foreign, &mut worker, 71_255_171).is_err());
        assert!(finish_plain_ground(&cache, &mut worker, 308_415_673).is_err());
        assert_eq!(cache.cpu_headroom(), 0);
        for _ in 0..2 {
            finish_plain_ground(&cache, &mut worker, 71_255_171).unwrap();
            assert_eq!(worker.bytes(), 71_255_171 + GENERATED_MIN_BYTES);
            assert_eq!(cache.cpu_headroom(), 308_415_672-worker.bytes());
        }
        let lamp = cache.reserve_temporary_cpu(169_184).unwrap();
        drop(worker);
        assert_eq!(cache.cpu_headroom(), 308_415_672-169_184);
        drop((lamp, held));
    }
    #[test]
    fn plain_ground_replacement_uses_only_paid_current_headroom() {
        use sop_world::tile_job::physics_budget::{GENERATED_MIN_BYTES, WorkerBudget};
        let mut cache = Cache::new(Budget { tiles: 2, jobs: 1, cpu_bytes: 2048*MIB, gpu_bytes: 1 }).unwrap();
        let tile = TileId(54, 60);
        let mut demand = Demand { tile, priority: 0, required: true, cpu_required: true, gpu_requested: true };
        cache.reconcile([demand]).unwrap();
        let ticket = cache.requests()[0];
        let base = WorkerBudget::SourceGround;
        assert!(reserve_plain_ground(&cache, ticket, base, 0).is_none());
        assert!(cache.finish(ticket, Ok(((), MIB))));
        let held = cache.reserve_temporary_cpu(cache.cpu_headroom()-303_313_688).unwrap();
        let mut stale = ticket;
        stale.generation += 1;
        assert!(reserve_plain_ground(&cache, stale, base, 0).is_none());
        assert!(reserve_plain_ground(&cache, ticket, base, 1).is_none());
        for other in [WorkerBudget::Generated, WorkerBudget::Maximum, WorkerBudget::SourceSupport] {
            assert!(reserve_plain_ground(&cache, ticket, other, 0).is_none());
        }
        let (worker, actual) = reserve_plain_ground(&cache, ticket, base, 0).unwrap();
        assert_eq!(actual, WorkerBudget::source_ground_within(303_313_688).unwrap());
        assert_eq!(worker.bytes(), actual.bytes());
        assert_eq!(cache.cpu_headroom(), 0);
        assert!(cache.owns_temporary_cpu(&worker));
        drop(worker);
        let pressure = cache.reserve_temporary_cpu(cache.cpu_headroom()-GENERATED_MIN_BYTES+1).unwrap();
        assert!(reserve_plain_ground(&cache, ticket, base, 0).is_none());
        assert_eq!(cache.cpu_headroom(), GENERATED_MIN_BYTES-1);
        drop(pressure);
        demand.required = false;
        demand.cpu_required = false;
        cache.reconcile([demand]).unwrap();
        assert!(reserve_plain_ground(&cache, ticket, base, 0).is_none());
        drop(held);
    }
    #[test]
    fn held_fixed_parking_yields_for_cpu_donor_without_refunding_live_owners(){
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let mut cache=Cache::<()>::new(Budget{tiles:2,jobs:1,cpu_bytes:2048*MIB,gpu_bytes:1}).unwrap();let tile=TileId(49,57);
        cache.reconcile([Demand{tile,priority:0,required:false,cpu_required:false,gpu_requested:true}]).unwrap();
        assert!(!yield_parking_for_cpu_donor(&cache,true,true));
        let scene=Arc::new(cache.reserve_temporary_cpu(221_249_536).unwrap());let live_scene=scene.clone();
        let mut pool=SourceWorkerPool::default();pool.set_phase(false,false,false);
        let parking=pool.reserve_parking(&cache,67_271_204).unwrap();
        let other=cache.reserve_temporary_cpu(1_570_712_729-cache.counts().cpu_bytes).unwrap();let before=cache.counts().cpu_bytes;
        assert_eq!(cache.cpu_headroom(),576_770_919);
        cache.reconcile([Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false}]).unwrap();
        assert!(yield_parking_for_cpu_donor(&cache,true,true));assert!(!yield_parking_for_cpu_donor(&cache,false,true));assert!(!yield_parking_for_cpu_donor(&cache,true,false));
        assert!(!pool.priority(),"yield does not relabel the global worker recipe");
        assert!(pool.reserve_optional(&cache,1).is_none());assert_eq!(pool.reserve_parking(&cache, 1).err(), Some("optional"));
        let escaped=parking.clone();drop(parking);assert_eq!(cache.counts().cpu_bytes,before);assert_eq!(pool.optional_jobs(),1);
        drop(escaped);assert_eq!(pool.optional_jobs(),0);
        let mut idle=None;let(worker,recipe)=reserve_available_worker(&cache,WorkerBudget::Generated,&mut idle).expect("original dispatcher funds a real full worker after parking retires");
        assert_eq!(recipe,WorkerBudget::Generated);assert_eq!(worker.bytes(),385_875_968);assert_eq!(live_scene.bytes(),221_249_536);assert_eq!(Arc::strong_count(&live_scene),2);
        let ticket=cache.requests_admitted(0,|_,_|true)[0];assert!(!yield_parking_for_cpu_donor(&cache,true,true),"already running World needs no parking yield");
        assert!(cache.finish(ticket,Ok(((),16_728_261))));assert_eq!(worker.bytes(),385_875_968,"full worker stays paid through complete retained publication");
        assert!(!yield_parking_for_cpu_donor(&cache,true,true));drop(worker);assert_eq!(live_scene.bytes(),221_249_536);
        cache.reconcile([]).unwrap();drop(other);drop(scene);drop(live_scene);assert_eq!(cache.counts().cpu_bytes,0);
    }
    #[test]
    fn cpu_donor_interest_does_not_change_bootstrap_without_a_retained_parking_wait(){
        let mut cache=cache();cache.reconcile([
            Demand{tile:TileId(53,57),priority:0,required:true,cpu_required:true,gpu_requested:true},
            Demand{tile:TileId(49,57),priority:1,required:false,cpu_required:true,gpu_requested:false},
        ]).unwrap();
        assert!(!yield_parking_for_cpu_donor(&cache,false,false));assert!(!yield_parking_for_cpu_donor(&cache,false,true));assert!(!yield_parking_for_cpu_donor(&cache,true,false));assert!(yield_parking_for_cpu_donor(&cache,true,true));
        let mut pool=SourceWorkerPool::default();pool.set_phase(false,true,false);assert!(!pool.priority());assert!(!pool.constructor_only());assert_eq!(pool.idle_bytes(),0);
    }
    #[test]
    fn fresh_home_replacement_charges_the_generated_floor_before_publication() {
        use sop_world::tile_job::physics_budget::{GENERATED_MIN_BYTES, WorkerBudget};
        let mut cache = Cache::new(Budget {
            tiles: 2,
            jobs: 1,
            cpu_bytes: 2048 * MIB,
            gpu_bytes: 1,
        })
        .unwrap();
        let tile = TileId(51, 62);
        cache
            .reconcile([Demand {
                tile,
                priority: 0,
                required: true,
                cpu_required: true,
                gpu_requested: true,
            }])
            .unwrap();
        let old = cache.requests()[0];
        // The size of OLD is deliberately unrelated to the top-up.
        assert!(cache.finish(old, Ok(((), 1))));
        assert!(cache.coarse_ready(old, 0));
        let key = cache.begin_replacement(old, 0).unwrap();
        let mut worker = cache.reserve_temporary_cpu(194_413_090).unwrap();
        let output = 37_798_598;
        let free = 157_339_677;
        let held = cache
            .reserve_temporary_cpu(cache.cpu_headroom() - free)
            .unwrap();
        let gap = GENERATED_MIN_BYTES - (worker.bytes() - output);
        let base = WorkerBudget::Generated;
        assert!(!cache.replacement_leaves_temporary_room(&key, output, &worker, base.bytes()));
        let busy = cache.reserve_temporary_cpu(free - gap + 1).unwrap();
        fund_generated_handoff(&cache, &mut worker, output, base).unwrap();
        assert_eq!(worker.bytes(), 194_413_090);
        assert_eq!(cache.cpu_headroom(), gap - 1);
        drop(busy);
        fund_generated_handoff(&cache, &mut worker, output, WorkerBudget::Maximum).unwrap();
        assert_eq!(cache.cpu_headroom(), free);
        for _ in 0..2 {
            fund_generated_handoff(&cache, &mut worker, output, base).unwrap();
            assert_eq!(cache.cpu_headroom(), free - gap);
            assert_eq!(worker.bytes(), output + GENERATED_MIN_BYTES);
        }
        assert!(cache.replacement_leaves_temporary_room(&key, output, &worker, GENERATED_MIN_BYTES));
        cache
            .prepare_reserved_replacement(&key, output, 0, &mut worker)
            .unwrap()
            .publish(());
        assert_eq!(worker.bytes(), GENERATED_MIN_BYTES);
        assert_eq!(cache.cpu_headroom(), free - gap + 1);
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(true, false, false);
        pool.give_back(worker);
        pool.restore_with_budget(&cache, false, base);
        let next = pool.take().unwrap();
        assert_eq!(next.bytes(), GENERATED_MIN_BYTES);
        assert!(cache.owns_temporary_cpu(&next));
        drop((next, held));
        assert_eq!(cache.counts().cpu_bytes, output);
    }
    #[test]
    fn captured_first_tick_reuses_exact_post_publication_worker_without_refunding_scene(){
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let mut cache=Cache::new(Budget{tiles:2,jobs:1,cpu_bytes:2*1024*MIB,gpu_bytes:1}).unwrap();
        let home=TileId(51,61);cache.reconcile([Demand{tile:home,priority:0,required:true,cpu_required:true,gpu_requested:true}]).unwrap();
        let old=cache.requests()[0];assert!(cache.finish(old,Ok(((),21_127_216))));assert!(cache.coarse_ready(old,0));
        let scene=Arc::new(cache.reserve_temporary_cpu(221_249_536).unwrap());let live_scene=scene.clone();
        let other=cache.reserve_temporary_cpu(2*1024*MIB-298_456-21_127_216-385_875_968-scene.bytes()).unwrap();
        let mut worker=cache.reserve_temporary_cpu(385_875_968).unwrap();
        let key=cache.begin_replacement(old,0).unwrap();
        assert_eq!(cache.cpu_headroom(),298_456);
        assert!(!cache.replacement_leaves_temporary_room(&key,25_736_976,&worker,385_875_968));
        assert_eq!(25_736_976-21_127_216-298_456,4_311_304);
        let retire_bytes=std::mem::size_of::<(sop_world::streaming::TemporaryGpu,TemporaryCpu)>()+6*std::mem::size_of::<Box<dyn FnOnce()+Send>>();
        let retirement=cache.reserve_temporary_cpu(retire_bytes).unwrap();
        let remainder=worker.bytes()-25_736_976;assert_eq!(remainder,360_138_992);
        let actual=required_worker_budget(WorkerBudget::Generated,remainder).unwrap();
        assert_eq!(actual,WorkerBudget::GeneratedWithin{bytes:360_138_992});
        assert!(cache.replacement_leaves_temporary_room(&key,25_736_976,&worker,actual.bytes()));
        cache.prepare_reserved_replacement(&key,25_736_976,0,&mut worker).unwrap().publish(());
        assert_eq!(worker.bytes(),remainder);assert_eq!(cache.cpu_headroom(),21_425_672-retire_bytes);
        let used=cache.counts().cpu_bytes;
        let mut pool=SourceWorkerPool::default();pool.set_phase(true,false,false);pool.give_back(worker);
        pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(),remainder);assert_eq!(cache.counts().cpu_bytes,used);
        let active=pool.credit().unwrap().clone();assert_eq!(pool.lent_bytes(),remainder);
        assert!(pool.take().is_none());assert_eq!(cache.counts().cpu_bytes,used);
        drop(active);let mut worker=pool.take().unwrap();
        assert!(cache.owns_temporary_cpu(&worker));assert_eq!(worker.bytes(),remainder);
        assert_eq!(required_worker_budget(WorkerBudget::Generated,worker.bytes()),Some(actual));
        assert_eq!(scene.bytes(),221_249_536);assert_eq!(live_scene.bytes(),221_249_536);assert_eq!(Arc::strong_count(&scene),2);
        assert!(required_worker_budget(WorkerBudget::Maximum,remainder).is_none());
        assert!(required_worker_budget(WorkerBudget::Generated,176*MIB-1).is_none());
        println!("R248_HANDOFF old=21127216 retained=25736976 worker=385875968 same_permit={remainder} frozen_headroom=298456 retirement_cpu={retire_bytes} next_headroom={}",cache.cpu_headroom());
        // A fresh bounded worker can consume every free byte. Prepay the next
        // actual Queue retirement record from this same exclusive owner while
        // the live Scene remains lent; never depend on a future refund.
        let fill=cache.reserve_temporary_cpu(cache.cpu_headroom()).unwrap();
        let charged=cache.counts().cpu_bytes;
        assert!(cache.reserve_temporary_cpu(retire_bytes).is_none());
        let mut next_record=cache.reserve_temporary_cpu(0).unwrap();
        worker.move_bytes_to(&mut next_record,retire_bytes).unwrap();
        assert_eq!(worker.bytes(),remainder-retire_bytes);
        assert_eq!(next_record.bytes(),retire_bytes);
        assert!(worker.same_cache_as(&next_record));
        assert_eq!(cache.counts().cpu_bytes,charged);
        assert_eq!(live_scene.bytes(),221_249_536);
        assert!(required_worker_budget(WorkerBudget::Generated,worker.bytes()).is_some());
        drop(next_record);drop(fill);
        drop(worker);drop(other);drop(scene);assert_eq!(live_scene.bytes(),221_249_536);drop(live_scene);drop(retirement);
        cache.reconcile([]).unwrap();assert_eq!(cache.counts().cpu_bytes,0);
    }
    #[test]
    fn new_actual_three_pending_invoices_progress_and_restore_after_constructor_retirement() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let mut cache=Cache::new(Budget{tiles:3,jobs:1,cpu_bytes:2*1024*MIB,gpu_bytes:1}).unwrap();
        // R244 actual ledger minus its idle304MiB. Keep Scene separate/live;
        // only real constructor-search ownership may later retire.
        let scene=cache.reserve_temporary_cpu(221_249_536).unwrap();
        let constructor=cache.reserve_temporary_cpu(256*MIB).unwrap();
        let headers=2*std::mem::size_of::<WorkerBudget>()+2*std::mem::size_of::<TemporaryCpu>()+4*2*std::mem::size_of::<usize>();
        let other=cache.reserve_temporary_cpu(1_799_685_513-221_249_536-256*MIB+headers).unwrap();
        let mut pool=SourceWorkerPool::default();pool.set_phase(false,true,false);pool.set_constructor(true);
        pool.restore_with_budget(&cache,false,WorkerBudget::SourceGround);
        assert_eq!(cache.cpu_headroom(),29_031_031-headers);
        let homes=[TileId(49,64),TileId(55,60),TileId(56,62)];
        cache.reconcile(homes.map(|tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
        let first=cache.requests()[0];assert_eq!(first.tile,homes[0]);
        assert!(cache.finish(first,Ok(((),29_293_248))));
        assert!(cache.resident(first.tile).unwrap().payload.is_none());
        cache.requeue_cpu_capacity();
        for (i,(home,bytes)) in homes.into_iter().zip([29_293_248,21_147_934,20_131_600]).enumerate(){
            let budget=if i==0{WorkerBudget::SourceGround}else{WorkerBudget::Generated};
            pool.restore_with_budget(&cache,false,WorkerBudget::SourceGround);
            let mut idle=pool.take();
            if i!=0 {
                assert!(idle.is_none(),"full304MiB is genuinely unavailable, not a fictional refill");
                let mut first_worker=None;
                let tickets=cache.requests_admitted(0,|c,t|{if t.tile!=home{return false;}
                    first_worker=reserve_available_worker(c,budget,&mut idle);first_worker.is_some()});
                assert_eq!(tickets.len(),1);
                let (worker,actual)=first_worker.unwrap();assert!(actual.bytes()>=176*MIB);
                assert!(cache.finish(tickets[0],Ok(((),bytes))));
                assert!(cache.resident(home).unwrap().cpu_rejection.is_some(),"unmeasured publication retains conservative overlap");
                drop(worker);cache.requeue_cpu_capacity();
            }
            let before=cache.cpu_headroom()+idle.as_ref().map_or(0,TemporaryCpu::bytes);
            let mut retry=None;
            let tickets=cache.requests_admitted(0,|c,t|{if t.tile!=home{return false;}
                retry=reserve_measured_retry(c,t,budget,&mut idle);retry.is_some()});
            assert_eq!(tickets.len(),1);let retry=retry.unwrap();
            assert_eq!(retry.worker.bytes(),before-bytes);
            assert_eq!(retry.retained.bytes(),bytes);
            assert_eq!(retry.retained.ticket(),tickets[0]);
            assert_eq!(cache.counts().cpu_bytes,2*1024*MIB);
            if i==0{assert_eq!(retry.worker.bytes(),318_504_887-headers);}
            assert!(cache.finish_reserved(tickets[0],Ok(((),bytes)),retry.retained));
            assert_eq!(cache.counts().collision_ready,i+1);
            assert_eq!(cache.counts().cpu_bytes,2*1024*MIB,"output transfers once while worker stays live");
            drop(retry.worker);
        }
        assert_eq!(cache.counts().required_missing,0);
        assert_eq!(scene.bytes(),221_249_536);
        pool.set_constructor(false);pool.set_phase(true,false,false);
        pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(),0,"no unearned full R1 refill");
        drop(constructor); // accepted constructor completion retires its search owners
        pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(),WorkerBudget::Generated.bytes());
        let active=pool.credit().unwrap().clone();pool.set_phase(false,false,false);
        assert_eq!(pool.lent_bytes(),WorkerBudget::Generated.bytes(),"never refund an active R1 loan");
        drop(active);pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        cache.reconcile([]).unwrap();drop(scene);drop(other);assert_eq!(cache.counts().cpu_bytes,0);
    }
    #[test]
    fn measured_retry_refuses_foreign_stale_and_underfunded_without_refunding_an_idle_owner() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let foreign=cache();let mut cache=cache();
        let mut idle=Some(foreign.reserve_temporary_cpu(200*MIB).unwrap());
        let home=TileId(49,64);cache.reconcile([Demand{tile:home,priority:0,required:false,cpu_required:true,gpu_requested:false}]).unwrap();
        let ticket=cache.requests()[0];let held=cache.reserve_temporary_cpu(741*MIB).unwrap();
        assert!(cache.finish(ticket,Ok(((),29_293_248))));cache.requeue_cpu_capacity();
        assert!(reserve_measured_retry(&cache,ticket,WorkerBudget::SourceGround,&mut idle).is_none());
        assert_eq!(idle.as_ref().unwrap().bytes(),200*MIB);
        drop(idle.take());
        let used=cache.counts().cpu_bytes;
        assert!(reserve_measured_retry(&cache,ticket,WorkerBudget::SourceGround,&mut idle).is_none());
        assert_eq!(cache.counts().cpu_bytes,used);
        drop(held);cache.reconcile([]).unwrap();
        assert!(reserve_measured_retry(&cache,ticket,WorkerBudget::SourceGround,&mut idle).is_none());
        assert!(WorkerBudget::source_ground_within(176*MIB-1).is_err());
        assert!(WorkerBudget::source_ground_within(WorkerBudget::SourceGround.bytes()+1).is_err());
        assert!(WorkerBudget::source_ground_within(318_504_887).is_ok());
    }
    #[test]
    fn detached_and_panicked_builder_keeps_both_loans_until_real_input_output_drop() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        use std::sync::{Weak,atomic::{AtomicBool,Ordering},mpsc};
        struct Payload{worker:Weak<TemporaryCpu>,retained:Weak<sop_world::streaming::RetainedPermit>,dropped:Arc<AtomicBool>}
        impl Drop for Payload{fn drop(&mut self){assert!(self.worker.upgrade().is_some_and(|p|p.bytes()>=176*MIB));assert!(self.retained.upgrade().is_some_and(|p|p.bytes()==29_293_248));self.dropped.store(true,Ordering::SeqCst);}}
        struct Done(mpsc::SyncSender<()>);
        impl Drop for Done{fn drop(&mut self){self.0.send(()).unwrap();}}
        for panic in [false,true]{
            let mut cache=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:2*1024*MIB,gpu_bytes:1}).unwrap();
            let held=cache.reserve_temporary_cpu(1_799_685_513).unwrap();
            let mut idle=Some(cache.reserve_temporary_cpu(WorkerBudget::SourceGround.bytes()).unwrap());
            cache.reconcile([Demand{tile:TileId(49,64),priority:0,required:false,cpu_required:true,gpu_requested:false}]).unwrap();
            let ticket=cache.requests()[0];assert!(cache.finish(ticket,Ok(((),29_293_248))));cache.requeue_cpu_capacity();
            let mut retry=None;assert_eq!(cache.requests_admitted(0,|c,t|{retry=reserve_measured_retry(c,t,WorkerBudget::SourceGround,&mut idle);retry.is_some()}).len(),1);
            let retry=retry.unwrap();let worker=Arc::new(retry.worker);let retained=Arc::new(retry.retained);
            let dropped=Arc::new(AtomicBool::new(false));
            let payload=Payload{worker:Arc::downgrade(&worker),retained:Arc::downgrade(&retained),dropped:dropped.clone()};
            let (go,wait)=mpsc::sync_channel(0);let(done,finished)=mpsc::sync_channel(0);
            let worker_pin=worker.clone();let retained_pin=retained.clone();
            let child=std::thread::spawn(move||{
                let last=Done(done);let worker_pin=worker_pin;let retained_pin=retained_pin;let payload=payload;
                wait.recv().unwrap();
                assert!(worker_pin.bytes()>=176*MIB&&retained_pin.bytes()==29_293_248);
                assert!(!panic,"deliberate owned builder unwind");
                // Production join order: result, map scope, worker, retained.
                (Ok::<_,String>(payload),(),worker_pin,retained_pin,last)
            });
            drop(worker);drop(retained);drop(child);
            assert_eq!(cache.counts().cpu_bytes,2*1024*MIB,"detaching cannot refund live work");
            go.send(()).unwrap();finished.recv().unwrap();
            assert!(dropped.load(Ordering::SeqCst));assert_eq!(cache.counts().cpu_bytes,held.bytes());
            drop(held);assert_eq!(cache.counts().cpu_bytes,0);
        }
    }
    #[test]
    fn constructor_handoff_preserves_short_loan_until_the_full_gap_fits() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let cache = cache();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(true, false, false);
        let full = WorkerBudget::Generated.bytes();
        let paid = WorkerBudget::SourceGround.bytes();
        let held = cache.reserve_temporary_cpu(cache.cpu_headroom() - full + 1).unwrap();
        pool.give_back(cache.reserve_temporary_cpu(paid).unwrap());
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(), paid);
        assert_eq!(cache.cpu_headroom(), full - paid - 1);
        drop(held);
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(), full);
        assert_eq!(cache.counts().cpu_bytes, full);
    }
    #[test]
    fn completed_constructor_hands_the_same_lane_back_to_normal_capture_without_refunding_live_work() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let cache=cache();let held=cache.reserve_temporary_cpu(100*MIB).unwrap();
        let mut pool=SourceWorkerPool::default();pool.set_phase(false,true,false);pool.set_constructor(true);
        pool.restore_with_budget(&cache,false,WorkerBudget::SourceGround);
        let old_worker=pool.credit().unwrap().clone();let before=cache.counts().cpu_bytes;
        pool.set_constructor(false);pool.set_phase(true,false,false);
        pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        assert!(pool.take().is_none());assert_eq!(cache.counts().cpu_bytes,before);
        drop(old_worker);pool.restore_with_budget(&cache,false,WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(),WorkerBudget::Generated.bytes());
        assert_eq!(cache.counts().cpu_bytes,100*MIB+WorkerBudget::Generated.bytes());
        pool.set_phase(false,false,false);assert_eq!(pool.idle_bytes(),0);
        drop(held);assert_eq!(cache.counts().cpu_bytes,0);
    }
    #[test]
    fn continue_constructor_support_fits_actual_headroom_without_capturing_or_waiving_publication() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let mut cache=Cache::new(Budget{tiles:2,jobs:1,cpu_bytes:2*1024*MIB,gpu_bytes:1}).unwrap();
        let held=cache.reserve_temporary_cpu(1_769_433_313).unwrap();
        assert_eq!(cache.cpu_headroom(),378_050_335);
        assert!(cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).is_none());
        let recipe=source_budget(true,false,false,false,false);
        assert_eq!(recipe,WorkerBudget::SourceGround);
        assert_eq!(recipe.bytes(),WorkerBudget::Generated.bytes()-64*MIB);
        cache.reconcile([TileId(52,58),TileId(53,58)].map(|tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
        let mut pool=SourceWorkerPool::default();pool.set_phase(false,true,false);
        assert!(!pool.priority(),"unrelated unconfigured search keeps its old policy");
        assert!(pool.set_constructor(true));assert!(pool.priority());
        pool.restore_with_budget(&cache,false,recipe);
        assert_eq!(pool.idle_bytes(),318_767_104);
        assert!(pool.reserve_optional(&cache,1).is_none());
        assert_eq!(pool.reserve_parking(&cache, 1).err(), Some("constructor"));
        let detached=pool.credit().unwrap().clone();
        pool.set_constructor(false);pool.restore_with_budget(&cache,false,recipe);
        assert_eq!(pool.lent_bytes(),recipe.bytes(),"cancelled constructor cannot refund a live worker");
        drop(detached);pool.restore_with_budget(&cache,false,recipe);
        assert_eq!(cache.cpu_headroom(),378_050_335);
        pool.set_constructor(true);
        for bytes in [16_728_261,18_206_494] {
            pool.restore_with_budget(&cache,false,recipe);
            let permit=pool.take().expect("actual Source donor worker funded");
            let ticket=cache.requests_admitted(0,|_,_|true)[0];
            // Same conservative publication order: full worker remains paid
            // while Cache admits the complete measured retained payload.
            assert!(cache.finish(ticket,Ok(((),bytes))));drop(permit);
        }
        assert_eq!(cache.counts().collision_ready,2);
        assert_eq!(cache.counts().cpu_bytes,1_769_433_313+16_728_261+18_206_494);
        assert!(pool.set_constructor(false));assert!(!pool.priority());
        pool.restore_with_budget(&cache,false,recipe);assert_eq!(pool.idle_bytes(),0);
        cache.reconcile([]).unwrap();drop(held);assert_eq!(cache.counts().cpu_bytes,0);
        for flags in [(false,false,false,false,false),(true,true,false,false,false),(true,false,true,false,false),(true,false,false,false,true)] {
            assert_eq!(source_budget(flags.0,flags.1,flags.2,flags.3,flags.4),WorkerBudget::Generated);
        }
        assert_eq!(source_budget(true,false,false,true,false),WorkerBudget::Maximum);
        eprintln!("Continue actual Cache boundary: full={} ordinary={} missing_retained=[16728261,18206494] pool_metadata={}B",WorkerBudget::Generated.bytes(),recipe.bytes(),std::mem::size_of::<SourceWorkerPool>());
    }
    #[test]
    fn wilsonova_captures_funded_neighbours_and_bounds_prediction() {
        let centre = |i: f64, j: f64| [(i + 0.5) * 250. - 17313.84, (j + 0.5) * 250. - 13069.33];
        let start = |tile, cold| journey_source([-2255.53, 2457.85], tile, 250., 400., cold, None);
        assert!(start(centre(59., 65.), true));
        assert!(!start(centre(59., 65.), false));
        assert!(!start(centre(59., 66.), true));
        // A reused parking donor needed a 1 s replacement at step 3540.
        let ahead = |tile, heading| departure_source([-2253.31, 2457.33], tile, 250., 400., heading);
        assert!(!start(centre(63., 64.), true));
        assert!(ahead(centre(63., 64.), 1.36612));
        assert!(!ahead(centre(63., 64.), 1.36612 + std::f64::consts::PI));
        // A constructor retained (59,66) as ground first. An active
        // motorcycle reached its edge after the player left the station.
        assert!(ahead(centre(59., 66.), 1.36612));
        assert!(!ahead(centre(59., 66.), 1.36612 + std::f64::consts::PI));
        assert!(!ahead(centre(58., 66.), 1.36612));
        assert!(!ahead(centre(64., 64.), 1.36612));
        assert!(!ahead(centre(63., 64.), f64::NAN));
        let moving = |v| journey_source([-2161.76, 2694.69], centre(60., 66.), 250., 400., false, Some(v));
        assert!(moving([7.07, 15.375]));
        // Eastbound Wilsonova bend. A half-tile prediction omitted a
        // queued page, forcing a fresh city build when support reached it.
        let bend = |v| journey_source([-2015.74, 2986.07], centre(63., 67.), 250., 400., false, Some(v));
        assert!(bend([5.69, 16.]));
        assert!(!bend([-5.69, -16.]));
        assert!(!bend([0., 1.]));
        for v in [[0., 0.], [0., 1.], [0., -20.], [20., 0.], [f64::NAN, 1.]] {
            assert!(!moving(v));
        }
        assert!(!journey_source([0., 0.], [0., 1000.], 250., 400., false, Some([0., 500.])));
    }

    #[test]
    fn driving_capture_covers_the_first_queued_ring_only() {
        let centre = [0., 0.];
        let radius = driving_source_radius(400., 250., true);
        assert!(near_source([617., 0.], centre, 250., radius));
        assert!(near_source([775., 0.], centre, 250., radius));
        assert!(!near_source([776., 0.], centre, 250., radius));
        assert_eq!(driving_source_radius(400., 250., false), 400.);
        assert_eq!(driving_source_radius(125., 250., true), 250.);
        assert_eq!(driving_source_radius(0., 250., true), 0.);
    }
    #[test]
    fn prepaid_capture_transfers_only_a_fully_funded_single_worker() {
        use sop_world::tile_job::physics_budget::{RETAINED_BYTES, WorkerBudget};
        let budget = WorkerBudget::Generated;
        let cap = PHYSICS_BYTES + RETAINED_BYTES;
        let make = || Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: cap, gpu_bytes: 1,
        }).unwrap();
        let mut cache = make();
        let other = make();
        let permit = cache.reserve_temporary_cpu(budget.bytes()).unwrap();
        let foreign = other.reserve_temporary_cpu(budget.bytes()).unwrap();
        let row = |x| Demand { tile: TileId(x,63), priority: 0, required: false,
            cpu_required: false, gpu_requested: true };
        cache.reconcile([row(61), row(62)]).unwrap();
        assert!(!prepaid_capture(&cache, &permit, budget));
        let ticket = cache.requests_along_road(1, None, |_, _| true)[0];
        assert!(!prepaid_capture(&cache, &foreign, budget));
        assert!(!prepaid_capture(&cache, &permit, WorkerBudget::SourceGround));
        assert!(!prepaid_capture(&cache, &permit, WorkerBudget::generated_within(budget.bytes()).unwrap()));
        assert!(prepaid_capture(&cache, &permit, budget));
        let held = cache.reserve_temporary_cpu(1).unwrap();
        assert!(!prepaid_capture(&cache, &permit, budget));
        drop(held);
        assert_eq!(cache.requests().len(), 1);
        assert!(!prepaid_capture(&cache, &permit, budget));
        assert!(cache.finish_prepared(ticket, Ok(((), RETAINED_BYTES)), permit));
        assert_eq!(cache.cpu_headroom(), PHYSICS_BYTES);
    }

    #[test]
    fn opening_capture_funds_two_workers_after_maximum_publication() {
        use sop_world::tile_job::physics_budget::{RETAINED_BYTES, WorkerBudget};
        let full = WorkerBudget::Generated;
        let mut recipe = WorkerBudget::SourceGround;
        let cap = 2 * PHYSICS_BYTES + RETAINED_BYTES;
        let mut cache = Cache::<()>::new(Budget { tiles: 2, jobs: 2, cpu_bytes: cap, gpu_bytes: 1 }).unwrap();
        let mut permit = cache.reserve_temporary_cpu(recipe.bytes()).unwrap();
        let row = |x| Demand { tile: TileId(x,62), priority: 0, required: false,
            cpu_required: true, gpu_requested: false };
        cache.reconcile([row(62), row(63)]).unwrap();
        assert!(!fund_lookahead(&cache, &mut permit, &mut recipe, full, true));
        let ticket = cache.requests_along_road(1, None, |_, _| true)[0];
        let held = cache.reserve_temporary_cpu(1).unwrap();
        assert!(!fund_lookahead(&cache, &mut permit, &mut recipe, full, true));
        assert_eq!(permit.bytes(), recipe.bytes());
        drop(held);
        assert!(!fund_lookahead(&cache, &mut permit, &mut recipe, full, false));
        let mut retry = WorkerBudget::source_ground_within(recipe.bytes() - 1).unwrap();
        assert!(!fund_lookahead(&cache, &mut permit, &mut retry, full, true));
        assert!(fund_lookahead(&cache, &mut permit, &mut recipe, full, true));
        assert_eq!(recipe, full);
        assert_eq!(permit.bytes(), full.bytes());
        assert!(cache.cpu_headroom() >= PHYSICS_BYTES);
        assert!(cache.finish_prepared(ticket, Ok(((), RETAINED_BYTES)), permit));
        assert_eq!(cache.cpu_headroom(), 2 * PHYSICS_BYTES);
    }
    #[test]
    fn lookahead_uses_actual_tile_bounds_and_pays_only_available_capture_gap() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        assert!(near_source([-150., 50.], [0., 0.], 100., 100.));
        assert!(!near_source([-150., 51.], [0., 0.], 100., 100.));
        assert!(!near_source([f64::NAN, 0.], [0., 0.], 100., 100.));
        let player = [-4066.2217986356804, 1435.133178680797];
        for (x,y) in [(51.,59.), (54.,58.)] {
            let centre = [(x+0.5)*250.-17313.84, (y+0.5)*250.-13069.33];
            assert!(!near_source(player, centre, 250., 250.));
            assert!(near_source(player, centre, 250., 400.));
        }
        let full = WorkerBudget::Generated;
        let mut recipe = WorkerBudget::SourceGround;
        let limit = 2 * PHYSICS_BYTES + full.bytes();
        let cache = Cache::<()>::new(Budget { tiles: 2, jobs: 2, cpu_bytes: limit, gpu_bytes: 1 }).unwrap();
        let mut loan = cache.reserve_temporary_cpu(recipe.bytes()).unwrap();
        let held = cache.reserve_temporary_cpu(1).unwrap();
        assert!(!fund_lookahead(&cache, &mut loan, &mut recipe, full, false));
        assert_eq!(loan.bytes(), WorkerBudget::SourceGround.bytes());
        drop(held);
        let mut retry = WorkerBudget::source_ground_within(recipe.bytes() - 1).unwrap();
        assert!(!fund_lookahead(&cache, &mut loan, &mut retry, full, false));
        assert!(fund_lookahead(&cache, &mut loan, &mut recipe, full, false));
        assert_eq!(recipe, full);
        assert_eq!(loan.bytes(), full.bytes());
        assert_eq!(cache.cpu_headroom(), 2 * PHYSICS_BYTES);
        drop(loan);
        assert_eq!(cache.cpu_headroom(), limit);
    }
    fn cache() -> Cache<()> {
        Cache::new(Budget {
            tiles: 3,
            jobs: 2,
            cpu_bytes: 768 * MIB,
            gpu_bytes: 1,
        })
        .unwrap()
    }
    #[test]
    fn joined_replacement_releases_only_unshared_duplicate_worker_credit() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let worker = WorkerBudget::Generated.bytes();
        let mut cache = Cache::new(Budget { tiles: 1, jobs: 1, cpu_bytes: worker * 2 + 64, gpu_bytes: 1 }).unwrap();
        cache.reconcile([Demand { tile: TileId(0,0), priority: 0, required: true, cpu_required: true, gpu_requested: true }]).unwrap();
        let old = cache.requests()[0];
        assert!(cache.finish(old, Ok(((), 32))));
        assert!(cache.coarse_ready(old, 0));
        let key = cache.begin_replacement(old, 0).unwrap();
        let candidate = cache.reserve_temporary_cpu(worker).unwrap();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(true, false, false);
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        let loan = pool.credit().unwrap().clone();
        assert!(!pool.replacement_room(&cache, &key, 48, &candidate, worker + 32));
        assert_eq!(pool.lent_bytes(), worker, "a live owner cannot be refunded");
        drop(loan);
        assert!(pool.replacement_room(&cache, &key, 48, &candidate, worker + 32));
        assert_eq!(pool.idle_bytes(), 0);
        assert!(cache.replacement_leaves_temporary_room(&key, 48, &candidate, worker + 32), "includes retained old picture");
    }
    #[test]
    fn actual_bus_plain_credit_fits_and_old_loan_survives_recipe_change() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        let cache = cache();
        let _actual = cache.reserve_temporary_cpu(417_493_446).unwrap();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(true, false, false);
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        assert_eq!(pool.idle_bytes(), WorkerBudget::Generated.bytes());
        let loan = pool.credit().unwrap().clone();
        let held = cache.counts().cpu_bytes;
        pool.restore_with_budget(&cache, false, WorkerBudget::Maximum);
        assert!(pool.take().is_none());
        assert_eq!(cache.counts().cpu_bytes, held);
        drop(loan);
        pool.restore_with_budget(&cache, false, WorkerBudget::Maximum);
        assert_eq!(pool.idle_bytes(), 0);
        assert_eq!(cache.counts().cpu_bytes, 417_493_446);
        pool.set_phase(false, false, false);
        pool.restore_with_budget(&cache, false, WorkerBudget::Generated);
        assert_eq!(
            pool.idle_bytes(),
            0,
            "enabled physics alone cannot retain an idle capture recipe"
        );
    }
    #[test]
    fn restore_keeps_search_room_then_normal_retirement_returns_required_credit() {
        let mut cache = cache();
        let _scene = cache.reserve_temporary_cpu(96 * MIB).unwrap();
        let _other_actual_receipt = cache.reserve_temporary_cpu(248_163_882).unwrap();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(false, true, false);
        pool.restore(&cache, false);
        assert_eq!(
            pool.idle_bytes(),
            0,
            "unconfigured restore must not preclaim384MiB"
        );
        cache
            .reconcile([
                Demand { cpu_required: false, gpu_requested: true,
                    tile: TileId(0, 0),
                    priority: 0,
                    required: true,
                },
                Demand { cpu_required: false, gpu_requested: true,
                    tile: TileId(1, 0),
                    priority: 2000,
                    required: false,
                },
            ])
            .unwrap();
        for ticket in cache.requests() {
            assert!(cache.finish(
                ticket,
                Ok((
                    (),
                    if ticket.tile == TileId(0, 0) {
                        24 * MIB
                    } else {
                        96 * MIB
                    }
                ))
            ));
        }
        pool.set_phase(true, false, false);
        pool.restore(&cache, false);
        assert!(
            pool.credit().is_none(),
            "required cook waits before real optional retirement"
        );
        let retired = cache
            .reconcile([Demand { cpu_required: false, gpu_requested: true,
                tile: TileId(0, 0),
                priority: 0,
                required: true,
            }])
            .unwrap();
        assert_eq!(retired.len(), 1);
        assert_eq!(retired[0].tile, TileId(1, 0));
        assert!(cache.resident(TileId(0, 0)).unwrap().payload.is_some());
        pool.restore(&cache, false);
        assert_eq!(pool.idle_bytes(), PHYSICS_BYTES);
        let escaped = pool.credit().unwrap().clone();
        let before = cache.counts().cpu_bytes;
        pool.set_phase(false, true, true);
        assert_eq!(pool.lent_bytes(), PHYSICS_BYTES);
        assert!(pool.take().is_none());
        assert_eq!(cache.counts().cpu_bytes, before);
        drop(escaped);
        pool.set_phase(false, true, false);
        assert_eq!(pool.idle_bytes(), 0);
        assert_eq!(cache.counts().cpu_bytes, before - PHYSICS_BYTES);
    }
    #[test]
    #[cfg(feature = "rapier-physics")]
    fn required_cook_never_spends_an_optional_loan() {
        let make = |jobs| Cache::<()>::new(Budget {
            tiles: 2, jobs, cpu_bytes: 110 * MIB, gpu_bytes: 1,
        }).unwrap();
        let cache = make(2);
        let mut pool = SourceWorkerPool::default();
        let loan = pool.reserve_optional(&cache, 64 * MIB).unwrap();
        assert_eq!(pool.required_beside_optional(&cache, 1), 46 * MIB);
        assert_eq!(pool.required_beside_optional(&cache, 2), 0);
        assert_eq!(pool.required_beside_optional(&make(2), 1), 0);
        let cook = cache.reserve_temporary_cpu(32 * MIB).unwrap();
        assert_eq!(pool.required_beside_optional(&cache, 1), 14 * MIB);
        assert_eq!(pool.optional_bytes(), 64 * MIB);
        assert!(pool.credit().is_none());
        drop(loan);
        assert_eq!(pool.required_beside_optional(&cache, 1), 0);
        assert_eq!(cache.counts().cpu_bytes, cook.bytes());
        let one = make(1);
        let _loan = pool.reserve_optional(&one, 64 * MIB).unwrap();
        assert_eq!(pool.required_beside_optional(&one, 1), 0);
    }
    #[test]
    fn detached_optional_inner_worker_keeps_credit_and_blocks_required_reuse() {
        let cache = cache();
        let mut pool = SourceWorkerPool::default();
        let outer = pool.reserve_optional(&cache, 64 * MIB).unwrap();
        let inner = outer.clone();
        drop(outer);
        assert_eq!(pool.optional_jobs(), 1);
        assert_eq!(pool.optional_bytes(), 64 * MIB);
        assert!(pool.reserve_optional(&cache, 64 * MIB).is_none());
        pool.set_phase(true, false, false);
        pool.restore(&cache, false);
        assert!(
            pool.credit().is_none(),
            "unacknowledged inner work owns the shared lane"
        );
        assert_eq!(cache.counts().cpu_bytes, 64 * MIB);
        drop(inner);
        pool.restore(&cache, false);
        assert_eq!(pool.optional_jobs(), 0);
        assert_eq!(pool.idle_bytes(), PHYSICS_BYTES);
        let permit = pool.take().unwrap();
        assert_eq!(permit.bytes(), PHYSICS_BYTES);
        pool.give_back(permit);
        pool.set_phase(false, false, false);
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert!(pool.reserve_optional(&cache, PHYSICS_BYTES + 1).is_none());
    }
    #[cfg(feature = "rapier-physics")]
    #[test]
    fn actual_police_restore_search_then_cook_releases_optional_worker_room() {
        use crate::native_physics_main::{DT, LegacyHatchRole, MapScope, State};
        use sop_world::{
            AssetSource, MapIndex,
            native_bins::Catalogue,
            streaming::{Coverage, NearbyTiles},
            tile_job::{PreparedTile, TileBytes},
            tile_sources::TileSources,
        };
        struct Files(std::path::PathBuf);
        impl AssetSource for Files {
            async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(path))?)
            }
        }
        fn ready<T>(f: impl std::future::Future<Output = T>) -> T {
            let mut f = std::pin::pin!(f);
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            match f.as_mut().poll(&mut cx) {
                std::task::Poll::Ready(v) => v,
                _ => panic!("synchronous file source"),
            }
        }
        let files = Files(
            std::env::var_os("SOP_SURVEY_DATA").map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")),
        );
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let coverage = Arc::new(Coverage::new(&index));
        let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let catalogue = Arc::new(
            Catalogue::decode(
                index.clone(),
                &ready(files.read("street-furniture.json")).unwrap(),
                &ready(files.read("lamps.bin.gz")).unwrap(),
            )
            .unwrap(),
        );
        let mut cache = Cache::<PreparedTile>::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 768 * MIB,
            gpu_bytes: 512 * MIB,
        })
        .unwrap();
        let scope = MapScope::prepare(
            index.clone(),
            coverage.clone(),
            Some(sources.clone()),
            catalogue.clone(),
            &cache,
        )
        .unwrap();
        let _other_receipt = cache
            .reserve_temporary_cpu(248_163_882 - scope.bytes())
            .unwrap();
        let target = [-4191.708683119387, 2248.0276864637276];
        let car = sop_core::driving::Car::new(-4198.7807354, 2246.6927176, -1.53522);
        let home = coverage.at([car.x, car.y]).unwrap();
        assert_eq!(home, TileId(52, 61));
        let mut nearby = NearbyTiles::new(64).unwrap();
        coverage.around(target, 150., &mut nearby).unwrap();
        let search: Vec<_> = nearby
            .entries()
            .iter()
            .map(|(_, tile)| Demand { cpu_required: false, gpu_requested: true,
                tile: *tile,
                priority: 0,
                required: true,
            })
            .collect();
        let mut pool = SourceWorkerPool::default();
        pool.set_phase(false, true, false);
        pool.restore(&cache, false);
        assert_eq!(pool.idle_bytes(), 0);
        cache.reconcile(search).unwrap();
        while !crate::native_restore_readiness::ready(&cache, &coverage, target, &mut nearby)
            .unwrap()
        {
            let requests = cache.requests();
            assert!(
                !requests.is_empty(),
                "actual restore search must progress within768MiB"
            );
            for ticket in requests {
                let bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap();
                let tile = if ticket.tile == home {
                    bytes.build_r1(
                        index.clone(),
                        Some(sources.clone()),
                        Some(catalogue.clone()),
                        || false,
                    )
                } else {
                    bytes.build_with_sources_and_coverage_and_bins(
                        index.clone(),
                        Some(sources.clone()),
                        &[],
                        Some(catalogue.clone()),
                        || false,
                    )
                }
                .unwrap();
                let cost = tile.cpu_budget_bytes;
                assert!(cache.finish(ticket, Ok((tile, cost))));
                assert!(
                    cache.resident(ticket.tile).unwrap().payload.is_some(),
                    "actual search World must fit before coarse acknowledgement"
                );
                assert!(cache.coarse_ready(ticket, 0));
            }
        }
        let search_bytes = cache.counts().cpu_bytes;
        assert!(
            search_bytes + PHYSICS_BYTES > 768 * MIB,
            "the old eager384MiB must genuinely prevent this actual search"
        );
        let world = cache
            .resident(home)
            .unwrap()
            .payload
            .as_ref()
            .unwrap()
            .world
            .clone();
        let matrix = sop_core::presentation::car_transform(
            &car,
            &sop_core::support::Support::default(),
            world.as_ref(),
        )
        .unwrap()
        .render_matrix_f64()
        .to_cols_array_2d();
        let mut state = State::new(true);
        assert!(!state.needs_cpu_preparation(&cache));
        state
            .configure(
                2,
                scope,
                Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap()),
                &car,
                LegacyHatchRole::NullControl,
                &cache,
            )
            .unwrap();
        state.refresh_demands(matrix).unwrap();
        assert!(state.needs_cpu_preparation(&cache));
        // Same live cache ticket path: required Scene/support owners survive;
        // search-only worlds retire before the cook's conservative384MiB.
        cache.reconcile(state.demands().iter().copied()).unwrap();
        pool.set_phase(true, false, false);
        pool.restore(&cache, false);
        assert_eq!(pool.idle_bytes(), PHYSICS_BYTES);
        let work = state
            .plan_with_worker_credit(&cache, 0, pool.credit())
            .unwrap()
            .unwrap();
        assert!(state.complete(&cache, work.prepare()).unwrap());
        state.synchronize(&cache).unwrap();
        assert!(state.ready());
        assert!(
            state
                .begin_fixed(2, DT, &car, LegacyHatchRole::NullControl, matrix, &cache)
                .unwrap()
        );
        assert!(
            state
                .finish_fixed(2, DT, &car, LegacyHatchRole::NullControl, matrix)
                .unwrap()
        );
        pool.set_phase(state.needs_cpu_preparation(&cache), false, false);
        assert_eq!(pool.idle_bytes(), 0);
        let close = pool.reserve_optional(&cache, 64 * MIB).unwrap();
        eprintln!(
            "actual R17 target {target:?}: search_tiles={} search_cpu={search_bytes}, prepared_cpu={}, close_credit={}, cook_credit=0, cap={}",
            nearby.entries().len(),
            cache.counts().cpu_bytes,
            close.bytes(),
            768 * MIB
        );
        assert!(cache.counts().cpu_bytes <= 768 * MIB);
    }
}
