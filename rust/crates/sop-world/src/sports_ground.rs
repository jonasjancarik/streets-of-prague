//! Source sports.py marks -> ground.ts strips/finish. Pure decoration on the
//! same authored ground, with real step cuts; never a collision or surface patch.
use crate::{
    MaterialFamily, MaterialRange, Mesh, Vertex, bounded::World, ground_subdivision as g,
    road_height::Side,
};
use anyhow::{Context, Result, ensure};
use std::mem::size_of;
pub const PREPARATION_BYTES: usize = 32 * 1024 * 1024;
pub const OUTPUT_BYTES: usize = 4 * 1024 * 1024;
const WORK: u64 = 20_000_000;
const WIDTH: f64 = 0.12;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub requested: bool,
    pub lines: usize,
    pub segments: usize,
    pub source_points: usize,
    pub triangles: usize,
    pub vertices: usize,
    pub bytes: usize,
    pub phase_bytes: usize,
    pub work: u64,
}
pub(crate) fn count(lines: &[Vec<[f64; 2]>]) -> Result<Stats> {
    ensure!(lines.len() <= 8192, "sports mark line bound");
    let mut s = Stats {
        requested: true,
        lines: lines.len(),
        ..Default::default()
    };
    for l in lines {
        s.source_points = s
            .source_points
            .checked_add(l.len())
            .context("sports points")?;
        s.segments = s
            .segments
            .checked_add(l.len().saturating_sub(1))
            .context("sports segments")?;
        ensure!(
            l.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1e7),
            "sports mark point"
        );
    }
    ensure!(
        s.source_points <= 16384 && s.segments <= 8192,
        "sports complete input bound"
    );
    Ok(s)
}
/// Exact Source undashed strips: interior ends extend half the width. The
/// original centre lines remain borrowed, including order and duplicate points.
pub(crate) fn geometry(lines: &[Vec<[f64; 2]>]) -> Result<g::Geometry> {
    geometry_width(lines, WIDTH)
}
pub(crate) fn geometry_width(lines: &[Vec<[f64; 2]>], width: f64) -> Result<g::Geometry> {
    ensure!(
        width.is_finite() && width > 0. && width <= 1.,
        "paint actual width"
    );
    let s = count(lines)?;
    let mut out = g::Geometry::default();
    out.positions.try_reserve_exact(s.segments * 4)?;
    out.indices.try_reserve_exact(s.segments * 6)?;
    for l in lines {
        for (i, p) in l.windows(2).enumerate() {
            let [mut a, mut b] = [p[0], p[1]];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len = dx.hypot(dy);
            let len = if len == 0. { 1. } else { len };
            let ex = dx / len * width * 0.5;
            let ey = dy / len * width * 0.5;
            if i > 0 {
                a[0] -= ex;
                a[1] -= ey;
            }
            if i < l.len() - 2 {
                b[0] += ex;
                b[1] += ey;
            }
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let len = if len == 0. { 1. } else { len };
            let nx = (b[1] - a[1]) / len * width / 2.;
            let ny = -(b[0] - a[0]) / len * width / 2.;
            let k = out.positions.len();
            out.positions.extend([
                [a[0] + nx, 0., -a[1] - ny],
                [a[0] - nx, 0., -a[1] + ny],
                [b[0] - nx, 0., -b[1] + ny],
                [b[0] + nx, 0., -b[1] - ny],
            ]);
            out.indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
        }
    }
    Ok(out)
}
struct Source<'a> {
    world: &'a World,
    sides: Option<crate::steps::Sides<'a>>,
    cancel: &'a dyn Fn() -> bool,
    street: bool,
    level:Option<usize>,
}
impl Source<'_> {
    /// None off a level, and where the road runs past the end of its floor: a
    /// line starts at the mouth of a tunnel, a little before the tunnel does.
    /// That part lies on the ground, as the ends of bridges do.
    fn on_level(&self,x:f64,y:f64)->Result<Option<f64>>{
        let Some(level)=self.level else{return Ok(None)};
        let h=self.world.declared_level_sample(level,x,y).context("paint declared level absent")?;
        let lift=if self.world.tiles[0].metadata.structures[level].kind==crate::levels::Kind::Tunnel{0.05}else{0.};
        Ok(h.is_finite().then_some(h+lift))
    }
    fn height(&self, x: f64, y: f64, s: Side) -> Result<f64> {
        ensure!(!(self.cancel)(), "sports cancelled");
        if let Some(h)=self.on_level(x,y)?{return Ok(h);}
        let h = self.world.tram_ground(
            x,
            y,
            match s {
                Side::Label(n) => Some(n),
                _ => None,
            },
        );
        ensure!(h.is_finite(), "sports actual ground unavailable");
        Ok(h)
    }
}
impl g::BendSource for Source<'_> {
    type Error = anyhow::Error;
    fn side(&mut self, x: f64, y: f64) -> Result<u8> {
        Ok(self.sides.as_ref().map_or(0, |s| s.at(x, y)))
    }
    fn heights(&mut self, x: f64, y: f64, s: Side) -> Result<[f64; 3]> {
        if let Some(h)=self.on_level(x,y)?{return Ok([h,0.,0.]);}
        Ok([
            self.height(x, y, s)?,
            self.world.tram_depth(x, y, true),
            self.world.tram_depth(x, y, false),
        ])
    }
}
impl g::RefinementSource for Source<'_>{
    fn terrain_detail(&self,x:f64,y:f64)->Option<(bool,bool,u8)>{self.world.terrain_detail(x,y)}
    fn height(&mut self, x: f64, y: f64, s: Option<Side>) -> Result<f64> {
        Source::height(self, x, y, s.unwrap_or(Side::False))
    }
}
impl g::CutSource for Source<'_> {
    type Error = anyhow::Error;
    fn label(&mut self, x: f64, y: f64) -> Result<u8> {
        g::BendSource::side(self, x, y)
    }
}
impl g::DrapeSource for Source<'_> {
    type Error = anyhow::Error;
    fn height(&mut self, x: f64, y: f64, s: Side) -> Result<f64> {
        Source::height(self, x, y, s)
    }
    fn depth(&mut self, x: f64, y: f64) -> Result<f64> {
        Ok(if self.on_level(x,y)?.is_some(){0.}else{self.world.tram_depth(x, y, self.street)})
    }
}
fn kernel<T, E: std::fmt::Debug>(r: std::result::Result<T, g::Error<E>>) -> Result<T> {
    r.map_err(|e| anyhow::anyhow!("sports Source finish: {e:?}"))
}
fn offset(
    lines: &[Vec<[f64; 2]>],
    p: [f32; 3],
    width: f64,
    cancel: &dyn Fn() -> bool,
) -> Result<[f32; 2]> {
    let x = f64::from(p[0]);
    let y = -f64::from(p[2]);
    let mut best = f64::INFINITY;
    let mut out = [0., 0.];
    for l in lines {
        for s in l.windows(2) {
            if best <= 1e-6 {
                return Ok(out);
            }
            ensure!(!cancel(), "sports hold cancelled");
            let [a, b] = [s[0], s[1]];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            if (x - a[0]).abs() > width + dx.abs() && (x - b[0]).abs() > width + dx.abs() {
                continue;
            }
            let len = dx * dx + dy * dy;
            let t = (((x - a[0]) * dx + (y - a[1]) * dy) / if len == 0. { 1. } else { len })
                .clamp(0., 1.);
            let qx = x - a[0] - dx * t;
            let qy = y - a[1] - dy * t;
            let d = qx * qx + qy * qy;
            if d < best {
                best = d;
                out = [qx as f32, -(qy as f32)];
            }
        }
    }
    Ok(out)
}
pub(crate) fn prepare(
    world: &World,
    available: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<(Mesh, Stats)> {
    ensure!(world.tiles.len() == 1, "sports actual single tile owner");
    let lines = &world.tiles[0].metadata.marks;
    let stats = count(lines)?;
    if stats.segments == 0 {
        return Ok((Mesh::default(), stats));
    }
    ensure!(
        stats.segments * (4 * 24 + 6 * size_of::<usize>()) + size_of::<g::Geometry>()
            <= available.min(PREPARATION_BYTES),
        "sports initial geometry before allocation"
    );
    finish(
        world,
        geometry(lines)?,
        Layer {
            stats,
            work_limit: WORK,
            hold: Some((lines, WIDTH)),
            street: false,
            level:None,
            family: MaterialFamily::CourtPaint,
            role: crate::render_roles::Role::GroundCourtPaint,
        },
        available,
        OUTPUT_BYTES,
        cancel,
    )
}
/// Shared existing Source ground finish for the actual authored paint/tactile
/// layer. The caller has prepaid and owns the supplied geometry, with no World
/// mutation or synthetic floor. Each layer retains its genuine street policy.
pub(crate) struct Layer<'a> {
    pub stats: Stats,
    pub work_limit: u64,
    pub hold: Option<(&'a [Vec<[f64; 2]>], f64)>,
    pub street: bool,
    pub level:Option<usize>,
    pub family: MaterialFamily,
    pub role: crate::render_roles::Role,
}
pub(crate) fn finish(
    world: &World,
    mut mesh: g::Geometry,
    layer: Layer<'_>,
    available: usize,
    output_limit: usize,
    cancel: &dyn Fn() -> bool,
) -> Result<(Mesh, Stats)> {
    let Layer {
        mut stats,
        work_limit,
        hold: lines,
        street,
        level,
        family,
        role,
    } = layer;
    ensure!(world.tiles.len() == 1, "paint actual single tile owner");
    let d = &world.tiles[0].metadata;
    ensure!(!cancel(), "sports cancelled");
    let phase = available.min(PREPARATION_BYTES);
    let fixed = size_of::<Mesh>() + 3 * 256;
    let raw = mesh.retained_bytes();
    ensure!(raw + fixed <= phase, "sports initial actual worker budget");
    let work_limit = work_limit.min(WORK);
    let limits = g::Limits {
        vertices: 32768,
        indices: 90000,
        bytes: phase - fixed,
        work: work_limit,
    };
    for t in mesh.indices.as_chunks_mut::<3>().0 {
        let a = mesh.positions[t[0]];
        let b = mesh.positions[t[1]];
        let c = mesh.positions[t[2]];
        if (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) < 0. {
            t.swap(1, 2);
        }
    }
    let mut source = Source {
        world,
        sides: crate::steps::Sides::new(
            world
                .water_has_labels()
                .then(|| d.terraces.as_deref().unwrap_or(&[])).filter(|_|level.is_none()),
            d.areas.get("water").map_or(&[], Vec::as_slice),
        ),
        cancel,
        street,
        level,
    };
    let p = kernel(g::prepare_refined(
        mesh,
        g::RefinementSettings {
            bend: g::BendSettings {
                fine: world.water_refinement(),
                flat: 8.,
                road_boxes: None,
                has_sides: source.sides.is_some(),
            },
            afloat: false,
            raster: None,
        },
        &mut source,
        limits,
    ))?;
    let (p, sides) = if let Some(s) = &source.sides {
        let n = s.outlines().count();
        let copy_bytes = s.outlines().try_fold(
            size_of::<Vec<crate::bounded::Polygon>>() + n * size_of::<crate::bounded::Polygon>(),
            |sum, (_, p)| {
                p.iter()
                    .try_fold(sum + p.len() * size_of::<Vec<[f64; 2]>>(), |sum, r| {
                        sum.checked_add(r.len() * size_of::<[f64; 2]>())
                            .context("sports step outline bytes")
                    })
            },
        )?;
        let copy_peak = p
            .geometry
            .retained_bytes()
            .checked_add(copy_bytes)
            .and_then(|b| b.checked_add(fixed))
            .context("sports exact step copy overlap")?;
        ensure!(copy_peak <= phase, "sports step outlines before allocation");
        stats.phase_bytes = stats.phase_bytes.max(copy_peak);
        let mut outlines = Vec::new();
        outlines.try_reserve_exact(n)?;
        ensure!(outlines.capacity() == n, "sports outline capacity");
        for (_, p) in s.outlines() {
            let mut rings = Vec::new();
            rings.try_reserve_exact(p.len())?;
            ensure!(rings.capacity() == p.len(), "sports ring capacity");
            for r in p {
                let mut points = Vec::new();
                points.try_reserve_exact(r.len())?;
                ensure!(points.capacity() == r.len(), "sports step point capacity");
                points.extend_from_slice(r);
                rings.push(points);
            }
            outlines.push(rings);
        }
        let cut = kernel(g::prepare_cut(p, outlines, &mut source, limits))?;
        (cut.prepared, Some(cut.sides))
    } else {
        (p, None)
    };
    let p = kernel(g::conform(p, sides, d.r#box, 2., limits))?;
    let a = kernel(g::pack_draped(p, false, &mut source, limits))?;
    let hold_work = (a.positions.len() as u64)
        .checked_mul(lines.map_or(0, |(lines, _)| {
            lines
                .iter()
                .map(|l| l.len().saturating_sub(1))
                .sum::<usize>()
        }) as u64)
        .context("sports hold work")?;
    stats.work = a.work.checked_add(hold_work).context("sports work")?;
    ensure!(stats.work <= work_limit, "sports held width work bound");
    let bytes = size_of::<Mesh>()
        + a.indices.len() * size_of::<Vertex>()
        + size_of::<MaterialRange>()
        + size_of::<crate::render_roles::Range>()
        + size_of::<std::ops::Range<usize>>();
    ensure!(
        bytes <= OUTPUT_BYTES.min(output_limit),
        "sports actual render output bound"
    );
    let hold_bytes = a.positions.len() * size_of::<[f32; 2]>();
    let arrays = a.positions.capacity() * 12
        + a.normals.capacity() * 12
        + a.indices.capacity() * 4
        + a.alpha.as_ref().map_or(0, |v| v.capacity() * 4);
    stats.phase_bytes = stats
        .phase_bytes
        .max(a.peak_bytes + fixed)
        .max(arrays + bytes + hold_bytes);
    ensure!(
        stats.phase_bytes <= phase,
        "sports complete arrays/output overlap"
    );
    let mut holds = Vec::new();
    holds.try_reserve_exact(a.positions.len())?;
    ensure!(
        holds.capacity() == a.positions.len(),
        "sports held offsets capacity"
    );
    for &p in &a.positions {
        holds.push(match lines {
            Some((lines, width)) => offset(lines, p, width, cancel)?,
            None => [0., 0.],
        });
    }
    let mut mesh = Mesh::default();
    mesh.vertices.try_reserve_exact(a.indices.len())?;
    ensure!(
        mesh.vertices.capacity() == a.indices.len(),
        "sports render capacity"
    );
    let colour = [239, 237, 228].map(crate::linear);
    for &i in &a.indices {
        let p = *a
            .positions
            .get(i as usize)
            .context("sports complete index")?;
        ensure!(p.iter().all(|v| v.is_finite()), "sports packed ground");
        mesh.vertices.push(Vertex {
            position: p,
            normal: [0., 1., 0.],
            color: colour,
            uv: holds[i as usize],
        });
    }
    mesh.double_sided.try_reserve_exact(1)?;
    mesh.double_sided.push(0..mesh.vertices.len());
    mesh.materials.try_reserve_exact(1)?;
    mesh.materials.push(MaterialRange {
        vertices: 0..mesh.vertices.len(),
        family,
    });
    crate::render_roles::mark(&mut mesh, role)?;
    stats.bytes = crate::pavement_laying::mesh_bytes(&mesh);
    ensure!(stats.bytes <= bytes, "sports actual output capacity");
    stats.vertices = mesh.vertices.len();
    stats.triangles = stats.vertices / 3;
    Ok((mesh, stats))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strip_joints_and_preallocation_rules() -> Result<()> {
        let lines = vec![vec![[0., 0.], [2., 0.], [2., 2.]]];
        let g = geometry(&lines)?;
        assert_eq!((g.positions.len(), g.indices.len()), (8, 12));
        assert_eq!(g.positions[2], [2.06, 0., -0.06]);
        assert_eq!(g.positions[4], [2.06, 0., 0.06]);
        assert_eq!(offset(&lines, [0., 0., 0.], WIDTH, &|| false)?, [0., 0.]);
        assert!(count(&[vec![[f64::NAN, 0.]]]).is_err());
        assert!(offset(&lines, [1., 0., -0.06], WIDTH, &|| true).is_err());
        Ok(())
    }
    #[test]
    fn surface_source_order_keeps_old_layer_ids() {
        let layers = crate::land_use::source_layers()
            .map(|(i, s)| (i, s.name))
            .collect::<Vec<_>>();
        let pitch = layers.iter().position(|(_, n)| *n == "pitch").unwrap();
        assert_eq!(layers[pitch - 1].1, "pitch_turf");
        assert_eq!(layers[pitch - 10].1, "pitch_site");
        assert_eq!(crate::land_use::SPECS[31].name, "pitch");
        assert_eq!(crate::MaterialFamily::CourtPaint.index(), 21);
        assert_eq!(size_of::<Vertex>(), 44);
    }
}
