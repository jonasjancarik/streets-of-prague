//! A transient support query is not itself a cache allocation failure.
use sop_world::{
    streaming::{Cache, Demand, Readiness, TileId},
    tile_job::physics_budget::WORKER_BYTES,
};

/// A current worker is already charged. Reuse its projected retention
/// limit for existing tickets, never for a new job or a new image.
pub(super) fn retain<T>(
    cache: &Cache<T>,
    demand: &mut Vec<Demand>,
    pinned: Option<TileId>,
    refused: bool,
    parking_only: bool,
    limit: usize,
) {
    let occupied = parking_only
        && demand
            .iter()
            .filter(|d| d.required || d.cpu_required)
            .all(|d| cache.resident(d.tile).is_some_and(|r| r.payload.is_some()));
    let blocked = refused || cache.residents().any(|r| r.cpu_rejection.is_some());
    let spare = occupied || cache.counts().cpu_bytes <= limit;
    demand.retain_mut(|row| {
        if row.required || row.cpu_required || Some(row.tile) == pinned {
            return true;
        }
        if blocked {
            return false;
        }
        let Some(resident) = cache.resident(row.tile) else {
            return false;
        };
        // A wanted job already owns its credit. Dropping its empty row
        // cannot reclaim that credit and would repeat the same build.
        if resident.readiness == Readiness::Loading {
            row.gpu_requested = false;
            return true;
        }
        if resident.payload.is_none() || resident.readiness == Readiness::Failed {
            return false;
        }
        // A partly installed page already owns its complete reservation.
        // Releasing it here also loses the in-order texture upload cursor.
        row.gpu_requested &= resident.gpu_bytes != 0
            || matches!(resident.readiness, Readiness::Coarse | Readiness::Fine);
        true
    });
    if !spare && !blocked {
        trim_optional_cpu(cache, demand, pinned, limit);
    }
}

// A smaller target has a known shortfall. Account for omitted streets
// first, then shed only enough optional payloads to cover the balance.
// Keep the render investment when an equally useful CPU-only row can go.
// This is a retention decision. Actual admission still waits for release.
fn trim_optional_cpu<T>(
    cache: &Cache<T>, demand: &mut Vec<Demand>, pinned: Option<TileId>, limit: usize,
) {
    let mut excess = cache.counts().cpu_bytes.saturating_sub(limit);
    let mut candidates = arrayvec::ArrayVec::<_, { super::CPU_WORLDS }>::new();
    for r in cache.residents() {
        if excess == 0 { return; }
        if r.cpu_bytes == 0 || pinned == Some(r.ticket.tile) { continue; }
        let mut roles = demand.iter().filter(|d| d.tile == r.ticket.tile).peekable();
        if roles.peek().is_none() {
            excess = excess.saturating_sub(r.cpu_bytes);
            continue;
        }
        let Some(priority) = roles.try_fold(u64::MAX, |p, d| {
            (!d.required && !d.cpu_required).then_some(p.min(d.priority))
        }) else { continue };
        candidates.push((r, priority));
    }
    candidates.sort_unstable_by_key(|(r, priority)| (
        std::cmp::Reverse(*priority), r.gpu_bytes != 0, r.ticket.generation,
    ));
    for (r, _) in candidates {
        if excess == 0 { break; }
        demand.retain(|d| d.tile != r.ticket.tile);
        excess = excess.saturating_sub(r.cpu_bytes);
    }
}

/// A busy cook alone must not retire an already admitted image. A real
/// resource wait takes priority, including when a CPU pin overlaps the ring.
/// No additional owner or render demand is introduced here. The independent
/// required GPU claim may still select this image as an eviction victim.
pub(super) fn defer_images<T>(
    cache: &Cache<T>,
    demand: &mut [Demand],
    pinned: Option<TileId>,
    keep_paid: bool,
) {
    for row in demand {
        if row.required || pinned == Some(row.tile) {
            continue;
        }
        row.gpu_requested &= keep_paid
            && cache.resident(row.tile).is_some_and(|r| {
                r.gpu_bytes != 0 && r.payload.is_some() && r.readiness != Readiness::Failed
            });
    }
}

const IDLE:u64=u64::MAX-1;

/// Reuse paid worlds after the whole CPU and image union is known. The
/// cache's CPU slots are independent of the renderer's 49 picture slots.
/// Never request a fetch, revive a failed job or claim an image here.
pub(super) fn reuse_support<T>(
    cache: &Cache<T>, demand: &mut Vec<Demand>, cpu_limit: usize,
    distance: impl Fn(&T) -> f64,
) -> usize {
    if cache.residents().any(|r| r.cpu_rejection.is_some()) { return 0; }
    let slots = demand.capacity().min(cache.tile_limit());
    if demand.len() >= slots {
        demand.sort_unstable_by_key(|r| r.tile);
        demand.dedup_by(|row, retained| {
            if row.tile != retained.tile { return false; }
            super::merge_demand_role(retained, *row);
            true
        });
    }
    let room = slots.saturating_sub(demand.len());
    if room == 0 { return 0; }

    // Only keep an omitted in-flight constructor when a second worker
    // fits. A published street keeps its CPU identity through GPU release.
    let spare = cache.cpu_headroom() >= 2 * WORKER_BYTES;
    let mut candidates = arrayvec::ArrayVec::<_, { super::CPU_WORLDS }>::new();
    for r in cache.residents().take(super::CPU_WORLDS) {
        let eligible = match r.readiness {
            Readiness::Collision | Readiness::Coarse | Readiness::Fine => r.payload.is_some(),
            Readiness::Loading => spare && !r.gpu_requested() && r.gpu_bytes == 0
                && (r.cpu_required() || r.priority() == IDLE),
            _ => false,
        };
        if eligible && !demand.iter().any(|d| d.tile == r.ticket.tile) {
            candidates.push((r, 0_f64));
        }
    }
    // The full union is already protected. Rank only if some remaining
    // paid pages must leave. A recent draw is no measure of proximity
    // to the physical actors that can need support on the next step.
    let mut excess = cache.counts().cpu_bytes.saturating_sub(cpu_limit);
    if excess != 0 || candidates.len() > room {
        for (r, d) in &mut candidates {
            *d = r.payload.as_ref().map_or(0., &distance);
        }
        candidates.sort_unstable_by(|(a, x), (b, y)| {
            x.total_cmp(y).then(b.cpu_required().cmp(&a.cpu_required()))
                .then(b.ticket.generation.cmp(&a.ticket.generation))
        });
        while excess != 0 || candidates.len() > room {
            let Some((r, _)) = candidates.pop() else { break; };
            excess = excess.saturating_sub(r.cpu_bytes);
        }
    }
    let mut kept = 0;
    for (r, _) in candidates {
        demand.push(Demand { tile: r.ticket.tile, priority: IDLE,
            required: false, cpu_required: false, gpu_requested: false });
        if r.priority() != IDLE { kept += r.cpu_bytes; }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;

    fn reuse_support<T>(cache: &Cache<T>, demand: &mut Vec<Demand>, cpu_limit: usize) -> usize {
        super::reuse_support(cache, demand, cpu_limit, |_| 0.)
    }

    #[test]
    fn current_contact_beats_recent_image_without_requiring_either() {
        let mut cache = Cache::new(Budget {
            tiles: 4, jobs: 2, cpu_bytes: 3 * WORKER_BYTES, gpu_bytes: 100,
        }).unwrap();
        let pages = [scatter_cpu(TileId(5, 6)), scatter_cpu(TileId(7, 8))];
        cache.reconcile(pages).unwrap();
        let tickets = cache.requests();
        assert_eq!(tickets.len(), 2);
        for (n, &ticket) in tickets.iter().enumerate() {
            assert!(cache.finish(ticket, Ok((n, 20))));
        }
        // A soft overage releases the optional images. Reconcile only
        // after the CPU pass, so a paid neighbour can keep its identity.
        let mut rows = Vec::with_capacity(4);
        rows.extend(pages.map(|row| Demand { gpu_requested: true, cpu_required: false, ..row }));
        super::retain(&cache, &mut rows, None, true, false, 20);
        assert!(rows.is_empty());
        super::reuse_support(&cache, &mut rows, 20, |n| [5., 240.][*n]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].tile, tickets[0].tile);
        assert!(!rows[0].required && !rows[0].cpu_required && !rows[0].gpu_requested);
        assert_eq!(cache.reconcile(rows).unwrap()[0], tickets[1]);
        assert!(cache.requests().is_empty());
    }

    fn limit<T>(cache: &Cache<T>) -> usize {
        super::super::worker_pool::retained_limit(cache, cache.cpu_limit(), None, 0)
    }

    // Reduced CPU-only demand transitions. The rail trace does not identify
    // which owner dropped the ticket at reconciliation.
    fn scatter_cpu(tile: TileId) -> Demand {
        Demand {
            tile,
            priority: 0,
            required: false,
            cpu_required: true,
            gpu_requested: false,
        }
    }

    #[test]
    fn paid_build_does_not_cancel_its_own_ticket_or_empty_the_support_cache() {
        use sop_world::tile_job::physics_budget::WorkerBudget;
        use super::super::worker_pool::retained_limit;
        const MIB: usize = 1024 * 1024;
        let mut cache = Cache::<()>::new(Budget {
            tiles: 4, jobs: 2, cpu_bytes: 1024 * MIB, gpu_bytes: 128,
        }).unwrap();
        let floors = [scatter_cpu(TileId(57, 66)), scatter_cpu(TileId(56, 61))];
        cache.reconcile(floors).unwrap();
        let original = cache.requests();
        for &ticket in &original { assert!(cache.finish(ticket, Ok(((), 32 * MIB)))); }
        let eye = Demand { tile: TileId(50, 64), cpu_required: false, gpu_requested: true,
            required: false, priority: 1 };
        cache.reconcile([floors[0], floors[1], eye]).unwrap();
        let ticket = cache.requests()[0];
        let worker = cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
        let _held = cache.reserve_temporary_cpu(cache.cpu_headroom() - 374 * MIB).unwrap();
        let before = cache.counts().cpu_bytes;
        for _ in 0..3 {
            let room = retained_limit(&cache, cache.cpu_limit(), None, worker.bytes());
            let mut rows = Vec::with_capacity(4);
            rows.push(eye);
            retain(&cache, &mut rows, None, false, false, room);
            reuse_support(&cache, &mut rows, room);
            assert_eq!(rows.len(), 3);
            assert!(rows.iter().all(|d| !d.gpu_requested && !d.cpu_required && !d.required));
            assert!(cache.reconcile(rows).unwrap().is_empty());
            assert_eq!(cache.resident(eye.tile).unwrap().ticket, ticket);
            assert_eq!(cache.counts().pending_jobs, 1);
            assert_eq!(cache.counts().cpu_bytes, before);
            assert!(cache.reserve_temporary_cpu(WORKER_BYTES).is_none());
        }
        // The parking pass at 53.64 was cancelling this wanted job
        // every four frames with 65 MiB left. It has no resident bytes.
        let tight = cache.reserve_temporary_cpu(cache.cpu_headroom() - 65 * MIB).unwrap();
        let room = retained_limit(&cache, cache.cpu_limit(), None, worker.bytes());
        assert!(cache.counts().cpu_bytes <= room);
        assert!(cache.reserve_temporary_cpu(WORKER_BYTES).is_none());
        let tightest = cache.reserve_temporary_cpu(64 * MIB).unwrap();
        assert!(cache.counts().cpu_bytes > room);
        let mut rows = vec![eye];
        retain(&cache, &mut rows, None, false, false, room);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].gpu_requested);
        assert_eq!(cache.resident(eye.tile).unwrap().ticket, ticket);
        retain(&cache, &mut rows, None, true, false, room);
        assert!(rows.is_empty());
        drop((tightest, tight));
        // A genuine shortfall of 10 MiB requires a single 32 MiB page.
        // Never spend a pending refund or release the active worker.
        let mut rows = Vec::with_capacity(4);
        rows.push(eye);
        reuse_support(&cache, &mut rows, limit(&cache));
        assert_eq!(rows.len(), 2);
        assert_eq!(cache.counts().cpu_bytes, before);
        let retired = cache.reconcile(rows).unwrap();
        assert_eq!(retired.len(), 1);
        assert!(original.contains(&retired[0]));
        assert_eq!(cache.counts().cpu_bytes, before - 32 * MIB);
        assert!(cache.finish(ticket, Ok(((), 16 * MIB))));
        assert_eq!(cache.counts().stale_results, 0);
    }

    fn dispatched_scatter() -> (Cache<()>, sop_world::streaming::Ticket) {
        let mut cache = Cache::new(Budget {
            tiles: 2,
            jobs: 2,
            cpu_bytes: WORKER_BYTES,
            gpu_bytes: 128,
        })
        .unwrap();
        cache.reconcile([scatter_cpu(TileId(63, 63))]).unwrap();
        let jobs = cache.requests();
        assert_eq!(jobs.len(), 1);
        let ticket = jobs[0];
        let r = cache.resident(ticket.tile).unwrap();
        assert_eq!(r.readiness, Readiness::Loading);
        assert!(r.cpu_required() && !r.gpu_requested() && r.payload.is_none());
        assert_eq!(cache.cpu_headroom(), WORKER_BYTES);
        (cache, ticket)
    }

    fn next_scatter(cache: &Cache<()>, full: bool) -> Vec<Demand> {
        let mut rows = Vec::with_capacity(2);
        rows.push(scatter_cpu(TileId(62, 62)));
        if full {
            rows.push(scatter_cpu(TileId(61, 64)));
        }
        reuse_support(cache, &mut rows, limit(cache));
        rows
    }

    // With only one worker of headroom an omitted loading row loses its cache
    // identity. Renewing demand must reject the stale result.
    #[test]
    fn omitted_scatter_at_one_worker_retires_loading_and_renewal_gets_new_ticket() {
        let (mut cache, old) = dispatched_scatter();
        let rows = next_scatter(&cache, false);
        assert_eq!(cache.reconcile(rows).unwrap(), vec![old]);
        assert!(cache.resident(old.tile).is_none());
        assert_eq!(cache.counts().pending_jobs, 1);
        let next = scatter_cpu(TileId(62, 62));
        let jobs = cache.requests();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].tile, next.tile);
        cache.reconcile([next, scatter_cpu(old.tile)]).unwrap();
        let renewed = cache.resident(old.tile).unwrap();
        assert_ne!(renewed.ticket, old);
        assert_eq!(renewed.readiness, Readiness::Queued);
        let replacement = renewed.ticket;
        assert!(cache.requests().is_empty());
        assert!(!cache.finish(old, Ok(((), 32))));
        assert_eq!(cache.counts().stale_results, 1);
        let current = cache.resident(old.tile).unwrap();
        assert_eq!(current.ticket, replacement);
        assert!(current.payload.is_none());
        assert_eq!(cache.requests(), vec![replacement]);
        assert!(cache.finish(replacement, Ok(((), 32))));
        assert!(cache.finish(jobs[0], Ok(((), 32))));
        assert_eq!(cache.counts().collision_ready, 2);
    }

    #[test]
    fn two_worker_scatter_keeps_dispatched_job_across_probes_until_publication() {
        let (mut cache, old) = dispatched_scatter();
        cache.set_memory_limits(2 * WORKER_BYTES + 32, 128).unwrap();
        for _ in 0..2 {
            let rows = next_scatter(&cache, false);
            assert_eq!(rows.len(), 2);
            assert!(!rows[1].cpu_required && !rows[1].gpu_requested);
            assert!(cache.reconcile(rows).unwrap().is_empty());
            assert_eq!(cache.resident(old.tile).unwrap().readiness, Readiness::Loading);
        }
        assert!(cache.finish(old, Ok(((), 32))));
        assert!(cache.reconcile([scatter_cpu(old.tile)]).unwrap().iter().all(|t| *t != old));
        assert_eq!(cache.resident(old.tile).unwrap().ticket, old);
        assert!(cache.requests().is_empty());
    }

    #[test]
    fn opening_keeps_only_dispatched_cpu_work_in_spare_slots() {
        let (mut cache, old) = dispatched_scatter();
        let omitted = |cache: &Cache<()>| {
            let mut rows = Vec::with_capacity(2);
            reuse_support(cache, &mut rows, limit(cache));
            rows
        };
        assert!(omitted(&cache).is_empty());
        cache.set_memory_limits(2 * WORKER_BYTES, 128).unwrap();
        let queued = scatter_cpu(TileId(62, 62));
        cache.reconcile([scatter_cpu(old.tile), queued]).unwrap();
        for _ in 0..2 {
            let rows = omitted(&cache);
            assert_eq!(rows.len(), 1);
            let d = rows[0];
            assert_eq!(d.tile, old.tile);
            assert!(!d.required && !d.cpu_required && !d.gpu_requested);
            cache.reconcile(rows).unwrap();
            assert!(cache.requests().is_empty());
        }
        assert!(cache.finish(old, Ok(((), 32))));
        cache.reconcile([scatter_cpu(old.tile)]).unwrap();
        assert_eq!(cache.resident(old.tile).unwrap().ticket, old);
        assert!(cache.requests().is_empty());
    }

    #[test]
    fn mandatory_scatter_replacement_displaces_loading_even_with_cpu_headroom() {
        let (mut cache, old) = dispatched_scatter();
        let rows = next_scatter(&cache, true);
        assert_eq!(cache.reconcile(rows).unwrap(), vec![old]);
        for tile in [TileId(62, 62), TileId(61, 64)] {
            assert!(cache.resident(tile).unwrap().cpu_required());
        }
        assert!(!cache.finish(old, Ok(((), 32))));
        assert_eq!(cache.counts().stale_results, 1);
        let jobs = cache.requests();
        assert_eq!(jobs.len(), 2);
        for ticket in jobs {
            assert!(cache.finish(ticket, Ok(((), 32))));
        }
        assert_eq!(cache.counts().collision_ready, 2);
    }

    #[test]
    fn scatter_with_less_than_worker_headroom_drops_omitted_loading_ticket() {
        let (mut cache, old) = dispatched_scatter();
        let loan = cache.reserve_temporary_cpu(1).unwrap();
        assert_eq!(cache.cpu_headroom(), WORKER_BYTES - 1);
        let rows = next_scatter(&cache, false);
        assert_eq!(cache.reconcile(rows).unwrap(), vec![old]);
        assert!(cache.resident(TileId(62, 62)).unwrap().cpu_required());
        assert!(!cache.finish(old, Ok(((), 32))));
        assert_eq!(cache.counts().stale_results, 1);
        drop(loan);
        assert_eq!(cache.cpu_headroom(), WORKER_BYTES);
    }

    fn fine_scatter_world() -> (Cache<()>, sop_world::streaming::Ticket) {
        let mut cache = Cache::new(Budget {
            tiles: 50,
            jobs: 2,
            cpu_bytes: WORKER_BYTES + 32,
            gpu_bytes: 128,
        })
        .unwrap();
        let image = Demand {
            gpu_requested: true,
            ..scatter_cpu(TileId(58, 64))
        };
        cache.reconcile([image]).unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 32))));
        assert!(cache.reserve_upload(ticket, 64));
        assert!(cache.coarse_ready(ticket, 64));
        assert!(cache.fine_ready(ticket, 16));
        assert_eq!(cache.cpu_headroom(), WORKER_BYTES);
        (cache, ticket)
    }

    #[test]
    fn transfer_renews_fine_support_without_releasing_gpu_before_fence() {
        let (mut cache, old) = fine_scatter_world();
        cache.set_memory_limits(2 * WORKER_BYTES + 32, 128).unwrap();
        let rows = next_scatter(&cache, false);
        assert_eq!(rows.len(), 2);
        assert!(!rows[1].gpu_requested && !rows[1].cpu_required);
        assert!(cache.reconcile(rows).unwrap().is_empty());
        let fence = cache.retire_render(old).unwrap();
        assert_eq!(fence.bytes(), 80);
        assert_eq!(cache.counts().external_gpu_bytes, 80);
        assert_eq!(cache.resident(old.tile).unwrap().ticket, old);
        drop(fence);
        assert_eq!(cache.counts().external_gpu_bytes, 0);
    }

    #[test]
    fn fine_scatter_support_stays_paid_during_render_retirement() {
        let (mut cache, ticket) = fine_scatter_world();
        let cpu = scatter_cpu(ticket.tile);
        assert!(cache.retire_render(ticket).is_err());
        let chosen = next_scatter(&cache, false);
        assert_eq!(chosen.len(), 2);
        assert_eq!(chosen[1].tile, ticket.tile);
        assert!(!chosen[1].gpu_requested);
        assert_eq!(cache.counts().gpu_bytes, 80);

        // A CPU claim keeps the ticket through withdrawal of image demand.
        assert!(cache.reconcile([cpu]).unwrap().is_empty());
        let fine = cache.resident(ticket.tile).unwrap();
        assert_eq!(fine.readiness, Readiness::Fine);
        assert!(fine.cpu_required() && !fine.gpu_requested());
        assert_eq!(fine.gpu_bytes, 80);
        assert_eq!(next_scatter(&cache, false).len(), 2);

        let fence = cache.retire_render(ticket).unwrap();
        let world = cache.resident(ticket.tile).unwrap();
        assert_eq!(world.readiness, Readiness::Collision);
        assert_eq!(world.gpu_bytes, 0);
        assert_eq!(fence.bytes(), 80);
        let loan = cache.reserve_temporary_cpu(1).unwrap();
        assert_eq!(next_scatter(&cache, false).len(), 1);
        drop(loan);
        let rows = next_scatter(&cache, false);
        assert_eq!(rows.len(), 2);
        let idle = rows.iter().find(|r| r.tile == ticket.tile).unwrap();
        assert!(!idle.required && !idle.cpu_required && !idle.gpu_requested);
        assert!(cache.reconcile(rows).unwrap().is_empty());
        cache.reconcile([cpu]).unwrap();
        let renewed = cache.resident(ticket.tile).unwrap();
        assert_eq!(renewed.ticket, ticket);
        assert!(renewed.cpu_required() && renewed.payload.is_some());
        assert!(cache.requests().is_empty());
        assert_eq!(cache.counts().external_gpu_bytes, 80);
        drop(fence);
        assert_eq!(cache.counts().external_gpu_bytes, 0);
    }

    #[test]
    fn omitted_fine_world_needs_a_new_ticket_only_at_the_cpu_slot_limit() {
        // A 50-slot CPU cache can keep one unpictured world beyond the
        // 49 visible slots. A real request still displaces it.
        for count in [48, 49, 50] {
            let (mut cache, old) = fine_scatter_world();
            let mut rows = Vec::with_capacity(50);
            rows.extend((0..count).map(|x| scatter_cpu(TileId(x, 62))));
            let kept = reuse_support(&cache, &mut rows, limit(&cache));
            assert_eq!(rows.iter().any(|r| r.tile == old.tile), count < 50);
            let retired = cache.reconcile_fenced(rows, &[], 8).unwrap();
            let cpu = scatter_cpu(old.tile);
            if count < 50 {
                assert_eq!(kept, 32);
                assert!(retired.tickets.is_empty() && retired.fence.is_none());
                let fence = cache.retire_render(old).unwrap();
                cache.reconcile([cpu]).unwrap();
                assert_eq!(cache.resident(cpu.tile).unwrap().ticket, old);
                assert!(cache.requests().is_empty());
                drop(fence);
            } else {
                assert_eq!(kept, 0);
                assert_eq!(retired.tickets, vec![old]);
                assert!(cache.resident(cpu.tile).is_none());
                let fence = retired.fence.unwrap();
                assert_eq!(fence.0.bytes(), 80);
                cache.reconcile([cpu]).unwrap();
                let jobs = cache.requests();
                assert_eq!(jobs.len(), 1);
                assert_eq!(jobs[0].tile, cpu.tile);
                assert_ne!(jobs[0], old);
                assert!(cache.finish(jobs[0], Ok(((), 32))));
                drop(fence);
            }
            assert_eq!(cache.counts().collision_ready, 1);
            assert_eq!(cache.counts().external_gpu_bytes, 0);
            assert_eq!(cache.cpu_headroom(), WORKER_BYTES);
        }
    }

    #[test]
    fn scatter_releases_only_the_idle_rows_needed_for_the_worker_overage() {
        let mut cache = Cache::new(Budget {
            tiles: 6, jobs: 2, cpu_bytes: 3 * WORKER_BYTES, gpu_bytes: 100,
        }).unwrap();
        let mut idle = scatter_cpu(TileId(65, 53));
        idle.cpu_required = false;
        idle.priority = IDLE;
        let current = scatter_cpu(TileId(62, 52));
        cache.reconcile([idle, current]).unwrap();
        let tickets = cache.requests();
        assert_eq!(tickets.len(), 2);
        for ticket in tickets {
            assert!(cache.finish(ticket, Ok(((), 20))));
        }
        let next = scatter_cpu(TileId(63, 51));
        let plan = |release| {
            let mut rows = Vec::with_capacity(6);
            rows.push(next);
            reuse_support(&cache, &mut rows, cache.counts().cpu_bytes.saturating_sub(release));
            rows
        };
        assert_eq!(plan(21).len(), 1);
        let rows = plan(20);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].tile, next.tile);
        assert_eq!(rows[1].tile, current.tile);
        let ticket = cache.resident(current.tile).unwrap().ticket;
        assert_eq!(cache.reconcile(rows).unwrap()[0].tile, idle.tile);
        assert_eq!(cache.resident(current.tile).unwrap().ticket, ticket);
        assert_eq!(cache.counts().cpu_bytes, 20);
    }

    #[test]
    fn successive_scatter_choices_reuse_cpu_world_beyond_render_slots() {
        let mut cache = Cache::new(Budget {
            tiles: 51, jobs: 2, cpu_bytes: WORKER_BYTES + 20, gpu_bytes: 100,
        }).unwrap();
        let support = |x| Demand {
            tile: TileId(x, 52), priority: 0, required: false,
            cpu_required: true, gpu_requested: false,
        };
        cache.reconcile([support(62)]).unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 20))));
        let plan = |cache: &Cache<()>| {
            let mut rows = Vec::with_capacity(51);
            rows.extend((0..50).map(support));
            reuse_support(cache, &mut rows, limit(cache));
            rows
        };
        let rows = plan(&cache);
        assert_eq!(rows.len(), 51);
        assert_eq!(rows[50].tile, ticket.tile);
        assert!(!rows[50].cpu_required && !rows[50].gpu_requested && !rows[50].required);
        assert!(cache.reconcile(rows).unwrap().is_empty());
        assert!(cache.reconcile([support(62)]).unwrap().iter().all(|t| *t != ticket));
        assert_eq!(cache.resident(ticket.tile).unwrap().ticket, ticket);
        assert!(cache.requests().is_empty());
        let _pressure = cache.reserve_temporary_cpu(1).unwrap();
        assert_eq!(plan(&cache).len(), 50);
    }

    #[test]
    fn auto_keeps_paid_cpu_through_wire_wait_without_restarting_an_image() {
        let mut cache = Cache::new(Budget { tiles: 3, jobs: 2, cpu_bytes: 3*WORKER_BYTES, gpu_bytes: 128 }).unwrap();
        let row = |x| Demand { tile: TileId(x,58), priority: 1, required: false, cpu_required: false, gpu_requested: false };
        let mut view = row(50);
        view.gpu_requested = true;
        cache.reconcile([view, row(51)]).unwrap();
        let tickets = cache.requests();
        assert_eq!(tickets.len(), 2);
        for &ticket in &tickets { assert!(cache.finish(ticket,Ok(((),40)))); }
        let mut support = view;
        support.cpu_required = true;
        defer_images(&cache, std::slice::from_mut(&mut support), None, false);
        assert!(!support.gpu_requested);
        cache.reconcile([support,row(51)]).unwrap();
        for pass in 0..3 {
            let mut rows = Vec::with_capacity(3);
            rows.push(row(52));
            assert_eq!(reuse_support(&cache, &mut rows, limit(&cache)),if pass==0 {80} else {0});
            assert_eq!(rows.len(),3);
            assert!(rows[1..].iter().all(|d| !d.required && !d.cpu_required && !d.gpu_requested));
            assert!(cache.reconcile(rows).unwrap().is_empty());
        }
        assert_eq!(cache.resident(view.tile).unwrap().ticket,tickets[0]);
        cache.reconcile([view]).unwrap();
        assert!(cache.requests().is_empty());
        assert!(cache.reserve_upload(tickets[0],80));
    }

    #[test]
    fn auto_keeps_cpu_across_image_retirement_and_wider_view(){
        let mut cache=Cache::new(Budget{tiles:3,jobs:2,cpu_bytes:3*WORKER_BYTES,gpu_bytes:128}).unwrap();
        let image=|x|Demand{tile:TileId(x,58),priority:2,required:false,cpu_required:false,gpu_requested:true};
        cache.reconcile([image(50),image(51)]).unwrap();
        let tickets=cache.requests();
        let old=tickets[0];
        let second=tickets[1];
        assert!(cache.finish(old,Ok(((),40))));
        assert!(cache.finish(second,Ok(((),60))));
        assert!(cache.reserve_upload(old,80));
        assert!(cache.coarse_ready(old,80));
        let mut rows=Vec::with_capacity(3);
        rows.push(image(52));
        let ptr=rows.as_ptr();
        assert_eq!(reuse_support(&cache, &mut rows, limit(&cache)),100);
        assert_eq!(rows.len(),3);
        assert_eq!(ptr,rows.as_ptr());
        assert!(cache.reconcile_render_union(rows,&[image(52).tile]).unwrap().is_empty());
        assert!(!cache.resident(old.tile).unwrap().gpu_requested());
        let fence=cache.retire_render(old).unwrap();
        assert_eq!(fence.bytes(),80);
        assert_eq!(cache.resident(old.tile).unwrap().readiness,Readiness::Collision);
        let mut held=Vec::with_capacity(3);
        held.push(image(52));
        reuse_support(&cache, &mut held, limit(&cache));
        assert_eq!(held.len(),3);
        assert!(cache.reconcile(held).unwrap().is_empty());
        assert!(cache.reconcile([image(50),image(51),image(52)]).unwrap().is_empty());
        assert_eq!(cache.resident(old.tile).unwrap().ticket,old);
        assert!(!cache.reserve_upload(old,80));
        drop(fence);
        assert!(cache.reserve_upload(old,80));
        let jobs=cache.requests();
        assert_eq!(jobs.len(),1);
        assert_eq!(jobs[0].tile,image(52).tile);
        let mut mandatory=vec![image(51),image(52),image(53)];
        assert_eq!(reuse_support(&cache, &mut mandatory, limit(&cache)),0);
        assert_eq!(cache.reconcile(mandatory).unwrap(),[old]);
    }

    #[test]
    fn temporary_actor_interest_keeps_a_paid_floor_until_real_demand_displaces_it() {
        let mut cache = Cache::new(Budget {
            tiles: 2, jobs: 1, cpu_bytes: 3 * WORKER_BYTES, gpu_bytes: 128,
        }).unwrap();
        let tile = TileId(57, 66);
        let forecast = Demand { tile, priority: 2500, cpu_required: false, required: false, gpu_requested: false };
        cache.reconcile([forecast]).unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 64))));
        let mut rows = Vec::with_capacity(2);
        assert_eq!(reuse_support(&cache, &mut rows, limit(&cache)), 64);
        assert!(cache.reconcile(rows).unwrap().is_empty());
        let contact = Demand { cpu_required: true, priority: 0, ..forecast };
        assert!(cache.reconcile([contact]).unwrap().is_empty());
        assert_eq!(cache.resident(tile).unwrap().ticket, ticket);
        assert!(cache.requests().is_empty());
        let mut rows = vec![Demand { tile: TileId(57, 65), ..contact }, Demand { tile: TileId(58, 65), ..contact }];
        assert_eq!(reuse_support(&cache, &mut rows, limit(&cache)), 0);
        assert_eq!(cache.reconcile(rows).unwrap(), [ticket]);
    }

    #[test]
    fn idle_support_reuses_only_paid_spare_rows_and_yields_to_pressure() {
        let mut cache = Cache::new(Budget {
            tiles: 3,
            jobs: 2,
            cpu_bytes: WORKER_BYTES + 20,
            gpu_bytes: 100,
        })
        .unwrap();
        let support = |x| Demand {
            tile: TileId(x, 0),
            priority: 1,
            required: false,
            cpu_required: true,
            gpu_requested: false,
        };
        cache.reconcile([support(1), support(2)]).unwrap();
        let jobs = cache.requests();
        assert_eq!(jobs.len(), 2);
        for &ticket in &jobs {
            assert!(cache.finish(ticket, Ok(((), 10))));
        }
        let mut d = Vec::with_capacity(3);
        d.push(support(3));
        reuse_support(&cache, &mut d, limit(&cache));
        assert_eq!(d.len(), 3);
        assert!(
            d[1..]
                .iter()
                .all(|r| !r.required && !r.cpu_required && !r.gpu_requested)
        );
        assert!(cache.reconcile(d).unwrap().is_empty());
        let next = cache.requests();
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].tile, TileId(3, 0));
        let mut d = Vec::with_capacity(3);
        d.extend([support(3), support(2)]);
        reuse_support(&cache, &mut d, limit(&cache));
        assert_eq!(d.len(), 3);
        assert_eq!(d[2].tile, TileId(1, 0));
        assert!(cache.reconcile(d).unwrap().is_empty());
        assert_eq!(cache.resident(TileId(2, 0)).unwrap().ticket, jobs[1]);
        let _pressure = cache.reserve_temporary_cpu(1).unwrap();
        let mut d = Vec::with_capacity(3);
        d.push(support(2));
        reuse_support(&cache, &mut d, limit(&cache));
        assert_eq!(d.len(), 1);
    }

    #[test]
    fn overlapping_claims_leave_the_paid_world_available_for_expansion() {
        let mut cache = Cache::new(Budget {
            tiles: 3, jobs: 2, cpu_bytes: 2 * WORKER_BYTES + 20, gpu_bytes: 100,
        }).unwrap();
        let support = |x| Demand {
            tile: TileId(x, 58), priority: 2, required: false, cpu_required: true, gpu_requested: false,
        };
        cache.reconcile([support(50)]).unwrap();
        let ticket = cache.requests()[0];
        assert!(cache.finish(ticket, Ok(((), 10))));
        let view = Demand { priority: 1, cpu_required: false, gpu_requested: true, ..support(52) };
        let mut rows = vec![support(52), support(51), view];
        let storage = rows.as_ptr();
        reuse_support(&cache, &mut rows, limit(&cache));
        assert_eq!(storage, rows.as_ptr());
        assert_eq!(rows.len(), 3);
        assert!(cache.reconcile_render_union(rows, &[view.tile]).unwrap().is_empty());
        let overlap = cache.resident(view.tile).unwrap();
        assert!(overlap.cpu_required() && overlap.gpu_requested());
        assert_eq!(overlap.priority(), 1);
        let idle = cache.resident(ticket.tile).unwrap();
        assert!(!idle.cpu_required() && !idle.gpu_requested());
        assert!(cache.reconcile([support(50), support(51), view]).unwrap().is_empty());
        assert_eq!(cache.resident(ticket.tile).unwrap().ticket, ticket);
        assert!(!cache.requests().contains(&ticket));
        // A third distinct mandatory owner still displaces idle support.
        let mut rows = vec![support(51), support(52), support(53)];
        reuse_support(&cache, &mut rows, limit(&cache));
        assert_eq!(cache.reconcile(rows).unwrap(), [ticket]);
    }

    #[test]
    fn busy_cook_retains_paid_upload_without_new_claim_or_revival() {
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
        let ticket = work[0];
        assert!(cache.reserve_upload(ticket, 80));
        let other = work[1];
        let pinned = Some(TileId(2, 0));
        let mut rows: Vec<_> = (0..5).map(row).collect();
        retain(&cache, &mut rows, pinned, false, false, limit(&cache));
        defer_images(&cache, &mut rows, pinned, true);
        let requested =
            |rows: &[Demand], tile| rows.iter().any(|r| r.tile == tile && r.gpu_requested);
        assert!(requested(&rows, ticket.tile));
        assert!(!requested(&rows, other.tile));
        assert!(!requested(&rows, TileId(1, 0)));
        assert!(requested(&rows, TileId(0, 0)) && requested(&rows, TileId(2, 0)));
        assert_eq!(cache.counts().gpu_bytes, 80);
        defer_images(&cache, &mut rows, pinned, false);
        assert!(!requested(&rows, ticket.tile));
        defer_images(&cache, &mut rows, pinned, true);
        assert!(!requested(&rows, ticket.tile));
    }

    #[test]
    fn support_transition_preserves_only_already_dispatched_optional_work() {
        let mut cache = Cache::new(Budget {
            tiles: 3, jobs: 1, cpu_bytes: 2 * WORKER_BYTES, gpu_bytes: 128,
        }).unwrap();
        let row = |x| Demand {
            tile: TileId(x, 0), priority: 1, required: false,
            cpu_required: false, gpu_requested: true,
        };
        cache.reconcile([row(0), row(1)]).unwrap();
        let ticket = cache.requests()[0];
        let mut rows = vec![row(0), row(1), row(2)];
        let mut pressure = rows.clone();
        retain(&cache, &mut pressure, None, true, false, limit(&cache));
        assert!(pressure.is_empty());
        retain(&cache, &mut rows, None, false, false, limit(&cache));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].tile, ticket.tile);
        assert!(!rows[0].gpu_requested && !rows[0].cpu_required && !rows[0].required);
        cache.reconcile(rows).unwrap();
        assert!(cache.requests().is_empty());
        assert!(cache.finish(ticket, Ok(((), 32))));
        assert_eq!(cache.resident(ticket.tile).unwrap().payload, Some(()));
    }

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
            retain(cache, &mut rows, Some(TileId(2, 0)), pressure, false, limit(cache));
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
        // A one-byte shortage retires one CPU-only payload. The other
        // street already has an image and remains useful.
        let shrunk = plan(&cache, false);
        assert_eq!(shrunk.len(), 4);
        assert!(shrunk.iter().any(|d| d.tile == ready.tile && d.gpu_requested));
        let mut waiting = kept.clone();
        retain(&cache, &mut waiting, None, false, true, limit(&cache));
        assert_eq!(waiting.len(), 3);
        let mut paid = vec![row(3), row(4)];
        paid[0].cpu_required = true;
        retain(&cache, &mut paid, None, false, true, limit(&cache));
        assert_eq!(paid.len(), 2);
        retain(&cache, &mut paid, None, true, true, limit(&cache));
        assert_eq!(paid.len(), 1);
        drop(loan);
        assert!(cache.reconcile(kept).unwrap().is_empty());
        assert_eq!(cache.resident(ready.tile).unwrap().ticket, ready);
        assert_eq!(cache.counts().cpu_bytes, 20);
    }
}
