//! Narrow retained-tile replacement. Old collision/render ownership stays usable
//! while a separately-ticketed candidate shares the existing job/byte limits.
use super::*;

#[derive(Clone, Debug)]
pub struct Replacement {
    old: Ticket,
    next: Ticket,
    scope: std::sync::Weak<AtomicUsize>,
}
impl Replacement {
    pub fn old(&self) -> Ticket {
        self.old
    }
    pub fn next(&self) -> Ticket {
        self.next
    }
}
/// A checked synchronous publication borrow. No cache mutation can invalidate
/// its preflight before publish; optional old-owner consumers retire BEFORE it.
pub struct ReplacementCommit<'a, T> {
    cache: &'a mut Cache<T>,
    key: Replacement,
    cpu_bytes: usize,
    gpu_bytes: usize,
}
/// Candidate storage is already covered by this cache's live worker permit.
/// Publication transfers its retained charge and destroys the old payload
/// before releasing the worker, unless a separate CPU loan takes ownership.
pub struct ReservedReplacementCommit<'a, T> {
    commit: ReplacementCommit<'a, T>,
    permit: &'a mut TemporaryCpu,
}
/// Borrowed exclusively from a checked, still-live reserved publication token.
/// Old payload remains Cache-charged; no future destruction credit is spent.
pub struct ReplacementBacking<'a, T> {
    cache: &'a Cache<T>,
    key: &'a Replacement,
    permit: &'a TemporaryCpu,
    candidate_bytes: usize,
}
impl<T> ReplacementBacking<'_, T> {
    pub fn old(&self) -> Ticket {
        self.key.old
    }
    pub fn next(&self) -> Ticket {
        self.key.next
    }
    pub fn old_payload(&self) -> &T {
        self.cache.entries[&self.key.old.tile]
            .payload
            .as_ref()
            .unwrap()
    }
    pub fn same_cache_as(&self, charge: &TemporaryCpu) -> bool {
        self.permit.sop.same_ledger(&charge.sop)
    }
    pub fn remaining_bytes(&self) -> usize {
        self.permit.bytes()
            .saturating_sub(self.candidate_bytes)
            .saturating_sub(self.cache.entries[&self.key.old.tile].cpu_bytes)
    }
}
impl<T> Cache<T> {
    /// Cold replacement-only backpressure. Required/gameplay/camera owners are
    /// protected by the caller in addition to the cache's required flag. This
    /// only proposes retirements; consumer hooks must run before actual drop.
    pub fn replacement_room_candidates(
        &self,
        bytes: usize,
        protected: impl Fn(TileId) -> bool,
    ) -> Option<Vec<Ticket>> {
        if self.entries.len() > NATIVE_CPU_WORLDS {
            return None;
        }
        let used = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>()
            + self.temporary_cpu.load(Ordering::Acquire);
        let need = bytes.saturating_sub(self.budget.cpu_bytes.saturating_sub(used));
        if need == 0 {
            return Some(Vec::new());
        }
        let mut optional: Vec<_> = self
            .entries
            .values()
            .filter(|e| {
                !e.demand.required && !e.demand.cpu_required
                    && e.payload.is_some()
                    && !protected(e.ticket.tile)
                    && !self.in_flight.iter().any(|t| t.tile == e.ticket.tile)
            })
            .map(|e| (e.demand.priority, e.ticket, e.cpu_bytes))
            .collect();
        optional.sort_by_key(|(priority, ticket, _)| (std::cmp::Reverse(*priority), *ticket));
        let mut freed = 0usize;
        let mut selected = Vec::new();
        for (_, ticket, n) in optional {
            selected.push(ticket);
            freed = freed.saturating_add(n);
            if freed >= need {
                return Some(selected);
            }
        }
        None
    }
    fn optional_for_replacement(&self, ticket:Ticket)->bool {
        self
            .entries
            .get(&ticket.tile)
            .is_some_and(|e| e.ticket == ticket && !e.demand.required && !e.demand.cpu_required)
            && !self.in_flight.iter().any(|t| t.tile == ticket.tile)
    }
    pub fn retire_optional_fenced(&mut self, ticket:Ticket, callback_bytes:usize)->Result<Option<(TemporaryGpu,TemporaryCpu)>> {
        ensure!(self.optional_for_replacement(ticket),"optional retirement owner changed");
        let fence=self.retirement_fence(&[ticket],callback_bytes)?;
        drop(self.entries.remove(&ticket.tile));
        Ok(fence)
    }
    pub fn retire_optional_for_replacement(&mut self, ticket: Ticket) -> bool {
        if !self.optional_for_replacement(ticket) {
            return false;
        }
        // Destruction completes here, before any subsequent reservation/query.
        drop(self.entries.remove(&ticket.tile));
        true
    }
    pub fn begin_replacement(&mut self, old: Ticket, external_jobs: usize) -> Option<Replacement> {
        let entry = self.entries.get(&old.tile)?;
        if entry.ticket != old
            || entry.payload.is_none()
            || !(matches!(entry.readiness, Readiness::Coarse | Readiness::Fine)
                || entry.readiness == Readiness::Collision
                    && !entry.gpu_requested() && entry.gpu_bytes == 0)
            || self.in_flight.len().saturating_add(external_jobs) >= self.budget.jobs
            || self.in_flight.iter().any(|t| t.tile == old.tile)
        {
            return None;
        }
        self.generation = self.generation.checked_add(1)?;
        let next = Ticket {
            tile: old.tile,
            generation: self.generation,
        };
        self.in_flight.insert(next);
        Some(Replacement {
            old,
            next,
            scope: Arc::downgrade(&self.temporary_cpu),
        })
    }
    /// GPU loss may move the OLD resident back to Collision; its CPU identity
    /// remains current while the matching candidate waits/reuploads cold data.
    pub fn replacement_current(&self, key: &Replacement) -> bool {
        key.scope.as_ptr() == Arc::as_ptr(&self.temporary_cpu)
            && self.in_flight.contains(&key.next)
            && self.entries.get(&key.old.tile).is_some_and(|e| {
                e.ticket == key.old
                    && e.payload.is_some()
                    && matches!(
                        e.readiness,
                        Readiness::Collision | Readiness::Coarse | Readiness::Fine
                    )
            })
    }
    /// Proof that this cache published the exact checked replacement. A pending,
    /// cancelled, foreign-cache or subsequently retired ticket cannot transfer
    /// an accepted support owner to a different generation.
    pub fn replacement_published(&self, key: &Replacement) -> bool {
        key.scope.as_ptr() == Arc::as_ptr(&self.temporary_cpu)
            && !self.in_flight.contains(&key.next)
            && self.entries.get(&key.old.tile).is_some_and(|e| {
                e.ticket == key.next
                    && e.payload.is_some()
                    && matches!(
                        e.readiness,
                        Readiness::Collision | Readiness::Coarse | Readiness::Fine
                    )
            })
    }
    pub fn cancel_replacement(&mut self, key: &Replacement) -> bool {
        if key.scope.as_ptr() != Arc::as_ptr(&self.temporary_cpu) {
            return false;
        }
        let current = self.replacement_current(key);
        let removed = self.in_flight.remove(&key.next);
        if removed && !current {
            self.stale_results += 1;
        }
        removed
    }
    /// Candidate GPU bytes must ALREADY be charged beside the old page, using
    /// the actual matching Renderer owner. CPU/worker reservations stay charged
    /// through this check, publication and destruction of the old payload.
    pub fn prepare_replacement(
        &mut self,
        key: &Replacement,
        cpu_bytes: usize,
        gpu_bytes: usize,
    ) -> Result<ReplacementCommit<'_, T>> {
        self.check_replacement(key, cpu_bytes, gpu_bytes)?;
        Ok(ReplacementCommit {
            cache: self,
            key: key.clone(),
            cpu_bytes,
            gpu_bytes,
        })
    }
    pub fn check_replacement(
        &self,
        key: &Replacement,
        cpu_bytes: usize,
        gpu_bytes: usize,
    ) -> Result<()> {
        ensure!(
            self.replacement_current(key),
            "stale replacement source ticket"
        );
        let cpu = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>()
            + self.temporary_cpu.load(Ordering::Acquire);
        let gpu = self.entries.values().map(|e| e.gpu_bytes).sum::<usize>();
        ensure!(
            cpu_bytes <= self.budget.cpu_bytes.saturating_sub(cpu),
            "replacement old+candidate CPU budget"
        );
        ensure!(
            gpu <= self.gpu_limit() && gpu_bytes <= self.entries[&key.old.tile].gpu_bytes,
            "replacement staged GPU budget"
        );
        Ok(())
    }
    pub fn check_reserved_replacement(
        &self,
        key: &Replacement,
        cpu_bytes: usize,
        gpu_bytes: usize,
        permit: &TemporaryCpu,
    ) -> Result<()> {
        ensure!(
            self.replacement_current(key),
            "stale replacement source ticket"
        );
        ensure!(
            self.owns_temporary_cpu(permit),
            "foreign replacement reservation"
        );
        let old = &self.entries[&key.old.tile];
        ensure!(
            cpu_bytes
                .checked_add(old.cpu_bytes)
                .is_some_and(|n| n <= permit.bytes()),
            "replacement reservation must cover candidate and old payload destruction"
        );
        let cpu = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>()
            + self.temporary_cpu.load(Ordering::Acquire);
        let gpu = self.entries.values().map(|e| e.gpu_bytes).sum::<usize>();
        ensure!(
            cpu <= self.budget.cpu_bytes,
            "replacement reserved CPU budget"
        );
        ensure!(
            gpu <= self.gpu_limit() && gpu_bytes <= old.gpu_bytes,
            "replacement staged GPU budget"
        );
        Ok(())
    }
    /// Check the final resident set can restore a borrowed worker envelope.
    /// The current envelope already covers the old/candidate overlap; only
    /// the atomic publication's final resident delta is relevant here.
    pub fn replacement_leaves_temporary_room(
        &self,
        key: &Replacement,
        cpu_bytes: usize,
        permit: &TemporaryCpu,
        room: usize,
    ) -> bool {
        if !self.replacement_current(key) || !self.owns_temporary_cpu(permit) {
            return false;
        }
        let resident = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>();
        let temporary = self.temporary_cpu.load(Ordering::Acquire);
        resident
            .checked_sub(self.entries[&key.old.tile].cpu_bytes)
            .and_then(|n| n.checked_add(cpu_bytes))
            .and_then(|n| n.checked_add(temporary.checked_sub(permit.bytes())?))
            .and_then(|n| n.checked_add(room))
            .is_some_and(|n| n <= self.budget.cpu_bytes)
    }
    pub fn prepare_reserved_replacement<'a>(
        &'a mut self,
        key: &Replacement,
        cpu_bytes: usize,
        gpu_bytes: usize,
        permit: &'a mut TemporaryCpu,
    ) -> Result<ReservedReplacementCommit<'a, T>> {
        self.check_reserved_replacement(key, cpu_bytes, gpu_bytes, permit)?;
        Ok(ReservedReplacementCommit {
            commit: ReplacementCommit {
                cache: self,
                key: key.clone(),
                cpu_bytes,
                gpu_bytes,
            },
            permit,
        })
    }
}
impl<T> ReservedReplacementCommit<'_, T> {
    pub fn staging(&mut self) -> (&Cache<T>, ReplacementBacking<'_, T>) {
        let cache = &*self.commit.cache;
        (
            cache,
            ReplacementBacking {
                cache,
                key: &self.commit.key,
                permit: self.permit,
                candidate_bytes: self.commit.cpu_bytes,
            },
        )
    }
    /// Infallible checked publication that retains OLD GPU credit for Queue
    /// retirement. Establish the temporary charge before resident bytes shrink.
    pub fn publish_retiring_gpu(self,payload:T)->TemporaryGpu{
        let bytes=self.commit.cache.entries[&self.commit.key.old.tile].gpu_bytes-self.commit.gpu_bytes;
        let used=self.commit.cache.temporary_gpu.clone();
        used.try_update(Ordering::AcqRel,Ordering::Acquire,|n|n.checked_add(bytes))
            .expect("checked resident plus temporary GPU total fits budget");
        self.publish(payload);
        TemporaryGpu{used,bytes}
    }
    /// Publish authoritative CPU/collision independently of a still-live old
    /// render image. Transfer its ACTUAL charges before the resident changes;
    /// the caller must keep all three returned owners until that image retires.
    pub fn publish_collision_retaining_render(self,payload:T)->(T,TemporaryCpu,TemporaryGpu){
        assert_eq!(self.commit.gpu_bytes,0,"collision publication owns no new image");
        let entry=&self.commit.cache.entries[&self.commit.key.old.tile];
        let (cpu_bytes,gpu_bytes)=(entry.cpu_bytes,entry.gpu_bytes);
        assert!(matches!(entry.readiness,Readiness::Coarse|Readiness::Fine));
        let cpu_used=self.commit.cache.temporary_cpu.clone();
        let gpu_used=self.commit.cache.temporary_gpu.clone();
        // Exclusive, allocation-free charge handoff; no admission observes the
        // conservative instant where resident and temporary both name OLD.
        let other_resident=self.commit.cache.entries.iter().filter(|(tile,_)|**tile!=self.commit.key.old.tile).map(|(_,e)|e.cpu_bytes).sum::<usize>();
        let cpu=TemporaryCpu::reserve_on_ledger(&cpu_used,self.commit.cache.budget.cpu_bytes.saturating_sub(other_resident),cpu_bytes).expect("exclusive checked resident CPU transfer");
        gpu_used.fetch_add(gpu_bytes,Ordering::AcqRel);
        let candidate_bytes=self.commit.cpu_bytes;
        let tile=self.commit.key.next.tile;
        let cache=self.commit.cache;
        let old=ReplacementCommit{cache:&mut *cache,key:self.commit.key,cpu_bytes:candidate_bytes,gpu_bytes:0}.publish(payload);
        cache.entries.get_mut(&tile).unwrap().readiness=Readiness::Collision;
        self.permit.shrink_to(self.permit.bytes()-candidate_bytes).expect("preflighted collision CPU transfer");
        (old,cpu,TemporaryGpu{used:gpu_used,bytes:gpu_bytes})
    }
    /// Optional CPU-only handoff. Prepay the entire old owner and its
    /// container on the same ledger. A failed loan never vetoes publication.
    /// GPU retirement must still use the separate queue-fenced path.
    pub fn publish_saving_cpu(
        self,
        payload: T,
        header: usize,
        protected: usize,
    ) -> Option<(T, TemporaryCpu)> {
        let cache = &*self.commit.cache;
        let row = &cache.entries[&self.commit.key.old.tile];
        assert_eq!(row.gpu_bytes, 0, "old GPU requires queue retirement");
        let loan = row.cpu_bytes.checked_add(header)
            .and_then(|bytes| cache.reserve_background_cpu(bytes, protected));
        let old = self.exchange(payload);
        loan.map(|credit| (old, credit))
    }
    pub fn publish(self, payload: T) {
        drop(self.exchange(payload));
    }
    fn exchange(self, payload: T) -> T {
        let bytes = self.commit.cpu_bytes;
        // Establish the resident charge before removing its permit coverage.
        // Both operations are inside this exclusive, infallible publication;
        // no budget admission can observe the brief conservative overlap.
        let old = self.commit.publish(payload);
        self.permit.shrink_to(self.permit.bytes()-bytes).expect("preflighted replacement CPU transfer");
        // The remainder still covers OLD until it is dropped or separately paid.
        old
    }
}
impl<T> ReplacementCommit<'_, T> {
    /// Infallible under this exclusive checked borrow. Caller publishes its
    /// prechecked renderer/collider candidate in the SAME frame boundary.
    pub fn publish(self, payload: T) -> T {
        let entry = self
            .cache
            .entries
            .get_mut(&self.key.old.tile)
            .expect("checked resident");
        let old = entry.payload.replace(payload).expect("checked old payload");
        entry.ticket = self.key.next;
        entry.cpu_bytes = self.cpu_bytes;
        entry.gpu_bytes = self.gpu_bytes;
        // A collision-only Source transaction never manufactured a render page.
        // Later camera demand uploads the new payload through the normal path.
        entry.readiness = if entry.readiness == Readiness::Collision && self.gpu_bytes == 0 {
            Readiness::Collision
        } else {
            Readiness::Coarse
        };
        entry.error = None;
        self.cache.in_flight.remove(&self.key.next);
        old
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn old() -> (Cache<&'static str>, Ticket) {
        let mut cache = Cache::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: 128,
            gpu_bytes: 128,
        })
        .unwrap();
        cache
            .reconcile([Demand { cpu_required: false, gpu_requested: true,
                tile: TileId(2, 2),
                priority: 0,
                required: true,
            }])
            .unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(("old", 20))));
        assert!(cache.coarse_ready(ticket, 12));
        (cache, ticket)
    }
    #[test]
    fn old_cpu_handoff_is_optional_and_releases_every_loan() {
        for (limit, header, saved) in [(128, 4, true), (127, 4, false), (128, usize::MAX, false)] {
            let mut cache = Cache::new(Budget {tiles:1, jobs:1, cpu_bytes:limit, gpu_bytes:1}).unwrap();
            let tile = TileId(64, 65);
            let demand = Demand { tile, priority:0, required:false, cpu_required:true, gpu_requested:false };
            for _ in 0..3 {
                cache.reconcile([demand]).unwrap();
                let first = cache.requests()[0];
                assert!(cache.finish(first, Ok(("old", 20))));
                let stale = cache.begin_replacement(first, 0).unwrap();
                assert!(cache.cancel_replacement(&stale));
                let mut worker = cache.reserve_temporary_cpu(64).unwrap();
                assert!(cache.prepare_reserved_replacement(&stale, 24, 0, &mut worker).is_err());
                let key = cache.begin_replacement(first, 0).unwrap();
                let result = cache.prepare_reserved_replacement(&key, 24, 0, &mut worker).unwrap()
                    .publish_saving_cpu("next", header, 20);
                assert_eq!(result.is_some(), saved);
                let current = cache.resident(tile).unwrap();
                assert_eq!(current.ticket, key.next());
                assert_eq!(current.payload, Some("next"));
                assert_eq!(current.readiness, Readiness::Collision);
                if let Some((old, loan)) = &result {
                    assert_eq!(*old, "old");
                    assert!(cache.owns_temporary_cpu(loan));
                    assert_eq!(loan.bytes(), 24);
                }
                assert_eq!(worker.bytes(), 40);
                drop(worker);
                assert_eq!(cache.counts().cpu_bytes, if saved {48} else {24});
                drop(result);
                cache.reconcile([]).unwrap();
                assert_eq!(cache.cpu_headroom(), limit);
                assert_eq!(cache.counts().pending_jobs, 0);
            }
        }
    }

    #[test]
    fn cancelled_uploaded_candidate_frees_source_lane_and_keeps_current_ack_loans(){
        let tile=TileId(2,2);let required=TileId(3,2);
        let mut cache=Cache::new(Budget{tiles:2,jobs:1,cpu_bytes:256,gpu_bytes:128}).unwrap();
        let demand=|tile|Demand{tile,priority:0,required:true,cpu_required:true,gpu_requested:true};
        cache.reconcile([demand(tile)]).unwrap();let old=cache.requests()[0];
        assert!(cache.finish(old,Ok(("accepted World/Scene",20))));assert!(cache.coarse_ready(old,12));
        let key=cache.begin_replacement(old,0).unwrap();let worker=cache.reserve_temporary_cpu(64).unwrap();
        assert!(cache.add_fine_gpu_bytes(old,16),"private candidate upload was really charged");
        cache.reconcile([demand(tile),demand(required)]).unwrap();assert!(cache.requests().is_empty());
        let ack=cache.retire_fine_gpu_bytes(old,16).unwrap();
        assert!(cache.cancel_replacement(&key));drop(worker);
        assert_eq!(cache.resident(tile).unwrap().payload,Some("accepted World/Scene"));
        assert_eq!(cache.resident(tile).unwrap().ticket,old);assert!(cache.playable(tile));
        assert_eq!(cache.counts().gpu_bytes,12);assert_eq!(ack.bytes(),16);
        assert_eq!(cache.counts().external_gpu_bytes,16,"unacknowledged private upload cannot refund early");
        let next=cache.requests();assert_eq!(next.len(),1);assert_eq!(next[0].tile,required);
        assert!(cache.finish(next[0],Ok(("new required Source",24))));assert!(cache.coarse_ready(next[0],8));
        assert!(!cache.cancel_replacement(&key),"stale private completion cannot cancel new work");
        assert_eq!(cache.resident(tile).unwrap().payload,Some("accepted World/Scene"));
        drop(ack);assert_eq!(cache.counts().external_gpu_bytes,0);assert_eq!(cache.counts().gpu_bytes,20);
    }
    #[test]
    fn collision_publication_keeps_old_render_payload_and_loans_until_real_retirement(){
        use std::sync::atomic::AtomicBool;
        struct Payload {id:u8,live:Arc<AtomicBool>}
        impl Drop for Payload {fn drop(&mut self){self.live.store(false,Ordering::Release);}}
        let tile=TileId(53,61);let mut cache=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:128,gpu_bytes:20}).unwrap();
        cache.reconcile([Demand{tile,priority:0,required:true,cpu_required:true,gpu_requested:true}]).unwrap();
        let old=cache.requests()[0];let alive=Arc::new(AtomicBool::new(true));
        assert!(cache.finish(old,Ok((Payload{id:1,live:alive.clone()},20))));assert!(cache.coarse_ready(old,12));
        assert!(cache.reserve_temporary_gpu(16).is_none(),"old plus new image genuinely cannot fit");
        let key=cache.begin_replacement(old,0).unwrap();let mut worker=cache.reserve_temporary_cpu(64).unwrap();
        let (image,cpu,gpu)=cache.prepare_reserved_replacement(&key,24,0,&mut worker).unwrap().publish_collision_retaining_render(Payload{id:2,live:Arc::new(AtomicBool::new(true))});
        assert_eq!(image.id,1);assert!(alive.load(Ordering::Acquire));
        let row=cache.resident(tile).unwrap();assert_eq!(row.ticket,key.next());assert_eq!(row.readiness,Readiness::Collision);assert_eq!((row.cpu_bytes,row.gpu_bytes),(24,0));assert_eq!(row.payload.as_ref().unwrap().id,2);
        assert!(!cache.playable(tile),"new CPU owner must not claim new Fine pixels");
        assert!(cache.replacement_published(&key));assert!(!cache.replacement_current(&key));
        drop(worker);assert_eq!(cache.counts().cpu_bytes,44);assert_eq!(cache.gpu_limit(),8);
        assert!(!cache.reserve_upload(key.next(),16),"live old image cannot be spent as future credit");
        let cpu_counter=cache.temporary_cpu.clone();let gpu_counter=cache.temporary_gpu.clone();
        drop(cache);assert!(alive.load(Ordering::Acquire));assert_eq!(cpu_counter.load(Ordering::Acquire),20);assert_eq!(gpu_counter.load(Ordering::Acquire),12);
        // Renderer/actual submission retains these three after Streaming drops.
        drop(image);assert!(!alive.load(Ordering::Acquire));assert_eq!(cpu_counter.load(Ordering::Acquire),20);
        drop((cpu,gpu));assert_eq!(cpu_counter.load(Ordering::Acquire),0);assert_eq!(gpu_counter.load(Ordering::Acquire),0);
    }
    #[test]
    fn collision_only_replacement_keeps_cpu_support_without_inventing_a_render_page() {
        let tile=TileId(2,2);
        let mut cache=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:128,gpu_bytes:8}).unwrap();
        let cpu=Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false};
        cache.reconcile([cpu]).unwrap();
        let old=cache.requests()[0];
        assert!(cache.finish(old,Ok(("old collider",20))));
        let key=cache.begin_replacement(old,0).unwrap();
        let mut permit=cache.reserve_temporary_cpu(64).unwrap();
        cache.prepare_reserved_replacement(&key,24,0,&mut permit).unwrap().publish("new collider");
        drop(permit);
        let row=cache.resident(tile).unwrap();
        assert_eq!(row.ticket,key.next());
        assert_eq!(row.payload,Some("new collider"));
        assert_eq!(row.readiness,Readiness::Collision);
        assert_eq!((row.cpu_bytes,row.gpu_bytes),(24,0));
        assert!(cache.replacement_published(&key));
        assert!(!cache.reserve_upload(key.next(),8));
        cache.reconcile([Demand{gpu_requested:true,..cpu}]).unwrap();
        // A newly visible CPU world must wait for its real upload, rather than
        // gaining Coarse from the previous collision-only publication.
        assert!(cache.begin_replacement(key.next(),0).is_none());
        assert_eq!(cache.resident(tile).unwrap().readiness,Readiness::Collision);
        assert!(cache.reserve_upload(key.next(),8));
        assert!(cache.coarse_ready(key.next(),8));
        assert_eq!(cache.resident(tile).unwrap().readiness,Readiness::Coarse);
    }
    #[test]
    fn checked_replacement_keeps_old_usable_and_overlap_charged_until_commit() {
        let (mut cache, old) = old();
        let key = cache.begin_replacement(old, 0).unwrap();
        assert!(key.next().generation > old.generation);
        assert!(cache.begin_replacement(old, 0).is_none());
        assert_eq!(cache.resident(old.tile).unwrap().payload, Some("old"));
        let permit = cache.reserve_temporary_cpu(32).unwrap();
        assert!(cache.add_fine_gpu_bytes(old, 16));
        assert!(cache.prepare_replacement(&key, 100, 16).is_err());
        assert_eq!(cache.resident(old.tile).unwrap().ticket, old);
        let previous = cache
            .prepare_replacement(&key, 40, 16)
            .unwrap()
            .publish("new");
        assert_eq!(previous, "old");
        let entry = cache.resident(old.tile).unwrap();
        assert_eq!(entry.ticket, key.next());
        assert_eq!(entry.payload, Some("new"));
        assert_eq!((entry.cpu_bytes, entry.gpu_bytes), (40, 16));
        assert_eq!(cache.counts().pending_jobs, 0);
        assert_eq!(cache.counts().cpu_bytes, 72);
        drop(permit);
        assert_eq!(cache.counts().cpu_bytes, 40);
    }
    #[test]
    fn reset_reupload_and_stale_cancel_do_not_replace_another_owner() {
        let (mut cache, old) = old();
        let key = cache.begin_replacement(old, 0).unwrap();
        cache.reset_render();
        assert!(cache.replacement_current(&key));
        assert!(cache.prepare_replacement(&key, 40, 16).is_err());
        cache.reconcile([]).unwrap();
        assert!(!cache.replacement_current(&key));
        assert!(cache.cancel_replacement(&key));
        assert!(!cache.cancel_replacement(&key));
        assert_eq!(cache.counts().pending_jobs, 0);
        assert_eq!(cache.counts().stale_results, 1);
    }
    #[test]
    fn same_numbered_tickets_from_a_foreign_cache_cannot_cancel_or_publish() {
        let (mut a, old_a) = old();
        let (mut b, old_b) = old();
        assert_eq!(old_a, old_b);
        let ka = a.begin_replacement(old_a, 0).unwrap();
        let kb = b.begin_replacement(old_b, 0).unwrap();
        assert_eq!(ka.next(), kb.next());
        assert!(!b.replacement_current(&ka));
        assert!(!b.cancel_replacement(&ka));
        assert!(b.prepare_replacement(&ka, 40, 0).is_err());
        assert!(b.replacement_current(&kb));
        assert_eq!(b.counts().pending_jobs, 1);
    }
    #[test]
    fn cold_room_proposal_never_retires_required_or_protected_camera_support() {
        let mut cache = Cache::<()>::new(Budget {
            tiles: 3,
            jobs: 1,
            cpu_bytes: 128,
            gpu_bytes: 128,
        })
        .unwrap();
        cache
            .reconcile((0..3).map(|i| Demand { cpu_required: false, gpu_requested: true,
                tile: TileId(i, 0),
                priority: u64::try_from(i).unwrap(),
                required: i == 0,
            }))
            .unwrap();
        for _ in 0..3 {
            let t = cache.requests()[0];
            assert!(cache.finish(t, Ok(((), 30))));
            assert!(cache.coarse_ready(t, 0));
        }
        let pin = cache.reserve_temporary_cpu(16).unwrap();
        let protect = TileId(1, 0);
        assert!(
            cache
                .replacement_room_candidates(60, |t| t == protect)
                .is_none()
        );
        let rows = cache
            .replacement_room_candidates(40, |t| t == protect)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].tile, TileId(2, 0));
        assert!(
            !cache.retire_optional_for_replacement(cache.resident(TileId(0, 0)).unwrap().ticket)
        );
        assert!(cache.retire_optional_for_replacement(rows[0]));
        let permit = cache.reserve_temporary_cpu(40).unwrap();
        assert!(cache.resident(protect).is_some());
        drop(permit);
        drop(pin);
    }
    #[test]
    fn reserved_publication_transfers_candidate_once_and_rejects_foreign_permit() {
        let (mut cache, old) = old();
        let key = cache.begin_replacement(old, 0).unwrap();
        let mut permit = cache.reserve_temporary_cpu(108).unwrap();
        assert!(cache.add_fine_gpu_bytes(old, 16));
        assert!(cache.check_replacement(&key, 40, 16).is_err());
        let (foreign, _) = self::old();
        let other = foreign.reserve_temporary_cpu(80).unwrap();
        assert!(cache.replacement_leaves_temporary_room(&key, 40, &permit, 88));
        assert!(!cache.replacement_leaves_temporary_room(&key, 40, &permit, 89));
        assert!(!cache.replacement_leaves_temporary_room(&key, 40, &other, 0));
        assert!(
            cache
                .check_reserved_replacement(&key, 40, 16, &other)
                .is_err()
        );
        {
            let mut abandoned = cache
                .prepare_reserved_replacement(&key, 40, 16, &mut permit)
                .unwrap();
            let (view, backing) = abandoned.staging();
            assert_eq!(view.counts().cpu_bytes, 128);
            assert_eq!((backing.old(), backing.next()), (old, key.next()));
            assert_eq!(*backing.old_payload(), "old");
            assert_eq!(backing.remaining_bytes(), 48);
            assert!(!backing.same_cache_as(&other));
        }
        assert_eq!(cache.resident(old.tile).unwrap().payload, Some("old"));
        assert_eq!(cache.counts().cpu_bytes, 128);
        cache
            .prepare_reserved_replacement(&key, 40, 16, &mut permit)
            .unwrap()
            .publish("new");
        assert_eq!(cache.counts().cpu_bytes, 108);
        assert_eq!(cache.resident(old.tile).unwrap().payload, Some("new"));
        drop(permit);
        assert_eq!(cache.counts().cpu_bytes, 40);
    }
}
