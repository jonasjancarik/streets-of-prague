//! Retained rails and bed share one target per ticket and memory domain.
//! Borrowing never mints credit. The existing worker loan or GPU ledger
//! must cover the entire result, including the excess over the target.
use sop_world::streaming::{Cache, TemporaryCpu, Ticket};
pub const TARGET: usize = 1024 * 1024;
// Each independently admitted job can retain at most its own preparation
// loan. A dense bed cannot consume the rail worker's credit or vice versa.
pub const LAYER:usize = sop_world::facade_shade::PROJECTION_BYTES;
pub const HARD:usize = 2 * LAYER;
pub fn publish<T>(
    cache: &mut Cache<T>,
    ticket: Ticket,
    bytes: usize,
    other: usize,
    permit: &mut TemporaryCpu,
) -> Result<(), &'static str> {
    if bytes > LAYER || other > LAYER || bytes.checked_add(other).is_none_or(|sum| sum > HARD) {
        return Err("per-tile auxiliary CPU cap");
    }
    if !cache.add_fine_cpu_from_permit(ticket, bytes, permit) {
        return Err("shared CPU budget");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Demand, TileId};
    #[test]
    fn dense_layers_can_retain_only_their_own_paid_work() {
        let mut c = Cache::new(Budget{tiles:1,jobs:1,cpu_bytes:6*TARGET+1,gpu_bytes:1}).unwrap();
        c.reconcile([Demand{tile:TileId(0,0),priority:0,required:true,cpu_required:true,gpu_requested:true}]).unwrap();
        let ticket=c.requests()[0];
        assert!(c.finish(ticket,Ok(((),1))));
        for peer in [0,3*TARGET] {
            let mut loan=c.reserve_temporary_cpu(3*TARGET).unwrap();
            publish(&mut c,ticket,3*TARGET,peer,&mut loan).unwrap();
            assert_eq!(loan.bytes(),0);
        }
        assert_eq!(c.cpu_headroom(),0);
        assert!(c.reserve_temporary_cpu(1).is_none());
    }
    #[test]
    fn actual_metro_pair_borrows_and_releases_without_using_reserved_memory() {
        let (rails, bed) = (274292, 784976);
        let total = rails + bed;
        assert_eq!(total - TARGET, 10692);
        let mut c = Cache::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: total + 1,
            gpu_bytes: total + 1,
        })
        .unwrap();
        c.reconcile([Demand {
            tile: TileId(51, 67),
            required: true,
            cpu_required: true,
            gpu_requested: true,
            priority: 0,
        }])
        .unwrap();
        let t = c.requests()[0];
        assert!(c.finish(t, Ok(((), 1))));
        assert!(c.coarse_ready(t, 1));
        let mut a = c.reserve_temporary_cpu(rails).unwrap();
        publish(&mut c, t, rails, 0, &mut a).unwrap();
        let blocked = c.reserve_temporary_cpu(1).unwrap();
        assert!(c.reserve_temporary_cpu(bed).is_none());
        drop(blocked);
        let mut b = c.reserve_temporary_cpu(bed).unwrap();
        for other in [HARD, usize::MAX] {
            assert_eq!(
                publish(&mut c, t, bed, other, &mut b),
                Err("per-tile auxiliary CPU cap")
            );
            assert_eq!(b.bytes(), bed);
        }
        assert_eq!(
            publish(&mut c, t, bed + 1, rails, &mut b),
            Err("shared CPU budget")
        );
        assert_eq!(b.bytes(), bed);
        publish(&mut c, t, bed, rails, &mut b).unwrap();
        assert_eq!(b.bytes(), 0);
        assert_eq!(c.counts().cpu_bytes, total + 1);
        assert!(c.add_fine_gpu_bytes(t, rails));
        let queued = c.reserve_temporary_gpu(1).unwrap();
        assert!(!c.add_fine_gpu_bytes(t, bed));
        assert_eq!(c.counts().gpu_bytes, rails + 1);
        drop(queued);
        assert!(c.add_fine_gpu_bytes(t, bed));
        assert_eq!(c.counts().gpu_bytes, total + 1);
        for amount in [bed, rails] {
            assert!(c.release_fine_cpu_bytes(t, amount));
            assert!(c.release_fine_gpu_bytes(t, amount));
        }
        assert_eq!((c.counts().cpu_bytes, c.counts().gpu_bytes), (1, 1));
        assert!(c.playable(t.tile));
    }
}
