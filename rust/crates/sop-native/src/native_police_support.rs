//! Pure Source sight-corridor readiness certificate, before gameplay credit.
use sop_core::{
    network::{NetworkError, Point},
    play::Ground,
};
use sop_world::streaming::Coverage;
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
// police.ts clear multiplies before division. Preserve that order at grid edges.
fn sight_point(a:Point,b:Point,i:usize,n:usize)->Point{
    std::array::from_fn(|j|a[j]+(b[j]-a[j])*i as f64/n as f64)
}
/// Source sees() reaches110m.32m additionally covers actual next mover sweeps,
/// the other chassis/person centre of a controlled-player contact (<=16m),
/// and witness movement. A Source tile is uniformly collision-ready, so each
/// real tile is proved once across all rays; no raster cells become fake-clear.
/// The two actual target/known-goal regions cover at most18 tiles at250m.
pub(super) fn sight_support(
    world: &impl Ground,
    coverage: &Coverage,
    a: Point,
    b: Point,
    verified: &mut [Option<sop_world::streaming::TileId>; 32],
) -> Result<Option<Point>, NetworkError> {
    if a.into_iter().chain(b).any(|v| !v.is_finite()) {
        return Err(NetworkError::Invalid("police sight endpoints"));
    }
    let distance = distance(a, b);
    if distance >= 142. {
        return Ok(None);
    }
    let n = (distance / 2.).ceil().max(1.) as usize;
    for i in 0..=n {
        let p = sight_point(a,b,i,n);
        for dx in [-32., 0., 32.] {
            for dy in [-32., 0., 32.] {
                let q = [p[0] + dx, p[1] + dy];
                // A sweep may extend beyond the declared map. Never request a
                // fabricated tile there; the genuine endpoints remain validated.
                if let Some(tile) = coverage.at(q) {
                    if verified.contains(&Some(tile)) {
                        continue;
                    }
                    if !world.ready(q[0], q[1]) {
                        return Ok(Some(q));
                    }
                    let slot = verified
                        .iter_mut()
                        .find(|t| t.is_none())
                        .ok_or(NetworkError::Limit("police sight tile proof"))?;
                    *slot = Some(tile);
                }
            }
        }
    }
    Ok(None)
}

// Observation may miss a witness until terrain arrives. Physical actions
// keep the strict clear() contract and cannot infer a free shot.
pub(super) fn visible(world: &impl Ground, a: Point, b: Point) -> Result<bool, NetworkError> {
    if a.into_iter().chain(b).any(|v| !v.is_finite()) {
        return Err(NetworkError::Invalid("police sight endpoints"));
    }
    if !world.ready(a[0], a[1]) || !world.ready(b[0], b[1]) {
        return Ok(false);
    }
    match clear(world, a, b) {
        Err(NetworkError::Invalid("police sight support unavailable")) => Ok(false),
        result => result,
    }
}

pub(crate) fn clear(world: &impl Ground, a: Point, b: Point) -> Result<bool, NetworkError> {
    let n = (distance(a, b) / 2.).ceil() as usize;
    if n > 1000 {
        return Err(NetworkError::Limit("police sight samples"));
    }
    for i in 1..n {
        let [x, y] = sight_point(a,b,i,n);
        if world.outside_coverage(x, y) { return Ok(false); }
        if !world.ready(x, y) {
            return Err(NetworkError::Invalid("police sight support unavailable"));
        }
        if world.grid_at(x, y) == 255 {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod sight_tests {
    use super::*;
    #[test]
    fn sight_stops_at_permanent_gaps_but_defers_unloaded_streets() {
        struct Border(bool);
        impl Ground for Border {
            fn ready(&self, x: f64, _: f64) -> bool { x != 2. }
            fn outside_coverage(&self, x: f64, _: f64) -> bool { self.0 && x == 2. }
            fn solid(&self, _: f64, _: f64) -> bool { false }
            fn height(&self, _: f64, _: f64) -> f64 { 0. }
        }
        let ray = |gap| clear(&Border(gap), [0., 0.], [4., 0.]);
        assert!(!ray(true).unwrap());
        assert!(ray(false).is_err());
        assert!(!visible(&Border(false), [0., 0.], [4., 0.]).unwrap());
        assert!(!visible(&Border(false), [0., 0.], [2., 0.]).unwrap());
        assert!(visible(&Border(false), [0., 0.], [1., 0.]).unwrap());
        assert!(visible(&Border(false), [0., 0.], [f64::NAN, 0.]).is_err());
    }
    struct Playable<'a> {
        coverage: &'a Coverage,
        missing: Option<sop_world::streaming::TileId>,
    }
    impl Ground for Playable<'_> {
        fn height(&self, _x: f64, _y: f64) -> f64 {
            0.
        }
        fn solid(&self, _x: f64, _y: f64) -> bool {
            false
        }
        fn ready(&self, x: f64, y: f64) -> bool {
            self.coverage
                .at([x, y])
                .is_some_and(|id| Some(id) != self.missing)
        }
    }
    #[test]
    fn actual_pit_patrol_sight_tile_is_a_precredit_hold_until_playable() {
        let index = sop_world::MapIndex::decode(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public/data/praha_now/index.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let coverage = Coverage::new(&index);
        let missing = sop_world::streaming::TileId(51, 59);
        // Exact full-ID78 observer / actual player points from failed91030
        // receipt1796266686285-26408. This is a cache-readiness oracle test;
        // no terrain, collision cells, actors or Source random state are forged.
        let patrol = [-4322.176710437172, 2005.7297830867751];
        let player = [-4305.850104731551, 1911.0103290392663];
        let held = Playable {
            coverage: &coverage,
            missing: Some(missing),
        };
        let mut verified = [None; 32];
        let point = sight_support(&held, &coverage, patrol, player, &mut verified)
            .unwrap()
            .unwrap();
        assert_eq!(coverage.at(point), Some(missing));
        // The retained player centreline itself skirts51_59. The Source
        // postmovement/contact/witness envelope enters it; test the genuine
        // guard there without pretending the final snapshot is the failed ray.
        assert!(
            clear(&held, point, [point[0] + 4., point[1] + 4.]).is_err(),
            "missing Source support must never become clear LOS"
        );
        let ready = Playable {
            coverage: &coverage,
            missing: None,
        };
        assert_eq!(
            sight_support(&ready, &coverage, patrol, player, &mut [None; 32]).unwrap(),
            None
        );
        assert!(clear(&ready, patrol, player).unwrap());
        eprintln!(
            "actual patrol78 sight requires {:?}; Source pre-credit demand {:?}",
            missing, point
        );
    }
}
