//! Source ground.ts paintLaying. Index paint samples instead of replicating
//! wide sett triangles across empty cells. Visit triangles in draw order.
use crate::{MaterialFamily as Family, Vertex, chunks::Chunk};
use anyhow::{Context, Result, ensure};

fn paint(f: Family) -> bool {
    matches!(
        f,
        Family::CourtPaint
            | Family::ZebraPaint
            | Family::LanePaint
            | Family::ParkingPaint
            | Family::ArrowPaint
            | Family::HatchPaint
            | Family::TaperPaint
            | Family::CyclePaint
    )
}

struct Sample {
    chunk: usize,
    vertex: usize,
    cell: [i32; 2],
    p: [f64; 3],
    near: f64,
    lay: f32,
}
impl Sample {
    fn visit(&mut self, tri: [&Vertex; 3]) {
        let [x, y, z] = self.p;
        if self.near < 0. || (f64::from(tri[0].position[1]) - y).abs() > 1.5 {
            return;
        }
        let [[ax, _, az], [bx, _, bz], [cx, _, cz]] = tri.map(|v| v.position.map(f64::from));
        let d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
        let l1 = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d;
        let l2 = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d;
        if l1 >= 0. && l2 >= 0. && l1 + l2 <= 1. {
            self.near = -1.;
            self.lay = tri[0].uv[0] + 10.;
            return;
        }
        for v in tri {
            let [vx, _, vz] = v.position.map(f64::from);
            let e = (vx - x).powi(2) + (vz - z).powi(2);
            if e < self.near {
                self.near = e;
                self.lay = v.uv[0] + 10.;
            }
        }
    }
}

fn cell(x: f64) -> i32 {
    (x / 2.).floor() as i32
}

fn allocate(n: usize, available: usize) -> Result<Vec<Sample>> {
    ensure!(
        n <= available / size_of::<Sample>(),
        "paint laying scratch credit"
    );
    let mut samples = Vec::new();
    samples.try_reserve_exact(n)?;
    ensure!(
        samples.capacity() <= available / size_of::<Sample>(),
        "paint laying allocation credit"
    );
    Ok(samples)
}
fn lookup(
    chunks: &[Chunk],
    samples: &mut [Sample],
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<usize> {
    let stone = |c: &Chunk| matches!(c.material, Family::Setts | Family::AreaSetts);
    samples.sort_unstable_by_key(|s| s.cell);
    let mut work = 0usize;
    for c in chunks.iter().filter(|c| stone(c)) {
        for t in c.indices.as_chunks::<3>().0 {
            let tri = t.map(|i| &c.vertices[i as usize]);
            let range = |axis: usize| {
                let p = tri.map(|v| f64::from(v.position[axis]));
                [
                    cell(p.into_iter().fold(f64::INFINITY, f64::min) - 0.7),
                    cell(p.into_iter().fold(f64::NEG_INFINITY, f64::max) + 0.7),
                ]
            };
            let [x0, x1] = range(0);
            let [z0, z1] = range(2);
            let mut row = samples.partition_point(|v| v.cell[0] < x0);
            let end = samples.partition_point(|v| v.cell[0] <= x1);
            while row < end {
                let x = samples[row].cell[0];
                let lo = row + samples[row..end].partition_point(|s| s.cell < [x, z0]);
                let hi = lo + samples[lo..end].partition_point(|s| s.cell <= [x, z1]);
                work = work.checked_add(hi - lo + 1).context("paint laying work")?;
                ensure!(
                    work <= 128 * 1024 * 1024,
                    "paint laying excessive intersections"
                );
                for v in &mut samples[lo..hi] {
                    v.visit(tri);
                }
                row = hi + samples[hi..end].partition_point(|s| s.cell[0] == x);
            }
        }
        ensure!(!cancel.is_some_and(|f| f()), "paint laying cancelled");
    }
    Ok(work)
}

pub(crate) fn deck_paint(
    bank: &mut crate::static_tram::Prepared,
    chunks: &[Chunk],
    budget: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<usize> {
    use crate::static_tram::Kind;
    let retained = bank.retained_bytes();
    if bank.stats.held_vertices == 0
        || !chunks
            .iter()
            .any(|c| matches!(c.material, Family::Setts | Family::AreaSetts))
    {
        return Ok(0);
    }
    let n = bank
        .parts
        .iter()
        .filter(|part| part.kind == Kind::Paint)
        .map(|p| p.vertices.len())
        .sum::<usize>();
    let mut samples = allocate(
        n,
        budget.checked_sub(retained).context("deck paint scratch")?,
    )?;
    bank.stats.preparation_peak = bank
        .stats
        .preparation_peak
        .max(retained + samples.capacity() * size_of::<Sample>());
    for (chunk, part) in bank
        .parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.kind == Kind::Paint)
    {
        for (vertex, v) in part.vertices.iter().enumerate() {
            let p = v.position.map(f64::from);
            samples.push(Sample {
                chunk,
                vertex,
                cell: [cell(p[0]), cell(p[2])],
                p,
                near: 0.49,
                lay: 0.,
            });
        }
    }
    let work = lookup(chunks, &mut samples, Some(cancel))?;
    for s in samples {
        bank.parts[s.chunk].vertices[s.vertex].coordinate = s.lay;
    }
    Ok(work)
}
pub(super) fn apply(
    chunks: &mut [Chunk],
    available: usize,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<()> {
    let stone = |c: &Chunk| matches!(c.material, Family::Setts | Family::AreaSetts);
    if !chunks.iter().any(stone) {
        return Ok(());
    }
    let n = chunks
        .iter()
        .filter(|c| paint(c.material))
        .map(|c| c.vertices.len())
        .sum::<usize>();
    if n == 0 {
        return Ok(());
    }
    let mut samples = allocate(n, available)?;
    for (chunk, c) in chunks.iter().enumerate().filter(|(_, c)| paint(c.material)) {
        ensure!(!cancel.is_some_and(|f| f()), "paint laying cancelled");
        for (vertex, v) in c.vertices.iter().enumerate() {
            let p = v.position.map(f64::from);
            samples.push(Sample {
                chunk,
                vertex,
                cell: [cell(p[0]), cell(p[2])],
                p,
                near: 0.49,
                lay: 0.,
            });
        }
    }
    lookup(chunks, &mut samples, cancel)?;
    for s in samples.into_iter().filter(|s| s.lay != 0.) {
        // Paint has a constant up normal from sports_ground::finish. Carry
        // the angle in its magnitude only after all contact and clipping
        // work. The paint vertex shader restores the unit axis before interpolation.
        let v = &mut chunks[s.chunk].vertices[s.vertex];
        ensure!(
            v.normal == [0., 1., 0.] && s.lay.is_finite(),
            "paint vertex basis"
        );
        v.normal[1] = s.lay;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn height_corner_and_first_containing_surface() {
        let point = |x, z, y, a| Vertex {
            position: [x, y, z],
            normal: [0., 1., 0.],
            color: [1.; 3],
            uv: [a, 0.],
        };
        let mut s = Sample {
            chunk: 0,
            vertex: 0,
            cell: [0; 2],
            p: [0.1, 0., 0.1],
            near: 0.49,
            lay: 0.,
        };
        let mut visit = |x, y, a| {
            s.visit([
                &point(x, 0., y, a),
                &point(x + 1., 0., y, a),
                &point(x, 1., y, a),
            ]);
            s.lay
        };
        assert_eq!(visit(0., 1.51, 0.), 0.);
        assert_eq!(visit(0.6, 0., 0.25), 10.25);
        assert_eq!(visit(0., 1.5, 0.5), 10.5);
        assert_eq!(visit(0., 0., 1.), 10.5);
    }
}
