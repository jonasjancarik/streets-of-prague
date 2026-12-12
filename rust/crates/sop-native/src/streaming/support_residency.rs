//! A transient support query is not itself a cache allocation failure.
use sop_world::{
    streaming::{Cache, Demand, Readiness, TileId},
    tile_job::physics_budget::WORKER_BYTES,
};

/// Keep already paid, still wanted CPU worlds when the largest worker fits
/// alongside every current charge. While parking alone holds the worker lane,
/// a second cook cannot start. A missing required payload still takes priority,
/// as does a refused reservation for the in-flight job's measured remainder.
/// Do not start new optional tile loads here.
/// These rows stay optional in the final 49-slot union, and the normal queue
/// fence still owns any render retirement.
pub(super) fn retain<T>(
    cache: &Cache<T>,
    demand: &mut Vec<Demand>,
    pinned: Option<TileId>,
    needs_room: bool,
    parking_only: bool,
) {
    let occupied = parking_only
        && demand
            .iter()
            .filter(|d| d.required || d.cpu_required)
            .all(|d| cache.resident(d.tile).is_some_and(|r| r.payload.is_some()));
    let spare = !needs_room
        && (occupied || cache.cpu_headroom() >= WORKER_BYTES)
        && !cache.residents().any(|r| r.cpu_rejection.is_some());
    demand.retain_mut(|row| {
        if row.required || row.cpu_required || Some(row.tile) == pinned {
            return true;
        }
        if !spare {
            return false;
        }
        let Some(resident) = cache.resident(row.tile) else {
            return false;
        };
        if resident.payload.is_none() || resident.readiness == Readiness::Failed {
            return false;
        }
        row.gpu_requested &= matches!(resident.readiness, Readiness::Coarse | Readiness::Fine);
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;

    #[test]
    fn support_keeps_paid_neighbors_only_while_a_complete_worker_fits() {
        let mut cache = Cache::new(Budget {
            tiles: 5,
            jobs: 2,
            cpu_bytes: WORKER_BYTES + 20,
            gpu_bytes: 100,
        })
        .unwrap();
        let row = |x| Demand {
            tile: TileId(x, 0),
            priority: 1,
            required: x == 0,
            cpu_required: x == 1,
            gpu_requested: true,
        };
        cache.reconcile([row(3), row(4)]).unwrap();
        let work = cache.requests();
        for &ticket in &work {
            assert!(cache.finish(ticket, Ok(((), 10))));
        }
        let ready = work[0];
        assert!(cache.reserve_upload(ready, 10));
        assert!(cache.coarse_ready(ready, 10));
        let plan = |cache: &Cache<()>, pressure| {
            let mut rows = (0..6).map(row).collect();
            retain(cache, &mut rows, Some(TileId(2, 0)), pressure, false);
            rows
        };
        let kept = plan(&cache, false);
        assert_eq!(kept.len(), 5);
        for d in &kept[3..] {
            assert!(!d.required && !d.cpu_required);
            assert_eq!(d.gpu_requested, d.tile == ready.tile);
        }
        assert_eq!(plan(&cache, true).len(), 3);
        let loan = cache.reserve_temporary_cpu(1).unwrap();
        assert_eq!(plan(&cache, false).len(), 3);
        let mut waiting = kept.clone();
        retain(&cache, &mut waiting, None, false, true);
        assert_eq!(waiting.len(), 2);
        let mut paid = vec![row(3), row(4)];
        paid[0].cpu_required = true;
        retain(&cache, &mut paid, None, false, true);
        assert_eq!(paid.len(), 2);
        retain(&cache, &mut paid, None, true, true);
        assert_eq!(paid.len(), 1);
        drop(loan);
        assert!(cache.reconcile(kept).unwrap().is_empty());
        assert_eq!(cache.resident(ready.tile).unwrap().ticket, ready);
        assert_eq!(cache.counts().cpu_bytes, 20);
    }
}
