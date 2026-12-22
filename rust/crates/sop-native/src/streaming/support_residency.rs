//! A transient support query is not itself a cache allocation failure.
use sop_world::{
    streaming::{Cache, Demand, Readiness, TileId},
    tile_job::physics_budget::WORKER_BYTES,
};

/// Keep already paid, still wanted CPU worlds when the largest worker fits
/// alongside every current charge. With the worker lane already funded,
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
    funded_lane: bool,
) {
    let occupied = funded_lane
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
        // A temporary support pass can run between dispatch and finish.
        // Dropping a still-wanted Loading ticket here strands its in-flight
        // worker and turns the result stale. Keep only the existing CPU
        // request when there is headroom, without queuing work or an image.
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

/// Auto can widen the view shortly after constructor pages leave it.
/// Keep their already paid CPU payloads behind active support, never
/// their image intent. The caller runs ordinary queue-fenced GPU retirement
/// immediately after reconciliation. No extra tickets or new fetches.
pub(super) fn retain_expansion<T>(cache:&Cache<T>,demand:&mut Vec<Demand>)->usize{
    retain_matching(cache, demand, |_| true)
}

pub(super) fn retain_matching<T>(
    cache: &Cache<T>, demand: &mut Vec<Demand>, keep: impl Fn(&T) -> bool,
) -> usize {
    let limit=demand.capacity().min(cache.tile_limit()).min(49);
    let mut spare=WORKER_BYTES;
    let mut kept=0;
    for r in cache.residents(){
        if demand.len()>=limit {break;}
        // Image deferral may have stripped GPU intent one pass before
        // the CPU claim expired. A collision payload is still reusable.
        if r.payload.is_none() || r.cpu_rejection.is_some()
            || !matches!(r.readiness,Readiness::Collision|Readiness::Coarse|Readiness::Fine)
            || (r.gpu_bytes==0 && r.readiness!=Readiness::Collision)
            || demand.iter().any(|d|d.tile==r.ticket.tile){continue;}
        if !r.payload.as_ref().is_some_and(&keep) { continue; }
        let Some(left)=spare.checked_sub(r.cpu_bytes) else{continue};
        spare=left;
        demand.push(Demand{tile:r.ticket.tile,priority:IDLE,required:false,cpu_required:false,gpu_requested:false});
        // Report newly retained bytes only, never recount idle renewals.
        if r.priority()!=IDLE { kept+=r.cpu_bytes; }
    }
    kept
}

/// Keep already-paid worlds when a transient support request ends.
/// This runs only after the actual rendering, ground and actor union is final.
/// No new job, render page, slot reservation or physics obligation is created.
/// A subsequent request for the tile reinstates its ordinary priority.
pub(super) fn reuse_support<T>(cache: &Cache<T>, demand: &mut Vec<Demand>, scatter: bool) {
    // At a transfer, successive people can revisit the same CPU-only floor
    // after the 49 render slots are occupied. Reuse that paid payload until
    // the scatter ends or a higher-priority demand displaces it. This adds
    // neither image requests nor Rapier source claims.
    let slots = demand.capacity().min(cache.tile_limit());
    let limit = if scatter { slots } else { slots.min(49) };
    if cache.cpu_headroom() < WORKER_BYTES
        || cache.residents().any(|r| r.cpu_rejection.is_some())
    {
        return;
    }
    // A view, actor and wire may all name the same owner. Reconcile
    // combines them by tile, so count those slots once even at the limit.
    // Never grow the paid Vec. Reconcile ranks by priority and tile.
    if demand.len() >= limit {
        demand.sort_unstable_by_key(|r| r.tile);
        demand.dedup_by(|row, retained| {
            if row.tile != retained.tile {
                return false;
            }
            super::merge_demand_role(retained, *row);
            true
        });
    }
    // An opening support query can end one frame before the next
    // constructor asks for the same floor. Loading already has a worker.
    // Keep that ticket in a spare slot until publication, even between
    // scatters. Only a scatter may retain an omitted image this way.
    let spare = cache.cpu_headroom() >= 2 * WORKER_BYTES;
    let transfer = scatter && spare;
    // Prefer support used in this interval to older idle rows.
    for idle in [false, true] {
        for r in cache.residents() {
            if demand.len() >= limit {
                return;
            }
            let reusable = match r.readiness {
                Readiness::Collision => r.payload.is_some() && r.gpu_bytes == 0 && !r.gpu_requested(),
                Readiness::Loading => spare && !r.gpu_requested() && r.gpu_bytes == 0,
                Readiness::Fine | Readiness::Coarse => transfer && r.payload.is_some(),
                _ => false,
            };
            if !reusable || !(if idle {
                    r.priority() == IDLE
                } else {
                    r.cpu_required()
                })
                || demand.iter().any(|d| d.tile == r.ticket.tile)
            {
                continue;
            }
            demand.push(Demand {
                tile: r.ticket.tile,
                priority: IDLE,
                required: false,
                cpu_required: false,
                gpu_requested: false,
            });
        }
    }
}

/// Keep the final mandatory union intact. Only omit complete CPU-only payloads
/// that would otherwise be renewed by this pass. Reconcile owns the actual
/// retirements and accounting. Never spend the projected savings in advance.
pub(super) fn trim_scatter<T>(cache: &Cache<T>, demand: &mut Vec<Demand>, mut release: usize) {
    if release == 0 || cache.cpu_headroom() < 2 * WORKER_BYTES {
        return;
    }
    let first = demand.len();
    if first >= demand.capacity().min(cache.tile_limit()) {
        return;
    }
    // Below the limit reuse_support only appends, in current-then-idle order.
    reuse_support(cache, demand, true);
    while release != 0 && demand.len() > first {
        let tile = demand.pop().expect("appended scatter support").tile;
        if let Some(r) = cache.resident(tile) {
            release = release.saturating_sub(r.cpu_bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;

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
        reuse_support(cache, &mut rows, true);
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
            reuse_support(cache, &mut rows, false);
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
    fn fine_scatter_support_becomes_reusable_after_render_retirement() {
        let (mut cache, ticket) = fine_scatter_world();
        let cpu = scatter_cpu(ticket.tile);
        assert!(cache.retire_render(ticket).is_err());
        assert_eq!(next_scatter(&cache, false).len(), 1);

        // A CPU claim keeps the ticket through withdrawal of image demand.
        assert!(cache.reconcile([cpu]).unwrap().is_empty());
        let fine = cache.resident(ticket.tile).unwrap();
        assert_eq!(fine.readiness, Readiness::Fine);
        assert!(fine.cpu_required() && !fine.gpu_requested());
        assert_eq!(fine.gpu_bytes, 80);
        assert_eq!(next_scatter(&cache, false).len(), 1);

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
    fn omitted_fine_scatter_world_at_auto_expansion_limit_requires_fresh_ticket() {
        // Exercise both sides of the expansion limit with one spare CPU slot
        // or more. The live trace does not record this pre-reconcile union.
        for count in [48, 49] {
            let (mut cache, old) = fine_scatter_world();
            let mut rows = Vec::with_capacity(50);
            rows.extend((0..count).map(|x| scatter_cpu(TileId(x, 62))));
            reuse_support(&cache, &mut rows, true);
            assert!(!rows.iter().any(|r| r.tile == old.tile));
            let kept = retain_expansion(&cache, &mut rows);
            let retired = cache.reconcile_fenced(rows, &[], 8).unwrap();
            let cpu = scatter_cpu(old.tile);
            if count == 48 {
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
            trim_scatter(&cache, &mut rows, release);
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
        let plan = |cache: &Cache<()>, scatter| {
            let mut rows = Vec::with_capacity(51);
            rows.extend((0..50).map(support));
            reuse_support(cache, &mut rows, scatter);
            rows
        };
        assert_eq!(plan(&cache, false).len(), 50);
        let rows = plan(&cache, true);
        assert_eq!(rows.len(), 51);
        assert_eq!(rows[50].tile, ticket.tile);
        assert!(!rows[50].cpu_required && !rows[50].gpu_requested && !rows[50].required);
        assert!(cache.reconcile(rows).unwrap().is_empty());
        assert!(cache.reconcile([support(62)]).unwrap().iter().all(|t| *t != ticket));
        assert_eq!(cache.resident(ticket.tile).unwrap().ticket, ticket);
        assert!(cache.requests().is_empty());
        let _pressure = cache.reserve_temporary_cpu(1).unwrap();
        assert_eq!(plan(&cache, true).len(), 50);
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
            assert_eq!(retain_expansion(&cache, &mut rows),if pass==0 {80} else {0});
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
        reuse_support(&cache, &mut rows, false);
        assert_eq!(rows.len(),1);
        assert_eq!(retain_expansion(&cache,&mut rows),100);
        assert_eq!(ptr,rows.as_ptr());
        assert!(cache.reconcile_render_union(rows,&[image(52).tile]).unwrap().is_empty());
        assert!(!cache.resident(old.tile).unwrap().gpu_requested());
        let fence=cache.retire_render(old).unwrap();
        assert_eq!(fence.bytes(),80);
        assert_eq!(cache.resident(old.tile).unwrap().readiness,Readiness::Collision);
        let mut held=Vec::with_capacity(3);
        held.push(image(52));
        reuse_support(&cache, &mut held, false);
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
        assert_eq!(retain_expansion(&cache,&mut mandatory),0);
        assert_eq!(cache.reconcile(mandatory).unwrap(),[old]);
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
        reuse_support(&cache, &mut d, false);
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
        reuse_support(&cache, &mut d, false);
        assert_eq!(d.len(), 3);
        assert_eq!(d[2].tile, TileId(1, 0));
        assert!(cache.reconcile(d).unwrap().is_empty());
        assert_eq!(cache.resident(TileId(2, 0)).unwrap().ticket, jobs[1]);
        let _pressure = cache.reserve_temporary_cpu(1).unwrap();
        let mut d = Vec::with_capacity(3);
        d.push(support(2));
        reuse_support(&cache, &mut d, false);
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
        reuse_support(&cache, &mut rows, false);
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
        reuse_support(&cache, &mut rows, false);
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
        retain(&cache, &mut rows, pinned, false, false);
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
        retain(&cache, &mut pressure, None, true, false);
        assert!(pressure.is_empty());
        retain(&cache, &mut rows, None, false, false);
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
