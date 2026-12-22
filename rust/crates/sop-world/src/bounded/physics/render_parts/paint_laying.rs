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
    piece: usize,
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

// Connected paint within an indexed part shares one angle up to 15 m.
// Use the samples themselves as a disjoint set and append strict midpoint
// queries to the same spatial search as the corners. No per-piece grids.
const MIDDLE: usize = usize::MAX;

fn root(rows: &mut [Sample], mut i: usize) -> usize {
    while rows[i].piece != i {
        rows[i].piece = rows[rows[i].piece].piece;
        i = rows[i].piece;
    }
    i
}

fn add_part<I: Copy + Into<u32>>(
    rows: &mut Vec<Sample>,
    chunk: usize,
    positions: impl Iterator<Item = [f32; 3]>,
    indices: &[I],
) -> Result<()> {
    let base = rows.len();
    for (vertex, position) in positions.enumerate() {
        let p = position.map(f64::from);
        rows.push(Sample {
            chunk,
            vertex,
            piece: vertex,
            cell: [cell(p[0]), cell(p[2])],
            p,
            near: 0.49,
            lay: 0.,
        });
    }
    let part = &mut rows[base..];
    let (triangles, tail) = indices.as_chunks::<3>();
    ensure!(tail.is_empty(), "paint triangle indices");
    for tri in triangles {
        let [a, b, c] = tri.map(|v| v.into() as usize);
        ensure!(a.max(b).max(c) < part.len(), "paint vertex index");
        let a = root(part, a);
        let b = root(part, b);
        let c = root(part, c);
        part[b].piece = a;
        part[c].piece = a;
    }
    for i in 0..part.len() {
        let r = root(part, i);
        part[i].piece = r;
    }
    part.sort_unstable_by_key(|s| (s.piece, s.vertex));
    let end = rows.len();
    let mut i = base;
    while i < end {
        let j = i + rows[i..end].partition_point(|s| s.piece == rows[i].piece);
        if j - i > 1 {
            let [mut x0, _, mut z0] = rows[i].p;
            let (mut x1, mut z1, mut y) = (x0, z0, 0.);
            for s in &rows[i..j] {
                x0 = x0.min(s.p[0]);
                x1 = x1.max(s.p[0]);
                z0 = z0.min(s.p[2]);
                z1 = z1.max(s.p[2]);
                y += s.p[1] / (j - i) as f64;
            }
            if x1 - x0 <= 15. && z1 - z0 <= 15. {
                // Source stores midpoints in Float32Array. Zero radius
                // disables the nearest-corner fallback for these queries.
                let p = [(x0 + x1) * 0.5, y, (z0 + z1) * 0.5].map(|v| f64::from(v as f32));
                rows.push(Sample {
                    chunk,
                    vertex: MIDDLE,
                    piece: rows[i].piece,
                    cell: [cell(p[0]), cell(p[2])],
                    p,
                    near: 0.,
                    lay: 0.,
                });
            }
        }
        i = j;
    }
    Ok(())
}

fn unify(rows: &mut [Sample]) {
    // Equal vote counts use the first vertex, as in the JS insertion-order map.
    rows.sort_unstable_by_key(|s| {
        (
            s.chunk,
            s.piece,
            s.vertex == MIDDLE,
            s.lay.to_bits(),
            s.vertex,
        )
    });
    for part in rows.chunk_by_mut(|a, b| a.chunk == b.chunk && a.piece == b.piece) {
        let Some((middle, corners)) = part.split_last_mut() else {
            continue;
        };
        if middle.vertex != MIDDLE {
            continue;
        }
        let mut best = (0, std::cmp::Reverse(usize::MAX));
        let mut lay = 0.;
        for group in corners.chunk_by(|a, b| a.lay == b.lay) {
            let rank = (group.len(), std::cmp::Reverse(group[0].vertex));
            if rank > best {
                best = rank;
                lay = group[0].lay;
            }
        }
        if lay != 0. && middle.lay != 0. {
            lay = middle.lay;
        }
        for s in corners {
            s.lay = lay;
        }
    }
}

fn allocate(n: usize, available: usize) -> Result<Vec<Sample>> {
    // Each extra midpoint represents at least two distinct vertices.
    let n = n.checked_add(n / 2).context("paint sample bound")?;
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
        add_part(
            &mut samples,
            chunk,
            part.vertices.iter().map(|v| v.position),
            &part.indices,
        )?;
    }
    let work = lookup(chunks, &mut samples, Some(cancel))?;
    unify(&mut samples);
    for s in samples.into_iter().filter(|s| s.vertex != MIDDLE) {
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
        add_part(
            &mut samples,
            chunk,
            c.vertices.iter().map(|v| v.position),
            &c.indices,
        )?;
    }
    lookup(chunks, &mut samples, cancel)?;
    unify(&mut samples);
    for s in samples
        .into_iter()
        .filter(|s| s.vertex != MIDDLE && s.lay != 0.)
    {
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
    fn vertex(x: f32, z: f32, a: f32) -> Vertex {
        Vertex {
            position: [x, 0., z],
            normal: [0., 1., 0.],
            color: [1.; 3],
            uv: [a, 0.],
        }
    }

    fn chunk(material: Family) -> Chunk {
        Chunk {
            material,
            vertices: vec![],
            indices: vec![],
            bounds: [[0.; 3]; 2],
            double_sided: false,
            visibility: Default::default(),
            role: Default::default(),
        }
    }

    #[test]
    fn tile_batches_stripe_centres_and_preserves_long_markings() -> Result<()> {
        // Match scripts/check-paint-laying.mjs, including the 80,000 triangles.
        let mut stone = chunk(Family::Setts);
        for x in -100..=100 {
            for z in -100..=100 {
                let a = stone.vertices.len() as u32;
                stone
                    .vertices
                    .push(vertex(x as f32, z as f32, if x < 0 { 0.3 } else { 0.9 }));
                if x < 100 && z < 100 {
                    stone
                        .indices
                        .extend([a, a + 201, a + 1, a + 1, a + 201, a + 202]);
                }
            }
        }
        let mut paint = chunk(Family::ZebraPaint);
        let mut stripe = |x: f32, z: f32, w: f32| {
            let a = paint.vertices.len() as u32;
            for (dx, dz) in [(0., 0.), (w, 0.), (w, 3.), (0., 3.)] {
                paint.vertices.push(vertex(x + dx, z + dz, 0.));
            }
            paint.indices.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
        };
        stripe(-50.2, 10.3, 0.5);
        stripe(50.2, 10.3, 0.5);
        stripe(150., 10., 0.5);
        stripe(-0.1, 0., 0.5);
        stripe(-10., 0., 20.);
        for i in 0..600 {
            stripe(
                -95. + (i % 30) as f32 * 6.3,
                -95. + (i / 30) as f32 * 9.1,
                0.5,
            );
        }
        let mut chunks = [stone, paint];
        assert!(apply(&mut chunks, 8, None).is_err());
        assert!(apply(&mut chunks, 1 << 20, Some(&|| true)).is_err());
        let start = std::time::Instant::now();
        apply(&mut chunks, 1 << 20, None)?;
        eprintln!("paint laying, 605 pieces: {:?}", start.elapsed());
        let v = &chunks[1].vertices;
        for (i, expected) in [10.3, 10.9, 1., 10.9].into_iter().enumerate() {
            assert!(v[i * 4..i * 4 + 4].iter().all(|v| v.normal[1] == expected));
        }
        assert_eq!(v[16].normal[1], 10.3);
        assert_eq!(v[17].normal[1], 10.9);
        assert!(v[20..].chunks_exact(4).all(|s| {
            s.iter()
                .all(|v| v.normal[1] > 10. && v.normal[1] == s[0].normal[1])
        }));
        Ok(())
    }

    #[test]
    fn vote_ties_follow_first_corner_and_zero_blocks_midpoint() -> Result<()> {
        let mut rows = allocate(8, 4096)?;
        for chunk in 0..2 {
            add_part(
                &mut rows,
                chunk,
                [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]].into_iter(),
                &[0u16, 1, 2, 0, 2, 3],
            )?;
        }
        for r in &mut rows {
            r.lay = match (r.chunk, r.vertex) {
                (0, MIDDLE) => 0.,
                (1, MIDDLE) => 10.9,
                (0, 0 | 1) => 10.7,
                (1, 0 | 1) => 0.,
                _ => 10.3,
            };
        }
        unify(&mut rows);
        for r in rows.iter().filter(|s| s.vertex != MIDDLE) {
            assert_eq!(r.lay, if r.chunk == 0 { 10.7 } else { 0. });
        }
        Ok(())
    }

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
            piece: 0,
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
