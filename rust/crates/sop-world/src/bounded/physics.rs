//! Opt-in R1 source capture. The regular builder remains the default. Bounded
//! pre-Float32 triangles feed BOTH collision capture and the matching render
//! surfaces; no collision geometry is recovered from a display Mesh.
use super::*;
use crate::physics_source::{Collector, Kind, Provenance, Role, kerbs};
use crate::stair_ground::{Limits, Mask, SOURCE_GROUND_WORK};
mod render_parts;
#[cfg(not(target_arch="wasm32"))]
pub(crate) use render_parts::deck_paint;
mod ground_render;
pub(crate) use ground_render::{depth_boxes,grade_boxes};
mod kerb_render;
pub(super) use ground_render::GroundPicture;
pub(super) const fn ground_bounds_bytes()->usize{ground_render::Bounds::MAX_BYTES}
pub(super) const fn ground_attribute_bytes()->usize{kerb_render::BYTES}
pub(crate) use render_parts::{RenderParts,StageScope};
pub(super) const TRIANGLES: usize = 131_072;
/// Authenticated render-only span from the actual pristine IPR append. This
/// does not expose a path for recovering physical faces from a display mesh.
#[derive(Clone,Copy)]
pub(crate) struct IprSpan {
    start: usize,
    count: usize,
    digest: [u8; 32],
}
impl IprSpan {
    pub(crate) fn shell_from(mesh:&Mesh,start:usize,raw:&[u8],tile:&TileMetadata)->Result<Self>{
        let source=Mesh::ipr(raw,[tile.r#box[0],tile.r#box[1]],tile.ipr.as_ref().context("shell IPR required")?)?;
        let span=Self::pristine(&source)?.at(start);span.check(mesh)?;Ok(span)
    }
    /// Presentation-only range: same byte identity after fine facade installation.
    /// Existing policies may intersect other raw parents; shell installation
    /// independently rejects overlap with every selected parent.
    pub(crate) fn shell_start(&self,mesh:&Mesh)->Result<usize>{
        let vertices=mesh.vertices.get(self.start..self.start+self.count).context("shell IPR span missing")?;
        ensure!(crate::asset_hash::sha256(bytemuck::cast_slice(vertices))==self.digest,"shell IPR span changed");Ok(self.start)
    }
    pub(super) fn pristine(mesh: &Mesh) -> Result<Self> {
        ensure!(
            mesh.visibility.is_empty()
                && mesh.materials.is_empty()
                && mesh.double_sided.is_empty()
                && mesh.render_roles.is_empty(),
            "R1 expected pristine IPR mesh"
        );
        Ok(Self {
            start: 0,
            count: mesh.vertices.len(),
            digest: crate::asset_hash::sha256(bytemuck::cast_slice(&mesh.vertices)),
        })
    }
    pub(super) fn at(mut self, start: usize) -> Self {
        self.start = start;
        self
    }
    fn check(&self, mesh: &Mesh) -> Result<()> {
        let end = self
            .start
            .checked_add(self.count)
            .context("IPR span overflow")?;
        let vertices = mesh
            .vertices
            .get(self.start..end)
            .context("IPR span missing")?;
        ensure!(
            crate::asset_hash::sha256(bytemuck::cast_slice(vertices)) == self.digest,
            "IPR render span changed after capture"
        );
        ensure!(
            mesh.visibility
                .iter()
                .all(|r| r.vertices.end <= self.start || r.vertices.start >= end)
                && mesh
                    .materials
                    .iter()
                    .all(|r| r.vertices.end <= self.start || r.vertices.start >= end)
                && mesh
                    .double_sided
                    .iter()
                    .all(|r| r.end <= self.start || r.start >= end)
                && mesh
                    .render_roles
                    .iter()
                    .all(|r| r.vertices.end <= self.start || r.vertices.start >= end),
            "IPR span intersects non-pristine render policy"
        );
        Ok(())
    }
    pub(crate) fn copy(&self, mesh: &Mesh) -> Result<Mesh> {
        self.check(mesh)?;
        let mut out = Mesh::default();
        out.vertices.try_reserve_exact(self.count)?;
        out.vertices
            .extend_from_slice(&mesh.vertices[self.start..self.start + self.count]);
        Ok(out)
    }
    /// All allocation/validation precedes mutation. Prefix/suffix vertices and
    /// their policies remain exact; only the authenticated raw IPR is replaced.
    pub(crate) fn replace(&self, mesh: &mut Mesh, replacement: Mesh) -> Result<()> {
        self.check(mesh)?;
        let end = self.start + self.count;
        let added = replacement.vertices.len();
        let new_len = mesh.vertices.len() - self.count + added;
        let shift = |n: usize| {
            if n <= self.start {
                n
            } else {
                n - self.count + added
            }
        };
        let mut next = Mesh::default();
        next.vertices.try_reserve_exact(new_len)?;
        next.double_sided
            .try_reserve_exact(mesh.double_sided.len() + replacement.double_sided.len())?;
        next.visibility
            .try_reserve_exact(mesh.visibility.len() + replacement.visibility.len())?;
        next.materials
            .try_reserve_exact(mesh.materials.len() + replacement.materials.len())?;
        next.render_roles
            .try_reserve_exact(mesh.render_roles.len() + replacement.render_roles.len())?;
        next.vertices
            .extend_from_slice(&mesh.vertices[..self.start]);
        next.vertices.extend_from_slice(&replacement.vertices);
        next.vertices.extend_from_slice(&mesh.vertices[end..]);
        for r in &mesh.double_sided {
            next.double_sided.push(shift(r.start)..shift(r.end));
        }
        next.double_sided.extend(
            replacement
                .double_sided
                .into_iter()
                .map(|r| r.start + self.start..r.end + self.start),
        );
        for r in &mesh.visibility {
            next.visibility.push(crate::VisibilityRange {
                vertices: shift(r.vertices.start)..shift(r.vertices.end),
                policy: r.policy,
            });
        }
        next.visibility
            .extend(
                replacement
                    .visibility
                    .into_iter()
                    .map(|r| crate::VisibilityRange {
                        vertices: r.vertices.start + self.start..r.vertices.end + self.start,
                        policy: r.policy,
                    }),
            );
        for r in &mesh.materials {
            next.materials.push(crate::MaterialRange {
                vertices: shift(r.vertices.start)..shift(r.vertices.end),
                family: r.family,
            });
        }
        next.materials.extend(
            replacement
                .materials
                .into_iter()
                .map(|r| crate::MaterialRange {
                    vertices: r.vertices.start + self.start..r.vertices.end + self.start,
                    family: r.family,
                }),
        );
        for r in &mesh.render_roles {
            next.render_roles.push(crate::render_roles::Range {
                vertices: shift(r.vertices.start)..shift(r.vertices.end),
                role: r.role,
            });
        }
        next.render_roles
            .extend(
                replacement
                    .render_roles
                    .into_iter()
                    .map(|r| crate::render_roles::Range {
                        vertices: r.vertices.start + self.start..r.vertices.end + self.start,
                        role: r.role,
                    }),
            );
        next.double_sided.sort_unstable_by_key(|r| r.start);
        next.visibility.sort_unstable_by_key(|r| r.vertices.start);
        next.materials.sort_unstable_by_key(|r| r.vertices.start);
        next.render_roles.sort_unstable_by_key(|r| r.vertices.start);
        next.validate_materials()?;
        crate::render_roles::validate(&next.render_roles, next.vertices.len())?;
        *mesh = next;
        Ok(())
    }
}
#[cfg(test)]
mod span_tests {
    use super::*;
    fn mesh(x: f32) -> Mesh {
        Mesh {
            vertices: vec![
                crate::Vertex {
                    position: [x, 0., 0.],
                    normal: [0., 1., 0.],
                    color: [1.; 3],
                    uv: [0.; 2]
                };
                3
            ],
            ..Mesh::default()
        }
    }
    #[test]
    fn authenticated_ipr_splice_preserves_all_other_vertices_and_ranges() {
        let mut world = mesh(1.);
        crate::render_roles::mark(&mut world, crate::render_roles::Role::GroundBase).unwrap();
        let raw = mesh(2.);
        let span = IprSpan::pristine(&raw).unwrap().at(3);
        world.append(raw);
        let mut suffix = mesh(3.);
        suffix.double_sided.push(0..3);
        suffix.visibility.push(crate::VisibilityRange {
            vertices: 0..3,
            policy: crate::Visibility {
                street_only: true,
                ..Default::default()
            },
        });
        suffix.materials.push(crate::MaterialRange {
            vertices: 0..3,
            family: crate::MaterialFamily::TunnelWall,
        });
        crate::render_roles::mark(&mut suffix, crate::render_roles::Role::GroundTread).unwrap();
        world.append(suffix);
        let before = bytemuck::cast_slice::<crate::Vertex, u8>(&world.vertices).to_vec();
        let mut replacement = span.copy(&world).unwrap();
        replacement.visibility.push(crate::VisibilityRange {
            vertices: 0..3,
            policy: crate::Visibility {
                above_only: true,
                ..Default::default()
            },
        });
        replacement.append(mesh(4.));
        span.replace(&mut world, replacement).unwrap();
        assert_eq!(
            &bytemuck::cast_slice::<crate::Vertex, u8>(&world.vertices)[..132],
            &before[..132]
        );
        assert_eq!(
            &bytemuck::cast_slice::<crate::Vertex, u8>(&world.vertices)[396..],
            &before[264..]
        );
        assert_eq!(world.double_sided.len(), 1);
        assert_eq!(world.double_sided[0], 9..12);
        assert_eq!(world.materials[0].vertices, 9..12);
        assert_eq!(world.materials[0].family, crate::MaterialFamily::TunnelWall);
        assert_eq!(world.render_roles[0].vertices, 0..3);
        assert_eq!(world.render_roles[1].vertices, 9..12);
        assert_eq!(
            world.render_roles[1].role,
            crate::render_roles::Role::GroundTread
        );
        assert_eq!(world.visibility[0].vertices, 3..6);
        assert!(world.visibility[0].policy.above_only);
        assert_eq!(world.visibility[1].vertices, 9..12);
    }
    #[test]
    fn changed_span_or_crossing_policy_cannot_replace_geometry() {
        let mut world = mesh(1.);
        let span = IprSpan::pristine(&world).unwrap().at(0);
        world.vertices[0].normal[0] = 1.;
        let before = bytemuck::cast_slice::<crate::Vertex, u8>(&world.vertices).to_vec();
        assert!(span.replace(&mut world, mesh(2.)).is_err());
        assert_eq!(
            bytemuck::cast_slice::<crate::Vertex, u8>(&world.vertices),
            before
        );
        let mut world = mesh(1.);
        let span = IprSpan::pristine(&world).unwrap().at(0);
        crate::render_roles::mark(&mut world, crate::render_roles::Role::GroundBase).unwrap();
        assert!(span.copy(&world).is_err());
    }
}
/// Bound the simultaneous source Mesh and its reallocation/partition copies.
/// Default builds still use their original append path and capacities.
pub(super) const RENDER_APPEND_BYTES:usize=64*1024*1024;
pub(super) fn raw_vertex_limit(profile:crate::ground_work::Profile)->usize{match profile{
    crate::ground_work::Profile::Shared=>524_288,
    #[cfg(not(target_arch="wasm32"))]
    crate::ground_work::Profile::NativeFullCityCache49=>RENDER_APPEND_BYTES/(2*std::mem::size_of::<crate::Vertex>()),
}}
pub(super) fn append(target: &mut Mesh, source: Mesh, captured: bool,profile:crate::ground_work::Profile) -> Result<()> {
    if captured {
        let n = target
            .vertices
            .len()
            .checked_add(source.vertices.len())
            .context("R1 render vertex overflow")?;
        // The old vertex-only256K gate rejected actual51_58 before its byte
        // reservation/packet checks. Keep the existing512K allocation envelope
        // and bill both complete inputs plus all replacement arrays before any
        // growth. This cold phase remains inside the same Source worker.
        let next=|a:usize,b:usize,size:usize|a.checked_add(b).and_then(|n|n.checked_mul(size));
        let owned=|m:&Mesh| -> Option<usize> {
            [Some(std::mem::size_of::<Mesh>()),Some(m.vertices.capacity()*std::mem::size_of::<crate::Vertex>()),
                Some(m.double_sided.capacity()*std::mem::size_of::<std::ops::Range<usize>>()),
                Some(m.visibility.capacity()*std::mem::size_of::<crate::VisibilityRange>()),
                Some(m.materials.capacity()*std::mem::size_of::<crate::MaterialRange>()),
                Some(m.render_roles.capacity()*std::mem::size_of::<crate::render_roles::Range>())]
                .into_iter().try_fold(0usize,|sum,n|sum.checked_add(n?))
        };
        let growth=[next(target.vertices.len(),source.vertices.len(),std::mem::size_of::<crate::Vertex>()),
            next(target.double_sided.len(),source.double_sided.len(),std::mem::size_of::<std::ops::Range<usize>>()),
            next(target.visibility.len(),source.visibility.len(),std::mem::size_of::<crate::VisibilityRange>()),
            next(target.materials.len(),source.materials.len(),std::mem::size_of::<crate::MaterialRange>()),
            next(target.render_roles.len(),source.render_roles.len(),std::mem::size_of::<crate::render_roles::Range>())]
            .into_iter().try_fold(0usize,|sum,n|sum.checked_add(n?)).context("R1 render growth overflow")?;
        let peak=owned(target).and_then(|a|owned(&source).and_then(|b|a.checked_add(b))).and_then(|n|n.checked_add(growth)).context("R1 render overlap overflow")?;
        ensure!(n<=raw_vertex_limit(profile)&&peak<=RENDER_APPEND_BYTES,"R1 aggregate render append budget: vertices={n} overlap={peak}");
        target
            .vertices
            .try_reserve_exact(n.saturating_sub(target.vertices.len()))?;
        ensure!(
            target.vertices.capacity() <= raw_vertex_limit(profile),
            "R1 render allocation limit"
        );
        target.double_sided.try_reserve_exact(source.double_sided.len())?;
        target.visibility.try_reserve_exact(source.visibility.len())?;
        target.materials.try_reserve_exact(source.materials.len())?;
        target.render_roles.try_reserve_exact(source.render_roles.len())?;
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
pub(super) fn polygon(p: &Polygon, emit: &mut dyn FnMut([[f64; 2]; 3]) -> Result<()>) -> Result<()> {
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
pub(crate) fn coverage<'a>(
    polys: impl Iterator<Item = &'a Polygon>,
    extra: &[[[f64; 3]; 3]],
    cancel: Option<&dyn Fn() -> bool>,
    work: u64,
    bounds: Option<[f64; 4]>,
) -> Result<(Mask, u64)> {
    coverage_prepared(polys.map(|p|(p,None)),extra,None,cancel,work,bounds,crate::ground_work::Profile::Shared)
}
// Asphalt and sett boundaries do not always coincide. A thin
// strip of terrain left between them can stand a full kerb above both
// streets. Check the two materials on opposite sides of the actual cut.
// No face is removed, and the same cut feeds the picture and contacts.
fn join_road_surfaces(
    world: &World,
    r: &crate::kerb_height::Raster,
    road: &[Polygon],
    sett: &[Polygon],
    t: &mut [[f64; 3]; 3],
    work: &mut u64,
    limit: u64,
) -> Result<()> {
    let [a, b, c] = *t;
    let length2 = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    let ab = length2(a, b);
    let bc = length2(b, c);
    let ca = length2(c, a);
    let twice_area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let (a, b, len2) = if ab >= bc && ab >= ca {
        (a, b, ab)
    } else if bc >= ca {
        (b, c, bc)
    } else {
        (c, a, ca)
    };
    const GAP: f64 = 0.025;
    if len2 == 0. || twice_area * twice_area > GAP * GAP * len2 {
        return Ok(());
    }
    *work += 32;
    ensure!(*work <= limit, "street joint work");
    let (x, y) = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5);
    // Keep islands, bridge fades and the edges of ordinary pavements.
    let mask = r.source();
    let i = ((x - mask.box_[0]) * 4.).floor() as usize;
    let j = ((y - mask.box_[1]) * 4.).floor() as usize;
    if i >= mask.w || j >= mask.h || mask.drop[j * mask.w + i] != 255 {
        return Ok(());
    }
    // Probe across the longest side, twice the maximum gap width.
    let side = 2. * GAP / len2.sqrt();
    let (dx, dy) = ((b[1] - a[1]) * side, (a[0] - b[0]) * side);
    let mut covers = |family: &[Polygon], side: f64| -> Result<bool> {
        for p in family {
            *work += 1 + 2 * p.iter().map(|ring| 1 + ring.len() as u64).sum::<u64>();
            ensure!(*work <= limit, "street joint coverage work");
            if [0.25, 0.75].into_iter().all(|u| {
                in_polygon(
                    p,
                    a[0] + u * (b[0] - a[0]) + side * dx,
                    a[1] + u * (b[1] - a[1]) + side * dy,
                )
            }) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if !(covers(road, 1.)? && covers(sett, -1.)? || covers(road, -1.)? && covers(sett, 1.)?) {
        return Ok(());
    }
    // The clipped face may already contain part of a crossing ramp.
    // Use the road's grade once and only on the same height layer.
    let mut joined = *t;
    for [x, y, z] in &mut joined {
        let depth = r
            .street_depth(*x, *y)
            .map_err(|_| anyhow::anyhow!("street joint depth"))?
            * crate::kerb_height::KERB_HEIGHT;
        let h = world.capture_base_on(*x, *y, None) - depth;
        if !(-0.01..=depth + 0.01).contains(&(*z - h)) {
            return Ok(());
        }
        *z = h;
    }
    *t = joined;
    Ok(())
}

fn coverage_prepared<'a>(
    polys:impl Iterator<Item=(&'a Polygon,Option<[f64;4]>)>,extra:&[[[f64;3];3]],extra_bounds:Option<&[[f64;4]]>,cancel:Option<&dyn Fn()->bool>,work:u64,bounds:Option<[f64;4]>,profile:crate::ground_work::Profile,
)->Result<(Mask,u64)>{
    const GROUP: usize = ground_render::Bounds::GROUP;
    let groups = if let Some(b) = extra_bounds {
        let tail = b.get(extra.len()..).context("Source cached footprint bounds identity")?;
        ensure!(tail.is_empty() || tail.len() == extra.len().div_ceil(GROUP), "Source cached group identity");
        tail
    } else { &[] };
    let mut scans = 0u64;
    let mut relevant = |points: &mut dyn Iterator<Item = [f64; 2]>,cached:Option<[f64;4]>| -> Result<bool> {
        if let Some(b)=cached{if let Some(a)=bounds{scans=scans.checked_add(8).context("R1 cached coverage query work")?;ensure!(scans<=work,"R1 cached coverage work limit");return Ok(!(a[2]+1e-7<b[0]||a[3]+1e-7<b[1]||a[0]-1e-7>b[2]||a[1]-1e-7>b[3]));}return Ok(true);}
        let mut b = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in points {
            scans = scans.checked_add(8).context("R1 coverage scan overflow")?;
            ensure!(scans <= work, "R1 coverage scan work limit");
            ensure!(p.iter().all(|v| v.is_finite()), "R1 coverage coordinate");
            b = [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ];
        }
        // Inclusive AABB rejection only: retain touching bounds and preserve
        // the original order of every possible contributor to the same union.
        Ok(bounds.is_none_or(|a| {
            !(a[2] + 1e-7 < b[0] || a[3] + 1e-7 < b[1] || a[0] - 1e-7 > b[2] || a[1] - 1e-7 > b[3])
        }))
    };
    let mut triangles = Vec::new();
    for (p,cached) in polys {
        ensure!(!cancel.is_some_and(|f| f()), "R1 coverage cancelled");
        if !relevant(&mut p.iter().flatten().copied(),cached)? {
            continue;
        }
        polygon(p, &mut |t| {
            ensure!(triangles.len() < crate::stair_ground::FOOTPRINTS, "R1 coverage footprint limit");
            push(&mut triangles, t.map(|p| [p[0], p[1], 0.]))
        })?;
    }
    for (group, chunk) in extra.chunks(GROUP).enumerate() {
        if let Some(&aabb) = groups.get(group) {
            ensure!(!cancel.is_some_and(|f| f()), "R1 coverage cancelled");
            if !relevant(&mut std::iter::empty(), Some(aabb))? { continue; }
        }
        for (i, &t) in chunk.iter().enumerate() {
            ensure!(!cancel.is_some_and(|f| f()), "R1 coverage cancelled");
            let cached = extra_bounds.map(|b| b[group * GROUP + i]);
            if !relevant(&mut t.into_iter().map(|p| [p[0], p[1]]), cached)? { continue; }
            ensure!(triangles.len() < crate::stair_ground::FOOTPRINTS, "R1 coverage footprint limit");
            push(&mut triangles, t)?;
        }
    }
    let limits=Limits {
            bytes: 8 * 1024 * 1024,
            footprints:crate::stair_ground::FOOTPRINTS,
            work: work - scans,
            ..Limits::default()
        };
    let mask=if profile==crate::ground_work::Profile::Shared{match bounds{
        Some(bounds)=>Mask::source_triangles_bounded(triangles,limits,cancel,Some(bounds))?,
        None=>Mask::source_triangles(triangles,limits,cancel)?,
    }}else{Mask::source_triangles_profile(triangles,limits,cancel,bounds,profile)?};
    Ok((mask, scans))
}
#[derive(Default)]
pub(super) struct Ground {
    pub wall_cuts:crate::terrain_cut::BaseCuts,
    pub witness:Option<crate::physics_source::render_ground::Witness>,
    pub witness_work:u64,
    pub work:u64,
    pub mask_work:u64,pub refine_work:u64,
    pub terrain: Mesh,
    pub road: Mesh,
    pub road_parts:Vec<Mesh>,
    pub kerb: Mesh,
}
impl Ground{
 fn split_road(&mut self,picture:GroundPicture,fixed:usize,extra:usize)->Result<()>{
    if crate::pavement_laying::mesh_bytes(&self.road)>=8*1024*1024{
                ensure!(self.road_parts.len()<9,"Source road family part count");
                let grow=(self.road_parts.len()+1).checked_mul(std::mem::size_of::<Mesh>()).context("Source road family header growth")?;
                let held=crate::streaming::checked_bytes([self.road_parts_bytes(),crate::pavement_laying::mesh_bytes(&self.road),crate::pavement_laying::mesh_bytes(&self.terrain),crate::pavement_laying::mesh_bytes(&self.kerb),grow])?;
                if !matches!(picture, GroundPicture::Quality { .. }) {
                    ensure!(held <= RENDER_APPEND_BYTES, "Source road family raw64MiB growth");
                }
                let _ = picture.remaining(fixed.checked_add(held).and_then(|n|n.checked_add(extra)).context("Source road family whole growth")?)?;
                self.road_parts.try_reserve_exact(1)?;
                self.road_parts.push(std::mem::take(&mut self.road));
    }
    Ok(())
 }
 pub(super) fn clip_work(&self)->u64{self.work.checked_sub(self.witness_work).expect("witness work belongs to total ground work")}
 pub(super) fn road_parts_bytes(&self)->usize{self.road_parts.capacity()*std::mem::size_of::<Mesh>()+self.road_parts.iter().map(crate::pavement_laying::mesh_bytes).sum::<usize>()}
 pub(super) fn kerb_and_parts_bytes(&self)->usize{crate::pavement_laying::mesh_bytes(&self.kerb)+self.road_parts_bytes()}
}
impl World {
    // Level-zero road grade and the walk under the bridge belong to the
    // CPU surface. Keep their order, side labels and datum identical for
    // terrain, clipped roads and point queries, at every graphics setting.
    pub(super) fn ground_profile(&self, point: [f64; 2], side: Option<u8>, raw: impl Fn() -> f64) -> f64 {
        let reference = self.index.reference();
        let parts = &self.tiles[0].metadata.magistrala;
        let h = if parts.is_empty() { raw() } else {
            self.grades.sample(parts, raw, point, 0, side, reference)
        };
        self.after_grade(point, side, h)
    }

    // The clipped road and terrain faces at a street-running tram
    // landing must meet the same profile as the rails and point probes.
    // Leave ordinary TIN planes and other bridge types alone.
    pub(super) fn tin_profile(&self, point: [f64; 2], label: u8, h: f64) -> f64 {
        let z = self.ground_profile(point, Some(label), || h);
        if label == 0 && self.tram_parts.near_ramp(&[point]) {
            self.landing_base(point[0], point[1], Some(label), z)
        } else {
            z
        }
    }

    /// Source heightSampler clamps its genuine retained lattice at the tile
    /// edge, including authored wall/kerb offsets outside that edge. Never use
    /// raw_ground_on's legacy outside-world zero for a captured source face.
    pub(super) fn capture_base_on(&self, x: f64, y: f64, side: Option<u8>) -> f64 {
        self.capture_surface::<false>(x, y, side)
    }
    fn capture_surface<const UPPER: bool>(&self, x: f64, y: f64, side: Option<u8>) -> f64 {
        let tile = &self.tiles[0];
        let h = self.ground_profile([x, y], side, || self.surveyed(x, y, side, || {
            if let Some(tin)=&self.tin
                && let Some(height)=tin.sample_surface::<UPPER>(x,y,side,self.index.reference()) {
                return height;
            }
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
        }));
        self.landing_base(x,y,side,h)
    }
    pub(crate) fn capture_height(&self, x: f64, y: f64) -> f64 {
        self.capture_rail_height::<false>(x, y)
    }
    pub(crate) fn capture_rail_height<const UPPER: bool>(&self, x: f64, y: f64) -> f64 {
        self.capture_surface::<UPPER>(x, y, None)
            - self
                .kerbs
                .as_ref()
                .map_or(0., |k| k.drop_at(x, y).unwrap_or(f64::NAN))
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn source_ground_mode(&self,mut c:Option<&mut Collector<'_>>,k:&kerbs::Prepared,stairs:&[[[f64;3];3]],cut:&mut Option<crate::terrain_cut::Index>,cancel:Option<&dyn Fn()->bool>,picture:GroundPicture,profile:crate::ground_work::Profile,witness_enabled:bool,placement_queries:bool)->Result<Ground>{
        let work_limit=profile.limit();
        let cancelled = || cancel.is_some_and(|f| f());
        let quality=matches!(picture,GroundPicture::Quality{..});
        // Cover the complete pre-conform position stream alongside the kernel.
        // Both physical paths need the original lattice stations. Display
        // refinement collects its own positions below, never for contacts.
        // A private support World keeps the actual height samplers, roads,
        // kerbs and occupancy. With no collector, picture or wall faces
        // there is no consumer of triangulation or lattice wall cuts.
        let queries_only = placement_queries && c.is_none() && matches!(picture, GroundPicture::None { .. }) && !witness_enabled;
        let lattice=!queries_only && !quality && cut.is_some();
        let corners=if lattice {3*TRIANGLES}else if quality && self.water_has_labels(){131_072}else{0};
        let picture=picture.remaining(corners*16)?;
        if lattice && let Some(index)=cut.as_mut(){
            let mut base=crate::terrain_cut::BaseCuts::default();
            base.reserve(corners)?;
            index.collecting=Some(base);
        }
        // Opt-in cold producer diagnostics: existing metered work only, no
        // retained state, geometry change or extra query/triangle traversal.
        #[cfg(not(target_arch="wasm32"))]
        let work_diagnostics=std::env::var_os("SOP_SOURCE_GROUND_WORK").is_some();
        #[cfg(target_arch="wasm32")]
        let work_diagnostics=false;
        #[cfg(test)] eprintln!("ground actual phase tile=({},{}),render_quality={quality}",self.tiles[0].metadata.i,self.tiles[0].metadata.j);
        ensure!(!quality||c.is_none(),"render batch cannot emit physical triangles");
        let mut grade_cache=None;
        let mut work = 0u64;
        let tile = &self.tiles[0].metadata;
        // Source ground.layers order. A nonempty unimplemented family is an
        // explicit refusal, never a silently absent physical surface.
        const ORDER: [&str; 14] = [
            "parking",
            "dirt",
            "path",
            "pavement_asphalt",
            "pavement",
            "raised_grass",
            "raised_gravel",
            "sett",
            "road",
            "bridge",
            "trambed",
            "bed_sett",
            "bed_grass",
            "bed_gravel",
        ];
        ensure!(
            tile.roads.iter().all(|(name, p)| p.is_empty()
                || ORDER[1..].contains(&name.as_str())),
            "R1 unimplemented road family"
        );
        if queries_only {
            ensure!(!cancelled(), "support ground cancelled");
            return Ok(Ground::default());
        }
        // Source builtGround without level grids draws A.bridge then R.bridge
        // on its actual draped ground. With levels, the lower layer excludes
        // both: the physical deck belongs to the separate declared slab.
        let legacy_bridges = self.levels.is_empty();
        let mut ordered = Vec::new();
        ordered.try_reserve_exact(
            tile.roads.values().map(Vec::len).sum::<usize>()
                + tile.areas.get("parking").map_or(0, Vec::len)
                + if legacy_bridges { tile.areas.get("bridge").map_or(0, Vec::len) } else { 0 },
        )?;
        for name in ORDER {
            if name == "bridge" {
                if legacy_bridges {
                    for ps in [tile.areas.get(name), tile.roads.get(name)].into_iter().flatten() {
                        for p in ps { ordered.push((name, p)); }
                    }
                }
                continue;
            }
            let ps = if name == "parking" {
                tile.areas.get(name)
            } else {
                tile.roads.get(name)
            };
            for p in ps.into_iter().flatten() {
                // The survey labels what lies on a single bed. The later
                // pieces subtract from the asphalt before contact capture.
                let layer=if name=="trambed"&&tile.roads.contains_key("bed_gravel"){"bed_asphalt"}else{name};
                ordered.push((layer, p));
            }
        }
        ensure!(ordered.len() <= 4096, "R1 ground polygon count");
        let coordinates=!matches!(picture,GroundPicture::None{..});
        let raised = k.raster.is_some() && !k.lines.is_empty();
        let mut top_coordinates=Vec::new();
        let mut top_features=Vec::new();
        if coordinates && !raised {
            let _ = picture.remaining(kerb_render::BYTES + if witness_enabled { 4096*4 } else { 0 })?;
            if witness_enabled {
                top_features.try_reserve_exact(4096)?;
                ensure!(top_features.capacity()<=4096,"kerb original feature capacity");
            }
            top_coordinates.try_reserve_exact(4096)?;
            ensure!(top_coordinates.capacity()<=4096,"kerb original coordinate capacity");
        }
        let mut tops = Vec::new();
        let mut render_work=0u64;
        // raisedKerbs offsets the *sampled* line. Offsetting before splitting
        // changes the normals at bends and can cut away terrain outside the
        // actual stone (Nerudova ride, rail receiver 47_67). Prepare once and
        // publish in the original order after terrain and roads.
        let stones = if raised {
            let scratch = picture.remaining(ordered.capacity()*std::mem::size_of::<(&str,&Polygon)>())?;
            let faces = ground_render::prepare_stones(
                self, k, scratch, &mut grade_cache, cancel, &mut render_work, work_limit,
            )?;
            if !quality { grade_cache = None; }
            faces
        } else {
            k.top_with_feature(coordinates && witness_enabled, |t, uv, feature| {
                if tops.len() >= 4096 {
                    return Err(kerbs::Error::Limit);
                }
                push(&mut tops, t.map(|p| [p[0], p[1], 0.])).map_err(|_| kerbs::Error::Limit)?;
                if coordinates { top_coordinates.push(uv); }
                if coordinates && witness_enabled { top_features.push(feature); }
                Ok(())
            })?;
            Vec::new()
        };
        let picture = picture.remaining(stones.capacity() * std::mem::size_of::<ground_render::Face>())?;
        let upper_limit=match profile{
            crate::ground_work::Profile::Shared=>4096,
            #[cfg(not(target_arch="wasm32"))]
            crate::ground_work::Profile::NativeFullCityCache49=>8192,
        };
        ensure!(stairs.len()<=4096&&tops.len()<=4096,"R1 upper contributor limit");
        let mut upper = Vec::new();
        for &t in stairs.iter().chain(&tops) {
            ensure!(upper.len() < upper_limit, "R1 upper footprint limit; stairs={},kerbs={},limit={upper_limit}",stairs.len(),tops.len());
            push(&mut upper, t)?;
        }
        for face in stones.iter().filter(|face|face.cap) {
            ensure!(upper.len()<upper_limit,"R1 sampled kerb footprint limit");
            push(&mut upper,face.t.map(|p|[p[0],p[1],0.]))?;
        }
        // Only immutable contributor polygons/upper triangles are cached. The
        // bounds of each freshly draped input stay below, per surface. Default
        // uses the same conservative cache as physical-only/quality traversal.
        let cached_bounds={
            let bytes=ground_render::Bounds::bytes(ordered.len(),upper.len(),profile)?;let _=picture.remaining(bytes)?;
            let cache=ground_render::Bounds::prepare(ordered.iter().map(|(_,p)|*p),&upper,work_limit-work,cancel,profile)?;
            work=work.checked_add(cache.work).context("ground immutable bounds preparation work")?;Some(cache)
        };
        let (mut terrain_mask, scans) = coverage_prepared(
            ordered.iter().enumerate().map(|(i,(_,p))|(*p,cached_bounds.as_ref().map(|b|b.polys[i]))),
            &upper,cached_bounds.as_ref().map(|b|b.extra.as_slice()),cancel,work_limit-work,None,profile,
        )
        .context("R1 terrain coverage")?;
        let terrain_prepare_work=terrain_mask.work();
        // Real source input-growth bound + one existing8MiB mask, paid beside
        // current output meshes before any optional refinement allocation.
        let fixed=crate::streaming::checked_bytes([top_features.capacity()*std::mem::size_of::<u32>(),cached_bounds.as_ref().map_or(0,|b|b.retained_bytes()),(if quality{3}else{2})*TRIANGLES*72,if quality{(self.tiles[0].metadata.magistrala.len()+usize::from(self.underpass.is_some()))*32+std::mem::size_of::<Vec<[f64;4]>>()}else{0},if coordinates{kerb_render::BYTES}else{0},8*1024*1024,tops.capacity()*72,upper.capacity()*72,ordered.capacity()*std::mem::size_of::<(&str,&Polygon)>()])?;
        let mut witness=crate::physics_source::render_ground::Builder::new(work_limit,if self.tin.is_some(){Provenance::TerrainTin}else{Provenance::TerrainLattice},witness_enabled);
        if coordinates&&witness_enabled{witness.feature_input_work((3*k.lines.len()+k.lines.iter().map(|l|l.points.len().saturating_sub(1)).sum::<usize>()) as u64,cancel)?;}
        let terrain_picture=picture.remaining(fixed)?;
        let mut input = Vec::new();
        let lower = |t: &mut [[f64;3];3]| -> Result<()> {
            if let Some(r) = &k.raster && (!r.lowered.is_empty() || k.has_crossings()) {
                for p in t {
                    p[2] -= k.crossing_drop(p[0],p[1]).map_err(|_|anyhow::anyhow!("crossing ramp"))?;
                }
            }
            Ok(())
        };
        let surfaces = k.raster.as_ref().zip(tile.roads.get("road")).zip(tile.roads.get("sett"));
        let join = |t: &mut [[f64; 3]; 3], work: &mut u64| -> Result<()> {
            if let Some(((r, road), sett)) = surfaces {
                join_road_surfaces(self, r, road, sett, t, work, work_limit)?;
            }
            Ok(())
        };
        let mut terrain_source=|mut t: [[f64;3];3]| {
            if !quality && !k.has_crossings() { lower(&mut t)?; }
            ensure!(!cancelled(), "R1 lattice cancelled");
            push(&mut input, t)
        };
        if matches!(picture,GroundPicture::Quality{..}) {
            let b=self.bounds;
            terrain_picture.surface(self,[[b[0],b[1]],[b[2],b[1]],[b[0],b[3]]],0.,cut,cancel,work_limit,&mut render_work,&mut terrain_source)?;
            terrain_picture.surface(self,[[b[2],b[1]],[b[2],b[3]],[b[0],b[3]]],0.,cut,cancel,work_limit,&mut render_work,&mut terrain_source)?;
        } else if let Some(tin)=&self.tin {
            tin.terrain_source(self.index.reference(),
                &|point, label, h| self.tin_profile(point, label, h), &mut terrain_source)?;
        } else {self.lattice_source(cut,&mut terrain_source)?;}
        let provenance=if self.tin.is_some(){Provenance::TerrainTin}else{Provenance::TerrainLattice};
        let mut out = Ground {
            wall_cuts:cut.as_mut().and_then(|i|i.collecting.take()).unwrap_or_default(),
            witness:None,
            witness_work:0,
            work:0,mask_work:0,refine_work:0,
            terrain: Mesh::default(),
            road: Mesh::default(),road_parts:Vec::new(),
            kerb: Mesh::default(),
        };
        let mut seeds=Vec::new();
        terrain_mask
            .clip_source_cancellable_work(&input, cancel, work_diagnostics, |mut t| {
                // The cut, not the coarse input triangle, owns the vertices
                // that meet the road at the edges of a tram crossing.
                if !quality && k.has_crossings() { lower(&mut t)?; }
                if !quality { join(&mut t, &mut work)?; }
                if let Some(c)=c.as_deref_mut(){c.triangle(Kind::Terrain, provenance, 0, Role::Solid, t)?;}
                if quality{push(&mut seeds,t)}else{terrain_picture.render_witness(profile,
                    &mut out.terrain,t,[crate::linear(145), crate::linear(158), crate::linear(122)],true,Kind::Terrain,&mut witness,terrain_picture.bytes(),0,cancel)}
            })
            .context("R1 terrain subtraction")?;
        if let Some(c)=c.as_deref_mut(){c.complete(Kind::Terrain)?;}
        if work_diagnostics{eprintln!("Source ground work tile=({},{}),surface=terrain,input={},scans={scans},prepare={terrain_prepare_work},query={},clip_other={},mask_peak={},prior={work}",self.tiles[0].metadata.i,self.tiles[0].metadata.j,input.len(),terrain_mask.source_query_work(),terrain_mask.work()-terrain_prepare_work-terrain_mask.source_query_work(),terrain_mask.peak_bytes());}
        work += scans + terrain_mask.work();
        drop(terrain_mask);
        drop(input);
        terrain_picture.kernel_budget(profile,witness.bytes(),0)?.finish_attributed(self,&seeds,&mut grade_cache,None,None,Some(&mut out.wall_cuts),Some(k),cancel,work_limit,&mut render_work,&mut|mut t,_,held|{lower(&mut t)?;join(&mut t,&mut work)?;terrain_picture.render_witness(profile,&mut out.terrain,t,[crate::linear(145),crate::linear(158),crate::linear(122)],true,Kind::Terrain,&mut witness,terrain_picture.bytes(),held,cancel)})?;
        drop(seeds);
        let mut street=ground_render::Street::default();
        // Keep the existing bank mask partition on quays. It supplies
        // additional stations for the upper walk above the river wall.
        let bank = tile.terraces.as_ref().is_some_and(|sides|
            sides.iter().any(|side| side.label == 1 && !side.polys.is_empty()));
        let mut sett_index = 0;
        for (i, (name, p)) in ordered.iter().enumerate() {
            let lay = if *name == "sett" {
                let frame = tile.sett_lay(sett_index);
                sett_index += 1;
                frame
            } else { None };
            let joined=quality && matches!(*name,"sett"|"road");
            // Native keeps complete Source material families together. This
            // preserves one layingAngles topology across every pavement/sett
            // family while preventing previous families from filling its16MiB
            // raw display Mesh. All parts stay real paid siblings until stage.
            let native=profile!=crate::ground_work::Profile::Shared;
            if native&&i>0&&ordered[i-1].0!=*name&&!(joined&&ordered[i-1].0=="sett"){
                out.split_road(picture,fixed,witness.bytes())?;
            }
            let raw=crate::streaming::checked_bytes([crate::pavement_laying::mesh_bytes(&out.terrain),crate::pavement_laying::mesh_bytes(&out.kerb),out.road_parts_bytes()])?;
            let others=crate::streaming::checked_bytes([fixed,raw,street.bytes()])?;
            let _=picture.remaining(others.checked_add(witness.bytes()).context("road witness actual phase")?)?;
            let road_phase=picture.remaining(others)?;
            let road_picture = road_phase.component(profile, raw)?;
            let raw_road=crate::pavement_laying::mesh_bytes(&out.road);
            let surface_picture=road_picture.remaining(raw_road)?.capped(road_phase.bytes().checked_sub(raw_road.checked_add(witness.bytes()).context("road witness seed siblings")?).context("road witness seed phase")?);
            let mut input = Vec::new();
            polygon(p, &mut |mut t| {
                // ground.ts polygons sends the original ears to finish. A
                // separate flat subdivision before masking doubles refinement
                // on long, narrow triangles along roads and terraces.
                // Keep the physical drape and raised kerb inputs independent.
                if quality && (!bank || *name == "pavement_asphalt") {
                    ensure!(!cancelled(), "ground polygon cancelled");
                    if super::cross(t[0],t[1],t[2]) < 0. { t.swap(1,2); }
                    return push(&mut input, t.map(|[x,y]| [x,y,0.]));
                }
                surface_picture.surface(self,t,0.,cut,cancel,work_limit,&mut render_work,&mut |mut t| {
                    ensure!(!cancelled(), "R1 road capture cancelled");
                    if !quality && matches!(*name, "parking" | "sett" | "road" | "trambed" | "bed_sett" | "bed_grass" | "bed_gravel" | "bed_asphalt") {
                        for p in &mut t {
                            p[2] -= k
                                .raster
                                .as_ref()
                                .map_or(Ok(0.), |r| r.street_depth(p[0], p[1]))
                                .map_err(|_| anyhow::anyhow!("R1 street depth query"))?
                                * crate::kerb_height::KERB_HEIGHT;
                        }
                    } else if !quality { lower(&mut t)?; }
                    push(&mut input, t)
                })
            })?;
            let mut bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for p in input.iter().flatten() {
                work += 8;
                ensure!(work <= work_limit, "R1 road input bounds work");
                bounds = [
                    bounds[0].min(p[0]),
                    bounds[1].min(p[1]),
                    bounds[2].max(p[0]),
                    bounds[3].max(p[1]),
                ];
            }
            let (mut mask, scans) = coverage_prepared(
                ordered[i+1..].iter().enumerate().map(|(offset,(_,p))|(*p,cached_bounds.as_ref().map(|b|b.polys[i+1+offset]))),
                &upper,cached_bounds.as_ref().map(|b|b.extra.as_slice()),cancel,work_limit-work,Some(bounds),profile,
            )
            .with_context(|| format!("R1 {name} coverage {i}; prior work={work}"))?;
            let prepare_work=mask.work();
            let color = match *name {
                "road"|"bed_asphalt" => [122,121,122].map(crate::linear),
                "sett"|"bed_sett" => [128,123,118].map(crate::linear),
                "pavement" => [0.43,0.42,0.39],
                "pavement_asphalt" => [146,144,140].map(crate::linear),
                "parking"=>[128,127,125].map(crate::linear),
                "bridge"=>[109,108,106].map(crate::linear),
                _ => crate::land_use::road_finish(name).map_or([0.30, 0.29, 0.26],|(_,color)|color),
            };
            let render_first = out.road.vertices.len();let mut seeds=Vec::new();
            mask.clip_source_cancellable_work(&input, cancel, work_diagnostics, |t| {
                if let Some(c)=c.as_deref_mut(){c.triangle(Kind::Road, Provenance::RoadDrape, 0, Role::Solid, t)
                    .with_context(|| format!("R1 actual road {name} polygon {i}"))?;}
                if quality{push(&mut seeds,t)}else{road_picture.render_witness(profile,&mut out.road,t,color,true,Kind::Road,&mut witness,road_phase.bytes(),0,cancel)}
            })
            .with_context(|| format!("R1 {name} subtraction {i}; prior work={work}, scans={scans}, mask work={}, mask peak={} /8MiB",mask.work(),mask.peak_bytes()))?;
            if work_diagnostics{eprintln!("Source ground work tile=({},{}),surface={name},ordinal={i},input={},scans={scans},prepare={prepare_work},query={},clip_other={},mask_peak={},prior={work}",self.tiles[0].metadata.i,self.tiles[0].metadata.j,input.len(),mask.source_query_work(),mask.work()-prepare_work-mask.source_query_work(),mask.peak_bytes());}
            let mask_work=mask.work();drop(mask);drop(input);
            if joined {
                street.lay = lay;
                road_phase.kernel_budget(profile,witness.bytes(),raw_road)?
                    .finish_attributed(self,&seeds,&mut grade_cache,None,Some((&mut street,*name=="sett")),None,None,cancel,work_limit,&mut render_work,&mut|_,_,_|anyhow::bail!("unexpected street batch emission"))?;
                work+=scans+mask_work;
                if ordered.get(i+1).is_some_and(|(next,_)|matches!(*next,"sett"|"road")){continue;}
                drop(seeds);
                let mut family=None;
                let mut phase=picture.remaining(fixed+raw+street.bytes())?;
                let mut display = phase.component(profile, raw)?;
                let free=phase.bytes().checked_sub(witness.bytes()+crate::pavement_laying::mesh_bytes(&out.road)).context("street seam workspace")?;
                street.finish(free,work_limit,&mut render_work,cancel,|sett,lay,mut t,scratch|{
                    if family!=Some(sett){
                        if native&&family.is_some(){
                            out.split_road(picture,fixed,witness.bytes()+street.bytes()+scratch)?;
                            let raw=crate::pavement_laying::mesh_bytes(&out.terrain)+crate::pavement_laying::mesh_bytes(&out.kerb)+out.road_parts_bytes();
                            phase=picture.remaining(fixed+raw+street.bytes())?;
                            display = phase.component(profile, raw)?;
                        }
                        family=Some(sett);
                        let first=out.road.vertices.len();
                        out.road.materials.try_reserve(1)?;
                        out.road.materials.push(crate::MaterialRange{vertices:first..first,family:if sett{crate::MaterialFamily::Setts}else{crate::MaterialFamily::Asphalt}});
                    }
                    for p in &mut t{p[2]-=k.raster.as_ref().map_or(Ok(0.),|r|r.street_depth(p[0],p[1])).map_err(|_|anyhow::anyhow!("R1 street depth query"))?*crate::kerb_height::KERB_HEIGHT;}
                    let color=if sett{[128,123,118]}else{[122,121,122]}.map(crate::linear);
                    let start = out.road.vertices.len();
                    display.render_witness(profile,&mut out.road,t,color,true,Kind::Road,&mut witness,phase.bytes(),scratch,cancel)?;
                    crate::pavement_laying::stamp(&mut out.road.vertices[start..], lay);
                    out.road.materials.last_mut().context("street range")?.vertices.end=out.road.vertices.len();
                    Ok(())
                })?;
                street=ground_render::Street::default();
                continue;
            }
            let gaps = (k.has_crossings() && !matches!(*name,"parking"|"sett"|"road"|"trambed"|"bed_sett"|"bed_grass"|"bed_gravel"|"bed_asphalt")).then_some(k);
            road_phase.kernel_budget(profile,witness.bytes(),raw_road)?.finish(self,gaps,&seeds,&mut grade_cache,cancel,work_limit,&mut render_work,&mut|mut t,held|{
                if matches!(*name,"parking"|"sett"|"road"|"trambed"|"bed_sett"|"bed_grass"|"bed_gravel"|"bed_asphalt"){for p in &mut t{p[2]-=k.raster.as_ref().map_or(Ok(0.),|r|r.street_depth(p[0],p[1])).map_err(|_|anyhow::anyhow!("R1 street depth query"))?*crate::kerb_height::KERB_HEIGHT;}} else { lower(&mut t)?; }
                road_picture.render_witness(profile,&mut out.road,t,color,true,Kind::Road,&mut witness,road_phase.bytes(),held,cancel)
            })?;
            crate::pavement_laying::stamp(&mut out.road.vertices[render_first..], lay);
            if (crate::land_use::road_finish(name).is_some()||matches!(*name,"road"|"pavement"|"pavement_asphalt"|"sett"|"bed_sett"|"bed_asphalt"|"parking"|"bridge")) && out.road.vertices.len() > render_first {
                out.road.materials.try_reserve(1)?;
                out.road.materials.push(crate::MaterialRange {vertices:render_first..out.road.vertices.len(),family:crate::land_use::road_finish(name).map_or(match *name {"bridge"=>crate::MaterialFamily::LegacyBridge,"pavement"=>crate::MaterialFamily::Pavement,"sett"|"bed_sett"=>crate::MaterialFamily::Setts,_=>crate::MaterialFamily::Asphalt},|(family,_)|family)});
            }
            work += scans + mask_work;
        }
        if let Some(c)=c.as_deref_mut(){c.complete(Kind::Road)?;}
        let kerb_raw=crate::streaming::checked_bytes([crate::pavement_laying::mesh_bytes(&out.terrain),crate::pavement_laying::mesh_bytes(&out.road),out.road_parts_bytes()])?;
        let kerb_phase=picture.remaining(crate::streaming::checked_bytes([fixed,kerb_raw])?)?;
        let kerb_picture = kerb_phase.component(profile, kerb_raw)?;
        let raw_kerb=crate::pavement_laying::mesh_bytes(&out.kerb);
        let surface_picture=kerb_picture.remaining(raw_kerb)?.capped(kerb_phase.bytes().checked_sub(raw_kerb.checked_add(witness.bytes()).context("kerb witness seed siblings")?).context("kerb witness seed phase")?);
        let (mut stair_mask, scans) = coverage_prepared(std::iter::empty(),stairs,None,cancel,work_limit-work,None,profile)?;
        let granite = [crate::linear(154), crate::linear(152), crate::linear(147)];
        if raised {
            let held=grade_cache.as_ref().map_or(0,|v|v.capacity()*32);
            for face in stones {
                let mut publish=|t:[[f64;3];3]|->Result<()>{
                    if let Some(c)=c.as_deref_mut(){c.triangle(Kind::Kerb,Provenance::Kerb,0,Role::Solid,t)?;}
                    witness.set_feature(if witness_enabled{face.feature}else{0});
                    kerb_picture.render_witness(profile,&mut out.kerb,t,granite,face.cap,Kind::Kerb,&mut witness,kerb_phase.bytes(),held,cancel)?;
                    if coordinates{
                        for (i,v) in out.kerb.vertices.iter_mut().rev().take(3).enumerate(){
                            let j=2-i;
                            let uv=if face.cap&&t!=face.t{
                                [kerb_render::along(face.t,face.uv.map(|p|p[0]),t[j])?,kerb_render::along(face.t,face.uv.map(|p|p[1]),t[j])?]
                            }else{face.uv[j]};
                            v.normal=face.normal;
                            v.uv=uv.map(|u|u as f32);
                            ensure!(v.uv.iter().all(|u|u.is_finite()),"raised kerb coordinate");
                        }
                    }
                    Ok(())
                };
                if face.cap && !stairs.is_empty(){
                    stair_mask.clip_source_with_origin(&[face.t],cancel,|_,t|publish(t))
                }else{publish(face.t)}?;
            }
            work+=scans+stair_mask.work();
        }else{
        let mut input = Vec::new();let mut origins=Vec::new();
        for (origin,&t) in tops.iter().enumerate() {
            surface_picture.surface(self,t.map(|p| [p[0], p[1]]),0.,cut,cancel,work_limit,&mut render_work,&mut |t| {
                push(&mut input, t)?;
                if coordinates{kerb_render::origin_push(&mut origins,origin)?;}
                Ok(())
            })?;
        }

        let mut seeds=Vec::new();let mut seed_origins=Vec::new();
        stair_mask.clip_source_with_origin(&input, cancel, |ordinal,t| {
            if let Some(c)=c.as_deref_mut(){c.triangle(Kind::Kerb, Provenance::Kerb, 0, Role::Solid, t)?;}
            if quality{push(&mut seeds,t)?;kerb_render::origin_push(&mut seed_origins,usize::from(origins[ordinal]))?;}
            else{witness.set_feature(if witness_enabled&&coordinates{top_features[usize::from(origins[ordinal])]}else{0});kerb_picture.render_witness(profile,&mut out.kerb,t,granite,true,Kind::Kerb,&mut witness,kerb_phase.bytes(),0,cancel)?;
                if coordinates{let origin=usize::from(origins[ordinal]);let uv=t.map(|p|kerb_render::along(tops[origin],top_coordinates[origin],p));
                    for(v,u)in out.kerb.vertices.iter_mut().rev().take(3).zip(uv.into_iter().rev()){v.uv=[u? as f32,0.];}
                    render_work=render_work.checked_add(3*32).context("kerb along work")?;}}
            Ok(())
        })?;
        work += scans + stair_mask.work();drop(stair_mask);drop(input);
        witness.set_feature(0); // Discrete quality lineage is not inferred from refined geometry.
        kerb_phase.kernel_budget(profile,witness.bytes(),raw_kerb)?.finish_with_extra(self,&seeds,&mut grade_cache,&|ordinal,p|{let origin=usize::from(seed_origins[ordinal]);kerb_render::along(tops[origin],top_coordinates[origin],p)},cancel,work_limit,&mut render_work,&mut|t,uv,held|{kerb_picture.render_witness(profile,&mut out.kerb,t,granite,true,Kind::Kerb,&mut witness,kerb_phase.bytes(),held,cancel)?;for(v,u)in out.kerb.vertices.iter_mut().rev().take(3).zip(uv.into_iter().rev()){ensure!((u as f32).is_finite(),"kerb final Source coordinate");v.uv=[u as f32,0.];}Ok(())})?;drop(seeds);drop(seed_origins);
        ensure!(work <= work_limit, "R1 aggregate ground work");
        // Authored two-sided vertical faces are retained, not welded or moved.
        k.faces_with_feature(
            coordinates&&witness_enabled,
            |x, y| {
                if cancelled() {
                    Err(kerbs::Error::Cancelled)
                } else {
                    Ok(self.capture_base_on(x, y, None))
                }
            },
            |t, n,uv,feature| {
                if let Some(c)=c.as_deref_mut(){c.triangle(Kind::Kerb, Provenance::Kerb, 0, Role::Solid, t)
                    .map_err(|_| kerbs::Error::Limit)?;}
                witness.set_feature(feature);
                kerb_picture.render_witness(profile,&mut out.kerb,t,granite,false,Kind::Kerb,&mut witness,kerb_phase.bytes(),0,cancel).map_err(|_|kerbs::Error::Limit)?;
                if coordinates{for (v,u) in out.kerb.vertices.iter_mut().rev().take(3).zip(uv.into_iter().rev()) {
                    if !(u as f32).is_finite(){return Err(kerbs::Error::Invalid);}
                    v.normal = [n[0] as f32, n[2] as f32, -(n[1] as f32)];v.uv=[u as f32,0.];
                }}
                Ok(())
            },
        )?;
        }
        if let Some(c)=c{c.complete(Kind::Kerb)?;}
        if work_diagnostics && quality {
            eprintln!("Source ground display raw={kerb_raw} kerb={} road_parts={} available={}", crate::pavement_laying::mesh_bytes(&out.kerb),out.road_parts.len(),picture.bytes()-fixed);
        }
        out.mask_work=work;out.refine_work=render_work;
        if !out.kerb.vertices.is_empty(){out.kerb.materials.try_reserve_exact(1)?;out.kerb.materials.push(crate::MaterialRange{vertices:0..out.kerb.vertices.len(),family:crate::MaterialFamily::KerbStone});}
        let mut witness_work=witness.work();
        if coordinates&&witness_enabled{let raw=crate::streaming::checked_bytes([crate::pavement_laying::mesh_bytes(&out.terrain),crate::pavement_laying::mesh_bytes(&out.road),out.road_parts_bytes(),crate::pavement_laying::mesh_bytes(&out.kerb)])?;let (sealed,work)=witness.finish(picture.bytes().checked_sub(raw.checked_add(fixed).context("render ground witness final siblings")?).context("render ground witness final overlap")?,cancel)?;out.witness=Some(sealed);witness_work=work;}
        out.witness_work=witness_work;
        out.work=work.checked_add(render_work).and_then(|n|n.checked_add(witness_work)).context("ground combined render work overflow")?;
        let aggregate = profile.aggregate(quality, false);
        ensure!(render_work <= work_limit && out.work <= aggregate,
            "ground combined render work limit: mask={work}, refine={render_work}, witness={witness_work}, total={}, limit={aggregate}", out.work);
        Ok(out)
    }
}

#[cfg(test)]
mod coverage_tests {
    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn wilsonova_station_roofs_and_shells() -> Result<()> {
        use crate::models::station_stairwells::{FRAME,PANE};
        let files = Files(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let id = crate::streaming::TileId(60,62);
        let tile = ready(TileBytes::fetch(&files,&index,id))?.with_source_ground()
            .with_static_tram_request(crate::static_tram::Request::Requested)
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_spacing(crate::ground_quality::Spacing{fine:2.,flat:8.})?
            .build_r1(index.clone(),Some(sources),None,||false)?;
        let ir=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("missing R1")?;
        let w=&tile.world;
        let stairs=crate::models::station_stairwells::prepare(w,64*1024*1024,None)?.context("station model")?;
        let glass=&stairs.glass.vertices;
        let steel=&stairs.frame.vertices;
        assert_eq!(steel.len(),4*FRAME);
        // Real stationStairwells.ts / THREE toNonIndexed, using these four
        // live ground samples in building order. Includes every Float32 normal.
        let digest=|vertices:&[crate::Vertex],k:usize|crate::asset_hash::sha256(
            &vertices.iter().flat_map(|v|[v.position,v.normal,v.color][k]).flat_map(f32::to_le_bytes).collect::<Vec<_>>());
        assert_eq!(digest(steel, 0), [223,209,205,190,33,122,238,197,168,246,225,86,241,17,155,183,2,251,206,68,139,85,180,33,207,107,83,45,26,110,16,75]);
        assert_eq!(digest(steel, 1), [159,95,229,244,13,159,64,137,7,116,71,251,239,226,217,230,98,23,58,225,167,94,174,201,185,80,170,76,238,117,251,9]);
        assert_eq!(digest(steel, 2), [157,12,90,69,95,112,243,206,243,240,110,115,155,212,39,94,74,253,112,89,176,162,121,20,23,50,221,112,140,236,178,119]);
        assert_eq!(digest(glass, 0), [164,168,30,75,102,33,37,21,15,151,154,54,127,204,212,61,221,222,99,103,35,208,30,124,70,126,146,112,230,89,213,251]);
        assert_eq!(digest(glass, 1), [15,246,199,15,20,196,107,171,118,135,103,248,194,11,133,238,160,114,231,119,117,127,178,68,179,155,68,28,108,147,17,244]);
        assert_eq!(glass.len(),4*PANE);
        assert_eq!(tile.chunks.iter().filter(|c|c.role==crate::render_roles::Role::StationGlass&&c.double_sided).map(|c|c.indices.len()).sum::<usize>(),glass.len());
        assert_eq!(ir.layers().iter().filter(|l|l.provenance()==crate::physics_source::Provenance::StationGlass).map(|l|l.triangles().len()).sum::<usize>(),glass.len()/3);
        for drum in glass.chunks_exact(PANE){
            let [x,h,z]=drum.iter().max_by(|a,b|a.position[1].total_cmp(&b.position[1])).unwrap().position.map(f64::from);
            assert!((h+index.reference()-220.345).abs()<0.0001);
            assert!((w.roofs.at(x,-z)-h).abs()<0.001);
        }
        Ok(())
    }
    #[test]
    #[cfg(not(target_arch="wasm32"))]
    #[ignore = "requires the deployed beta map via SOP_ACTUAL_PRAHA"]
    fn andel_and_letna_terrain_owners() -> Result<()> {
        let files = Files(std::path::PathBuf::from(std::env::var("SOP_ACTUAL_PRAHA")?));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let bins = Arc::new(crate::native_bins::Catalogue::decode(index.clone(),
            &ready(files.read("street-furniture.json"))?, &ready(files.read("lamps.bin.gz"))?)?);
        let mut failures = Vec::new();
        for (id,capture) in [crate::streaming::TileId(50,61),crate::streaming::TileId(58,68),
            crate::streaming::TileId(60,63)]
            .into_iter().flat_map(|id| [false,true].map(|capture|(id,capture))) {
            let mut input = ready(TileBytes::fetch(&files,&index,id))?
                .with_source_ground()
                .with_static_tram_request(crate::static_tram::Request::Requested)
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_roof_clutter(true)
                .with_standing_request(crate::standing_trees::Request::Requested)
                .with_land_use_request(crate::land_use::Request::Requested)
                .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                .with_ground_relief_request(crate::ground_relief::Request::Requested);
            ready(input.fetch_shell(&files,&index,crate::building_shell::Request::Requested));
            ready(input.fetch_ground_relief(&files,&index));
            ready(input.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false))?;
            let result = if capture {
                input.build_r1(index.clone(),Some(sources.clone()),Some(bins.clone()),||false)
            } else {
                input.with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false))
                    .build_with_sources_and_coverage_and_bins(index.clone(),Some(sources.clone()),&[],Some(bins.clone()),||false)
            };
            match result {
                Ok(tile) => {
                    let paved = tile.world.paved.as_ref().context("missing paving")?;
                    if paved.error.is_some() { failures.push(format!("paving {id:?} capture={capture} {paved:?}")); }
                    if id == crate::streaming::TileId(50,61) {
                        assert!(paved.stats.source_triangles > 262144/3);
                        assert!(paved.stats.triangles > 0);
                        assert!(paved.stats.work >= 36 * paved.stats.source_triangles as u64);
                    }
                    if !matches!(&tile.land_use,Ok(Some(_))) {
                        failures.push(format!("land {id:?} capture={capture} {:?}",tile.land_use.err()));
                    }
                }
                Err(e) => failures.push(format!("ground {id:?} capture={capture} {e:#}")),
            }
        }
        assert!(failures.is_empty(),"{failures:?}");
        Ok(())
    }
    #[test]
    #[cfg(not(target_arch="wasm32"))]
    #[ignore = "requires the deployed beta map via SOP_ACTUAL_PRAHA"]
    fn masarykovo_quay_restore_and_terrain() -> Result<()> {
        let files = Files(std::path::PathBuf::from(std::env::var("SOP_ACTUAL_PRAHA")?));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let bins = Arc::new(crate::native_bins::Catalogue::decode(index.clone(),
            &ready(files.read("street-furniture.json"))?, &ready(files.read("lamps.bin.gz"))?)?);
        let mut original = None;
        for requested in [None, Some(crate::ground_quality::Spacing::default())] {
            let mut input = ready(TileBytes::fetch(&files,&index,crate::streaming::TileId(54,59)))?
                .with_source_ground()
                .with_static_tram_request(crate::static_tram::Request::Requested)
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_roof_clutter(true)
                .with_standing_request(crate::standing_trees::Request::Requested)
                .with_land_use_request(crate::land_use::Request::Requested)
                .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                .with_ground_relief_request(crate::ground_relief::Request::Requested);
            if let Some(spacing) = requested {
                input = input.with_ground_spacing(spacing)?;
            }
            ready(input.fetch_shell(&files,&index,crate::building_shell::Request::Requested));
            ready(input.fetch_ground_relief(&files,&index));
            ready(input.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false))?;
            let tile = input.build_r1(index.clone(),Some(sources.clone()),Some(bins.clone()),||false)?;
            let w = &*tile.world;
            assert_eq!(w.render_spacing, requested);
            let x = -3659.8400000000097;
            let y = 1829.67141149228;
            let cell = |a,b| sop_core::support::untracked_cell(w,a,b).context("missing cell");
            let placed = crate::placement::nearest_walkable(cell,x,y,60.)?;
            // people.ts nearestWalkable requires all four cardinal neighbours.
            // The bare tile misses the north obstruction at this saved position.
            let probes = |a| -> Result<_> {
                Ok([cell(a,y)?,cell(a+1.,y)?,cell(a-1.,y)?,cell(a,y+1.)?,cell(a,y-1.)?])
            };
            assert_eq!(probes(x)?, [0,0,0,255,0]);
            assert_eq!(probes(x+1.)?, [0;5]);
            assert_eq!(placed, [x+1.,y]);
            let ir = tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("missing R1")?;
            let signature = ir.layers().iter().map(|l| {
                let bytes = l.positions().iter().flatten().flat_map(|x|x.to_le_bytes())
                    .chain(l.triangles().iter().flatten().flat_map(|i|i.to_le_bytes())).collect::<Vec<_>>();
                (l.kind(), l.provenance(), l.origin(), crate::asset_hash::sha256(&bytes))
            }).collect::<Vec<_>>();
            if let Some(first) = &original { assert_eq!(first,&signature); }
            else { original = Some(signature); }
            // Street-side points under the two TPV rays through the missing pavement.
            for q in [[-3685.3353477856963,1909.624855199107],[-3684.521112973218,1913.889474611129]] {
                let mut hits = Vec::new();
                for layer in w.render_ground_layers().context("missing ground witness")? {
                    let o = layer.origin();
                    for tri in layer.triangles() {
                        let v = tri.map(|i|layer.positions()[i as usize]);
                        let [a,b,c] = v.map(|p|[p[0]+o[0],p[1]+o[1]]);
                        let det = crate::bounded::cross(a,b,c);
                        if det.abs()<1e-10 { continue; }
                        let weights = [crate::bounded::cross(q,b,c),crate::bounded::cross(a,q,c),crate::bounded::cross(a,b,q)].map(|n|n/det);
                        if weights.iter().all(|n|*n>=-1e-8) {
                            hits.push((layer.kind(),(0..3).map(|k|weights[k]*v[k][2]).sum::<f64>()));
                        }
                    }
                }
                assert_eq!(hits.len(), 1);
                assert_eq!(hits[0].0, Kind::Road);
                assert!((13.6..13.8).contains(&hits[0].1));
                assert!((hits[0].1 - w.ground(q[0],q[1])).abs() < 0.02);
            }
        }
        Ok(())
    }
    #[test]
    #[cfg(not(target_arch="wasm32"))]
    fn stefanik_lower_walk_is_shared_by_live_capture_and_weather() -> Result<()> {
        let files = Files(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let id = crate::streaming::TileId(58,67);
        let tile = ready(TileBytes::fetch(&files,&index,id))?.with_source_ground()
            .with_static_tram_request(crate::static_tram::Request::Requested)
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_ground_spacing(crate::ground_quality::Spacing{fine:2.,flat:8.})?
            .build_r1(index.clone(),Some(sources),None,||false)?;
        let ir=tile.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("missing R1")?;
        assert!(!ir.layers().is_empty());
        let w=tile.world.clone();
        let fit=w.underpass.as_deref().context("missing surveyed walk")?;
        // Intersect genuine ground layers at the surveyed centre lines,
        // ignoring the bridge deck overhead. Never use a height callback as
        // a substitute for the physical triangle actually sent to Rapier.
        let mut lower_crossings=0;
        for s in fit.segments(){
            let q=[s.x+s.dx/2.,s.y+s.dy/2.];
            let mut hits=Vec::new();
            for layer in ir.layers().iter().filter(|l|matches!(l.kind(),Kind::Road|Kind::Terrain|Kind::SurveyedStair|Kind::Kerb)){
                let o=layer.origin();
                for tri in layer.triangles(){
                    let v=tri.map(|i|layer.positions()[i as usize]);
                    let [a,b,c]=v.map(|p|[p[0]+o[0],p[1]+o[1]]);
                    let det=crate::bounded::cross(a,b,c);
                    if det.abs()<1e-10{continue;}
                    let weights=[crate::bounded::cross(q,b,c),crate::bounded::cross(a,q,c),crate::bounded::cross(a,b,q)].map(|n|n/det);
                    if weights.iter().all(|n|*n>=-1e-8){
                        hits.push((layer.kind(),(0..3).map(|k|weights[k]*v[k][2]).sum::<f64>()+index.reference()));
                    }
                }
            }
            eprintln!("bridge walk midpoint {q:?} expected {} raw {} physical {hits:?}",s.z+s.dz/2.,w.raw_ground_on(q[0],q[1],None)+index.reference());
            assert_eq!(hits.len(),1,"one ground owner at {q:?}");
            // These two sidewalk points were carried up to the roadway by
            // the raw TIN. Check separation from the upper stair landings.
            if s.z.max(s.z+s.dz)<=187.15 && w.raw_ground_on(q[0],q[1],None)+index.reference()>191.2 {
                assert_eq!(hits[0].0,Kind::Road);
                assert!((186.7..=187.15).contains(&hits[0].1));
                lower_crossings+=1;
            }
        }
        assert_eq!(lower_crossings,2);
        // map/stairs.ts bridgeStairRails on this file via three.toNonIndexed.
        let rails=crate::bridge_walk::rails::prepare(fit,index.reference(),None)?;
        assert_eq!(rails.vertices.len(),2496);
        let digest=|normal:bool|crate::asset_hash::sha256(&rails.vertices.iter()
            .flat_map(|v|if normal {v.normal} else {v.position}).flat_map(f32::to_le_bytes).collect::<Vec<_>>());
        assert_eq!(digest(false),[53,227,31,9,220,107,221,45,23,156,110,70,1,165,161,158,226,207,39,183,3,164,74,126,26,99,79,57,72,255,191,170]);
        assert_eq!(digest(true),[101,17,73,91,198,205,160,105,145,96,149,17,240,197,48,171,11,202,236,98,16,208,7,35,154,190,64,60,254,27,62,8]);
        assert!(tile.chunks.iter().flat_map(|c|&c.vertices).any(|v|v.position==rails.vertices[0].position && v.color==rails.vertices[0].color));
        drop(tile);
        let edges=w.tiles[0].metadata.walk.iter().map(crate::roads::Street::graph_edge).collect::<Result<Vec<_>>>()?;
        let raw=crate::bridge_walk::compile(&edges,Default::default()).unwrap().unwrap();
        assert_eq!(fit.bounds(), raw.bounds());
        assert_eq!(serde_json::to_vec(fit.segments())?,serde_json::to_vec(raw.segments())?);
        let [x,y]=[-2758.6,3729.49];
        let reference=index.reference();
        let lower=187.-reference;
        let water=w.raw_ground_on(x,y,Some(1));
        eprintln!("Štefánik segments {} raw {} corrected {} water {}",fit.segments().len(),
            w.raw_ground_on(x,y,None)+reference,w.capture_base_on(x,y,None)+reference,water+reference);
        assert_eq!(w.base_ground_on(x,y,None),lower);
        assert_eq!(w.capture_base_on(x,y,None),lower);
        assert_eq!(w.capture_height(x,y),w.ground_on(x,y,None));
        assert_eq!(w.capture_base_on(x,y,Some(1)),water);
        for s in fit.segments(){
            let p=[s.x+s.dx/2.,s.y+s.dy/2.];
            assert_eq!(w.capture_base_on(p[0],p[1],None),w.base_ground_on(p[0],p[1],None));
        }
        let weather=Arc::try_unwrap(w).ok().context("shared tile after release")?.into_weather_projection()?;
        assert!(weather.owns(&index,id));
        assert_eq!(weather.weather_terrain([x,y],false),Some(lower));
        assert_eq!(weather.weather_terrain([x,y],true),Some(water));
        Ok(())
    }
    use super::super::bridge_source_tests::{Files, ready};
    use super::*;
    use crate::{AssetSource, tile_job::TileBytes};
    #[test]
    fn grouped_upper_bounds_keep_tail_touching_faces_and_order() -> Result<()> {
        use crate::ground_work::Profile::Shared;
        let face = |x: f64| [[x, 0., 0.], [x + 0.25, 0., 0.], [x, 0.25, 0.]];
        let mut upper = (0..129).map(|i| face(10. + i as f64)).collect::<Vec<_>>();
        upper[16] = face(-0.25);
        upper[32] = face(0.125);
        upper[128] = face(0.5);
        let empty = std::iter::empty;
        let bounds = Some([0., 0., 1., 1.]);
        let cache = ground_render::Bounds::prepare(empty(), &upper, 100_000, None, Shared)?;
        assert_eq!(cache.extra.len(), 129 + 9);
        assert_eq!(cache.retained_bytes(), ground_render::Bounds::bytes(0, 129, Shared)?);
        let query = |rows| coverage_prepared(std::iter::empty(), &upper, Some(rows), None, 100_000, bounds, Shared);
        let (mut original, full) = query(&cache.extra[..129])?;
        let (mut grouped, paid) = query(&cache.extra)?;
        assert!(paid < full);
        let input = [[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]];
        let mut a = Vec::new();
        let mut b = Vec::new();
        original.clip_source(&input, |t| push(&mut a, t))?;
        grouped.clip_source(&input, |t| push(&mut b, t))?;
        assert!(!a.is_empty());
        assert_eq!(a, b);
        assert!(query(&cache.extra[..130]).is_err());
        assert!(ground_render::Bounds::prepare(empty(), &upper, cache.work - 1, None, Shared).is_err());
        Ok(())
    }
    #[test]
    fn actual_2_2_mask_exclusion_preserves_source_faces_and_order() {
        let files = Files(
            std::env::var_os("SOP_TEST_UJEZD_DATA").map(std::path::PathBuf::from)
                .unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public/data/ujezd_now")),
        );
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let plain = ready(TileBytes::fetch(
            &files,
            &index,
            crate::streaming::TileId(2, 2),
        ))
        .unwrap()
        .build(index)
        .unwrap();
        let world = &plain.world;
        let meta = &world.tiles[0].metadata;
        let mut saved = 0;
        let mut retained_faces = 0;
        for p in &meta.roads["pavement_asphalt"] {
            let mut input = Vec::new();
            polygon(p, &mut |t| {
                world.surface_source(t, 0., &mut None, &mut |t| push(&mut input, t))
            })
            .unwrap();
            let mut bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for p in input.iter().flatten() {
                bounds = [
                    bounds[0].min(p[0]),
                    bounds[1].min(p[1]),
                    bounds[2].max(p[0]),
                    bounds[3].max(p[1]),
                ];
            }
            let contributors = || {
                meta.roads
                    .iter()
                    .filter(|(name, _)| name.as_str() != "bridge")
                    .flat_map(|(_, ps)| ps)
                    .filter(|q| !std::ptr::eq(*q, p))
            };
            let (mut reference, _) =
                coverage(contributors(), &[], None, 100_000_000, None).unwrap();
            let (mut bounded, _) =
                coverage(contributors(), &[], None, 100_000_000, Some(bounds)).unwrap();
            let mut a = Vec::new();
            let mut b = Vec::new();
            reference.clip_source(&input, |t| push(&mut a, t)).unwrap();
            bounded.clip_source(&input, |t| push(&mut b, t)).unwrap();
            assert_eq!(
                a, b,
                "same actual f64 positions, heights, winding and sequence"
            );
            let polys=contributors().collect::<Vec<_>>();
            let cache=ground_render::Bounds::prepare(polys.iter().copied(),&[],100_000_000,None,crate::ground_work::Profile::Shared).unwrap();
            let(mut cached,_)=coverage_prepared(polys.iter().enumerate().map(|(i,p)|(*p,Some(cache.polys[i]))),&[],Some(&cache.extra),None,100_000_000-cache.work,Some(bounds),crate::ground_work::Profile::Shared).unwrap();
            let mut cached_faces=Vec::new();cached.clip_source(&input,|t|push(&mut cached_faces,t)).unwrap();
            assert_eq!(b,cached_faces,"immutable bounds cache keeps exact Source mask output/order");
            assert!(b.iter().flatten().flatten().zip(cached_faces.iter().flatten().flatten())
                .all(|(a,b)|a.to_bits()==b.to_bits()),"cached contributor bounds preserve every f64 bit");
            retained_faces += b.len();
            saved += reference.work().saturating_sub(bounded.work());
        }
        assert!(retained_faces > 0 && saved > 0);
        eprintln!(
            "actual2_2 bounded mask: retainedfaces={retained_faces}, removed irrelevant work={saved}"
        );
    }
}
