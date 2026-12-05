//! Pre-Float32 adapter to the SAME retained-span arrangement and footprint index.
//! Source triangles use [east,north,height]; this never converts through Mesh.
use super::*;

#[derive(Clone, Copy)]
struct SourceVertex([f64; 3]);
impl ClipVertex for SourceVertex {
    fn point(self) -> [f64; 2] {
        [self.0[0], self.0[1]]
    }
    fn between(self, other: Self, t: f64) -> Self {
        Self(std::array::from_fn(|i| {
            self.0[i] + (other.0[i] - self.0[i]) * t
        }))
    }
}
/// Conservative envelope of the ORIGINAL cross-product containment, not the
/// normalized arrangement planes. All Source coordinates are checked <=1e6.
/// Each edge/point difference is <=2e6;32*epsilon*edge*2e6 bounds subtraction,
/// multiplication and subtraction rounding in the signed cross. If its area
/// cannot certify the orientation/denominator, keep the exact test unconditionally.
/// Barycentric weights of an accepted point are >=-error/exact_area;4*error*edge
/// is conservative for either coordinate's extrapolation. Directed rounding and
/// the existing1e-7 plane margin only enlarge it; no tolerated point is excluded.
fn containment_bounds(m:&Footprint)->[f64;4]{
    let mut edge=0f64;
    for i in 0..3{for a in 0..2{edge=edge.max((m.p[(i+1)%3][a]-m.p[i][a]).abs());}}
    let edge=edge.next_up();
    let error=(32.*f64::EPSILON*edge*2_000_000.+f64::MIN_POSITIVE).next_up();
    let denominator=(crate::bounded::cross(m.p[0],m.p[1],m.p[2]).abs()-error).next_down();
    if denominator<=0.||!denominator.is_finite(){return [f64::NEG_INFINITY,f64::NEG_INFINITY,f64::INFINITY,f64::INFINITY];}
    let pad=(4.*error*edge/denominator+1e-7).next_up();
    [(m.bounds[0]-pad).next_down(),(m.bounds[1]-pad).next_down(),
     (m.bounds[2]+pad).next_up(),(m.bounds[3]+pad).next_up()]
}

impl Mask {
    /// Actual triangulated coverage, including holes already resolved by the
    /// producer. Projected degenerate triangles cover no ground. This adapter
    /// shares the existing mask/arrangement limits and cancellation policy.
    pub(crate) fn source_triangles(
        triangles: impl IntoIterator<Item = [[f64; 3]; 3]>,
        limits: Limits,
        cancel: Option<&dyn Fn() -> bool>,
    ) -> Result<Self> {
        let mut out = Self::controlled(&Prepared::default(), limits, None)?;
        for tri in triangles {
            ensure!(!cancel.is_some_and(|f| f()), "source footprint cancelled");
            checked(out.budget.take(32))?;
            ensure!(
                tri.iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 1e6),
                "source footprint coordinates"
            );
            let p = tri.map(|p| [p[0], p[1]]);
            let area = crate::bounded::cross(p[0], p[1], p[2]);
            if area.abs() <= 1e-14 {
                continue;
            }
            let bounds = [
                p.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
                p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
                p.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
                p.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
            ];
            let edges = std::array::from_fn(|i| {
                let a = p[i];
                let z = p[(i + 1) % 3];
                let d = [z[0] - a[0], z[1] - a[1]];
                let l = d[0].hypot(d[1]);
                Edge {
                    a,
                    n: [-d[1] / l, d[0] / l],
                }
            });
            let need = out.footprints.len() + 1;
            reserve(
                &mut out.footprints,
                need,
                limits.footprints,
                &mut out.budget,
            )?;
            out.footprints.push(Footprint {
                p,
                bounds,
                edges,
                sign: area.signum(),
            });
        }
        out.index = index::Index::prepare(&out.footprints, limits.footprints, &mut out.budget)?;
        Ok(out)
    }
    /// Remove the union, with original f64 interpolation and winding. Scratch is
    /// allocated once per cold batch and shared across all triangles. Output is
    /// emitted only to an unpublished caller-owned candidate.
    #[cfg(test)]
    pub(crate) fn clip_source(
        &mut self,
        input: &[[[f64; 3]; 3]],
        emit: impl FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        self.clip_source_cancellable(input, None, emit)
    }
    pub(crate) fn clip_source_cancellable(
        &mut self,
        input: &[[[f64; 3]; 3]],
        cancel: Option<&dyn Fn() -> bool>,
        mut emit: impl FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        self.select_source(input, cancel, false, false, |_,t|emit(t))
    }
    /// Same Source subtraction; only explicit render preparation may skip an
    /// impossible whole-face containment query using a certified cached bound.
    pub(crate) fn clip_ground_source_cancellable(&mut self,input:&[[[f64;3];3]],cancel:Option<&dyn Fn()->bool>,render:bool,mut emit:impl FnMut([[f64;3];3])->Result<()>)->Result<()>{
        self.select_source(input,cancel,false,render,|_,t|emit(t))
    }
    /// Intersect genuine authored coverage with an existing completed ground
    /// surface. The default outside/physical clipping path is unchanged.
    pub(crate) fn intersect_source_cancellable(
        &mut self,
        input: &[[[f64; 3]; 3]],
        cancel: Option<&dyn Fn() -> bool>,
        mut emit: impl FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        self.select_source(input, cancel, true, false, |_,t|emit(t))
    }
    /// Same f64 cut/order/work, with the original input ordinal for a caller's
    /// bounded render attribute table. No extra geometry or nearest-face search.
    pub(crate) fn clip_source_with_origin(&mut self,input:&[[[f64;3];3]],cancel:Option<&dyn Fn()->bool>,render:bool,emit:impl FnMut(usize,[[f64;3];3])->Result<()>)->Result<()>{self.select_source(input,cancel,false,render,emit)}
    fn select_source(
        &mut self,input:&[[[f64;3];3]],cancel:Option<&dyn Fn()->bool>,inside:bool,render:bool,
        emit:impl FnMut(usize,[[f64;3];3])->Result<()>,
    )->Result<()>{
        self.select_source_inner(input,cancel,inside,render,emit).with_context(||format!("source mask phase input_triangles={} input_corners={} input_bytes={} footprints={}/{} work={}/{} peak_bytes={}/{} input_limit={} output_limit={} inside={}",input.len(),input.len()*3,std::mem::size_of_val(input),self.footprints.len(),self.limits.footprints,self.budget.work,self.limits.work,self.budget.peak,self.limits.bytes,self.limits.input_vertices,self.limits.output_vertices,inside))
    }
    fn select_source_inner(
        &mut self,
        input: &[[[f64; 3]; 3]],
        cancel: Option<&dyn Fn() -> bool>,
        inside: bool,
        render: bool,
        mut emit: impl FnMut(usize,[[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        ensure!(
            input.len() <= self.limits.input_vertices / 3,
            "source clip input budget"
        );
        let input_bytes = size_of_val(input) + 3 * size_of::<Vec<usize>>();
        checked(self.budget.add(input_bytes))?;
        let mut nearby = Vec::new();
        let mut candidates = Vec::<&Footprint>::new();
        let mut planes = Vec::<&Edge>::new();
        let bound_bytes=if render{size_of::<Vec<[f64;4]>>()+self.footprints.len()*size_of::<[f64;4]>()}else{0};
        checked(self.budget.add(bound_bytes))?;
        let mut containment=Vec::new();
        if render{
            containment.try_reserve_exact(self.footprints.len())?;
            ensure!(containment.capacity()==self.footprints.len(),"render containment exact bound capacity");
            for m in &self.footprints{
                checked(self.budget.check_cancel())?;
                checked(self.budget.take(96))?; // all bound construction arithmetic/comparisons
                containment.push(containment_bounds(m));
            }
        }
        let mut output_vertices = 0usize;
        for (ordinal,&tri) in input.iter().enumerate() {
            ensure!(!cancel.is_some_and(|f| f()), "source clip cancelled");
            checked(self.budget.take(32))?;
            ensure!(
                tri.iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 1e6),
                "nonfinite source clip input"
            );
            let original = tri.map(SourceVertex);
            let p = original.map(ClipVertex::point);
            let signed = crate::bounded::cross(p[0], p[1], p[2]);
            let bounds = [
                p.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
                p.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
                p.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
                p.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
            ];
            candidates.clear();
            planes.clear();
            let mut wholly_covered = false;
            if signed.abs() > 1e-14 {
                self.index.query(
                    &self.footprints,
                    bounds,
                    &mut nearby,
                    self.limits.footprints,
                    &mut self.budget,
                )?;
                for &id in &nearby {
                    checked(self.budget.take(19))?;
                    let m = &self.footprints[id];
                    if !m.overlaps(p, signed.signum()) {
                        continue;
                    }
                    // A convex coverage triangle containing all three input
                    // corners contains their whole face. Its internal Earcut
                    // edges cannot change the union's inside/outside result;
                    // avoid arranging those artificial divisions.
                    let possible=if render{
                        checked(self.budget.take(4))?;
                        let b=containment[id];
                        bounds[0]>=b[0]&&bounds[1]>=b[1]&&bounds[2]<=b[2]&&bounds[3]<=b[3]
                    }else{true};
                    if possible{
                        checked(self.budget.take(12))?;
                        if p.into_iter().all(|q|m.contains(q)) {
                            wholly_covered = true;
                            break;
                        }
                    }
                    let need = candidates.len() + 1;
                    reserve(
                        &mut candidates,
                        need,
                        self.limits.footprints,
                        &mut self.budget,
                    )?;
                    candidates.push(m);
                    for e in &m.edges {
                        let ds = p.map(|p| e.distance(p));
                        if ds.into_iter().fold(f64::INFINITY, f64::min) < -1e-7
                            && ds.into_iter().fold(f64::NEG_INFINITY, f64::max) > 1e-7
                        {
                            let need = planes.len() + 1;
                            reserve(
                                &mut planes,
                                need,
                                self.limits.footprints * 3,
                                &mut self.budget,
                            )?;
                            planes.push(e);
                        }
                    }
                }
            }
            let mut output = |t: [SourceVertex; 3], b: &mut Budget| -> Result<()> {
                checked(b.take(9))?;
                output_vertices = output_vertices
                    .checked_add(3)
                    .context("source clip output overflow")?;
                ensure!(
                    output_vertices <= self.limits.output_vertices,
                    "source clip output budget"
                );
                emit(ordinal,t.map(|v| v.0))
            };
            if wholly_covered {
                if inside { output(original, &mut self.budget)?; }
                continue;
            }
            if candidates.is_empty() {
                if !inside {
                    output(original, &mut self.budget)?;
                }
                continue;
            }
            let parts = checked(arrangement::arrange_retained_in(
                original,
                &planes,
                &mut self.budget,
            ))?;
            for part in parts.parts() {
                checked(self.budget.take(part.len()))?;
                let mid = [
                    part.iter().map(|v| v.point()[0]).sum::<f64>() / part.len() as f64,
                    part.iter().map(|v| v.point()[1]).sum::<f64>() / part.len() as f64,
                ];
                let mut covered = false;
                for m in &candidates {
                    checked(self.budget.take(4))?;
                    if m.contains(mid) {
                        covered = true;
                        break;
                    }
                }
                if covered != inside {
                    continue;
                }
                for i in 1..part.len() - 1 {
                    let t = [part[0], part[i], part[i + 1]];
                    if crate::bounded::cross(t[0].point(), t[1].point(), t[2].point()).abs() > 1e-14
                    {
                        output(t, &mut self.budget)?;
                    }
                }
            }
            let retired = parts.retained_bytes();
            drop(parts);
            self.budget.release(retired);
        }
        let scratch = nearby.capacity() * size_of::<usize>()
            + candidates.capacity() * size_of::<&Footprint>()
            + planes.capacity() * size_of::<&Edge>();
        drop(nearby);
        drop(candidates);
        drop(planes);
        drop(containment);
        self.budget.release(scratch + input_bytes + bound_bytes);
        checked(self.budget.check_cancel())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn render_reference(cover:&[[[f64;3];3]],input:&[[[f64;3];3]])->Result<()>{
        let mut reference=Mask::source_triangles(cover.iter().copied(),Limits::default(),None)?;
        let mut optimized=Mask::source_triangles(cover.iter().copied(),Limits::default(),None)?;
        let mut expected=Vec::new();let mut actual=Vec::new();
        reference.clip_source_cancellable(input,None,|t|{expected.push(t);Ok(())})?;
        optimized.clip_ground_source_cancellable(input,None,true,|t|{actual.push(t);Ok(())})?;
        let bits=|rows:Vec<[[f64;3];3]>|rows.into_iter().map(|t|t.map(|p|p.map(f64::to_bits))).collect::<Vec<_>>();
        assert_eq!(bits(actual),bits(expected),"render containment changed exact ordered f64 output");
        for m in &optimized.footprints{let b=containment_bounds(m);
            for q in input.iter().flatten().map(|p|[p[0],p[1]]){if m.contains(q){assert!(q[0]>=b[0]&&q[1]>=b[1]&&q[0]<=b[2]&&q[1]<=b[3],"canonical accepted point outside certified envelope");}}
        }
        Ok(())
    }
    #[test]
    fn whole_inside_face_keeps_original_f64_vertices_without_arrangement() -> Result<()> {
        let at=|x,y|[x,y,2.*x+3.*y+0.000000001];
        let cover=[at(-1.,-1.),at(10.,-1.),at(-1.,10.)];
        let source=[at(0.000000001,0.),at(1.,0.),at(0.,1.)];
        render_reference(&[cover],&[source])?;
        let mut mask=Mask::source_triangles([cover],Limits::default(),None)?;
        let mut output=Vec::new();
        mask.intersect_source_cancellable(&[source],None,|t|{output.push(t);Ok(())})?;
        assert_eq!(output,[source]);
        assert!(mask.work()<1_000,"whole contained face must not expand an arrangement");
        let before=mask.work();
        mask.clip_source(&[source],|_|panic!("fully covered subtraction emitted"))?;
        assert!(mask.work()-before<1_000,"whole contained subtraction must not expand artificial planes");
        assert!(mask.intersect_source_cancellable(&[source],Some(&||true),|_|panic!("cancelled face emitted")).is_err());
        Ok(())
    }
    #[test]
    fn source_union_preserves_heights_winding_and_sub_float32_coordinates() -> Result<()> {
        let offset = 80.600000001;
        let at = |x: f64, y: f64| [offset + x, y, 2. * x + 3. * y + 0.000000001];
        // Two overlapping coverage triangles; a point outside both must survive.
        let cover = [
            [at(1., 0.), at(2., 0.), at(1., 1.)],
            [at(1., 0.), at(2., 0.), at(2., 1.)],
        ];
        let mut mask = Mask::source_triangles(cover, Limits::default(), None)?;
        let source = [at(0., 0.), at(3., 0.), at(0., 3.)];
        render_reference(&cover,&[source])?;
        let mut result = Vec::new();
        mask.clip_source(&[source], |t| {
            result.push(t);
            Ok(())
        })?;
        assert!(result.len() > 1);
        assert!(
            result
                .iter()
                .flatten()
                .any(|p| p[0].to_bits() == offset.to_bits())
        );
        for t in result {
            assert!(
                crate::bounded::cross([t[0][0], t[0][1]], [t[1][0], t[1][1]], [t[2][0], t[2][1]])
                    > 0.
            );
            for p in t {
                assert!((p[2] - (2. * (p[0] - offset) + 3. * p[1] + 0.000000001)).abs() < 1e-12);
            }
            let m = [
                t.iter().map(|p| p[0]).sum::<f64>() / 3.,
                t.iter().map(|p| p[1]).sum::<f64>() / 3.,
            ];
            assert!(!mask.contains(m));
        }
        Ok(())
    }
    #[test]
    fn ground_intersection_and_outside_partition_keep_the_same_height_plane() -> Result<()> {
        let at = |x, y| [x, y, 2. * x + 3. * y];
        let source = [at(0., 0.), at(3., 0.), at(0., 3.)];
        let cover = [[at(0., 0.), at(1., 0.), at(0., 1.)]];
        render_reference(&cover,&[source])?;
        let mut inside = Mask::source_triangles(cover, Limits::default(), None)?;
        let mut outside = Mask::source_triangles(cover, Limits::default(), None)?;
        let mut a = 0.;
        let mut b = 0.;
        inside.intersect_source_cancellable(&[source], None, |t| {
            for p in t {
                assert!((p[2] - (2. * p[0] + 3. * p[1])).abs() < 1e-12);
            }
            a += crate::bounded::cross([t[0][0], t[0][1]], [t[1][0], t[1][1]], [t[2][0], t[2][1]])
                / 2.;
            Ok(())
        })?;
        outside.clip_source(&[source], |t| {
            b += crate::bounded::cross([t[0][0], t[0][1]], [t[1][0], t[1][1]], [t[2][0], t[2][1]])
                / 2.;
            Ok(())
        })?;
        assert!((a - 0.5).abs() < 1e-12);
        assert!((a + b - 4.5).abs() < 1e-12);
        Ok(())
    }
    #[test]
    fn source_hole_and_cancellation_remain_explicit() -> Result<()> {
        // Four strips form a square ring, leaving its actual central hole.
        let mut cover = Vec::new();
        for [x, y, w, h] in [
            [0., 0., 3., 1.],
            [0., 2., 3., 1.],
            [0., 1., 1., 1.],
            [2., 1., 1., 1.],
        ] {
            let p = [
                [x, y, 0.],
                [x + w, y, 0.],
                [x + w, y + h, 0.],
                [x, y + h, 0.],
            ];
            cover.extend([[p[0], p[1], p[2]], [p[0], p[2], p[3]]]);
        }
        let mut mask = Mask::source_triangles(cover.clone(), Limits::default(), None)?;
        let input = [
            [[0., 0., 7.], [3., 0., 7.], [0., 3., 7.]],
            [[3., 0., 7.], [3., 3., 7.], [0., 3., 7.]],
        ];
        render_reference(&cover,&input)?;
        let mut area = 0.;
        mask.clip_source(&input, |t| {
            area +=
                crate::bounded::cross([t[0][0], t[0][1]], [t[1][0], t[1][1]], [t[2][0], t[2][1]])
                    / 2.;
            Ok(())
        })?;
        assert!((area - 1.).abs() < 1e-12);
        let mut emitted = false;
        assert!(
            mask.clip_source_cancellable(&input, Some(&|| true), |_| {
                emitted = true;
                Ok(())
            })
            .is_err()
        );
        assert!(!emitted);
        assert!(Mask::source_triangles(cover, Limits::default(), Some(&|| true)).is_err());
        Ok(())
    }
}
