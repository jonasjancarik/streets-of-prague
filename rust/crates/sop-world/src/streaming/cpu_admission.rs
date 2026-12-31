//! Typed retained-packet backpressure. Source/decoder errors are not retryable here.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CpuRejection {
    pub needed_bytes: usize,
    pub used_bytes: usize,
    pub temporary_bytes: usize,
    pub limit_bytes: usize,
}
pub struct RetainedPermit {
    ticket: Ticket,
    permit: TemporaryCpu,
}
impl RetainedPermit {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn bytes(&self) -> usize {
        self.permit.bytes()
    }
}
impl<T> Cache<T> {
    /// Synchronous handoff from an actual same-cache cold worker. The existing
    /// retained publication checks own the loan until payload admission/drop.
    pub fn finish_prepared(&mut self, ticket: Ticket, result: Result<(T, usize)>, permit: TemporaryCpu) -> bool {
        self.finish_reserved(ticket, result, RetainedPermit { ticket, permit })
    }
    /// Atomic CPU/Scene handoff. The infallible host commit runs once while
    /// this exact cold loan still covers any refused external source owner.
    /// `admitted` is actual payload admission, not merely worker acknowledgement.
    pub fn finish_prepared_then(&mut self, ticket:Ticket, result:Result<(T,usize)>, permit:TemporaryCpu,
        on_admitted:impl FnOnce(bool))->bool {
        self.finish_reserved_then(ticket,result,RetainedPermit{ticket,permit},on_admitted)
    }
    pub fn reserve_retained_retry(&self, ticket: Ticket) -> Option<RetainedPermit> {
        let e = self.entries.get(&ticket.tile)?;
        if e.ticket != ticket || e.readiness != Readiness::Queued {
            return None;
        }
        let bytes = e.cpu_rejection?.needed_bytes;
        Some(RetainedPermit {
            ticket,
            permit: self.reserve_temporary_cpu(bytes)?,
        })
    }
    pub fn cpu_headroom(&self) -> usize {
        let used = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>()
            + self.temporary_cpu.load(Ordering::Acquire);
        self.budget.cpu_bytes.saturating_sub(used)
    }
    /// A queued retry still carries the measured requirement. The host MUST
    /// reserve it in requests_admitted before Loading. Test the live limit:
    /// the original sample remains diagnostic evidence even after growth.
    pub fn requeue_cpu_capacity(&mut self) -> usize {
        let mut count = 0;
        for e in self.entries.values_mut() {
            if e.readiness == Readiness::Failed
                && e.cpu_rejection
                    .is_some_and(|r| r.needed_bytes <= self.budget.cpu_bytes)
            {
                e.readiness = Readiness::Queued;
                e.error = None;
                count += 1;
            }
        }
        count
    }
    /// Transfer only this cache's actual retained-size reservation. Any stale,
    /// foreign or refused payload is destroyed while its permit is still live.
    /// This does not change conservative R1 worker-envelope publication.
    pub fn finish_reserved(
        &mut self,
        ticket: Ticket,
        result: Result<(T, usize)>,
        reserved: RetainedPermit,
    ) -> bool {
        self.finish_reserved_then(ticket,result,reserved,|_|{})
    }
    fn finish_reserved_then(&mut self,ticket:Ticket,result:Result<(T,usize)>,reserved:RetainedPermit,
        on_admitted:impl FnOnce(bool))->bool {
        let RetainedPermit {
            ticket: reserved_ticket,
            mut permit,
        } = reserved;
        if reserved_ticket != ticket || !self.owns_temporary_cpu(&permit) {
            on_admitted(false);
            drop(result);
            drop(permit);
            return false;
        }
        if !self.in_flight.remove(&ticket) {
            on_admitted(false);
            drop(result);
            drop(permit);
            return false;
        }
        if self
            .entries
            .get(&ticket.tile)
            .is_none_or(|e| e.ticket != ticket)
        {
            self.stale_results += 1;
            on_admitted(false);
            drop(result);
            drop(permit);
            return false;
        }
        let temporary = self.temporary_cpu.load(Ordering::Acquire);
        let used = self.entries.values().map(|e| e.cpu_bytes).sum::<usize>() + temporary;
        let e = self.entries.get_mut(&ticket.tile).unwrap();
        e.cpu_rejection = None;
        let admitted=match result {
            Ok((payload, bytes))
                if e.payload.is_none()
                    && bytes <= permit.bytes()
                    && bytes <= self.budget.cpu_bytes.saturating_sub(used - permit.bytes()) =>
            {
                e.payload = Some(payload);
                e.cpu_bytes = bytes;
                e.readiness = Readiness::Collision;
                e.error = None;
                // Exclusive synchronous publication: establish the resident
                // charge first, then remove that same amount from the permit.
                permit.shrink_to(permit.bytes()-bytes).expect("preflighted resident CPU transfer");
                true
            }
            Ok((payload, needed_bytes)) => {
                e.readiness = Readiness::Failed;
                e.error = Some("CPU residency budget exhausted".into());
                e.cpu_rejection = Some(CpuRejection {
                    needed_bytes,
                    used_bytes: used,
                    temporary_bytes: temporary,
                    limit_bytes: self.budget.cpu_bytes,
                });
                drop(payload);
                false
            }
            Err(error) => {
                e.readiness = Readiness::Failed;
                e.error = Some(format!("{error:#}"));
                false
            }
        };
        on_admitted(admitted);
        drop(permit);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    struct Probe {
        used: Option<Arc<AtomicUsize>>,
        minimum: usize,
        dropped: Arc<AtomicUsize>,
    }
    impl Drop for Probe {
        fn drop(&mut self) {
            if let Some(used) = &self.used {
                assert!(
                    used.load(Ordering::Acquire) >= self.minimum,
                    "payload lost reservation before destructor"
                );
            }
            self.dropped.fetch_add(1, Ordering::AcqRel);
        }
    }
    fn payload(dropped: &Arc<AtomicUsize>) -> Probe {
        Probe {
            used: None,
            minimum: 0,
            dropped: dropped.clone(),
        }
    }
    fn blocked() -> (Cache<Probe>, Ticket, TemporaryCpu, Arc<AtomicUsize>) {
        let mut c = Cache::new(Budget {
            tiles: 2,
            jobs: 2,
            cpu_bytes: 128,
            gpu_bytes: 128,
        })
        .unwrap();
        c.reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(50, 60),
            required: true,
            priority: 0,
        }])
        .unwrap();
        let t = c.requests()[0];
        let block = c.reserve_temporary_cpu(100).unwrap();
        let dropped = Arc::new(AtomicUsize::new(0));
        assert!(c.finish(t, Ok((payload(&dropped), 64))));
        assert_eq!(
            c.resident(t.tile).unwrap().cpu_rejection,
            Some(CpuRejection {
                needed_bytes: 64,
                used_bytes: 100,
                temporary_bytes: 100,
                limit_bytes: 128
            })
        );
        (c, t, block, dropped)
    }
    #[test]
    fn scene_commit_observes_retained_charge_and_refusal_keeps_cold_loan_until_drop(){
        let mut c=Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:128,gpu_bytes:128}).unwrap();
        c.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:TileId(2,1),required:true,priority:0}]).unwrap();
        let t=c.requests()[0];let dropped=Arc::new(AtomicUsize::new(0));
        let loan=c.reserve_temporary_cpu(96).unwrap();let used=c.temporary_cpu.clone();let mut calls=0;
        assert!(c.finish_prepared_then(t,Ok((payload(&dropped),64)),loan,|admitted|{calls+=1;assert!(admitted);assert_eq!(used.load(Ordering::Acquire),32);}));
        assert_eq!(calls,1);assert_eq!(c.counts().cpu_bytes,64);
        c.reconcile([]).unwrap();assert_eq!(dropped.load(Ordering::Acquire),1);
        c.reconcile([Demand{ cpu_required: false, gpu_requested: true,tile:t.tile,required:true,priority:0}]).unwrap();let next=c.requests()[0];
        let loan=c.reserve_temporary_cpu(96).unwrap();let used=c.temporary_cpu.clone();
        c.reconcile([]).unwrap();
        assert!(!c.finish_prepared_then(next,Ok((Probe{used:Some(used.clone()),minimum:96,dropped:dropped.clone()},64)),loan,|admitted|{calls+=1;assert!(!admitted);assert_eq!(used.load(Ordering::Acquire),96);}));
        assert_eq!(calls,2);assert_eq!(dropped.load(Ordering::Acquire),2);assert_eq!(c.counts().cpu_bytes,0);
    }
    #[test]
    fn pressure_release_reserves_measured_packet_and_transfers_without_double_charge() {
        let (mut c, t, block, dropped) = blocked();
        assert_eq!(c.requeue_cpu_capacity(), 1);
        assert!(c.reserve_retained_retry(t).is_none());
        assert!(
            c.requests_admitted(0, |c, t| c.reserve_retained_retry(t).is_some())
                .is_empty()
        );
        assert_eq!(c.requeue_cpu_capacity(), 0);
        assert_eq!(c.counts().pending_jobs, 0);
        drop(block);
        let permit = c.reserve_retained_retry(t).unwrap();
        assert_eq!(permit.bytes(), 64);
        assert_eq!(c.requests(), [t]);
        assert_eq!(c.counts().cpu_bytes, 64);
        assert!(c.finish_reserved(t, Ok((payload(&dropped), 64)), permit));
        assert_eq!(c.counts().cpu_bytes, 64);
        assert_eq!(c.cpu_headroom(), 64);
        assert!(c.resident(t.tile).unwrap().payload.is_some());
        assert!(c.resident(t.tile).unwrap().cpu_rejection.is_none());
    }
    #[test]
    fn stale_foreign_and_changed_size_destroy_payload_before_permit_release() {
        let (mut c, t, block, dropped) = blocked();
        drop(block);
        c.requeue_cpu_capacity();
        let permit = c.reserve_retained_retry(t).unwrap();
        let used = c.temporary_cpu.clone();
        c.requests();
        c.reconcile([]).unwrap();
        assert!(!c.finish_reserved(
            t,
            Ok((
                Probe {
                    used: Some(used),
                    minimum: 64,
                    dropped: dropped.clone()
                },
                64
            )),
            permit
        ));
        assert_eq!(c.counts().cpu_bytes, 0);
        let (mut c, t, block, dropped) = blocked();
        drop(block);
        c.requeue_cpu_capacity();
        let permit = c.reserve_retained_retry(t).unwrap();
        let used = c.temporary_cpu.clone();
        c.requests();
        let mut foreign = Cache::<Probe>::new(Budget {
            tiles: 2,
            jobs: 2,
            cpu_bytes: 128,
            gpu_bytes: 128,
        })
        .unwrap();
        foreign
            .reconcile([Demand { cpu_required: false, gpu_requested: true,
                tile: t.tile,
                required: true,
                priority: 0,
            }])
            .unwrap();
        assert_eq!(foreign.requests(), [t]);
        assert!(!foreign.finish_reserved(
            t,
            Ok((
                Probe {
                    used: Some(used),
                    minimum: 64,
                    dropped: dropped.clone()
                },
                64
            )),
            permit
        ));
        assert_eq!(foreign.counts().pending_jobs, 1);
        assert_eq!(c.counts().cpu_bytes, 0);
        assert!(c.finish(t, Err(anyhow::anyhow!("semantic source error"))));
        assert_eq!(c.requeue_cpu_capacity(), 0);
        let (mut c, t, block, dropped) = blocked();
        drop(block);
        c.requeue_cpu_capacity();
        let permit = c.reserve_retained_retry(t).unwrap();
        let used = c.temporary_cpu.clone();
        c.requests();
        assert!(c.finish_reserved(
            t,
            Ok((
                Probe {
                    used: Some(used),
                    minimum: 64,
                    dropped: dropped.clone()
                },
                80
            )),
            permit
        ));
        assert_eq!(c.counts().cpu_bytes, 0);
        assert_eq!(
            c.resident(t.tile)
                .unwrap()
                .cpu_rejection
                .unwrap()
                .needed_bytes,
            80
        );
        assert_eq!(c.requeue_cpu_capacity(), 1);
        let permit = c.reserve_retained_retry(t).unwrap();
        assert_eq!(permit.bytes(), 80);
        c.requests();
        assert!(c.finish_reserved(t, Ok((payload(&dropped), 80)), permit));
        assert_eq!(c.counts().cpu_bytes, 80);
    }
    #[test]
    fn growth_retries_a_previously_oversized_packet_only_with_real_credit() {
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 1, cpu_bytes: 64, gpu_bytes: 64,
        }).unwrap();
        let tile = TileId(1, 3);
        cache.reconcile([Demand {
            tile, priority: 0, required: false, cpu_required: true, gpu_requested: false,
        }]).unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 80))));
        assert_eq!(cache.requeue_cpu_capacity(), 0);
        let busy = cache.reserve_temporary_cpu(24).unwrap();
        cache.set_memory_limits(96, 64).unwrap();
        assert_eq!(cache.requeue_cpu_capacity(), 1);
        assert_eq!(cache.resident(tile).unwrap().cpu_rejection.unwrap().limit_bytes, 64);
        assert!(cache.reserve_retained_retry(ticket).is_none());
        drop(busy);
        let permit = cache.reserve_retained_retry(ticket).unwrap();
        assert_eq!(cache.requests(), [ticket]);
        assert!(cache.finish_reserved(ticket, Ok(((), 80)), permit));
        assert_eq!(cache.counts().cpu_bytes, 80);
        assert!(cache.resident(tile).unwrap().cpu_rejection.is_none());
    }

    #[test]
    fn semantic_error_even_with_matching_text_is_never_auto_retried() {
        let (mut c, t, block, _) = blocked();
        drop(block);
        assert!(c.retry(t.tile));
        c.requests();
        assert!(c.finish(t, Err(anyhow::anyhow!("CPU residency budget exhausted"))));
        assert!(c.resident(t.tile).unwrap().cpu_rejection.is_none());
        assert_eq!(c.requeue_cpu_capacity(), 0);
        assert!(c.requests().is_empty());
    }
}
