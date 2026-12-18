//! A held service tick can try several dispatch sites before it commits.
//! The navigation union belongs to the tick. Its first missing playable tile
//! belongs only to the current wait and can change within the same tick.
use super::Streaming;
use sop_world::streaming::TileId;

use sop_core::network::NetworkError;

fn choose(
    prior: Option<TileId>,
    mut tiles: impl Iterator<Item = TileId>,
    playable: impl Fn(TileId) -> bool,
) -> (bool, Option<TileId>) {
    let needed = tiles.find(|&tile| !playable(tile));
    let pending = prior.filter(|&tile| !playable(tile));
    (needed.is_none(), pending.or(needed))
}

impl Streaming {
    pub(crate) fn service_scope(
        &self,
        bounds: [[f64; 2]; 2],
        limit: i64,
        target: &mut Option<[f64; 2]>,
    ) -> Result<bool, NetworkError> {
        let tiles = self.coverage.indexed_support(bounds, limit)
            .map_err(|_| NetworkError::Limit("service source envelope"))?;
        let prior = target.and_then(|p| self.coverage.at(p));
        let (ready, pending) = choose(prior, tiles, |tile| self.cache.playable(tile));
        if prior != pending {
            *target = pending.map(|tile| {
                self.index().tile_interior(tile)
                    .filter(|&p| self.coverage.at(p) == Some(tile))
                    .ok_or(NetworkError::Invalid("service support tile interior"))
            }).transpose()?;
        }
        Ok(ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn advance(
        prior: Option<TileId>, first: TileId, last: TileId,
        playable: impl Fn(TileId) -> bool,
    ) -> (bool, Option<TileId>) {
        let tiles=(first.0..=last.0).flat_map(|x| (first.1..=last.1).map(move |y|TileId(x,y)));
        choose(prior, tiles, playable)
    }

    #[test]
    fn missing_map_cell_never_masks_a_real_service_wait() {
        let map = sop_world::MapIndex::decode(br#"{"format":2,"area":"service","built":"test","size":[540,250],"origin":[0,0],"tile":250,"cols":3,"rows":1,"tiles":[[0,0,0],[2,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap();
        let coverage = sop_world::streaming::Coverage::new(&map);
        let bounds = [[-1., 20.], [550., 21.]];
        let tiles = coverage.indexed_support(bounds, 128).unwrap();
        let wait = choose(None, tiles, |tile| tile == TileId(0,0));
        assert_eq!(wait, (false, Some(TileId(2,0))));
        let p = map.tile_interior(wait.1.unwrap()).unwrap();
        assert_eq!(coverage.at(p), wait.1);
        // The signed envelope spans -1 through 2 inclusive. Charge even
        // the off-map cell and the hole before filtering playable tiles.
        assert_eq!(coverage.indexed_support(bounds, 4).unwrap().collect::<Vec<_>>(),
            [TileId(0,0), TileId(2,0)]);
        assert!(coverage.indexed_support(bounds, 3).is_err());
        assert!(coverage.indexed_support([bounds[0], [750., 21.]], 4).is_err());
    }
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
