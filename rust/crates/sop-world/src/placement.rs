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
    cell: impl FnMut(f64, f64) -> Option<u8>,
    point: [f64; 2],
) -> Option<[f64; 2]> {
    Landing::Metro.search(point,cell)
}

/// Source nearestWalkable samples one metre past the outer search ring.
/// Keep these bounds and radii together for the streaming consumer.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Landing {
    Metro,
    Ferry,
    Funicular,
    Surface,
}
impl Landing {
    fn radius(self)->f64{
        match self {Self::Metro|Self::Ferry=>30.,Self::Funicular|Self::Surface=>60.}
    }
    pub fn bounds(self,[x,y]:[f64;2])->[[f64;2];2]{
        let r=self.radius()+1.;
        [[x-r,y-r],[x+r,y+r]]
    }
    pub fn search(self,[x,y]:[f64;2],mut cell:impl FnMut(f64,f64)->Option<u8>)->Option<[f64;2]>{
        search(&mut |x,y| cell(x,y).ok_or(()), x, y, self.radius(), |_, _| Ok(true))
        .ok()
            .map(|point| point.unwrap_or([x,y]))
    }
}

fn footprint<E>(
    cell: &mut impl FnMut(f64, f64) -> Result<u8, E>,
    [px, py]: [f64; 2],
) -> Result<bool, E> {
    Ok(cell(px, py)? == 0
        && cell(px + 1., py)? == 0
        && cell(px - 1., py)? == 0
        && cell(px, py + 1.)? == 0
        && cell(px, py - 1.)? == 0)
}

fn ring_point([x, y]: [f64; 2], r: f64, i: usize, n: usize) -> [f64; 2] {
    let a = (i as f64 / n as f64) * std::f64::consts::PI * 2.;
    [x + a.cos() * r, y + a.sin() * r]
}

/// The Source teleportTo search runs while the world is held. Yield between
/// candidates, never between committing placement and tracking its support.
pub struct ArrivalSearch {
    origin: [f64; 2],
    ring: u16,
    index: u16,
}

impl ArrivalSearch {
    pub fn new(origin: [f64; 2]) -> Self {
        Self { origin, ring: 0, index: 0 }
    }

    /// At most 2048 five-cell footprints per call, even on a fully blocked
    /// district. Missing terrain retries the same footprint, including its
    /// centre, so a partially ready pavement cannot win.
    pub fn advance(&mut self, cell: impl FnMut(f64, f64) -> Option<u8>) -> Result<Option<[f64; 2]>> {
        self.advance_checked(cell, |_,_|Some(true))
    }
    /// Physical startup also needs support for the smaller tracked walker
    /// footprint. Missing samples hold this exact candidate across frames.
    pub fn advance_checked(&mut self, mut cell:impl FnMut(f64,f64)->Option<u8>,mut accept:impl FnMut(f64,f64)->Option<bool>)->Result<Option<[f64;2]>>{
        ensure!(self.origin.into_iter().all(f64::is_finite), "invalid arrival point");
        for _ in 0..2048 {
            if self.ring > 150 {
                // Source uses the original point if every footprint failed.
                return Ok(Some(self.origin));
            }
            let n = (self.ring * 6).max(8);
            let point = ring_point(self.origin, f64::from(self.ring), self.index.into(), n.into());
            match footprint(&mut |x,y| cell(x,y).ok_or(()), point) {
                Ok(true) => match accept(point[0],point[1]){
                    Some(true)=>return Ok(Some(point)),
                    Some(false)=>{},
                    None=>return Ok(None),
                },
                Err(()) => return Ok(None),
                Ok(false) => {}
            }
            self.index += 1;
            if self.index == n {
                self.ring += 1;
                self.index = 0;
            }
        }
        Ok(None)
    }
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
            let [px, py] = ring_point([x, y], r, i, n);
            if footprint(cell, [px, py])?
                && accept(px, py)?
            {
                return Ok(Some([px, py]));
            }
        }
        r += 1.;
    }
    Ok(None)
}
#[test]
fn arrival_retries_unloaded_walking_support_before_later_candidates() {
    let mut search = ArrivalSearch::new([0., 0.]);
    let open = |_: f64, _: f64| Some(0);
    let held = search.advance_checked(open, |x, y| (x == 0. && y == 0.).then_some(false));
    assert_eq!(held.unwrap(), None);
    assert_eq!(search.advance_checked(open, |_, _| Some(true)).unwrap(), Some([1., 0.]));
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
    fn arrival_matches_synchronous_order_past_one_hundred_thousand_probes() {
        let start = [12.5, -17.25];
        for open in [true, false] {
            // Alternating occupied metre strips leave no five-cell opening
            // until the distant edge. A fully enclosed district falls back.
            let cell = |x: f64, y: f64| {
                if open && (x-start[0]).hypot(y-start[1]) > 144. { 0 }
                else if y.floor() as i32 % 2 == 0 { 255 } else { 0 }
            };
            let mut reference = Vec::new();
            let expected = nearest_walkable(|x,y| {
                reference.push([x,y]);
                Ok(cell(x,y))
            },start[0],start[1],150.).unwrap();
            assert!(reference.len() > 100_000);
            assert_eq!(expected != start, open);
            let mut seen = 0;
            let mut search = ArrivalSearch::new(start);
            for _ in 0..40 {
                let before = seen;
                let result = search.advance(|x,y| {
                    assert_eq!([x,y], reference[seen]);
                    seen += 1;
                    Some(cell(x,y))
                }).unwrap();
                assert!(seen - before <= 2048 * 5);
                if let Some(point) = result {
                    assert_eq!(point, expected);
                    assert_eq!(seen, reference.len());
                    break;
                }
                assert!(seen < reference.len());
            }
            assert_eq!(seen, reference.len());
        }
    }

    #[test]
    fn shore_landing_waits_for_the_furthest_footprint_sample() {
        for landing in [Landing::Ferry,Landing::Funicular,Landing::Surface] {
            let at=[0.,0.];
            let end=landing.bounds(at)[1][0];
            let centre=end-1.;
            let grid=|x:f64,y:f64| u8::from((x-centre).hypot(y)>1.);
            assert_eq!(landing.search(at,|x,y|(x!=end).then(||grid(x,y))),None);
            assert_eq!(landing.search(at,|x,y|Some(grid(x,y))),Some([centre,0.]));
        }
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
