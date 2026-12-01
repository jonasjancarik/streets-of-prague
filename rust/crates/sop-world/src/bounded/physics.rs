//! Opt-in R1 source capture. The regular builder remains the default. Bounded
//! pre-Float32 triangles feed BOTH collision capture and the matching render
//! surfaces; no collision geometry is recovered from a display Mesh.
use super::*;
use crate::physics_source::{Collector, Kind, Provenance, Role, kerbs};
use crate::stair_ground::{Limits, Mask};
pub(super) const TRIANGLES: usize = 131_072;
/// Bound the simultaneous source Mesh and its reallocation/partition copies.
/// Default builds still use their original append path and capacities.
pub(super) fn append(target: &mut Mesh, source: Mesh, captured: bool) -> Result<()> {
    if captured {
        let n = target
            .vertices
            .len()
            .checked_add(source.vertices.len())
            .context("R1 render vertex overflow")?;
        ensure!(n <= 262_144, "R1 aggregate render vertex limit");
        target
            .vertices
            .try_reserve_exact(n.saturating_sub(target.vertices.len()))?;
        ensure!(
            target.vertices.capacity() <= 524_288,
            "R1 render allocation limit"
        );
    }
    target.append(source);
    Ok(())
}
pub(super) fn push(out: &mut Vec<[[f64; 3]; 3]>, t: [[f64; 3]; 3]) -> Result<()> {
    ensure!(out.len() < TRIANGLES, "R1 source triangle scratch limit");
    if out.len() == out.capacity() {
        let next = (out.capacity().max(64) * 2).min(TRIANGLES);
        let mut v = Vec::new();
        v.try_reserve_exact(next)?;
        ensure!(
            v.capacity() <= TRIANGLES,
            "R1 source scratch allocation capacity"
        );
        v.extend_from_slice(out);
        *out = v;
    }
    out.push(t);
    Ok(())
}
fn polygon(p: &Polygon, emit: &mut dyn FnMut([[f64; 2]; 3]) -> Result<()>) -> Result<()> {
    let points = p.iter().map(Vec::len).sum::<usize>();
    ensure!(points <= 262_144, "R1 polygon input bound");
    let mut coords = Vec::new();
    coords.try_reserve_exact(points * 2)?;
    let mut holes = Vec::new();
    holes.try_reserve_exact(p.len())?;
    for (i, ring) in p.iter().enumerate() {
        if i > 0 {
            holes.push(coords.len() / 2);
        }
        for &v in ring {
            ensure!(v.iter().all(|v| v.is_finite()), "R1 polygon coordinate");
            coords.extend(v);
        }
    }
    if coords.len() < 6 {
        return Ok(());
    }
    let indices = earcutr::earcut(&coords, &holes, 2).context("R1 source polygon triangulation")?;
    ensure!(indices.len() <= TRIANGLES * 3, "R1 polygon output bound");
    for t in indices.as_chunks::<3>().0 {
        emit(t.map_array(|&i| [coords[2 * i], coords[2 * i + 1]]))?;
    }
    Ok(())
}
fn coverage<'a>(
    polys: impl Iterator<Item = &'a Polygon>,
    extra: &[[[f64; 3]; 3]],
    cancel: Option<&dyn Fn() -> bool>,
    work: u64,
) -> Result<Mask> {
    let mut triangles = Vec::new();
    for p in polys {
        ensure!(!cancel.is_some_and(|f| f()), "R1 coverage cancelled");
        polygon(p, &mut |t| {
            ensure!(triangles.len() < 4096, "R1 coverage footprint limit");
            push(&mut triangles, t.map(|p| [p[0], p[1], 0.]))
        })?;
    }
    for &t in extra {
        ensure!(triangles.len() < 4096, "R1 coverage footprint limit");
        push(&mut triangles, t)?;
    }
    Mask::source_triangles(
        triangles,
        Limits {
            bytes: 8 * 1024 * 1024,
            work,
            ..Limits::default()
        },
        cancel,
    )
}
fn render(mesh: &mut Mesh, t: [[f64; 3]; 3], color: [f32; 3], up: bool) -> Result<()> {
    let cap = 16 * 1024 * 1024 / std::mem::size_of::<crate::Vertex>();
    ensure!(mesh.vertices.len() + 3 <= cap, "R1 render output budget");
    if mesh.vertices.capacity() < mesh.vertices.len() + 3 {
        let next = (mesh.vertices.capacity().max(64) * 2)
            .min(cap)
            .max(mesh.vertices.len() + 3);
        let mut v = Vec::new();
        v.try_reserve_exact(next)?;
        ensure!(v.capacity() <= cap, "R1 render allocation capacity");
        v.append(&mut mesh.vertices);
        mesh.vertices = v;
    }
    mesh.triangle(t.map(|p| point([p[0], p[1]], p[2])), color);
    if up {
        for v in mesh.vertices.iter_mut().rev().take(3) {
            v.normal = [0., 1., 0.];
        }
    }
    Ok(())
}
pub(super) struct Ground {
    pub terrain: Mesh,
    pub road: Mesh,
    pub kerb: Mesh,
}
impl World {
    /// Source heightSampler clamps its genuine retained lattice at the tile
    /// edge, including authored wall/kerb offsets outside that edge. Never use
    /// raw_ground_on's legacy outside-world zero for a captured source face.
    pub(super) fn capture_base_on(&self, x: f64, y: f64, side: Option<u8>) -> f64 {
        let tile = &self.tiles[0];
        self.grades.sample(
            &tile.metadata.magistrala,
            || {
                self.terrain_samplers.first().map_or(f64::NAN, |s| {
                    s.sample(
                        &tile.grid,
                        tile.metadata.terraces.as_deref().unwrap_or_default(),
                        [tile.metadata.r#box[0], tile.metadata.r#box[1]],
                        x,
                        y,
                        side,
                    )
                })
            },
            [x, y],
            0,
            side,
            self.index.reference(),
        )
    }
    pub(super) fn capture_height(&self, x: f64, y: f64) -> f64 {
        self.capture_base_on(x, y, None)
            - self
                .kerbs
                .as_ref()
                .map_or(0., |k| k.drop_at(x, y).unwrap_or(f64::NAN))
    }
    pub(super) fn capture_ground(
        &self,
        c: &mut Collector<'_>,
        k: &kerbs::Prepared,
        stairs: &[[[f64; 3]; 3]],
        cut: &mut Option<crate::terrain_cut::Index>,
    ) -> Result<Ground> {
        let cancel = c.cancellation();
        let cancelled = || cancel.is_some_and(|f| f());
        let mut work = 0u64;
        let tile = &self.tiles[0].metadata;
        // Source ground.layers order. A nonempty unimplemented family is an
        // explicit refusal, never a silently absent physical surface.
        const ORDER: [&str; 8] = [
            "parking",
            "dirt",
            "path",
            "pavement_asphalt",
            "pavement",
            "sett",
            "road",
            "trambed",
        ];
        ensure!(
            tile.roads
                .iter()
                .all(|(name, p)| p.is_empty() || ORDER[1..].contains(&name.as_str())),
            "R1 unimplemented road family"
        );
        let mut ordered = Vec::new();
        ordered.try_reserve_exact(
            tile.roads.values().map(Vec::len).sum::<usize>()
                + tile.areas.get("parking").map_or(0, Vec::len),
        )?;
        for name in ORDER {
            let ps = if name == "parking" {
                tile.areas.get(name)
            } else {
                tile.roads.get(name)
            };
            for p in ps.into_iter().flatten() {
                ordered.push((name, p));
            }
        }
        ensure!(ordered.len() <= 4096, "R1 ground polygon count");
        let mut tops = Vec::new();
        k.top(|t| {
            if tops.len() >= 4096 {
                return Err(kerbs::Error::Limit);
            }
            push(&mut tops, t.map(|p| [p[0], p[1], 0.])).map_err(|_| kerbs::Error::Limit)
        })?;
        let mut upper = Vec::new();
        for &t in stairs.iter().chain(&tops) {
            ensure!(upper.len() < 4096, "R1 upper footprint limit");
            push(&mut upper, t)?;
        }
        let mut terrain_mask = coverage(
            ordered.iter().map(|(_, p)| *p),
            &upper,
            cancel,
            100_000_000 - work,
        )?;
        let mut input = Vec::new();
        self.lattice_source(cut, &mut |t| {
            ensure!(!cancelled(), "R1 lattice cancelled");
            push(&mut input, t)
        })?;
        let mut out = Ground {
            terrain: Mesh::default(),
            road: Mesh::default(),
            kerb: Mesh::default(),
        };
        terrain_mask.clip_source_cancellable(&input, cancel, |t| {
            c.triangle(Kind::Terrain, Provenance::TerrainLattice, 0, Role::Solid, t)?;
            render(
                &mut out.terrain,
                t,
                [crate::linear(145), crate::linear(158), crate::linear(122)],
                true,
            )
        })?;
        c.complete(Kind::Terrain)?;
        work += terrain_mask.work();
        drop(terrain_mask);
        drop(input);
        for (i, (name, p)) in ordered.iter().enumerate() {
            let mut mask = coverage(
                ordered[i + 1..].iter().map(|(_, p)| *p),
                &upper,
                cancel,
                100_000_000 - work,
            )?;
            let mut input = Vec::new();
            polygon(p, &mut |t| {
                self.surface_source(t, 0., cut, &mut |mut t| {
                    ensure!(!cancelled(), "R1 road capture cancelled");
                    if matches!(*name, "parking" | "sett" | "road" | "trambed") {
                        for p in &mut t {
                            p[2] -= k
                                .raster
                                .as_ref()
                                .map_or(Ok(0.), |r| r.street_depth(p[0], p[1]))
                                .map_err(|_| anyhow::anyhow!("R1 street depth query"))?
                                * crate::kerb_height::KERB_HEIGHT;
                        }
                    }
                    push(&mut input, t)
                })
            })?;
            let color = match *name {
                "road" => [0.13, 0.145, 0.16],
                "sett" => [0.23, 0.24, 0.25],
                "pavement" | "pavement_asphalt" => [0.43, 0.42, 0.39],
                _ => [0.30, 0.29, 0.26],
            };
            mask.clip_source_cancellable(&input, cancel, |t| {
                c.triangle(Kind::Road, Provenance::RoadDrape, 0, Role::Solid, t)?;
                render(&mut out.road, t, color, true)
            })?;
            work += mask.work();
        }
        c.complete(Kind::Road)?;
        let mut stair_mask = coverage(std::iter::empty(), stairs, cancel, 100_000_000 - work)?;
        let mut input = Vec::new();
        for t in tops {
            self.surface_source(t.map(|p| [p[0], p[1]]), 0., cut, &mut |t| {
                push(&mut input, t)
            })?;
        }
        let granite = [crate::linear(154), crate::linear(152), crate::linear(147)];
        stair_mask.clip_source_cancellable(&input, cancel, |t| {
            c.triangle(Kind::Kerb, Provenance::Kerb, 0, Role::Solid, t)?;
            render(&mut out.kerb, t, granite, true)
        })?;
        // Authored two-sided vertical faces are retained, not welded or moved.
        k.faces_with_normal(
            |x, y| {
                if cancelled() {
                    Err(kerbs::Error::Cancelled)
                } else {
                    Ok(self.capture_base_on(x, y, None))
                }
            },
            |t, n| {
                c.triangle(Kind::Kerb, Provenance::Kerb, 0, Role::Solid, t)
                    .map_err(|_| kerbs::Error::Limit)?;
                render(&mut out.kerb, t, granite, false).map_err(|_| kerbs::Error::Limit)?;
                for v in out.kerb.vertices.iter_mut().rev().take(3) {
                    v.normal = [n[0] as f32, n[2] as f32, -(n[1] as f32)];
                }
                Ok(())
            },
        )?;
        c.complete(Kind::Kerb)?;
        Ok(out)
    }
}
