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
    pub fn finish_preparation(&mut self, job: &Preparation) -> bool {
        job.owner.ptr_eq(&Arc::downgrade(&self.temporary_cpu)) && self.in_flight.remove(&job.ticket)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::streaming::{Budget, Demand, Readiness};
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
