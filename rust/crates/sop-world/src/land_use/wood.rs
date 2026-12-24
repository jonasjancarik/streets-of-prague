//! ground.ts woodEdges. Classify both sides against all polygons, including
//! small stands and holes. The minimum area only selects emitting outlines.
use super::{Meter, Prepared, World, shade};
use crate::{
    bounded::Polygon,
    ground_footprints::{self, Block},
    ground_subdivision::Geometry,
};
use anyhow::{Result, ensure};

const WOOD: [&str; 2] = ["dtm_wood", "wood"];
const GRASS: [&str; 5] = ["park", "meadow", "lawn", "garden", "verge"];
type Point = [f64; 2];

#[derive(Clone, Copy)]
struct Cover {
    top: bool,
    wood: bool,
    grass: bool,
}
impl Cover {
    fn floor(self) -> bool {
        self.top || self.wood && !self.grass
    }
    fn edge(self, other: Self, outer: bool) -> bool {
        if outer {
            self.floor() && !other.wood && (!other.grass || self.grass)
        } else {
            self.grass && !self.top && other.floor() && !other.grass
        }
    }
}

struct Layers<'a> {
    top: Vec<Block<'a>>,
    wood: Vec<Block<'a>>,
    grass: Vec<Block<'a>>,
    bounds: [f64; 4],
}
impl Layers<'_> {
    fn at(&self, p: Point, m: &mut Meter<'_>) -> Result<Cover> {
        let mut hit = |v: &[Block<'_>]| ground_footprints::blocked(v, p, |n| m.work(n as u64));
        let top = hit(&self.top)?;
        Ok(Cover {
            top,
            wood: top || hit(&self.wood)?,
            grass: hit(&self.grass)?,
        })
    }
    fn keep(&self, a: Point, b: Point, outer: bool, m: &mut Meter<'_>) -> Result<bool> {
        for (k, v) in self.bounds.into_iter().enumerate() {
            if (a[k % 2] - v).abs() < 0.05 && (b[k % 2] - v).abs() < 0.05 {
                return Ok(false);
            }
        }
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = dx.hypot(dy);
        let len = if len == 0. { 1. } else { len };
        let x = (a[0] + b[0]) / 2.;
        let y = (a[1] + b[1]) / 2.;
        let nx = -dy / len * 1.5;
        let ny = dx / len * 1.5;
        let p = self.at([x + nx, y + ny], m)?;
        let q = self.at([x - nx, y - ny], m)?;
        Ok(p.edge(q, outer) || q.edge(p, outer))
    }
}

fn polygon(
    world: &World,
    p: &Polygon,
    layers: &Layers<'_>,
    outer: bool,
    scratch: usize,
    out: &mut Prepared,
    m: &mut Meter<'_>,
) -> Result<()> {
    let Some(first) = p.first() else {
        return Ok(());
    };
    let n = first.len();
    m.work(n as u64)?;
    let twice = first
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let b = first[(i + 1) % n];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>();
    if twice.abs() <= 3000. {
        return Ok(());
    }
    for (k, ring) in p.iter().enumerate() {
        let n = ring.len();
        if n < 2 {
            continue;
        }
        let prior = scratch + out.heap_bytes();
        m.phase(prior + n * (64 + 6 * size_of::<usize>()))?;
        m.work(n as u64 * 12)?;
        let mut mesh = Geometry::default();
        let mut alpha = Vec::new();
        mesh.positions.try_reserve_exact(n * 2)?;
        mesh.indices.try_reserve_exact(n * 6)?;
        alpha.try_reserve_exact(n * 2)?;
        mesh.extra = Some(alpha);
        shade::strip(
            &mut mesh,
            ring,
            k == 0,
            if outer { 6. } else { -6. },
            1.,
            |i| {
                if i % 128 == 0 {
                    ensure!(!(m.cancel)(), "wood edge cancelled");
                }
                layers.keep(ring[i], ring[(i + 1) % n], outer, m)
            },
        )?;
        shade::drape(world, mesh, out, m, prior, super::WOOD_EDGE, crate::mapped_water::Depth::Kerbs)?;
    }
    Ok(())
}

pub(super) fn prepare(world: &World, out: &mut Prepared, m: &mut Meter<'_>) -> Result<()> {
    let tile = &world.tiles[0].metadata;
    let rows = |s: &str| tile.areas.get(s).into_iter().flatten();
    let wood = WOOD.into_iter().flat_map(rows);
    if wood.clone().next().is_none() {
        return Ok(());
    }
    let grass = GRASS.into_iter().flat_map(rows);
    let scratch = (wood.clone().count() + grass.clone().count()) * size_of::<Block>();
    m.phase(scratch + out.heap_bytes())?;
    let mut spend = |n: usize| m.work(n as u64);
    let layers = Layers {
        bounds: tile.r#box,
        wood: ground_footprints::prepare_polygons(rows("dtm_wood"), scratch, &mut spend)?,
        top: ground_footprints::prepare_polygons(rows("wood"), scratch, &mut spend)?,
        grass: ground_footprints::prepare_polygons(grass.clone(), scratch, &mut spend)?,
    };
    for p in wood {
        polygon(world, p, &layers, true, scratch, out, m)?;
    }
    for p in grass {
        polygon(world, p, &layers, false, scratch, out, m)?;
    }
    Ok(())
}

#[test]
fn grass_boundary_owns_a_shared_outline_once() {
    let clearing = Cover {
        grass: true,
        top: false,
        wood: false,
    };
    let forest = Cover {
        grass: false,
        top: true,
        wood: true,
    };
    assert!(!forest.edge(clearing, true));
    assert!(clearing.edge(forest, false));
    assert!(
        !Cover {
            top: true,
            wood: true,
            ..clearing
        }
        .edge(forest, false)
    );
    assert!(forest.edge(
        Cover {
            grass: false,
            ..clearing
        },
        true
    ));
}
