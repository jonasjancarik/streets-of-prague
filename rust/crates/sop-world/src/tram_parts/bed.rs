//! A street survey includes local ridges from paving and kerbs, or
//! sleepers and vegetation. Fit one longitudinal grade per track before
//! applying the street drop. Use the same planes for the ground mesh,
//! rail geometry, collision and vehicle support.
use super::{Line, P, World};
use crate::levels::{Grade, Grades};
use anyhow::{Result, ensure};

pub(super) struct Bed {
    spans: Vec<Grade>,
    index: Grades,
    bounds: [f64; 4],
}

impl Bed {
    pub(super) fn prepare(w: &World, lines: &[Line]) -> Result<Option<Self>> {
        let t = &w.tiles[0].metadata;
        if !w.source_ground || t.bulhar || lines.is_empty() {
            return Ok(None);
        }
        let mut spans = Vec::new();
        for line in lines {
            fit(w, line, &mut spans)?;
        }
        if spans.is_empty() {
            return Ok(None);
        }
        let index = Grades::new(&spans)?;
        Ok(Some(Self {
            spans,
            index,
            bounds: t.r#box,
        }))
    }

    pub(super) fn bytes(&self) -> usize {
        self.spans.capacity() * size_of::<Grade>() + self.index.retained_bytes()
    }

    pub(super) fn sample(&self, x: f64, y: f64, h: f64) -> f64 {
        let [w, s, e, n] = self.bounds;
        let edge = (x - w).min(e - x).min(y - s).min(n - y);
        if edge <= 0. {
            return h;
        }
        let z = self.index.sample(&self.spans, || h, [x, y], 0, None, 0.);
        // Adjacent workers share boundary heights, but have independent
        // samples inland. Leave the seam and genuine retaining steps alone.
        let delta = z - h;
        h + delta * ease(edge / 0.65) * ease((0.7 - delta.abs()) / 0.3)
    }
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn distance(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

// Symmetric weights preserve a constant climb. Endpoints remain pinned
// to the original junction elevation even on a short run.
fn smooth(points: &[[f64; 4]], i: usize, k: usize) -> f64 {
    let mut sum = points[i][k];
    let mut weight = 1.;
    for (j, w) in [0.8825, 0.6065, 0.3247, 0.1353, 0.0439, 0.0111]
        .into_iter()
        .enumerate()
    {
        let d = j + 1;
        if d > i || i + d >= points.len() {
            break;
        }
        sum += w * (points[i - d][k] + points[i + d][k]);
        weight += 2. * w;
    }
    sum / weight
}

fn fit(w: &World, line: &[P], spans: &mut Vec<Grade>) -> Result<()> {
    let length: f64 = line.windows(2).map(|p| distance(p[0], p[1])).sum();
    if length < 12. {
        return Ok(());
    }
    let count = (length / 2.).ceil() as usize;
    ensure!(
        count <= 8192 && spans.len() + count <= 65536,
        "tram grade controls"
    );
    let mut points = Vec::with_capacity(count + 1);
    let mut j = 0;
    let mut start = 0.;
    let spacing = length / count as f64;
    for i in 0..=count {
        let at = spacing * i as f64;
        while j + 2 < line.len() && start + distance(line[j], line[j + 1]) <= at {
            start += distance(line[j], line[j + 1]);
            j += 1;
        }
        let ([x, y], [u, v]) = (line[j], line[j + 1]);
        let len = distance(line[j], line[j + 1]);
        if len < 1e-5 {
            return Ok(());
        }
        let (dx, dy) = ((u - x) / len, (v - y) / len);
        // Keep a tile cut exact. A rounded endpoint just outside the TIN
        // can pick up the coarser fallback lattice on only one side.
        let [x, y] = if i == 0 {
            line[0]
        } else if i == count {
            line[line.len() - 1]
        } else {
            [x + dx * (at - start), y + dy * (at - start)]
        };
        let height = |side: f64| w.deck_terrain(x + dy * side, y - dx * side);
        let (z, left, right) = (height(0.), height(-0.75), height(0.75));
        if ![z, left, right].into_iter().all(f64::is_finite) {
            return Ok(());
        }
        let centre = if i == 0 || i == count {
            z
        } else {
            z.clamp(left.min(right), left.max(right))
        };
        let bank = ((right - left) / 1.5).clamp(-0.03, 0.03);
        points.push([x, y, centre, bank]);
    }

    let control = |i: usize| {
        let [x, y, ..] = points[i];
        let h = smooth(&points, i, 2);
        let bank = smooth(&points, i, 3);
        [x, y, h * 100., bank * 1000., 100.]
    };
    let mut a = control(0);
    for i in 1..=count {
        let b = control(i);
        // Fitted uses centimetres for height, per mille for crossfall
        // and percent for confidence. Blend to the original shoulder.
        spans.push(Grade::Fitted([
            0., 0.45, a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3], a[4], b[4],
        ]));
        a = b;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_preserves_grade_and_suppresses_an_isolated_hump() {
        let mut p: Vec<_> = (0..15).map(|i| [0., 0., i as f64 * 0.08, 0.]).collect();
        for (i, q) in p.iter().enumerate() {
            assert!((smooth(&p, i, 2) - q[2]).abs() < 1e-9);
        }
        p[7][2] += 0.25;
        assert!((smooth(&p, 7, 2) - 0.56).abs() < 0.051);
        assert_eq!(smooth(&p, 0, 2), 0.);
    }
}
