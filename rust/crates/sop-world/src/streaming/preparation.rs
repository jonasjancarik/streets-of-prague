//! Private preparation consumes an ordinary worker slot but never creates a
//! resident, readiness signal or render owner. Finished products must still
//! pass a fresh live demand and normal cache admission.
use super::{Cache, Ticket, TileId};
use std::sync::{Arc, Weak, atomic::AtomicUsize};

pub struct Preparation {
    ticket: Ticket,
    owner: Weak<AtomicUsize>,
}
impl Preparation {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
}
impl<T> Cache<T> {
    pub fn claim_preparation(&mut self, tile: TileId, external: usize) -> Option<Preparation> {
        if self.in_flight.len().saturating_add(external) >= self.budget.jobs
            || self.entries.contains_key(&tile)
            || self.in_flight.iter().any(|t| t.tile == tile)
        {
            return None;
        }
        self.generation = self.generation.checked_add(1)?;
        let ticket = Ticket {
            tile,
            generation: self.generation,
        };
        self.in_flight.insert(ticket);
        Some(Preparation {
            ticket,
            owner: Arc::downgrade(&self.temporary_cpu),
        })
    }
    /// Convert a just-admitted CPU-only miss into a private worker. Preserve
    /// queue order, generation and in-flight accounting. A subsequent public
    /// demand always receives a fresh ticket, never this worker's result.
    pub fn detach_preparation(&mut self, ticket: Ticket) -> Option<Preparation> {
        let row = self.entries.get(&ticket.tile)?;
        if row.ticket != ticket
            || row.readiness != super::Readiness::Loading
            || !self.in_flight.contains(&ticket)
            || !row.cpu_required() || row.gpu_requested()
            || row.cpu_rejection.is_some() || row.payload.is_some()
            || row.cpu_bytes != 0 || row.gpu_bytes != 0
        {
            return None;
        }
        self.entries.remove(&ticket.tile);
        Some(Preparation { ticket, owner: Arc::downgrade(&self.temporary_cpu) })
    }

    pub fn finish_preparation(&mut self, job: &Preparation) -> bool {
        job.owner.ptr_eq(&Arc::downgrade(&self.temporary_cpu)) && self.in_flight.remove(&job.ticket)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::streaming::{Budget, Demand, Readiness};
    #[test]
    fn ordered_private_job_cannot_publish_over_a_new_demand() {
        let mut cache = Cache::<()>::new(Budget { jobs: 2, ..Default::default() }).unwrap();
        let row = Demand { tile: TileId(64, 62), priority: 0, required: false, cpu_required: true, gpu_requested: false };
        let other = Demand { tile: TileId(64, 63), gpu_requested: true, ..row };
        cache.reconcile([other, row]).unwrap();
        let pair = cache.requests();
        assert_eq!(pair.len(), 2);
        let job = cache.detach_preparation(pair[0]).unwrap();
        assert_eq!(job.ticket().tile, row.tile);
        assert!(cache.detach_preparation(pair[1]).is_none());
        assert_eq!(cache.counts().pending_jobs, 2);
        assert!(cache.resident(row.tile).is_none());
        cache.reconcile([row, other]).unwrap();
        assert!(cache.requests().is_empty());
        assert!(cache.finish_preparation(&job));
        let next = cache.requests()[0];
        assert_ne!(next, pair[0]);
        assert!(!cache.finish(pair[0], Ok(((), 1))));
        assert!(cache.finish(next, Ok(((), 1))));
        assert!(cache.finish(pair[1], Ok(((), 1))));
    }
    #[test]
    fn private_slot_is_scoped_and_never_completes_an_intervening_demand() {
        let mut a = Cache::<()>::new(Budget {
            jobs: 2,
            ..Default::default()
        })
        .unwrap();
        let mut b = Cache::<()>::new(Budget {
            jobs: 2,
            ..Default::default()
        })
        .unwrap();
        let id = TileId(52, 55);
        let job = a.claim_preparation(id, 1).unwrap();
        let foreign = b.claim_preparation(id, 1).unwrap();
        assert_eq!(job.ticket(), foreign.ticket());
        assert!(!a.finish_preparation(&foreign));
        assert!(a.claim_preparation(id, 0).is_none());
        assert!(a.claim_preparation(TileId(55, 58), 1).is_none());
        assert_eq!(a.residents().count(), 0);
        a.reconcile([Demand {
            tile: id,
            priority: 0,
            required: false,
            cpu_required: true,
            gpu_requested: false,
        }])
        .unwrap();
        assert!(a.requests_with_external_jobs(1).is_empty());
        let live = a.requests()[0];
        assert_ne!(job.ticket(), live);
        assert!(a.finish_preparation(&job));
        assert!(!a.finish_preparation(&job));
        assert_eq!(a.counts().pending_jobs, 1);
        assert_eq!(a.resident(id).unwrap().readiness, Readiness::Loading);
        assert!(a.finish(live, Ok(((), 1))));
        assert!(a.claim_preparation(id, 0).is_none());
    }
}
