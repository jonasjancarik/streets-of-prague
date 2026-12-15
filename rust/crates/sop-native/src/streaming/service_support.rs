//! A held service tick can try several dispatch sites before it commits.
//! The navigation union belongs to the tick. Its first missing playable tile
//! belongs only to the current wait and can change within the same tick.
use super::Streaming;
use sop_world::streaming::TileId;

fn missing(
    first: TileId,
    last: TileId,
    mut playable: impl FnMut(TileId) -> bool,
) -> Option<TileId> {
    for x in first.0..=last.0 {
        for y in first.1..=last.1 {
            let tile = TileId(x, y);
            if !playable(tile) {
                return Some(tile);
            }
        }
    }
    None
}

fn advance(
    prior: Option<TileId>,
    first: TileId,
    last: TileId,
    playable: impl Fn(TileId) -> bool,
) -> (bool, Option<TileId>) {
    let needed = missing(first, last, &playable);
    // Preserve the first outstanding request when several scope checks
    // share one preflight. A completed request must no longer mask another.
    let pending = prior.filter(|&tile| !playable(tile));
    (needed.is_none(), pending.or(needed))
}

impl Streaming {
    pub(crate) fn service_scope(
        &self,
        first: TileId,
        last: TileId,
        target: &mut Option<[f64; 2]>,
    ) -> bool {
        let prior = target.and_then(|p| self.coverage.at(p));
        let (ready, pending) = advance(prior, first, last, |tile| self.cache.playable(tile));
        if prior != pending {
            let index = self.index();
            *target = pending.map(|TileId(x, y)| {
                [
                    (f64::from(x) + 0.5) * index.tile - index.origin[0],
                    (f64::from(y) + 0.5) * index.tile - index.origin[1],
                ]
            });
        }
        ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_dispatch_rechecks_the_chosen_footprint_and_the_winning_site() {
        let first = TileId(54, 63);
        let next = TileId(55, 63);
        let win = TileId(53, 61);
        let (ready, wait) = advance(None, first, next, |_| false);
        assert_eq!((ready, wait), (false, Some(first)));
        assert_eq!(advance(wait, next, next, |_| false), (false, wait));
        let (ready, wait) = advance(wait, first, next, |t| t == first);
        assert_eq!((ready, wait), (false, Some(next)));
        let (ready, wait) = advance(wait, win, win, |t| t != win);
        assert_eq!((ready, wait), (false, Some(win)));
        assert_eq!(advance(wait, win, win, |_| true), (true, None));
    }
    #[test]
    fn active_dispatch_checks_all_four_corners_and_rechecks_retirement() {
        let a = TileId(54, 62);
        let b = TileId(55, 63);
        let tiles = [a, TileId(54, 63), TileId(55, 62), b];
        let mut wait = None;
        for n in 0..=tiles.len() {
            let (ready, next) = advance(wait, a, b, |tile| tiles[..n].contains(&tile));
            assert_eq!(ready, n == tiles.len());
            assert_eq!(next, tiles.get(n).copied());
            wait = next;
        }
        assert_eq!(advance(wait, a, b, |tile| tile != a), (false, Some(a)));
        assert_eq!(advance(Some(a), b, b, |tile| tile == b), (true, Some(a)));
    }
}
