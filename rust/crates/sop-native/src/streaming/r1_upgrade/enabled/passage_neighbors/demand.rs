use sop_world::streaming::{Demand, TileId};
use std::collections::BTreeSet;

pub(super) fn needs_ground(pending:bool,protected:bool,quality_change:bool)->bool {
    pending || protected && quality_change
}

/// A donor contributes its actual ground independently of its own opening.
/// Only expand a late resident for a pending opening or protected quality rebuild.
/// Never walk the map recursively or displace primary requests at the cap.
pub(super) fn extend<'a, I: Iterator<Item = (TileId, &'a [TileId], bool)>>(
    demand: &mut Vec<Demand>,
    tile_limit: usize,
    residents: impl Fn() -> I,
    coupled: impl Fn(TileId) -> bool,
    rebuilding: impl Fn(TileId) -> bool,
    defer_unshown: impl Fn(TileId) -> bool,
    world_only: impl Fn(TileId) -> bool,
) -> anyhow::Result<bool> {
    // Freeze original roles before merging any donor. An image requested
    // for a primary opening retains its projection receivers. It cannot
    // recursively promote a second ground-only opening to a primary image.
    let base: BTreeSet<_> = demand.iter().map(|d| (d.tile, d.required || d.gpu_requested)).collect();
    let mut wanted: BTreeSet<_> = demand.iter().map(|d| d.tile).collect();
    // A cold scatter query must fit alongside the displayed pages. An
    // unfinished CPU-only home still supplies its actual ground, but cannot
    // promote its own donors into required images ahead of that query.
    let residents = || residents().filter(|(home, _, pending)| {
        !*pending || base.contains(&(*home, true)) || !defer_unshown(*home)
    });
    let mut refused = false;
    for primary in [true, false] {
        // A newly rendered donor can also require additional rail receivers.
        // Finish resident pairs first. Then admit one new opening at a time,
        // giving coupled aliases first use of the larger worker reservation.
        let resident = |id| residents().any(|(tile, _, _)| tile == id);
        let warm = |ids: &[TileId]| ids.iter().all(|&id| wanted.contains(&id) || resident(id));
        let next = if primary || residents().any(|(_, ids, pending)| pending && warm(ids)) {
            None
        } else {
            residents().filter(|(_, _, pending)| *pending)
                .min_by_key(|(home, ids, _)| (!ids.iter().copied().any(&coupled), *home))
                .map(|(home, _, _)| home)
        };
        for (home, neighbors, pending) in residents() {
            let primary_image = base.contains(&(home, true));
            let initial = primary_image || base.contains(&(home, false));
            if neighbors.is_empty() || initial != primary || (!primary && !pending) {
                continue;
            }
            if !primary && next != Some(home)
                && !neighbors.iter().all(|&id| wanted.contains(&id) || resident(id))
            {
                continue;
            }
            let priority = demand.iter().find(|d| d.tile == home)
                .map_or(u64::MAX, |d| d.priority.saturating_add(1));
            // An unshown World can verify passage heights against another
            // paid World. Making it a draw would pull in that tile's rail
            // receivers and coupled models. Never demote an independent
            // view, probe, Scene or second opening's image request.
            let image = primary_image || (!world_only(home) && (pending || rebuilding(home)));
            for &tile in neighbors {
                if let Some(old) = demand.iter_mut().find(|d| d.tile == tile) {
                    old.required |= image;
                    old.cpu_required |= !image;
                    old.priority = old.priority.min(priority);
                } else if Demand::donor_fits(demand, tile_limit, image) {
                    demand.try_reserve(1)?;
                    wanted.insert(tile);
                    demand.push(Demand {
                        tile, priority, required: image, cpu_required: !image, gpu_requested: image,
                    });
                } else {
                    refused = true;
                }
            }
        }
    }
    Ok(refused)
}

/// Keep already resident, unfinished owners while their donors take turns.
pub(super) fn keep_openings(
    demand: &mut Vec<Demand>,
    spare: usize,
    homes: impl Iterator<Item = TileId>,
) {
    for tile in homes {
        if demand.len() >= spare || demand.len() == demand.capacity() {
            break;
        }
        if !demand.iter().any(|d| d.tile == tile) {
            demand.push(Demand {
                tile,
                cpu_required: false,
                required: false,
                gpu_requested: false,
                priority: u64::MAX,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extend<'a, I: Iterator<Item = (TileId, &'a [TileId], bool)>>(
        demand: &mut Vec<Demand>, residents: impl Fn() -> I,
        coupled: impl Fn(TileId) -> bool, rebuilding: impl Fn(TileId) -> bool,
    ) -> anyhow::Result<bool> {
        super::extend(demand,49,residents,coupled,rebuilding,|_|false,|_|false)
    }

    #[test]
    fn cold_scatter_preserves_visible_and_pinned_openings_before_late_donors() {
        let [query, visible, pinned, idle, donor] =
            [TileId(50,64),TileId(54,63),TileId(52,64),TileId(54,65),TileId(55,65)];
        let mut rows=vec![row(query),Demand{required:true,..row(visible)},row(pinned),row(idle)];
        let requests=[(idle,&[donor][..],true),(visible,&[TileId(54,64)][..],true),
            (pinned,&[TileId(51,64)][..],true)];
        super::extend(&mut rows,49,||requests.into_iter(),|_|false,|_|true,|id|id!=pinned,|_|false).unwrap();
        assert_eq!(rows.len(),6);
        assert!(rows[0].cpu_required && rows[0].tile==query);
        assert!(rows[4..].iter().all(|d|d.required && d.tile!=donor));
        extend(&mut rows,||requests.into_iter(),|_|false,|_|true).unwrap();
        assert!(rows.iter().any(|d|d.tile==donor && d.required));
    }

    #[test]
    fn kampa_cpu_openings_fit_with_the_existing_projected_receiver() {
        let homes = [TileId(55,63), TileId(55,64)];
        let donors = [TileId(56,63), TileId(56,64)];
        let requests = [
            (homes[0], &donors[..1], true),
            (homes[1], &donors[1..], true),
            (donors[1], &[homes[1],donors[0]][..], true),
        ];
        let mut rows: Vec<_> = (0..44).map(|i|row(TileId(49+i/8,59+i%8))).collect();
        rows.extend(homes.map(row));
        rows.push(row(TileId(55,66)));
        for _ in 0..2 {
            assert!(!super::extend(&mut rows,49,||requests.into_iter(),|_|false,|_|true,
                |_|false,|_|true).unwrap());
            assert_eq!(rows.len(),49);
            assert!(rows.iter().all(|d|d.cpu_required && !d.gpu_requested && !d.required));
        }
        // A live image must still request the full donor, even though a
        // different CPU opening is also reading it.
        rows[45].gpu_requested=true;
        super::extend(&mut rows,49,||requests.into_iter(),|_|false,|_|true,|_|false,|_|true).unwrap();
        assert!(rows.iter().any(|d|d.tile==donors[1] && d.required && d.cpu_required));
        assert!(rows.iter().any(|d|d.tile==donors[0] && !d.required && d.cpu_required));
    }

    #[test]
    fn cpu_ground_borrows_a_world_without_widening_the_image_ring() {
        let home=TileId(55,63);
        let donor=[TileId(56,63)];
        let mut rows:Vec<_>=(0..49).map(|i|Demand{required:true,gpu_requested:true,..row(TileId(i,0))}).collect();
        let requests=[(home,&donor[..],true)];
        let mut images=rows.clone();
        assert!(super::extend(&mut images,50,||requests.into_iter(),|_|false,|_|true,|_|false,|_|false).unwrap());
        assert_eq!(images.len(),49);
        assert!(!super::extend(&mut rows,50,||requests.into_iter(),|_|false,|_|true,|_|false,|_|true).unwrap());
        assert_eq!(rows.len(),50);
        assert!(rows[49].cpu_required && !rows[49].required && !rows[49].gpu_requested);
        assert_eq!(rows[49].tile,donor[0]);
    }

    fn row(tile: TileId) -> Demand {
        Demand { tile, priority: 2, required: false, cpu_required: true, gpu_requested: false }
    }

    #[test]
    fn late_opening_uses_only_unclaimed_cpu_slots() {
        let homes = [TileId(54,63), TileId(54,64), TileId(54,65)];
        let mut rows = Vec::with_capacity(3);
        rows.push(Demand { gpu_requested:true, ..row(homes[0]) });
        let ptr = rows.as_ptr();
        keep_openings(&mut rows, 2, homes.into_iter());
        assert_eq!(rows.len(), 2);
        assert!(rows[0].gpu_requested && rows[0].cpu_required);
        assert_eq!(rows[1].tile, homes[1]);
        assert!(!rows[1].required && !rows[1].cpu_required && !rows[1].gpu_requested);
        keep_openings(&mut rows, 49, homes.into_iter().chain([TileId(55,65)]));
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].tile, homes[2]);
        assert_eq!(rows.as_ptr(), ptr);
    }

    #[test]
    fn protected_square_refresh_reacquires_missing_south_until_publication() {
        let home=TileId(56,64);
        let west=TileId(55,64);
        let south=TileId(56,63);
        for (protected,change) in [(true,true),(true,false),(false,true)] {
            let mut rows=vec![row(west)];
            let request=[(home,&[west,south][..],needs_ground(false,protected,change))];
            assert!(!extend(&mut rows,||request.into_iter(),|_|false,|_|change).unwrap());
            assert_eq!(rows.iter().any(|r|r.tile==south&&r.required&&r.gpu_requested),protected&&change);
        }
    }

    #[test]
    fn pending_late_homes_request_real_ground_without_expanding_idle_donors() {
        let east = TileId(52, 64);
        let west = TileId(51, 64);
        let south = TileId(52, 63);
        let mut rows = vec![row(east), row(south)];
        let requests = [
            (west, &[TileId(51, 65)][..], true),
            (east, &[west, south][..], true),
            (TileId(54, 65), &[TileId(55, 65)][..], true),
            (TileId(55, 65), &[TileId(56, 65)][..], false),
        ];
        let paid = [(TileId(51, 65), &[][..], false)];
        assert!(!extend(&mut rows, || requests.into_iter().chain(paid), |_| false, |_| false).unwrap());
        assert_eq!(rows.len(), 5);
        assert!(rows[1].cpu_required && rows[1].required);
        assert_eq!(rows[2].tile, west);
        assert_eq!(rows[3].tile, TileId(51, 65));
        assert_eq!(rows[3].priority, 4);
        assert_eq!(rows[4].tile, TileId(55, 65));
        assert!(rows[2..].iter().all(|d| d.required && d.gpu_requested));
    }

    #[test]
    fn primary_dependency_wins_last_slot_even_when_late_home_sorts_first() {
        let mut rows: Vec<_> = (0..48).map(|i| row(TileId(i, 61))).collect();
        let requests = [
            (TileId(51, 64), &[TileId(51, 65)][..], true),
            (TileId(47, 61), &[TileId(48, 61)][..], false),
        ];
        assert!(extend(&mut rows, || requests.into_iter(), |_| false, |_| false).unwrap());
        assert_eq!(rows.len(), 49);
        assert_eq!(rows[48].tile, TileId(48, 61));
    }

    #[test]
    fn finish_resident_opening_then_load_one_cold_pair() {
        let west = TileId(51, 65);
        let east = TileId(55, 65);
        let cold = [(TileId(51, 64), &[west][..], true), (TileId(54, 65), &[east][..], true)];
        let mut rows = vec![row(TileId(52, 63))];
        let active = [(TileId(52, 64), &[TileId(52, 63)][..], true)];
        extend(&mut rows, || cold.into_iter().chain(active), |id| id == east, |_| false).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].required);
        extend(&mut rows, || cold.into_iter(), |id| id == east, |_| false).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].tile, east);
        rows.truncate(1);
        extend(&mut rows, || cold[..1].iter().copied(), |id| id == east, |_| false).unwrap();
        assert_eq!(rows[1].tile, west);
    }

    #[test]
    fn primary_image_keeps_receiver_but_does_not_promote_a_second_hop() {
        let home = TileId(52, 63);
        let receiver = TileId(52, 64);
        let west = TileId(51, 64);
        let mut rows = vec![Demand { gpu_requested: true, ..row(home) }, row(receiver)];
        let requests = [
            (home, &[receiver][..], false),
            (receiver, &[west][..], false),
        ];
        assert!(!extend(&mut rows, || requests.into_iter(), |_| false, |_| false).unwrap());
        assert!(rows[1].required && rows[1].cpu_required);
        assert_eq!(rows[2].tile, west);
        assert!(rows[2].cpu_required && !rows[2].required && !rows[2].gpu_requested);
    }

    #[test]
    fn finished_lining_keeps_ground_and_independent_image_roles() {
        let home = TileId(52, 64);
        let ground = TileId(51, 64);
        let camera = TileId(52, 63);
        let donors = [ground, camera];
        for rebuilding in [false, true] {
            let mut rows = vec![row(home), Demand { required: true, gpu_requested: true, ..row(camera) }];
            extend(&mut rows, || [(home, donors.as_slice(), false)].into_iter(),
                |_| false, |id| rebuilding && id == home).unwrap();
            assert!(rows[1].required && rows[1].gpu_requested);
            assert_eq!(rows[2].tile, ground);
            assert_eq!(rows[2].required, rebuilding);
            assert_eq!(rows[2].gpu_requested, rebuilding);
            assert_eq!(rows[2].cpu_required, !rebuilding);
        }
    }
}
