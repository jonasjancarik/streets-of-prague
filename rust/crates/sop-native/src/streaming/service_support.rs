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

// An active response can keep using streets after the camera leaves
// the patient. Preserve existing CPU footprints inside the 300 m dispatch
// radius. This never requests a missing world or a render page.
pub(super) fn near_patient(bounds: [f64;4], rigs: &[crate::native_medical::Rig]) -> bool {
    let [x0, y0, x1, y1] = bounds;
    rigs.iter().any(|r| {
        let [x, y] = r.patient.point;
        r.patient.hurt && !r.policy.wrecked &&
            (x0 - x).max(x - x1).max(0.).hypot((y0 - y).max(y - y1).max(0.)) <= 300.
    })
}

/// Tiles that have already passed the service's check in this pass.
/// Rebuilt from live rig and crew scopes, never from their navigation radius.
#[derive(Default)]
pub(crate) struct ServicePages(super::required_gpu::Tiles, bool);

impl ServicePages {
    pub(crate) fn slice(&self) -> &[TileId] { self.0.slice() }

    // After precredit, keep only images that still exist. They may yield to
    // real demand and cannot trigger a new load or claim a protected slot.
    pub(crate) fn release_claim(&mut self) { self.1 = true; }
    pub(crate) fn held(&self) -> &[TileId] { if self.1 { &[] } else { self.slice() } }
    pub(crate) fn warm(&self) -> &[TileId] { if self.1 { self.slice() } else { &[] } }

    // The dispatch candidate is offscreen. The engine needs real CPU
    // terrain and landmark overlays, even where no image has been drawn.
    pub(crate) fn brigade_scope(&mut self, stream: &Streaming, bounds: [[f64;2];2])
        -> Result<bool, NetworkError> {
        let tiles = stream.coverage.indexed_support(bounds, 128)
            .map_err(|_| NetworkError::Limit("fire source envelope"))?;
        self.ground_tiles(tiles, |tile| {
            stream.cache.resident(tile).is_some_and(|r| r.payload.is_some())
                && stream.landmark_tile_ready(tile)
        })
    }

    fn ground_tiles(&mut self, tiles: impl Iterator<Item = TileId>,
        ready: impl Fn(TileId) -> bool) -> Result<bool, NetworkError> {
        // Keep the first missing tile in this same bounded CPU set. Sending it
        // via a player interaction target would require a render upload too.
        for tile in tiles {
            self.0.add(tile).map_err(|_| NetworkError::Limit("service ground tile union"))?;
            if !ready(tile) { return Ok(false); }
        }
        Ok(true)
    }

    pub(super) fn retain_paid(
        &self, demand: &mut Vec<sop_world::streaming::Demand>, playable: impl Fn(TileId) -> bool,
    ) {
        use sop_world::streaming::Demand;
        for &tile in self.warm() {
            if !playable(tile) { continue; }
            if let Some(i) = demand.iter().position(|r| r.tile == tile) {
                if demand[i].cpu_required && !demand[i].gpu_requested && !demand[i].required
                    && demand.iter().filter(|d| d.required || d.gpu_requested || !d.cpu_required).count() >= 49
                { continue; }
                demand[i].gpu_requested = true;
            } else if demand.len() < demand.capacity() && Demand::donor_fits(demand, 49, true) {
                demand.push(Demand {
                    tile, required: false, cpu_required: false, gpu_requested: true, priority: 1750,
                });
            }
        }
    }

    fn check(
        &mut self,
        prior: Option<TileId>,
        tiles: impl Iterator<Item = TileId>,
        playable: impl Fn(TileId) -> bool,
    ) -> Result<(bool, Option<TileId>), NetworkError> {
        let mut missing = None;
        for tile in tiles {
            if !playable(tile) {
                missing = Some(tile);
                break;
            }
            self.0.add(tile).map_err(|_| NetworkError::Limit("service precredit render union"))?;
        }
        Ok((missing.is_none(), prior.filter(|&tile| !playable(tile)).or(missing)))
    }
}

pub(super) fn request_pages(demand: &mut Vec<sop_world::streaming::Demand>, pages: &[TileId]) {
    for &tile in pages {
        let request = sop_world::streaming::Demand {
            tile, required: true, cpu_required: false, gpu_requested: true, priority: 0,
        };
        if let Some(old) = demand.iter_mut().find(|r| r.tile == tile) {
            super::merge_demand_role(old, request);
        } else {
            demand.push(request);
        }
    }
}

impl Streaming {
    pub(crate) fn service_scope(
        &self,
        bounds: [[f64; 2]; 2],
        limit: i64,
        target: &mut Option<[f64; 2]>,
    ) -> Result<bool, NetworkError> {
        self.service_scope_with_pages(bounds, limit, target, None)
    }

    pub(crate) fn service_scope_with_pages(
        &self,
        bounds: [[f64; 2]; 2],
        limit: i64,
        target: &mut Option<[f64; 2]>,
        pages: Option<&mut ServicePages>,
    ) -> Result<bool, NetworkError> {
        let tiles = self.coverage.indexed_support(bounds, limit)
            .map_err(|_| NetworkError::Limit("service source envelope"))?;
        let prior = target.and_then(|p| self.coverage.at(p));
        let playable = |tile| self.cache.playable(tile);
        let (ready, pending) = match pages {
            Some(pages) => pages.check(prior, tiles, playable)?,
            None => choose(prior, tiles, playable),
        };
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
    #[test]
    fn brigade_retries_the_missing_ground_without_requesting_an_image() {
        let [rig, missing, next] = [TileId(61, 64), TileId(61, 63), TileId(61, 62)];
        let mut pages = ServicePages::default();
        assert!(!pages.ground_tiles([rig, missing, next].into_iter(), |t| t == rig).unwrap());
        assert_eq!(pages.held(), &[rig, missing]);
        let mut demand = Vec::new();
        request_pages(&mut demand, &[rig]);
        for &tile in pages.held() {
            super::super::ground_interest(&mut demand, tile, 0, true);
        }
        assert_eq!(demand.len(), 2);
        assert!(demand[0].required && demand[0].cpu_required && demand[0].gpu_requested);
        assert!(demand[1].cpu_required && !demand[1].gpu_requested && !demand[1].required);
        assert!(pages.ground_tiles([rig, missing, next].into_iter(), |_| true).unwrap());
        assert_eq!(pages.held(), &[rig, missing, next]);
        pages.release_claim();
        assert!(pages.held().is_empty());
    }

    use super::*;
    #[test]
    fn paid_sites_after_precredit_are_optional_and_never_resurrected() {
        use sop_world::streaming::{Budget, Cache, Demand};
        let sites = [TileId(51,63), TileId(52,63)];
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 256, gpu_bytes: 32,
        }).unwrap();
        let mut demand = Vec::with_capacity(2);
        request_pages(&mut demand, &sites);
        cache.reconcile(demand).unwrap();
        let tickets = cache.requests();
        for &ticket in &tickets {
            assert!(cache.finish(ticket, Ok(((), 1))));
            assert!(cache.coarse_ready(ticket, 4));
        }
        let mut pages = ServicePages::default();
        assert!(pages.check(None, sites.into_iter(), |id| cache.playable(id)).unwrap().0);
        pages.release_claim();
        assert!(pages.held().is_empty());
        let cpu = Demand { tile: sites[0], required: false, cpu_required: true,
            gpu_requested: false, priority: 0 };
        let mut next = Vec::with_capacity(2);
        next.push(cpu);
        pages.retain_paid(&mut next, |id| cache.playable(id));
        assert_eq!(next.len(), 2);
        assert!(next.iter().all(|d| !d.required && d.gpu_requested));
        assert!(next[0].cpu_required);
        assert!(cache.reconcile_fenced(next, &[], 8).unwrap().tickets.is_empty());
        for &ticket in &tickets {
            let r = cache.resident(ticket.tile).unwrap();
            assert!(r.gpu_requested() && r.ticket == ticket);
        }
        let retired = cache.reconcile_fenced(vec![cpu], &[], 8).unwrap();
        assert_eq!(retired.tickets.len(), 1);
        let fence = cache.retire_render(cache.resident(sites[0]).unwrap().ticket).unwrap();
        let mut next = vec![cpu];
        pages.retain_paid(&mut next, |id| cache.playable(id));
        assert!(!next[0].gpu_requested);
        drop(fence);
    }

    #[test]
    fn wilsonova_medical_held_prefix_reaches_patient_before_release() {
        let Some(root) = std::env::var_os("SOP_SURVEY_DATA") else { return };
        let index = std::fs::read(std::path::PathBuf::from(root).join("index.json")).unwrap();
        let map = sop_world::MapIndex::decode(&index).unwrap();
        let coverage = sop_world::streaming::Coverage::new(&map);
        // mixed100breuse, step 3095. Simulate immediate retirement of every
        // unclaimed page between retries, including the ambulance's own tile.
        let scopes = [
            [[-2399., 2923.], [-2367., 2955.]],
            [[-2439.84, 2938.], [-2382., 3806.67]],
        ];
        let patient = TileId(59, 67);
        assert_eq!(coverage.at([-2438.84, 3805.67]), Some(patient));
        for retain in [false, true] {
            let mut active = Vec::new();
            let mut reached = false;
            for _ in 0..16 {
                let mut pins = ServicePages::default();
                let mut missing = None;
                for bounds in scopes {
                    let tiles = coverage.indexed_support(bounds, 128).unwrap();
                    let (_, wait) = pins.check(None, tiles, |tile| active.contains(&tile)).unwrap();
                    if wait.is_some() { missing = wait; break; }
                }
                let Some(next) = missing else {
                    assert!(pins.held().contains(&patient));
                    reached = true;
                    break;
                };
                let mut demand = Vec::with_capacity(49);
                if retain { request_pages(&mut demand, pins.held()); }
                request_pages(&mut demand, &[next]);
                active = demand.iter().filter(|d| d.required).map(|d| d.tile).collect();
            }
            assert_eq!(reached, retain);
        }
    }

    #[test]
    fn held_sites_survive_each_others_render_retirement_until_precredit() {
        use sop_world::streaming::{Budget, Cache, Demand, Readiness};
        let sites = [TileId(51,60), TileId(52,60)];
        let cpu = || sites.map(|tile| Demand {
            tile, required: false, cpu_required: true, gpu_requested: false, priority: 0,
        }).to_vec();
        for keep in [false, true] {
            let mut cache = Cache::<()>::new(Budget {
                tiles: 2, jobs: 2, cpu_bytes: 256, gpu_bytes: 32,
            }).unwrap();
            cache.reconcile(cpu()).unwrap();
            let tickets = cache.requests();
            assert_eq!(tickets.len(), 2);
            for &ticket in &tickets { assert!(cache.finish(ticket, Ok(((), 1)))); }
            for pass in 0..3 {
                let mut demand = cpu();
                let mut pins = ServicePages::default();
                let (ready, missing) = pins.check(None, sites.into_iter(), |tile| cache.playable(tile)).unwrap();
                assert_eq!(ready, keep && pass == 2);
                if keep { request_pages(&mut demand, pins.slice()); }
                if let Some(tile) = missing {
                    assert_eq!(tile, sites[pass % 2]);
                    request_pages(&mut demand, &[tile]);
                } else {
                    // Host drops the precredit claim when the whole tick can advance.
                    demand = cpu();
                }
                let union: Vec<_> = demand.iter().filter(|d| d.required).map(|d| d.tile).collect();
                assert!(cache.reconcile_fenced(demand, &union, 8).unwrap().tickets.is_empty());
                let mut fences = vec![];
                for &ticket in &tickets {
                    let r = cache.resident(ticket.tile).unwrap();
                    assert_eq!(r.ticket, ticket);
                    if !r.gpu_requested() && r.gpu_bytes != 0 {
                        fences.push(cache.retire_render(ticket).unwrap());
                    }
                }
                if let Some(tile) = missing {
                    assert!(cache.coarse_ready(cache.resident(tile).unwrap().ticket, 4));
                    if pass == 1 { assert_eq!(sites.iter().all(|&id| cache.playable(id)), keep); }
                } else {
                    assert_eq!(fences.len(), 2);
                    assert!(sites.iter().all(|&id| cache.resident(id).unwrap().readiness == Readiness::Collision));
                }
                drop(fences);
            }
        }
    }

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
