//! Narrow retained-tile replacement. Old collision/render ownership stays usable
//! while a separately-ticketed candidate shares the existing job/byte limits.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replacement {
    old: Ticket,
    next: Ticket,
}
impl Replacement {
    pub fn old(self) -> Ticket {
        self.old
    }
    pub fn next(self) -> Ticket {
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
impl<T> Cache<T> {
    pub fn begin_replacement(&mut self, old: Ticket, external_jobs: usize) -> Option<Replacement> {
        let entry = self.entries.get(&old.tile)?;
        if entry.ticket != old
            || entry.payload.is_none()
            || !matches!(entry.readiness, Readiness::Coarse | Readiness::Fine)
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
        Some(Replacement { old, next })
    }
    /// GPU loss may move the OLD resident back to Collision; its CPU identity
    /// remains current while the matching candidate waits/reuploads cold data.
    pub fn replacement_current(&self, key: Replacement) -> bool {
        self.in_flight.contains(&key.next)
            && self.entries.get(&key.old.tile).is_some_and(|e| {
                e.ticket == key.old
                    && e.payload.is_some()
                    && matches!(
                        e.readiness,
                        Readiness::Collision | Readiness::Coarse | Readiness::Fine
                    )
            })
    }
    pub fn cancel_replacement(&mut self, key: Replacement) -> bool {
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
        key: Replacement,
        cpu_bytes: usize,
        gpu_bytes: usize,
    ) -> Result<ReplacementCommit<'_, T>> {
        self.check_replacement(key, cpu_bytes, gpu_bytes)?;
        Ok(ReplacementCommit {
            cache: self,
            key,
            cpu_bytes,
            gpu_bytes,
        })
    }
    pub fn check_replacement(
        &self,
        key: Replacement,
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
            gpu <= self.budget.gpu_bytes && gpu_bytes <= self.entries[&key.old.tile].gpu_bytes,
            "replacement staged GPU budget"
        );
        Ok(())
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
        entry.readiness = Readiness::Coarse;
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
            .reconcile([Demand {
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
    fn checked_replacement_keeps_old_usable_and_overlap_charged_until_commit() {
        let (mut cache, old) = old();
        let key = cache.begin_replacement(old, 0).unwrap();
        assert!(key.next().generation > old.generation);
        assert!(cache.begin_replacement(old, 0).is_none());
        assert_eq!(cache.resident(old.tile).unwrap().payload, Some("old"));
        let permit = cache.reserve_temporary_cpu(32).unwrap();
        assert!(cache.add_fine_gpu_bytes(old, 16));
        assert!(cache.prepare_replacement(key, 100, 16).is_err());
        assert_eq!(cache.resident(old.tile).unwrap().ticket, old);
        let previous = cache
            .prepare_replacement(key, 40, 16)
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
        assert!(cache.replacement_current(key));
        assert!(cache.prepare_replacement(key, 40, 16).is_err());
        cache.reconcile([]).unwrap();
        assert!(!cache.replacement_current(key));
        assert!(cache.cancel_replacement(key));
        assert!(!cache.cancel_replacement(key));
        assert_eq!(cache.counts().pending_jobs, 0);
        assert_eq!(cache.counts().stale_results, 1);
    }
}
