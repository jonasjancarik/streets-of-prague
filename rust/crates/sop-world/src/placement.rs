//! Source people.ts nearestWalkable, for teleport/resume/recovery placement.
//! Run broad searches on a worker using an owned, ready collision snapshot.
use anyhow::{Result, ensure};
pub fn nearest_walkable(
    mut cell: impl FnMut(f64, f64) -> Result<u8>,
    x: f64,
    y: f64,
    max_r: f64,
) -> Result<[f64; 2]> {
    ensure!(
        x.is_finite() && y.is_finite() && max_r.is_finite() && (0. ..=150.).contains(&max_r),
        "placement exceeds supported source search radius"
    );
    Ok(search(&mut cell, x, y, max_r, |_, _| Ok(true))?.unwrap_or([x, y]))
}
/// Source helicopter splash alone uses nearestWalkable200. The supplied
/// sampler treats absent/unloaded/wet cells as blocked; it does not demand all
/// possible rings or borrow another actor's placement radius.
pub fn nearest_helicopter_bank(
    mut cell: impl FnMut(f64, f64) -> Result<u8>,
    x: f64,
    y: f64,
) -> Result<[f64; 2]> {
    ensure!(
        x.is_finite() && y.is_finite(),
        "helicopter actual splash coordinates"
    );
    Ok(search(&mut cell, x, y, 200., |_, _| Ok(true))?.unwrap_or([x, y]))
}
/// Preserve nearestWalkable's probes and ring order. Only a fresh start
/// additionally checks the walker's tracked footprint before construction.
pub fn fresh_start(
    mut cell: impl FnMut(f64, f64) -> Result<u8>,
    x: f64,
    y: f64,
    accept: impl FnMut(f64, f64) -> Result<bool>,
) -> Result<Option<[f64; 2]>> {
    ensure!(x.is_finite() && y.is_finite(), "invalid fresh start point");
    search(&mut cell, x, y, 60., accept)
}
/// Stop at the first missing grid sample, without treating it as a wall.
/// A fully sampled but blocked search returns the original Source point.
pub(crate) fn metro_entrance(
    mut cell: impl FnMut(f64, f64) -> Option<u8>,
    [x, y]: [f64; 2],
) -> Option<[f64; 2]> {
    search(&mut |x,y| cell(x,y).ok_or(()), x, y, 30., |_, _| Ok(true))
        .ok()
        .map(|point| point.unwrap_or([x,y]))
}

fn search<E>(
    cell: &mut impl FnMut(f64, f64) -> Result<u8, E>,
    x: f64,
    y: f64,
    max_r: f64,
    mut accept: impl FnMut(f64, f64) -> Result<bool, E>,
) -> Result<Option<[f64; 2]>, E> {
    let mut r = 0.;
    while r <= max_r {
        let n = (r * 6.).round().max(8.) as usize;
        for i in 0..n {
            let a = (i as f64 / n as f64) * std::f64::consts::PI * 2.;
            let px = x + a.cos() * r;
            let py = y + a.sin() * r;
            if cell(px, py)? == 0
                && cell(px + 1., py)? == 0
                && cell(px - 1., py)? == 0
                && cell(px, py + 1.)? == 0
                && cell(px, py - 1.)? == 0
                && accept(px, py)?
            {
                return Ok(Some([px, py]));
            }
        }
        r += 1.;
    }
    Ok(None)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(serde::Deserialize)]
    struct Case {
        x: f64,
        y: f64,
        max_r: f64,
        boxes: Vec<[f64; 4]>,
        expected: [f64; 2],
        queries: usize,
    }
    #[derive(serde::Deserialize)]
    struct Golden {
        cases: Vec<Case>,
    }
    #[test]
    fn metro_waits_for_exact_prefix_and_never_skips_an_unknown_candidate() {
        let start = [-758.8, 1035.1];
        let mut probes = Vec::new();
        let p = metro_entrance(|x,y| {
            probes.push([x,y]);
            ((x-start[0]).abs() <= 1. && (y-start[1]).abs() <= 1.).then_some(0)
        }, start);
        assert_eq!(p, Some(start));
        assert_eq!(probes.len(), 5);
        for missing in probes {
            assert_eq!(metro_entrance(|x,y| ([x,y] != missing).then_some(0),start),None);
        }
        let edge = |x: f64, y: f64| if [x,y] == start {255} else {0};
        let placed = nearest_walkable(|x,y| Ok(edge(x,y)),start[0],start[1],30.).unwrap();
        assert_ne!(placed, start);
        assert_eq!(metro_entrance(|x,y| Some(edge(x,y)),start),Some(placed));
        assert_eq!(metro_entrance(|_,_|Some(255),start),Some(start));
    }

    #[test]
    fn ring_order_short_circuit_and_blocked_fallback_match_actual_source() {
        let source: Golden =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/placement.json"))
                .unwrap();
        for c in source.cases {
            let mut queries = 0;
            let p = nearest_walkable(
                |x, y| {
                    queries += 1;
                    Ok(
                        if c.boxes
                            .iter()
                            .any(|b| x >= b[0] && y >= b[1] && x < b[2] && y < b[3])
                        {
                            255
                        } else {
                            0
                        },
                    )
                },
                c.x,
                c.y,
                c.max_r,
            )
            .unwrap();
            assert_eq!(queries, c.queries, "({},{},{})", c.x, c.y, c.max_r);
            assert!((p[0] - c.expected[0]).abs() < 1e-12 && (p[1] - c.expected[1]).abs() < 1e-12);
        }
    }
    #[test]
    fn fresh_foot_checks_support_in_source_order_and_cannot_fallback_into_a_wall() {
        let open = |_: f64, _: f64| Ok(0);
        let at = fresh_start(open, 2., 4., |x, _| Ok(x != 2.)).unwrap();
        assert_eq!(at, Some([3., 4.]));
        assert_eq!(fresh_start(open, 2., 4., |_, _| Ok(false)).unwrap(), None);
        let mut probes = 0;
        let result = fresh_start(open, 2., 4., |_, _| {
            probes += 1;
            anyhow::bail!("missing neighbouring support")
        });
        assert!(result.is_err());
        assert_eq!(probes, 1);
    }
    #[test]
    fn unavailable_collision_aborts_and_resource_limits_are_explicit() {
        assert!(nearest_walkable(|_, _| anyhow::bail!("tile unready"), 0., 0., 150.).is_err());
        assert!(nearest_walkable(|_, _| Ok(255), 0., 0., 151.).is_err());
    }
}
