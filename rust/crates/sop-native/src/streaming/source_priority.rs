//! Ordering of the existing Source worker and initial page uploads. No owner,
//! reservation or readiness is minted here; callers retain all existing gates.

pub(crate) fn optional_source(scene: bool, capture: bool) -> bool {
    !scene && !capture
}

/// Only order the first background catalogue request. A started request can
/// itself own the outstanding actor quote and must be allowed to drain it.
pub(crate) fn start_catalogue<T>(
    cache: &sop_world::streaming::Cache<T>,
    union_ready: bool,
    protected: impl Fn(sop_world::streaming::Ticket) -> bool,
    replacing: impl Fn(&T) -> bool,
) -> bool {
    union_ready && !cache.residents().any(|r| {
        // A retained view or caster can own an image independently of the
        // gameplay flag. A CPU-only neighbor has no such picture obligation.
        protected(r.ticket) && (r.gpu_requested() || r.gpu_bytes != 0)
            && r.payload.as_ref().is_none_or(&replacing)
    })
}

/// Compare only eligible replacements within a single scheduling phase.
/// A missing Scene collision input blocks the next step. A nearer refresh
/// can already have a valid installed collider. Preserve the passage and
/// distance tie breaks, including resident order at equal distances.
pub(crate) fn prefer_upgrade(candidate: (bool, bool, f64), current: (bool, bool, f64)) -> bool {
    let (missing, passage, distance) = candidate;
    let (old_missing, old_passage, old_distance) = current;
    if missing != old_missing { return missing; }
    if passage != old_passage { return passage; }
    distance < old_distance
}

pub(crate) fn parking_retry_current(
    retry: &mut Option<sop_world::streaming::Ticket>,
    home: Option<sop_world::streaming::Ticket>,
) -> bool {
    if *retry != home { *retry = None; }
    retry.is_some()
}

/// Leave the lane to actual scene or parking demand while a visual-only replacement
/// would rebuild a collider already owned by the current Rapier scene.
pub(crate) fn defer_installed_quality(
    gap: bool, quality: bool, prerequisite: bool, current: impl FnOnce() -> bool,
) -> bool {
    gap && quality && !prerequisite && current()
}

pub(crate) fn prepare_source(cpu_needed: bool, scene: bool, capture: bool) -> bool {
    !cpu_needed || !optional_source(scene, capture)
}

/// A captured old packet may still have collision data even though the
/// current Scene no longer needs that tile. A protected old page can already
/// satisfy the image union. Only a mandatory successor may then hold the
/// shared lane while Scene or required Source work prevents optional publication.
pub(crate) fn defer_capture_refresh(source_cpu: bool, scene: bool, capture: bool, mandatory: bool) -> bool {
    source_cpu && !scene && capture && !mandatory
}

/// A quality change must publish image and Scene together. The old image
/// cannot serve as a fallback, so first let missing union pages use the lane.
pub(crate) fn quality_waits_for_union<T>(
    cache: &sop_world::streaming::Cache<T>,
    changing: bool,
    protected: impl Fn(sop_world::streaming::Ticket) -> bool,
) -> bool {
    use sop_world::streaming::Readiness;
    changing && cache.residents().any(|r| {
        r.payload.is_none() && matches!(r.readiness, Readiness::Queued | Readiness::Loading)
            && protected(r.ticket)
    })
}

/// A cold visual model can wait for constructor pins. Never defer a
/// simultaneous physical, passage, quality or ground obligation this way.
pub(crate) fn landmark_only(cold: bool, scene: bool, capture: bool, quality: bool,
    passage: bool, missing_ground: bool) -> bool {
    cold && optional_source(scene, capture) && !quality && !passage && !missing_ground
}

pub(crate) fn initial_capture_prerequisite(
    scene_required: bool,
    requested: bool,
    source_ir_missing: bool,
) -> bool {
    scene_required && requested && source_ir_missing
}

/// Only a real refused close upload on a protected Fine page may displace
/// off-keep images. The old page remains charged throughout the overlap.
pub(crate) fn close_needs_room<T>(
    cache: &sop_world::streaming::Cache<T>,
    wait: Option<(sop_world::streaming::Ticket, usize)>,
    protected_bytes: usize,
    protected: impl Fn(sop_world::streaming::TileId) -> bool,
) -> bool {
    let Some((ticket, bytes)) = wait else { return false; };
    let limit = cache.gpu_limit();
    protected(ticket.tile)
        && cache.resident(ticket.tile).is_some_and(|r| r.ticket == ticket
            && r.readiness == sop_world::streaming::Readiness::Fine && r.payload.is_some())
        && bytes <= limit.saturating_sub(protected_bytes)
        && bytes > limit.saturating_sub(cache.counts().gpu_bytes)
}

pub(crate) fn initial_upload(
    collision: bool,
    requested: bool,
    protected: bool,
    union_complete: bool,
    scene_required: bool,
) -> bool {
    collision && requested && (protected || union_complete || scene_required)
}

/// One optional image per retirement. Require a real path to the full quote
/// before touching any image. The caller must still wait for Queue release
/// and acquire a fresh loan, since these are not available bytes.
pub(crate) fn shadow_victim<T>(
    cache: &sop_world::streaming::Cache<T>,
    quote: usize,
    protected: impl Fn(sop_world::streaming::Ticket) -> bool,
) -> Option<sop_world::streaming::Ticket> {
    use sop_world::streaming::Readiness;
    let free = cache.gpu_limit().saturating_sub(cache.counts().gpu_bytes);
    if quote <= free { return None; }
    let gap = quote - free;
    let mut total = 0usize;
    let mut best = None;
    for r in cache.residents() {
        if r.required() || r.gpu_bytes == 0 || protected(r.ticket)
            || !matches!(r.readiness, Readiness::Coarse | Readiness::Fine) { continue; }
        total = total.checked_add(r.gpu_bytes)?;
        let score = (r.gpu_bytes < gap, r.gpu_bytes.abs_diff(gap), r.ticket);
        best = Some(best.map_or(score, |old| std::cmp::min(old, score)));
    }
    best.filter(|_| total >= gap).map(|(_, _, ticket)| ticket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parking_retry_spans_planning_passes_and_is_generation_bound() {
        use sop_world::streaming::{Ticket, TileId};
        let ticket = Ticket { tile: TileId(60, 63), generation: 285 };
        let mut retry = Some(ticket);
        assert!(parking_retry_current(&mut retry, Some(ticket)));
        // A second planning pass can precede the next parking poll.
        assert!(parking_retry_current(&mut retry, Some(ticket)));
        retry = None; // Grant or any refusal other than a busy lane.
        assert!(!parking_retry_current(&mut retry, Some(ticket)));
        for stale in [None, Some(Ticket { generation: 306, ..ticket })] {
            retry = Some(ticket);
            assert!(!parking_retry_current(&mut retry, stale));
            assert!(retry.is_none());
        }
    }

    #[test]
    fn installed_quality_yields_only_during_a_real_gap() {
        assert!(defer_installed_quality(true, true, false, || true));
        // Missing or stale ticket, including cached IR awaiting installation.
        assert!(!defer_installed_quality(true, true, false, || false));
        // The same installed page is eligible again as soon as the gap closes.
        assert!(!defer_installed_quality(false, true, false, || panic!()));
        assert!(!defer_installed_quality(true, false, false, || panic!()));
        assert!(!defer_installed_quality(true, true, true, || panic!()));
    }

    #[test]
    fn missing_scene_input_precedes_nearby_refresh_in_both_orders() {
        let missing = (true, false, 120_000.);
        let refresh = (false, false, 800.);
        let passage = (false, true, 250_000.);
        assert!(prefer_upgrade(missing, refresh));
        assert!(!prefer_upgrade(refresh, missing));
        assert!(prefer_upgrade(passage, refresh));
        assert!(!prefer_upgrade(refresh, passage));
        assert!(prefer_upgrade((true, false, 90_000.), missing));
        assert!(!prefer_upgrade(missing, missing));
        assert!(!prefer_upgrade((false, true, 300_000.), passage));
    }

    #[test]
    fn atomic_quality_yields_until_protected_cpu_page_arrives() {
        use sop_world::streaming::{Budget, Cache, Demand, TileId};
        let mut cache = Cache::new(Budget { tiles: 2, jobs: 1, cpu_bytes: 131072, gpu_bytes: 8192 }).unwrap();
        let required = TileId(50, 59);
        cache.reconcile([required, TileId(50, 63)].map(|tile| Demand {
            tile, priority: 0, required: tile == required, cpu_required: false, gpu_requested: true,
        })).unwrap();
        let waits = |cache: &Cache<()>, changing| quality_waits_for_union(cache, changing, |t| t.tile == required);
        assert!(waits(&cache, true));
        assert!(!waits(&cache, false));
        let ticket = cache.requests()[0];
        assert_eq!(ticket.tile, required);
        assert!(waits(&cache, true));
        assert!(cache.finish(ticket, Ok(((), 128))));
        assert!(!waits(&cache, true));
    }

    #[test]
    fn fresh_catalogue_follows_required_images_but_not_optional_or_cpu_donors() {
        use sop_world::streaming::{Budget, Cache, Demand, TileId};
        let mut cache = Cache::new(Budget { tiles: 4, jobs: 4, cpu_bytes: 131072, gpu_bytes: 8192 }).unwrap();
        cache.reconcile((0..4).map(|i| Demand {
            tile: TileId(i,0), priority: 0, required: i == 0 || i == 2, cpu_required: true, gpu_requested: i < 2,
        })).unwrap();
        assert!(!start_catalogue(&cache, true, |_| true, |_: &i32| false));
        for ticket in cache.requests() {
            assert!(cache.finish(ticket, Ok((ticket.tile.0, 128))));
            if ticket.tile.0 != 3 { assert!(cache.coarse_ready(ticket, 256)); }
        }
        assert!(!start_catalogue(&cache, false, |_| true, |_| false));
        assert!(!start_catalogue(&cache, true, |_| true, |id| *id == 2));
        assert!(!start_catalogue(&cache, true, |_| true, |id| *id == 1));
        assert!(start_catalogue(&cache, true, |t| t.tile.0 != 1, |id| *id == 1 || *id == 3));
    }

    #[test]
    fn shadow_edit_waits_for_actual_optional_queue_release() {
        use sop_world::streaming::{Budget, Cache, Demand, TileId};
        let mut cache = Cache::new(Budget { tiles: 4, jobs: 2, cpu_bytes: 131072, gpu_bytes: 419_906_724 }).unwrap();
        cache.reconcile((0..4).map(|i| Demand {
            tile: TileId(i,0), priority: 0, required: i == 0, cpu_required: true, gpu_requested: true,
        })).unwrap();
        for _ in 0..2 {
            for t in cache.requests() {
                assert!(cache.finish(t, Ok(((), 128))));
                assert!(cache.coarse_ready(t, [260_000_000,24_083_904,32_001_692,74_048_020][t.tile.0 as usize]));
            }
        }
        let claim = 6144 * 2048 * 4;
        let protected = |t: sop_world::streaming::Ticket| t.tile.0 == 1;
        assert!(cache.reserve_temporary_gpu(claim).is_none());
        assert!(shadow_victim(&cache, claim, |_| true).is_none());
        assert!(shadow_victim(&cache, 140_000_000, protected).is_none());
        let ticket = shadow_victim(&cache, claim, protected).unwrap();
        assert_eq!(ticket.tile, TileId(2,0));
        assert!(cache.defer_optional_render(ticket));
        let queued = cache.retire_render(ticket).unwrap();
        assert!(cache.reserve_temporary_gpu(claim).is_none());
        drop(queued);
        assert!(cache.reserve_temporary_gpu(claim).is_some());
        assert!(shadow_victim(&cache, claim, protected).is_none());
        assert!(cache.resident(ticket.tile).unwrap().payload.is_some());
    }

    #[test]
    fn close_overlap_keeps_old_page_and_waits_for_real_retirement() {
        use sop_world::streaming::{Budget, Cache, Demand, TileId};
        let mut cache = Cache::new(Budget { tiles: 2, jobs: 2, cpu_bytes: 131072, gpu_bytes: 369_562_920 }).unwrap();
        let home = TileId(52, 61);
        let keep = 341_789_004;
        cache.reconcile([home, TileId(54, 64)].map(|tile| Demand {
            tile, priority: 0, required: tile == home, cpu_required: true, gpu_requested: true,
        })).unwrap();
        for ticket in cache.requests() {
            assert!(cache.finish(ticket, Ok(((), 128))));
            assert!(cache.coarse_ready(ticket, if ticket.tile == home { keep } else { 363_142_892 - keep }));
            assert!(cache.fine_ready(ticket, 0));
        }
        let old = cache.resident(home).unwrap().ticket;
        let other = cache.resident(TileId(54, 64)).unwrap().ticket;
        let quote = 369_562_920 - 363_142_892 + 1;
        let wait = Some((old, quote));
        let protected = |tile| tile == home;
        assert!(!cache.add_fine_gpu_bytes(old, quote));
        assert!(close_needs_room(&cache, wait, keep, protected));
        let mut stale = old;
        stale.generation += 1;
        assert!(!close_needs_room(&cache, Some((stale, quote)), keep, protected));
        assert!(!close_needs_room(&cache, Some((other, quote)), keep, protected));
        assert!(!close_needs_room(&cache, Some((old, cache.gpu_limit()-keep+1)), keep, protected));
        assert!(cache.defer_optional_render(other));
        let queued = cache.retire_render(other).unwrap();
        assert!(!cache.add_fine_gpu_bytes(old, quote));
        drop(queued);
        assert!(!close_needs_room(&cache, wait, keep, protected));
        assert!(cache.add_fine_gpu_bytes(old, quote));
        assert_eq!(cache.resident(home).unwrap().gpu_bytes, keep + quote);
        assert!(cache.resident(other.tile).unwrap().payload.is_some());
    }

    #[test]
    fn only_a_cold_visual_model_yields_to_parking() {
        assert!(landmark_only(true, false, false, false, false, false));
        assert!(!landmark_only(false, false, false, false, false, false));
        for i in 0..5 {
            assert!(!landmark_only(true, i==0, i==1, i==2, i==3, i==4));
        }
    }

    #[test]
    fn lidicka_capture_refresh_yields_and_does_not_immediately_reclaim_the_scene_lane() {
        // Step 698, 54_57 generation 78. The replacement preserved collision
        // data, with no current Scene or mandatory page obligation.
        assert!(defer_capture_refresh(true, false, true, false));
        assert!(!defer_capture_refresh(false, false, true, false));
        assert!(!defer_capture_refresh(true, true, true, false));
        assert!(!defer_capture_refresh(true, false, true, true));
        assert!(!defer_capture_refresh(true, false, false, false));
    }

    #[test]
    fn actual_swan_cold_sources_finish_before_restarting_visual_work() {
        // R214a: 52_58:g8 is an initial Collision upload already requested and
        // reserved (6,746,168 B), outside the protected camera union. Scene CPU
        // preparation prevents that union from being complete. 54_60:g19 is
        // joined noncapture visual work, cancelled/recreated 206 times.
        assert!(initial_upload(true, true, false, false, true));
        assert!(!prepare_source(true, false, false));
        assert!(prepare_source(true, true, true));
        assert!(prepare_source(true, false, true));
        // A preempted optional candidate cannot immediately regain the same
        // lane; after the actual source is installed ordinary visuals resume.
        assert!(!prepare_source(true, false, false));
        assert!(prepare_source(false, false, false));
        assert!(initial_capture_prerequisite(true, true, true));
        assert!(!initial_capture_prerequisite(true, true, false),
            "accepted IR ends the temporary GPU prerequisite, even while CPU support stays required");
    }

    #[test]
    fn source_priority_never_invents_gpu_demand_or_general_readiness() {
        assert!(!initial_upload(true, false, false, false, true));
        assert!(!initial_upload(false, true, false, false, true));
        assert!(!initial_upload(true, true, false, false, false));
        assert!(!initial_capture_prerequisite(true, false, true));
        assert!(!initial_capture_prerequisite(false, true, true));
        assert!(initial_upload(true, true, true, false, false));
        assert!(initial_upload(true, true, false, true, false));
        // A changing Scene requirement simply removes the exception; the
        // ordinary reserve/upload/Queue ACK/cancellation owners are untouched.
        assert!(!initial_upload(true, true, false, false, false));
    }
}
