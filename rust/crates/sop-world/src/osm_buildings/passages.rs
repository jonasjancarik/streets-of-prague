//! Source map/passageOpenings.ts. Carry parent weights through every plane
//! so the f64 collision stream and all presentation channels share one cut.
use super::{Work, geometry::Output};
use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Section {
    ax: f64,
    ay: f64,
    dx: f64,
    dy: f64,
    half: f64,
    start: f64,
    end: f64,
    h: f64,
    slope: f64,
    spring: f64,
    rise: f64,
    top: f64,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}
type V = [f64; 5];
type Polygon = Vec<V>;
impl Section {
    pub(crate) fn valid(&self) -> bool {
        let Self {
            ax,
            ay,
            dx,
            dy,
            half,
            start,
            end,
            h,
            slope,
            spring,
            rise,
            top,
            min_x,
            min_y,
            max_x,
            max_y,
        } = *self;
        [
            ax, ay, dx, dy, half, start, end, h, slope, spring, rise, top, min_x, min_y, max_x,
            max_y,
        ]
        .iter()
        .all(|n| n.is_finite() && n.abs() < 1e6)
            && (dx * dx + dy * dy - 1.).abs() < 1e-6
            && start < end
            && min_x < max_x
            && min_y < max_y
            && half > 0.
            && half <= 1024. // reachPassages unions overlapping roads before cutting
            && rise >= 0.
            && spring > 0.
            && (top - spring - rise).abs() < 1e-6
    }
    fn distance(&self, v: V, k: usize) -> f64 {
        let x = v[0] - self.ax;
        let y = v[1] - self.ay;
        let along = x * self.dx + y * self.dy;
        let across = y * self.dx - x * self.dy;
        let z = v[2] - self.h - self.slope * along;
        match k {
            0 => along - self.start,
            1 => self.end - along,
            2 => self.half - across,
            3 => self.half + across,
            4 => z + 0.7,
            _ if self.rise == 0. => self.h + self.slope * along + self.spring - v[2],
            _ => {
                let angle = (k as f64 - 10.) * std::f64::consts::PI / 12.;
                self.half
                    - across * angle.sin()
                    - (z - self.spring) * self.half / self.rise * angle.cos()
            }
        }
    }
    fn subtract(&self, poly: Polygon, out: &mut Vec<Polygon>, work: &mut Work<'_>) -> Result<()> {
        let mark = out.len();
        let mut inside = poly.clone();
        let planes = if self.rise == 0. { 6 } else { 16 };
        for k in 0..planes {
            work.take(inside.len() as u64)?;
            let dist = |v: &V| self.distance(*v, k);
            if inside.iter().map(dist).fold(f64::NEG_INFINITY, f64::max) < 0.00001 {
                out.truncate(mark);
                out.push(poly);
                return Ok(());
            }
            if inside.iter().all(|v| dist(v) >= -0.00001) {
                continue;
            }
            let mut next = Vec::new();
            let mut outside = Vec::new();
            // The input is convex. A plane adds at most two intersections.
            next.try_reserve_exact(inside.len() + 2)?;
            outside.try_reserve_exact(inside.len() + 2)?;
            for i in 0..inside.len() {
                let a = inside[i];
                let b = inside[(i + 1) % inside.len()];
                let da = dist(&a);
                let db = dist(&b);
                if da >= 0. {
                    next.push(a)
                } else {
                    outside.push(a)
                }
                if (da >= 0.) != (db >= 0.) {
                    let t = da / (da - db);
                    let cut = std::array::from_fn(|j| a[j] + t * (b[j] - a[j]));
                    next.push(cut);
                    outside.push(cut);
                }
            }
            if outside.len() >= 3 {
                out.push(outside);
            }
            inside = next;
        }
        Ok(())
    }
}

fn mix<const N: usize>(values: [[f32; N]; 3], v: V) -> [f32; N] {
    std::array::from_fn(|k| {
        let [a, b, c] = values.map(|p| f64::from(p[k]));
        (a + v[3] * (b - a) + v[4] * (c - a)) as f32
    })
}
impl Output {
    pub(super) fn cut_last(&mut self, work: &mut Work<'_>) -> Result<()> {
        let sections = work.sections;
        if sections.is_empty() {
            return Ok(());
        }
        let start = self.vertices.len() - 3;
        let vertices = std::array::from_fn::<_, 3, _>(|i| self.vertices[start + i]);
        let tri = vertices.map(|v| v.position.map(f64::from));
        let x0 = tri.map(|p| p[0]).into_iter().fold(f64::INFINITY, f64::min);
        let x1 = tri
            .map(|p| p[0])
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max);
        let y0 = tri.map(|p| -p[2]).into_iter().fold(f64::INFINITY, f64::min);
        let y1 = tri
            .map(|p| -p[2])
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max);
        let low = tri.map(|p| p[1]).into_iter().fold(f64::INFINITY, f64::min);
        let sloped = vertices[0].normal[1].abs() > 0.18;
        // Exact bucket order of first encounter, including coincident paths.
        let cell = |x: f64| (x / 12.).floor() as i32;
        let mut ids = Vec::new();
        let keys = sections.len() * size_of::<(i32, i32, usize)>();
        work.take(sections.len() as u64)?;
        for (i, s) in sections.iter().enumerate() {
            let a = s.slope * s.start;
            let b = s.slope * s.end;
            if x0 > s.max_x
                || x1 < s.min_x
                || y0 > s.max_y
                || y1 < s.min_y
                || low > s.h + a.max(b) + s.top
                || sloped && low > s.h + a.min(b) + s.spring - 0.1
            {
                continue;
            }
            if ids.is_empty() {
                work.phase(keys + 4096)?;
                ids.try_reserve_exact(sections.len())?;
            }
            ids.push((cell(x0.max(s.min_x)), cell(y0.max(s.min_y)), i));
        }
        if ids.is_empty() {
            return Ok(());
        }
        ids.sort_unstable();
        let original: [V; 3] = std::array::from_fn(|i| {
            [
                tri[i][0],
                -tri[i][2],
                tri[i][1],
                f64::from(i == 1),
                f64::from(i == 2),
            ]
        });
        let mut pieces = vec![original.to_vec()];
        for (_, _, id) in ids {
            let count = pieces
                .len()
                .checked_mul(16)
                .ok_or_else(|| anyhow::anyhow!("passage fragment count"))?;
            // Two adjacent generations and the current clipping pair. Each
            // convex remainder can grow by at most one corner per plane.
            let bytes = pieces.iter().try_fold(
                keys + 4096 + pieces.capacity() * size_of::<Polygon>(),
                |n, p| {
                    let extra = 20 * (size_of::<Polygon>() + (p.capacity() + 18) * size_of::<V>());
                    n.checked_add(extra)
                        .ok_or_else(|| anyhow::anyhow!("passage scratch overflow"))
                },
            )?;
            work.phase(bytes)?;
            let mut out = Vec::new();
            out.try_reserve_exact(count)?;
            for poly in pieces {
                sections[id].subtract(poly, &mut out, work)?;
            }
            pieces = out;
            if pieces.is_empty() {
                break;
            }
        }
        if pieces.len() == 1 && pieces[0] == original {
            return Ok(());
        }
        let scratch = pieces.capacity() * size_of::<Polygon>()
            + pieces
                .iter()
                .map(|p| p.capacity() * size_of::<V>())
                .sum::<usize>();
        work.phase(scratch)?;
        work.held += scratch;
        let attrs = std::array::from_fn::<_, 3, _>(|i| self.attrs[start + i]);
        self.attrs.truncate(start);
        self.vertices.truncate(start);
        let [a, b, c] = self.physical.pop().expect("paired OSM parent");
        for poly in pieces {
            for pair in poly[1..].windows(2) {
                let [p, q, r] = [poly[0], pair[0], pair[1]];
                if ((q[3] - p[3]) * (r[4] - p[4]) - (q[4] - p[4]) * (r[3] - p[3])).abs() <= 1e-8 {
                    continue;
                }
                work.take(1)?;
                self.reserve(work)?;
                let physical: [[f64; 3]; 3] = [p, q, r].map(|v| {
                    std::array::from_fn(|j| a[j] + v[3] * (b[j] - a[j]) + v[4] * (c[j] - a[j]))
                });
                ensure!(
                    physical.iter().flatten().all(|x| x.is_finite()),
                    "passage cut contact"
                );
                self.physical.push(physical);
                for v in [p, q, r] {
                    self.vertices.push(crate::Vertex {
                        position: mix(vertices.map(|p| p.position), v),
                        normal: mix(vertices.map(|p| p.normal), v),
                        color: mix(vertices.map(|p| p.color), v),
                        uv: mix(vertices.map(|p| p.uv), v),
                    });
                    self.attrs.push(mix(attrs, v));
                }
            }
        }
        work.held -= scratch;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall_and_contact_keep_the_same_jambs_and_vault() -> Result<()> {
        for rise in [0., 1.] {
            let sections = [Section {
                ax: 0.,
                ay: 0.,
                dx: 1.,
                dy: 0.,
                half: 1.,
                start: -2.,
                end: 2.,
                h: 0.,
                slope: 0.,
                spring: 2.,
                rise,
                top: 2. + rise,
                min_x: -2.,
                max_x: 2.,
                min_y: -1.5,
                max_y: 1.5,
            }];
            let mut work = Work {
                sections: &sections,
                available: 1024 * 1024,
                held: 0,
                peak: 0,
                work: 0,
                max_work: 10000,
                cancel: &|| false,
            };
            let mut out = Output::new(1, &mut work)?;
            let [a, b, c, d] = [[0., -2., 0.], [0., 2., 0.], [0., 2., 4.], [0., -2., 4.]];
            for [p, q, r] in [[a, b, c], [a, c, d]] {
                out.tri(
                    p,
                    q,
                    r,
                    [[1.; 3]; 3],
                    [1., 0., 0.],
                    0.,
                    [4.; 2],
                    [2.; 2],
                    &mut work,
                )?;
            }
            let mut area = 0.;
            for ([p, q, r], vertices) in out.physical.iter().zip(out.vertices.chunks_exact(3)) {
                area += ((q[1] - p[1]) * (r[2] - p[2]) - (r[1] - p[1]) * (q[2] - p[2])).abs() / 2.;
                for (v, w) in [p, q, r].into_iter().zip(vertices) {
                    assert_eq!(w.position, [0., v[2] as f32, -v[1] as f32]);
                    assert!(v[1].abs() >= 1. - 1e-8 || v[2] >= 2. - 1e-8);
                }
            }
            let arch = 12. * (std::f64::consts::PI / 24.).tan() * rise;
            assert!((area - (12. - arch)).abs() < 1e-8);
            assert_eq!(out.physical.len() * 3, out.attrs.len());
        }
        Ok(())
    }
}
