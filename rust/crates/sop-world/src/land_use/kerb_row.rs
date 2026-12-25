//! The double row of granite setts laid in front of the kerb on many asphalt
//! streets, so that water runs along stone and not along the joint. Two narrow
//! triangles an edge; the shader (native_land_use.wgsl) cuts the stones.
use super::wear::rnd;
use crate::ground_subdivision as g;
use anyhow::{Context, Result};
type Point = [f64; 2];

/// Two courses of 15/17 granite (přídlažba). Keep the pitch in kerb_row() in sync.
pub(super) const WIDE: f64 = 2. * 0.16;
/// Values from here up in the wear layer are a row of setts: twice the whole
/// two-degree step of its direction, a half, and how far across it a point lies.
pub(super) const CODE: f64 = 1024.;
const TURN: f64 = std::f64::consts::PI / 90.;
/// Staroměstské náměstí, in the map's metres.
pub(super) const OLD_TOWN: Point = [-3259., 3069.];

/// Nearly every old street has the row, few on the outskirts do. It comes and goes
/// by whole blocks of streets.
fn laid([x, y]: Point) -> bool {
    let far = (x - OLD_TOWN[0]).hypot(y - OLD_TOWN[1]);
    let share = 0.72 - 0.57 * ((far - 2500.) / 3500.).clamp(0., 1.);
    rnd((x / 170.).floor(), (y / 170.).floor(), 41) < share
}
pub(super) fn lay(mesh: &mut g::Geometry, ring: &[Point], outer: bool, kerb: impl Fn(usize) -> Result<bool>) -> Result<()> {
    let n = ring.len();
    let area = (0..n).map(|i| (ring[i], ring[(i + 1) % n])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>();
    // The carriageway lies to the left of a ring that turns left.
    let side = if outer == (area > 0.) { 1. } else { -1. };
    let inward = |i: usize| {
        let (a, b) = (ring[i % n], ring[(i + 1) % n]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        [-(b[1] - a[1]) / l * side, (b[0] - a[0]) / l * side]
    };
    // Both edges at a corner end on the line that halves it.
    let foot = |i: usize| {
        let (a, b) = (inward(i + n - 1), inward(i));
        let k = WIDE / (1. + a[0] * b[0] + a[1] * b[1]).max(0.5);
        [ring[i % n][0] + (a[0] + b[0]) * k, ring[i % n][1] + (a[1] + b[1]) * k]
    };
    let extra = mesh.extra.as_mut().context("kerb row values")?;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if !kerb(i)? || (b[0] - a[0]).hypot(b[1] - a[1]) < 0.05 || !laid([(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]) {
            continue;
        }
        // Read so that the carriageway lies to the left.
        let way = (((b[1] - a[1]) * side).atan2((b[0] - a[0]) * side) / TURN).round().rem_euclid(180.);
        let at = mesh.positions.len();
        mesh.positions.extend([a, foot(i), foot(i + 1), b].map(|p| [p[0], 0., -p[1]]));
        extra.extend([0., 1., 1., 0.].map(|across| CODE + way * 2. + 0.5 + across));
        mesh.indices.extend([at, at + 1, at + 2, at, at + 2, at + 3]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_row_keeps_its_width_and_direction_on_the_carriageway_side() -> Result<()> {
        let mut found = 0;
        for k in 0..12 {
            let [x, y] = [OLD_TOWN[0] + f64::from(k) * 170., OLD_TOWN[1]];
            let mut ring = [[0., 0.], [40., 0.], [40., 9.], [0., 9.]].map(|p: Point| [x + p[0], y + p[1]]);
            for outer in [true, false] {
                ring.reverse();
                let mut mesh = g::Geometry { extra: Some(vec![]), ..Default::default() };
                lay(&mut mesh, &ring, outer, |i| Ok(i != 2))?;
                let extra = mesh.extra.as_ref().unwrap();
                assert_eq!(mesh.positions.len(), extra.len());
                for (corner, value) in mesh.positions.chunks(4).zip(extra.chunks(4)) {
                    found += 1;
                    let along = [corner[3][0] - corner[0][0], corner[3][2] - corner[0][2]];
                    let l = along[0].hypot(along[1]);
                    let across = [corner[1][0] - corner[0][0], corner[1][2] - corner[0][2]];
                    assert!(((along[0] * across[1] - along[1] * across[0]).abs() / l - WIDE).abs() < 1e-9);
                    let [px, py] = [corner[1][0] - x, -corner[1][2] - y];
                    assert_eq!(px > 0. && px < 40. && py > 0. && py < 9., outer);
                    let step = ((value[0] - CODE) / 2.).floor();
                    let (s, c) = (step * TURN).sin_cos();
                    assert!((along[0] * -s - along[1] * c).abs() < 0.02 * l);
                    assert!(across[0] * -s - across[1] * c > 0., "the carriageway is on the left");
                    assert!(value.iter().all(|v| ((v - CODE) / 2.).floor() == step));
                }
            }
        }
        assert!((12..=72).contains(&found), "{found}");
        Ok(())
    }
}
