//! Restore searches a bounded destination area, not every distant render demand.
//! An unavailable tile within that search still blocks; errors elsewhere remain
//! visible in streaming status without freezing this unrelated player restore.
use anyhow::{Result, ensure};
use sop_world::streaming::{Cache, Coverage, NearbyTiles};

// main.ts teleportTo awaits world.loadNow before finding street support
// and exposing the new district. Keep the smaller save search independent.
pub const TELEPORT_RADIUS: f64 = 300.;
pub fn teleport_ready<T>(cache:&Cache<T>,coverage:&Coverage,target:[f64;2],nearby:&mut NearbyTiles)->Result<bool>{
    ensure!(coverage.at(target).is_some(),"arrival outside map");
    coverage.around(target,TELEPORT_RADIUS,nearby)?;
    Ok(nearby.entries().iter().all(|(_,id)|cache.playable(*id)))
}

pub fn ready<T>(
    cache: &Cache<T>,
    coverage: &Coverage,
    target: [f64; 2],
    nearby: &mut NearbyTiles,
) -> Result<bool> {
    ensure!(
        coverage.at(target).is_some(),
        "restore destination has no map coverage"
    );
    // Same radius as CollisionSnapshot::place / source nearestWalkable.
    coverage.around(target, 150., nearby)?;
    Ok(nearby.entries().iter().all(|(_, id)| cache.playable(*id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::{
        MapIndex,
        streaming::{Budget, Demand, TileId},
    };
    #[test]
    fn distant_failed_tile_does_not_block_restore_but_in_area_missing_tile_does() {
        let index=MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[750,250],"origin":[0,0],"tile":250,"cols":3,"rows":1,"tiles":[[0,0,0],[1,0,0],[2,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap();
        let coverage = Coverage::new(&index);
        let mut cache = Cache::<()>::new(Budget {
            tiles: 3,
            jobs: 3,
            cpu_bytes: 100,
            gpu_bytes: 100,
        })
        .unwrap();
        cache
            .reconcile((0..3).map(|i| Demand { cpu_required: false, gpu_requested: true,
                tile: TileId(i, 0),
                priority: u64::try_from(i).unwrap(),
                required: i == 0,
            }))
            .unwrap();
        let tickets = cache.requests();
        let a = *tickets.iter().find(|t| t.tile == TileId(0, 0)).unwrap();
        let b = *tickets.iter().find(|t| t.tile == TileId(1, 0)).unwrap();
        let c = *tickets.iter().find(|t| t.tile == TileId(2, 0)).unwrap();
        assert!(cache.finish(a, Ok(((), 1))));
        let mut nearby = NearbyTiles::new(64).unwrap();
        assert!(
            !ready(&cache, &coverage, [25., 125.], &mut nearby).unwrap(),
            "collision alone cannot publish the player"
        );
        assert!(cache.coarse_ready(a, 1));
        assert!(cache.finish(c, Err(anyhow::anyhow!("distant genuine geometry failure"))));
        assert!(ready(&cache, &coverage, [25., 125.], &mut nearby).unwrap());
        assert_eq!(
            cache.counts().failed,
            1,
            "readiness must not relabel or remove the failed result"
        );
        assert!(!ready(&cache, &coverage, [200., 125.], &mut nearby).unwrap());
        // The same cursor used by hospital recovery needs 300 m.
        // Ground alone at the neighbouring site is insufficient.
        assert!(!teleport_ready(&cache, &coverage, [25., 125.], &mut nearby).unwrap());
        assert!(cache.finish(b, Ok(((), 1))));
        assert!(!teleport_ready(&cache, &coverage, [25., 125.], &mut nearby).unwrap());
        assert!(cache.coarse_ready(b, 1));
        assert!(teleport_ready(&cache, &coverage, [25., 125.], &mut nearby).unwrap());
        assert!(!teleport_ready(&cache, &coverage, [225., 125.], &mut nearby).unwrap());
        assert!(ready(&cache, &coverage, [200., 125.], &mut nearby).unwrap());
        assert!(
            !ready(&cache, &coverage, [400., 125.], &mut nearby).unwrap(),
            "a failed tile inside the query must still block"
        );
        assert!(ready(&cache, &coverage, [f64::NAN, 0.], &mut nearby).is_err());
    }
}
