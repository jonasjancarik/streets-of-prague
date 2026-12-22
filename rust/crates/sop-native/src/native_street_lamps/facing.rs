//! The drive graph is immutable for one gather. Visit its segments in the
//! original order, looking up nearby lamps instead of rescanning every road.
use super::{MAX_WORK, Row, charge, charge_many};
use anyhow::Result;
use sop_core::network::DriveGraph;
use std::ops::Range;

const REACH: f64 = 30.;
const ROWS: usize = 256;

#[derive(Clone, Copy)]
struct Hit {
    distance: f64,
    angle: f64,
}
impl Hit {
    const EMPTY: Self = Self {
        distance: REACH,
        angle: 0.,
    };

    fn consider(&mut self, p: [f64; 2], a: [f64; 2], b: [f64; 2]) {
        let ex = b[0] - a[0];
        let ey = b[1] - a[1];
        let d = ex * ex + ey * ey;
        let t = (((p[0] - a[0]) * ex + (p[1] - a[1]) * ey) / if d == 0. { 1. } else { d })
            .clamp(0., 1.);
        let dx = a[0] + ex * t - p[0];
        let dy = a[1] + ey * t - p[1];
        let distance = dx.hypot(dy);
        if distance < self.distance {
            self.distance = distance;
            self.angle = dy.atan2(dx);
        }
    }

    fn angle(self) -> Option<f64> {
        (self.distance < REACH).then_some(self.angle)
    }
}

fn roads(graph: &DriveGraph) -> impl Iterator<Item = &[[f64; 2]]> {
    graph
        .edges()
        .iter()
        .map(|edge| edge.raw())
        .filter(|edge| !edge.tunnel)
        .map(|edge| edge.pts.as_slice())
}

/// Independent physical post offers still need a single-point query.
pub(super) fn single(graph: &DriveGraph, p: [f64; 2], work: &mut u64) -> Result<Option<f64>> {
    let mut best = Hit::EMPTY;
    for line in roads(graph).flat_map(|pts| pts.windows(2)) {
        charge(work)?;
        let (a, b) = (line[0], line[1]);
        if p[0] < a[0].min(b[0]) - REACH
            || p[0] > a[0].max(b[0]) + REACH
            || p[1] < a[1].min(b[1]) - REACH
            || p[1] > a[1].max(b[1]) + REACH
        {
            continue;
        }
        best.consider(p, a, b);
    }
    Ok(best.angle())
}

pub(super) struct Batch<'a> {
    graph: &'a DriveGraph,
    rows: &'a [Row],
    segments: u64,
    range: Range<usize>,
    hits: [Hit; ROWS],
}

impl<'a> Batch<'a> {
    pub(super) fn new(graph: &'a DriveGraph, rows: &'a [Row]) -> Self {
        let segments = roads(graph).map(|p| p.windows(2).len() as u64).sum();
        Self {
            graph,
            rows,
            segments,
            range: 0..0,
            hits: [Hit::EMPTY; ROWS],
        }
    }

    pub(super) fn angle(&mut self, ordinal: usize, work: &mut u64) -> Result<Option<f64>> {
        // Charge the same logical visits, at the same point in placement.
        // Mounted lamps and missing support never consume a facing query.
        charge_many(work, self.segments)?;
        if self.segments == 0 {
            return Ok(None);
        }
        if !self.range.contains(&ordinal) {
            let affordable = 1 + ((MAX_WORK - *work) / self.segments) as usize;
            let count = ROWS.min(affordable).min(self.rows.len() - ordinal);
            self.range = ordinal..ordinal + count;
            let rows = &self.rows[self.range.clone()];
            self.hits[..count].fill(Hit::EMPTY);
            let mut order: [u8; ROWS] = std::array::from_fn(|i| i as u8);
            let order = &mut order[..count];
            let x = |i: u8| rows[usize::from(i)].point[0];
            order.sort_unstable_by(|&i, &j| x(i).total_cmp(&x(j)));
            for line in roads(self.graph).flat_map(|pts| pts.windows(2)) {
                let (a, b) = (line[0], line[1]);
                let left = a[0].min(b[0]) - REACH;
                let right = a[0].max(b[0]) + REACH;
                let low = a[1].min(b[1]) - REACH;
                let high = a[1].max(b[1]) + REACH;
                let start = order.partition_point(|&i| x(i) < left);
                for &i in &order[start..] {
                    let i = usize::from(i);
                    let p = rows[i].point;
                    if p[0] > right {
                        break;
                    }
                    if p[1] >= low && p[1] <= high {
                        self.hits[i].consider(p, a, b);
                    }
                }
            }
        }
        Ok(self.hits[ordinal - self.range.start].angle())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::network::RawStreetEdge;

    fn road(id: &str, pts: &[[f64; 2]], tunnel: bool) -> RawStreetEdge {
        serde_json::from_value(serde_json::json!({
            "id": id, "u": id, "v": "end", "hw": "residential",
            "width": 6., "pts": pts, "tunnel": tunnel
        }))
        .unwrap()
    }

    #[test]
    fn angle_bits_and_work_match_each_post_across_chunks_ties_and_skipped_rows() {
        let mut graph = DriveGraph::default();
        let receipt = graph.add_batch(vec![
            road("tunnel", &[[-20., 0.], [20., 0.]], true),
            road("first", &[[-20., 8.], [20., 8.]], false),
            road("second", &[[20., -8.], [-20., -8.]], false),
            road("bend", &[[84., -11.], [84., -11.], [84., 12.], [156., 2.]], false),
        ]).unwrap();
        let mut rows: Vec<_> = (0..ROWS * 3)
            .map(|i| Row {
                id: i as u32,
                point: [((i * 43) % 310) as f64 - 92., ((i * 13) % 111) as f64 - 50.],
                kind: 0,
            })
            .collect();
        rows[0].point = [0., 0.];
        rows[1].point = [0., 38.];
        rows[2].point = [0., 38. - 1e-10];
        let mut batch = Batch::new(&graph, &rows);
        let (mut indexed, mut scalar) = (0, 0);
        for (i, row) in rows.iter().enumerate() {
            if i % 17 == 7 {
                continue;
            }
            let actual = batch.angle(i, &mut indexed).unwrap();
            let expected = single(&graph, row.point, &mut scalar).unwrap();
            assert_eq!(actual.map(f64::to_bits), expected.map(f64::to_bits));
            assert_eq!(indexed, scalar);
            match i {
                0 => assert_eq!(actual, Some(std::f64::consts::FRAC_PI_2)),
                1 => assert_eq!(actual, None),
                2 => assert!(actual.is_some()),
                _ => {}
            }
        }
        assert!(graph.release(receipt).is_ok());
    }

    #[test]
    fn each_gather_observes_the_current_graph_and_original_work_limit() {
        let mut graph = DriveGraph::default();
        let rows = [Row { id: 1, point: [0., 0.], kind: 0 }; 2];
        let mut work = MAX_WORK - 1;
        assert_eq!(Batch::new(&graph, &rows).angle(0, &mut work).unwrap(), None);
        let receipt = graph.add_batch(vec![road("new", &[[4., 1.], [4., -1.]], false)]).unwrap();
        let mut batch = Batch::new(&graph, &rows);
        assert_eq!(batch.angle(0, &mut work).unwrap(), Some(0.));
        assert_eq!(work, MAX_WORK);
        assert!(batch.angle(1, &mut work).is_err());
        assert!(graph.release(receipt).is_ok());
        let mut work = 0;
        assert_eq!(Batch::new(&graph, &rows).angle(0, &mut work).unwrap(), None);
    }
}
