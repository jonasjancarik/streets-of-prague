//! Original terrain cut positions before edge conform and height evaluation.
//! Both directions of a shared segment use the same labelled base vertices.
use anyhow::{Result, ensure};
const EPS: f64 = 1e-7;
type Point = [f64; 2];
#[derive(Default)]
pub(crate) struct BaseCuts {
    points: Vec<Point>,
}
impl BaseCuts {
    pub(crate) fn bytes(&self) -> usize {
        self.points.capacity() * size_of::<Point>()
    }
    pub(crate) fn reserve(&mut self, n: usize) -> Result<()> {
        self.points.try_reserve_exact(n)?;
        Ok(())
    }
    pub(crate) fn add(&mut self, p: Point) -> Result<()> {
        ensure!(
            self.points.len() < self.points.capacity(),
            "step cuts exceeded prepaid terrain corners"
        );
        self.points.push(p);
        Ok(())
    }
    pub(crate) fn sort(&mut self) {
        self.points
            .sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        self.points.dedup();
    }
    pub(crate) fn stations(&self, a: Point, b: Point, work: &mut usize) -> Result<Vec<f64>> {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = dx.hypot(dy);
        let lo = self.points.partition_point(|p| p[0] < a[0].min(b[0]) - EPS);
        let hi = self
            .points
            .partition_point(|p| p[0] <= a[0].max(b[0]) + EPS);
        *work += hi - lo;
        ensure!(*work <= 100_000_000, "step station candidate limit");
        let mut cuts = Vec::new();
        for &[x, y] in &self.points[lo..hi] {
            let (px, py) = (x - a[0], y - a[1]);
            if (px * (-dy / len) + py * (dx / len)).abs() > EPS {
                continue;
            }
            let t = (px * dx + py * dy) / (dx * dx + dy * dy);
            if t > EPS && t < 1. - EPS {
                cuts.push(t);
            }
        }
        cuts.sort_unstable_by(f64::total_cmp);
        let mut prev = f64::NEG_INFINITY;
        cuts.retain(|&t| {
            let keep = t - prev > EPS;
            prev = t;
            keep
        });
        Ok(cuts)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversed_cut_stations_ignore_duplicates_and_nearby_parallel_edges() -> Result<()> {
        let mut base = BaseCuts::default();
        base.reserve(6)?;
        for p in [
            [2., 0.],
            [8., 0.],
            [8., 0.],
            [2.00000001, 0.],
            [4., 0.001],
            [10., 0.],
        ] {
            base.add(p)?;
        }
        base.sort();
        assert_eq!(base.stations([0., 0.], [10., 0.], &mut 0)?, vec![0.2, 0.8]);
        let rev = base.stations([10., 0.], [0., 0.], &mut 0)?;
        assert_eq!(rev.len(), 2);
        assert!((rev[0] - 0.2).abs() < EPS && (rev[1] - 0.8).abs() < EPS);
        Ok(())
    }
}
