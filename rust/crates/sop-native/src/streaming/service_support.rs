//! Fire and ambulance dispatch need ground, including the first missing
//! tile on a retry. Interactions that require a picture wait separately.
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

pub(crate) struct ServiceWaits {
    nearby: sop_world::streaming::NearbyTiles,
    pub target: Option<[f64; 2]>,
    pub nav: Vec<TileId>,
}
impl Default for ServiceWaits {
    fn default() -> Self {
        Self {
            nearby: sop_world::streaming::NearbyTiles::new(128).expect("bounded service region"),
            target: None,
            nav: Vec::with_capacity(128),
        }
    }
}
impl ServiceWaits {
    pub fn reset(&mut self) {
        self.target = None;
        self.nav.clear();
    }
    pub fn navigation_scope(&mut self, stream: &Streaming, at: [f64; 2], radius: f64)
        -> Result<bool, NetworkError>
    {
        stream.coverage.around(at, radius, &mut self.nearby)
            .map_err(|_| NetworkError::Limit("service navigation coverage"))?;
        for &(_, tile) in self.nearby.entries() {
            if !self.nav.contains(&tile) {
                if self.nav.len() == self.nav.capacity() {
                    return Err(NetworkError::Limit("service navigation tile union"));
                }
                self.nav.push(tile);
            }
        }
        Ok(stream.navigation.near(&self.nearby).is_ok())
    }
}

/// Each service records the footprint it actually read, including the first
/// missing tile. A different service cannot erase a retained request. No
/// service needs to know the cache's GPU budget or render eviction policy.
#[derive(Default)]
pub(crate) struct ServiceGround {
    pub brigade: std::cell::RefCell<ServicePages>,
    pub medical: std::cell::RefCell<ServicePages>,
    pub refuse: std::cell::RefCell<ServicePages>,
}

#[derive(Default)]
pub(crate) struct ServicePages(super::required_gpu::Tiles);

impl ServicePages {
    pub(super) fn held(&self) -> &[TileId] { self.0.slice() }
    // The dispatch candidate is offscreen. The engine needs real CPU
    // terrain and landmark overlays, even where no image has been drawn.
    pub(crate) fn ground_scope(&mut self, stream: &Streaming, bounds: [[f64;2];2])
        -> Result<bool, NetworkError> {
        let tiles = stream.coverage.indexed_support(bounds, 128)
            .map_err(|_| NetworkError::Limit("service ground envelope"))?;
        self.ground_tiles(tiles, |tile| {
            ground_ready(&stream.cache, tile, |id| stream.landmark_tile_ready(id))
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

}

pub(super) fn request_ground(demand: &mut Vec<sop_world::streaming::Demand>, pages: &[TileId]) {
    for &tile in pages {
        super::ground_interest(demand, tile, 0, true);
    }
}

// Physical support and authored neighbour patches are queried on the CPU.
// The camera, vehicle Scene and visible service models have their own gates.
fn ground_ready<T>(
    cache: &sop_world::streaming::Cache<T>,
    tile: TileId,
    landmarks_ready: impl FnOnce(TileId) -> bool,
) -> bool {
    cache.resident(tile).is_some_and(|r| r.payload.is_some()) && landmarks_ready(tile)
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
    use sop_world::streaming::Demand;

    // Independent camera or interaction demand, separate from dispatch.
    fn request_pages(demand: &mut Vec<Demand>, pages: &[TileId]) {
        for &tile in pages {
            let image = Demand { tile, required: true, cpu_required: false, gpu_requested: true, priority: 0 };
            if let Some(row) = demand.iter_mut().find(|r| r.tile == tile) {
                super::super::merge_demand_role(row, image);
            } else {
                demand.push(image);
            }
        }
    }

    #[test]
    fn brigade_retries_the_missing_ground_without_requesting_an_image() {
        let [rig, missing, next] = [TileId(61, 64), TileId(61, 63), TileId(61, 62)];
        let mut pages = ServicePages::default();
        assert!(!pages.ground_tiles([rig, missing, next].into_iter(), |t| t == rig).unwrap());
        assert_eq!(pages.held(), &[rig, missing]);
        let mut demand = Vec::new();
        request_pages(&mut demand, &[rig]);
        request_ground(&mut demand, pages.held());
        assert_eq!(demand.len(), 2);
        assert!(demand[0].required && demand[0].cpu_required && demand[0].gpu_requested);
        assert!(demand[1].cpu_required && !demand[1].gpu_requested && !demand[1].required);
        assert!(pages.ground_tiles([rig, missing, next].into_iter(), |_| true).unwrap());
        assert_eq!(pages.held(), &[rig, missing, next]);
        pages = ServicePages::default();
        assert!(pages.held().is_empty());
    }

    #[test]
    fn wilsonova_medical_precredit_survives_render_retirement_with_real_ground() {
        use sop_world::streaming::{Budget, Cache};
        // Ambulance and patient on opposite sides of the 60_61 / 60_62 seam.
        let [rig, patient] = [TileId(60, 61), TileId(60, 62)];
        let mut cache = Cache::<()>::new(Budget {
            tiles: 2, jobs: 2, cpu_bytes: 256, gpu_bytes: 32,
        }).unwrap();
        let mut demand = Vec::new();
        request_pages(&mut demand, &[rig]);
        request_ground(&mut demand, &[rig, patient]);
        assert!(demand[0].required && demand[0].gpu_requested && demand[0].cpu_required);
        assert!(!demand[1].required && !demand[1].gpu_requested && demand[1].cpu_required);
        cache.reconcile(demand).unwrap();
        let tickets = cache.requests();
        let car = *tickets.iter().find(|t| t.tile == rig).unwrap();
        let person = *tickets.iter().find(|t| t.tile == patient).unwrap();
        assert!(cache.finish(car, Ok(((), 1))));
        assert!(cache.reserve_upload(car, 4));
        assert!(cache.coarse_ready(car, 4));
        let mut pages = ServicePages::default();
        assert!(!pages.ground_tiles([rig, patient].into_iter(),
            |t| ground_ready(&cache, t, |_| true)).unwrap());
        assert_eq!(pages.held(), &[rig, patient]);
        assert!(cache.finish(person, Ok(((), 1))));
        let mut next = Vec::new();
        request_ground(&mut next, pages.held());
        let retired = cache.reconcile_fenced(next, &[], 8).unwrap();
        // Both CPU generations remain live. The host retires just the image
        // after reconciliation and keeps the queued bytes fenced.
        assert!(retired.tickets.is_empty() && retired.fence.is_none());
        assert_eq!(cache.resident(rig).unwrap().ticket, car);
        assert_eq!(cache.resident(patient).unwrap().ticket, person);
        assert!(cache.playable(rig));
        let fence = cache.retire_render(car).unwrap();
        assert_eq!(fence.bytes(), 4);
        assert_eq!(cache.counts().external_gpu_bytes, 4);
        assert!(!cache.playable(rig) && !cache.playable(patient));
        assert!(!ground_ready(&cache, rig, |_| false), "unresolved landmark grid");
        let mut retry = ServicePages::default();
        assert!(retry.ground_tiles([rig, patient].into_iter(),
            |t| ground_ready(&cache, t, |_| true)).unwrap());
        assert_eq!(retry.held(), &[rig, patient]);

        // Successful admission must keep the wider rig/patient footprint on
        // subsequent camera reconciliations, even when only the rig is near.
        let live = Some(retry);
        for _ in 0..3 {
            let mut demand = Vec::new();
            request_ground(&mut demand, &[rig]);
            request_ground(&mut demand, live.as_ref().unwrap().held());
            cache.reconcile(demand).unwrap();
            assert_eq!(cache.resident(patient).unwrap().ticket, person);
            assert!(!cache.playable(patient) && cache.requests().is_empty());
        }
        let mut demand = Vec::new();
        request_ground(&mut demand, &[rig]);
        cache.reconcile(demand).unwrap();
        assert!(cache.resident(patient).is_none());
    }
    #[test]
    fn service_ground_never_reactivates_render_pages_or_other_services() {
        use sop_world::streaming::{Budget, Cache};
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
        let mut services = ServiceGround::default();
        for (page, id) in [services.brigade.get_mut(), services.medical.get_mut()].into_iter().zip(sites) {
            assert!(page.ground_tiles([id].into_iter(), |id| ground_ready(&cache, id, |_| true)).unwrap());
        }
        services.brigade.take();
        let mut next = Vec::with_capacity(2);
        request_ground(&mut next, services.brigade.get_mut().held());
        request_ground(&mut next, services.medical.get_mut().held());
        assert_eq!(next.len(), 1);
        assert!(next[0].cpu_required && !next[0].gpu_requested && next[0].tile == sites[1]);
        let retired = cache.reconcile_fenced(next, &[], 8).unwrap();
        assert_eq!(retired.tickets.len(), 1);
        let fence = cache.retire_render(cache.resident(sites[1]).unwrap().ticket).unwrap();
        assert!(ground_ready(&cache, sites[1], |_| true));
        assert!(!cache.playable(sites[1]));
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
                    if !pins.ground_tiles(tiles, |tile| active.contains(&tile)).unwrap() {
                        missing = pins.held().last().copied();
                        break;
                    }
                }
                let Some(next) = missing else {
                    assert!(pins.held().contains(&patient));
                    reached = true;
                    break;
                };
                let mut demand = Vec::with_capacity(49);
                request_ground(&mut demand, if retain { pins.held() } else { std::slice::from_ref(&next) });
                assert!(demand.iter().all(|d| d.cpu_required && !d.gpu_requested && !d.required));
                active = demand.iter().map(|d| d.tile).collect();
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
                let (ready, missing) = choose(None, sites.into_iter(), |tile| cache.playable(tile));
                assert_eq!(ready, keep && pass == 2);
                if keep {
                    let checked = sites.iter().take_while(|&&id| cache.playable(id)).count();
                    request_pages(&mut demand, &sites[..checked]);
                }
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
