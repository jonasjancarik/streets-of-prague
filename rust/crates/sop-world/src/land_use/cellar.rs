//! Cellar lights: the openings in the pavement at the foot of older houses, under
//! bars, a pierced iron plate or glass prisms. Flat shapes in the street wear layer;
//! the shader (native_land_use.wgsl) draws the cover. They stand at even steps along
//! a street wall, only where the map has a pavement in front of it.
use super::kerb_row::OLD_TOWN;
use super::wear::rnd;
use crate::bounded::{Building, Polygon, in_polygon};
use crate::ground_subdivision as g;
use anyhow::{Context, Result};
type Point = [f64; 2];

/// Values from here up are a cover: its kind times 512, twice the two-degree step of
/// the wall's direction, a half, and how far it is from the wall (0) to its street side (1).
pub(super) const CODE: f64 = 2048.;
const TURN: f64 = std::f64::consts::PI / 90.;
/// The iron frame at either end, in metres.
const FRAME: f64 = 0.03;
pub(super) const VERTICES: usize = 12;
pub(super) const INDICES: usize = 18;

/// Tenements and town houses have cellars with lights to the street. Panel houses,
/// villas behind gardens, sheds and halls do not.
pub(super) fn has(house: &Building) -> bool {
    if !house.own || house.church || house.part || house.shelter.is_some() || house.minh > 0.5 {
        return false;
    }
    let tall = house.h.is_some_and(|h| (9. ..=32.).contains(&h));
    let Some(&[x, y]) = house.rings.first().and_then(|r| r.first()) else {
        return false;
    };
    let far = (x - OLD_TOWN[0]).hypot(y - OLD_TOWN[1]);
    let share = 0.55 * (1. - (far - 3500.) / 2000.).clamp(0., 1.);
    tall && matches!(house.kind.as_str(), "yes" | "residential" | "apartments" | "hotel" | "civic" | "office" | "commercial") && rnd(x.round(), y.round(), 1600) < share
}
/// The covers along one ring; returns how many were laid.
pub(super) fn lay(mesh: &mut g::Geometry, house: &Building, pavements: &[&Polygon]) -> Result<usize> {
    let Some(ring) = house.rings.first().filter(|r| r.len() >= 3) else {
        return Ok(0);
    };
    let n = ring.len();
    let key = ring[0].map(f64::round);
    let random = |k: usize| rnd(key[0], key[1], 1610 + k);
    let kind = if random(0) < 0.55 { 0. } else if random(1) < 0.6 { 1. } else { 2. };
    let (long, wide) = (0.5 + 0.35 * random(2), 0.26 + 0.14 * random(3));
    let step = 3. + 1.8 * random(4);
    let area = (0..n).map(|i| (ring[i], ring[(i + 1) % n])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>();
    let side = if area > 0. { 1. } else { -1. };
    let mut laid = 0;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !(6. ..200.).contains(&l) {
            continue;
        }
        let (dx, dy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
        // Out of the house, over the pavement.
        let (nx, ny) = (dy * side, -dx * side);
        let count = ((l - 2.4) / step).floor().max(1.);
        // Read so that the wall lies on a fixed side of the direction.
        let way = ((dy * side).atan2(dx * side) / TURN).round().rem_euclid(180.);
        for k in 0..count as usize {
            let s = l / 2. + (k as f64 - (count - 1.) / 2.) * step;
            let p: Point = [a[0] + dx * s, a[1] + dy * s];
            // Some were bricked up and paved over.
            if rnd((p[0] * 4.).round(), (p[1] * 4.).round(), 1620) < 0.3 {
                continue;
            }
            let open = |along: f64, out: f64| {
                let [x, y] = [p[0] + dx * along + nx * out, p[1] + dy * along + ny * out];
                pavements.iter().any(|q| in_polygon(q, x, y))
            };
            if ![[-long / 2., 0.1], [long / 2., 0.1], [0., wide + 0.7]].iter().all(|v| open(v[0], v[1])) {
                continue;
            }
            let at = |along: f64, out: f64| [p[0] + dx * along + nx * out, 0., -(p[1] + dy * along + ny * out)];
            let extra = mesh.extra.as_mut().context("cellar light values")?;
            let half = long / 2.;
            // The middle, then its two frame ends, whose value never leaves the frame.
            for (from, to, near, far) in [(-half + FRAME, half - FRAME, 0., 1.), (-half, -half + FRAME, 0., 0.02), (half - FRAME, half, 0., 0.02)] {
                let base = mesh.positions.len();
                mesh.positions.extend([at(from, 0.01), at(from, wide), at(to, wide), at(to, 0.01)]);
                extra.extend([near, far, far, near].map(|across| CODE + kind * 512. + way * 2. + 0.5 + across));
                mesh.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            laid += 1;
        }
    }
    Ok(laid)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn house(x: f64, reverse: bool) -> Building {
        let mut ring = vec![[x, 3069.], [x + 40., 3069.], [x + 40., 3081.], [x, 3081.]];
        if reverse {
            ring.reverse();
        }
        serde_json::from_value(serde_json::json!({"kind":"residential","h":18,"own":true,"rings":[ring]})).unwrap()
    }
    #[test]
    fn cellar_lights_lie_on_the_pavement_before_the_wall() -> Result<()> {
        // Pavement only along the south wall.
        let mut found = 0;
        for k in 0..12 {
            let x = OLD_TOWN[0] + f64::from(k) * 61.;
            let pavement: Polygon = vec![vec![[x - 5., 3066.], [x + 45., 3066.], [x + 45., 3069.], [x - 5., 3069.]]];
            for reverse in [false, true] {
                let house = house(x, reverse);
                let mut mesh = g::Geometry { extra: Some(vec![]), ..Default::default() };
                let laid = lay(&mut mesh, &house, &[&pavement])?;
                assert_eq!((mesh.positions.len(), mesh.indices.len()), (laid * VERTICES, laid * INDICES));
                assert_eq!(lay(&mut mesh, &house, &[])?, 0, "no pavement, no lights");
                found += laid;
                let extra = mesh.extra.as_ref().unwrap();
                for (p, v) in mesh.positions.iter().zip(extra) {
                    assert!(-p[2] < 3069. && -p[2] > 3068.5 && p[0] > x + 1. && p[0] < x + 39., "{p:?}");
                    assert!((CODE + 0.5..CODE + 3. * 512.).contains(v));
                    // The wall runs east and west: no turn at all.
                    let code = v % 512.;
                    assert!(code <= 1.51, "{code}");
                }
            }
        }
        assert!((60..260).contains(&found), "{found}");
        assert!(!has(&serde_json::from_value(serde_json::json!({"kind":"shed","h":18,"own":true,"rings":[[[0,0],[9,0],[9,9]]]}))?));
        let some = (0..400).filter(|k| has(&house(OLD_TOWN[0] + f64::from(*k) * 7., false))).count();
        assert!((150..290).contains(&some), "{some}");
        Ok(())
    }
}
