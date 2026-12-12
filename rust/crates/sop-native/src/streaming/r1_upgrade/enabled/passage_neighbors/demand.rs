use sop_world::streaming::{Demand, TileId};
use std::collections::BTreeSet;

/// A donor contributes its actual ground independently of its own opening.
/// Only expand an additional resident when it has a concrete pending opening.
/// Never walk the map recursively or displace primary requests at the cap.
pub(super) fn extend<'a, I: Iterator<Item = (TileId, &'a [TileId], bool)>>(
    demand: &mut Vec<Demand>,
    residents: impl Fn() -> I,
) -> anyhow::Result<bool> {
    let base: BTreeSet<_> = demand.iter().map(|d| d.tile).collect();
    let mut wanted = base.clone();
    let mut refused = false;
    for primary in [true, false] {
        for (home, neighbors, pending) in residents() {
            if neighbors.is_empty() || base.contains(&home) != primary || (!primary && !pending) {
                continue;
            }
            let priority = demand.iter().find(|d| d.tile == home)
                .map_or(u64::MAX, |d| d.priority.saturating_add(1));
            for &tile in neighbors {
                if let Some(old) = demand.iter_mut().find(|d| d.tile == tile) {
                    old.required = true;
                    old.priority = old.priority.min(priority);
                } else if wanted.len() < 49 {
                    demand.try_reserve(1)?;
                    wanted.insert(tile);
                    demand.push(Demand {
                        tile, priority, required: true, cpu_required: false, gpu_requested: true,
                    });
                } else {
                    refused = true;
                }
            }
        }
    }
    Ok(refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(tile: TileId) -> Demand {
        Demand { tile, priority: 2, required: false, cpu_required: true, gpu_requested: false }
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
        assert!(!extend(&mut rows, || requests.into_iter()).unwrap());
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
        assert!(extend(&mut rows, || requests.into_iter()).unwrap());
        assert_eq!(rows.len(), 49);
        assert_eq!(rows[48].tile, TileId(48, 61));
    }
}
