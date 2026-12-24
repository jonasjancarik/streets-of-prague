//! Source ground.ts skirtParts. Keep the two vertices of each ring
//! corner together. Courtyards fade into the hole, outer walls away from it.
use crate::mapped_water::Depth;
use super::{MAX_PARTS, Meter, Part, Prepared, Vertex, WALL_SHADE, World};
use crate::{bounded::Polygon, ground_subdivision as g};
use anyhow::{Context, Result, ensure};
type Point = [f64; 2];

pub(super) fn skirt(
    mesh: &mut g::Geometry,
    ring: &[Point],
    outer: bool,
    gutter: Option<(&[u8], usize)>,
) -> Result<()> {
    let (width, peak) = if gutter.is_some() {
        (-1.1, 0.9)
    } else {
        (1.8, 1.)
    };
    strip(mesh, ring, outer, width, peak, |index| {
        let Some((bits, base)) = gutter else {
            return Ok(true);
        };
        let edge = base + index;
        Ok(bits
            .get(edge / 8)
            .context("gutter classification missing")?
            & (1 << (edge % 8))
            != 0)
    })
}
pub(super) fn strip(
    mesh: &mut g::Geometry,
    ring: &[Point],
    outer: bool,
    width: f64,
    peak: f64,
    mut keep: impl FnMut(usize) -> Result<bool>,
) -> Result<()> {
    let n = ring.len();
    ensure!(
        n >= 2
            && ring
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= 1e6),
        "wall shade source ring"
    );
    let ccw = ring
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let b = ring[(i + 1) % n];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        > 0.;
    let d = if outer == ccw { width } else { -width };
    let base = mesh.positions.len();
    let alpha = mesh.extra.as_mut().context("wall shade alpha")?;
    // Equivalent to offsetLine([...ring, ring[0], ring[1]], d).slice(1,-1).
    for i in 0..n {
        let p = ring[(i + 1) % n];
        let q = sop_core::network::offset_point(&[ring[i], p, ring[(i + 2) % n]], 1, d);
        mesh.positions
            .extend([[p[0], 0., -p[1]], [q[0], 0., -q[1]]]);
        alpha.extend([peak, 0.]);
        if !keep((i + 1) % n)? {
            continue;
        }
        let a = base + i * 2;
        let b = base + (i + 1) % n * 2;
        mesh.indices.extend([a, a + 1, b + 1, a, b + 1, b]);
    }
    Ok(())
}

pub(super) fn walls(world: &World, out: &mut Prepared, meter: &mut Meter<'_>) -> Result<()> {
    let tile = &world.tiles[0].metadata;
    let mut group = Vec::<&Polygon>::new();
    const N: usize = 256;
    meter.phase(out.heap_bytes() + N * size_of::<&Polygon>())?;
    group.try_reserve_exact(N)?;
    let mut points = 0;
    for house in tile.buildings.iter().filter(|b| b.own && b.minh < 3.) {
        let n = house.rings.iter().map(Vec::len).sum::<usize>();
        if !group.is_empty() && (group.len() == N || points + n > 2048) {
            batch(world, &group, points, out, meter)?;
            group.clear();
            points = 0;
        }
        group.push(&house.rings);
        points += n;
    }
    batch(world, &group, points, out, meter)
}
fn batch(
    world: &World,
    group: &[&Polygon],
    n: usize,
    out: &mut Prepared,
    meter: &mut Meter<'_>,
) -> Result<()> {
    if n == 0 {
        return Ok(());
    }
    let prior = out.heap_bytes() + 4096;
    let bytes = n * (2 * (24 + 8) + 6 * size_of::<usize>());
    meter.phase(prior + bytes)?;
    meter.work(n as u64 * 12)?;
    let mut mesh = g::Geometry::default();
    let mut alpha = Vec::new();
    mesh.positions.try_reserve_exact(2 * n)?;
    mesh.indices.try_reserve_exact(6 * n)?;
    alpha.try_reserve_exact(2 * n)?;
    mesh.extra = Some(alpha);
    for rings in group {
        for (k, ring) in rings.iter().enumerate() {
            skirt(&mut mesh, ring, k == 0, None)?
        }
    }
    drape(world, mesh, out, meter, prior, WALL_SHADE, Depth::Kerbs)
}
pub(super) fn drape(
    world: &World,
    mesh: g::Geometry,
    out: &mut Prepared,
    meter: &mut Meter<'_>,
    prior: usize,
    layer: usize,
    depth: Depth,
) -> Result<()> {
    if mesh.indices.is_empty() {
        return Ok(());
    }
    meter.phase(prior + mesh.retained_bytes())?;
    let limits = g::Limits {
        bytes: meter.limit - prior,
        work: meter.left().min(100_000_000),
        ..Default::default()
    };
    let triangles = mesh.indices.len() / 3;
    let mut a = crate::mapped_water::drape(
        mesh,
        world,
        true,
        false,
        depth,
        limits,
        meter.cancel,
    ).with_context(|| format!(
        "land layer {layer}, {triangles} triangles, prior {}, land work {}, remaining {}, bytes {}",
        meter.stats.prior_work, meter.stats.work, limits.work, limits.bytes
    ))?;
    meter.phase(prior + a.peak_bytes)?;
    meter.work(a.work)?;
    if layer == super::GRASS_EDGE {
        // Clear of the lawn's own faces, which bend a little otherwise.
        a.positions.iter_mut().for_each(|p| p[1] += 0.006);
    }
    publish(a, out, meter, layer, prior - out.heap_bytes())
}

fn publish(
    a: g::Arrays,
    out: &mut Prepared,
    meter: &mut Meter<'_>,
    layer: usize,
    scratch: usize,
) -> Result<()> {
    let alpha = a.alpha.as_ref().context("wall shade lost alpha")?;
    ensure!(
        alpha.len() == a.positions.len()
            && a.indices.len().is_multiple_of(3)
            && a.positions
                .iter()
                .flatten()
                .chain(alpha)
                .all(|v| v.is_finite()),
        "wall shade drape"
    );
    meter.work((a.positions.len() + a.indices.len()) as u64)?;
    let live = scratch
        + a.positions.capacity() * 12
        + a.normals.capacity() * 12
        + a.indices.capacity() * 4
        + alpha.capacity() * 4
        + a.positions.len() * size_of::<(usize, u32)>();
    meter.phase(live + out.heap_bytes())?;
    let mut ids = Vec::new();
    ids.try_reserve_exact(a.positions.len())?;
    ids.resize(a.positions.len(), (0usize, 0u32));
    for (serial, chunk) in a
        .indices
        .chunks(3 * crate::chunks::MAX_CHUNK_TRIANGLES)
        .enumerate()
    {
        ensure!(out.parts.len() < MAX_PARTS, "wall shade part cap");
        let grow = if out.parts.len() == out.parts.capacity() {
            (out.parts.capacity().max(4) * 2).min(MAX_PARTS)
        } else {
            0
        };
        meter.phase(
            live + out.heap_bytes()
                + grow * size_of::<Part>()
                + chunk.len() * 4
                + chunk.len().min(ids.len()) * 16,
        )?;
        if grow > 0 {
            out.parts.try_reserve_exact(grow - out.parts.len())?;
        }
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        vertices.try_reserve_exact(chunk.len().min(ids.len()))?;
        indices.try_reserve_exact(chunk.len())?;
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for &idx in chunk {
            let i = idx as usize;
            let (generation, id) = ids.get_mut(i).context("wall shade index")?;
            if *generation != serial + 1 {
                *generation = serial + 1;
                *id = vertices.len() as u32;
                let position = a.positions[i];
                for axis in 0..3 {
                    bounds[0][axis] = bounds[0][axis].min(position[axis]);
                    bounds[1][axis] = bounds[1][axis].max(position[axis]);
                }
                vertices.push(Vertex {
                    position,
                    lay: alpha[i],
                });
            }
            indices.push(*id);
        }
        meter.stats.triangles += indices.len() / 3;
        out.parts.push(Part {
            vertices,
            indices,
            bounds,
            visibility: Default::default(),
            layer: layer as u16,
        });
        ensure!(
            out.heap_bytes() <= meter.retained,
            "wall shade remaining retention"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_courtyards_reverse_winding_and_wrap() {
        let mut ring = [[0., 0.], [8., 0.], [8., 6.], [0., 6.]];
        for _ in 0..2 {
            let mut mesh = g::Geometry {
                extra: Some(vec![]),
                ..Default::default()
            };
            for outer in [true, false] {
                skirt(&mut mesh, &ring, outer, None).unwrap()
            }
            assert_eq!(mesh.extra.unwrap(), [1., 0.].repeat(8));
            assert_eq!(&mesh.indices[18..24], &[6, 7, 1, 6, 1, 0]);
            for (i, pair) in mesh.positions.chunks_exact(2).enumerate() {
                let [x, _, z] = pair[1];
                assert_eq!(x > 0. && x < 8. && z < 0. && z > -6., i >= 4);
            }
            ring.reverse();
        }
    }
}
