//! Pre-Float32 adapter to the SAME retained-span arrangement and footprint index.
//! Source triangles use [east,north,height]; this never converts through Mesh.
use super::*;
mod finite;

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
impl Mask {
    /// Actual triangulated coverage, including holes already resolved by the
    /// producer. Projected degenerate triangles cover no ground. This adapter
    /// shares the existing mask/arrangement limits and cancellation policy.
    pub(crate) fn source_triangles(
        triangles: impl IntoIterator<Item = [[f64; 3]; 3]>,
        limits: Limits,
        cancel: Option<&dyn Fn() -> bool>,
    ) -> Result<Self> {
        Self::source_triangles_bounded(triangles,limits,cancel,None)
    }
    /// Bounds of the complete, freshly prepared input, never a mutable crop.
    /// Excluded faces cannot reach any input triangle's existing exact query.
    pub(crate) fn source_triangles_bounded(
        triangles:impl IntoIterator<Item=[ [f64;3];3]>,limits:Limits,
        cancel:Option<&dyn Fn()->bool>,input_bounds:Option<[f64;4]>,
    )->Result<Self>{
        Self::source_triangles_profile(triangles,limits,cancel,input_bounds,crate::ground_work::Profile::Shared)
    }
    pub(crate) fn source_triangles_profile(
        triangles:impl IntoIterator<Item=[[f64;3];3]>,limits:Limits,cancel:Option<&dyn Fn()->bool>,
        input_bounds:Option<[f64;4]>,profile:crate::ground_work::Profile,
    )->Result<Self>{
        let mut out = Self::controlled_source(&Prepared::default(), limits, None,profile)?;
        let prepared:Result<()>=(||{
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
            // Validate every original face before this conservative rejection.
            // IDs are private Vec offsets used only for source-relative order;
            // retaining a subsequence preserves every exact clipping tie.
            if let Some(a)=input_bounds{
                checked(out.budget.take(8))?;
                if a[2]+1e-7<bounds[0]||a[3]+1e-7<bounds[1]||a[0]-1e-7>bounds[2]||a[1]-1e-7>bounds[3]{continue;}
            }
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
        Ok(())
        })();
        prepared.with_context(||format!("source mask preparation footprints={}/{} work={}/{} peak_bytes={}/{} live_bytes={}",out.footprints.len(),limits.footprints,out.budget.work,limits.work,out.budget.peak,limits.bytes,out.budget.bytes))?;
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
        emit: impl FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        self.clip_source_cancellable_work(input,cancel,false,emit)
    }
    /// Opt-in existing work-counter collection for a cold Source producer.
    /// The ordinary path leaves the counters unchanged and allocates nothing.
    pub(crate) fn clip_source_cancellable_work(
        &mut self,input:&[[[f64;3];3]],cancel:Option<&dyn Fn()->bool>,measure_queries:bool,
        mut emit:impl FnMut([[f64;3];3])->Result<()>,
    )->Result<()>{
        self.select_source(input,cancel,false,measure_queries,|_,t|emit(t))
    }
    /// Test the same positive-area predicate before retaining a ground face.
    pub(crate) fn intersects_ground_face(&mut self, p: [[f64; 2]; 3]) -> Result<bool> {
        checked(self.budget.take(33))?;
        ensure!(p.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1e6), "nonfinite ground face");
        let signed = crate::bounded::cross(p[0], p[1], p[2]);
        if signed.abs() <= 1e-14 { return Ok(false); }
        let bounds = [
            p[0][0].min(p[1][0]).min(p[2][0]), p[0][1].min(p[1][1]).min(p[2][1]),
            p[0][0].max(p[1][0]).max(p[2][0]), p[0][1].max(p[1][1]).max(p[2][1]),
        ];
        self.index.any_source_overlap(&self.footprints, bounds, p, signed.signum(), &mut self.budget)
    }
    /// A large paved polygon is one region. Opposite faces of an exact
    /// triangulation diagonal cannot separate its inside from its outside.
    /// Keep all perimeter and hole planes, and all original membership tests.
    pub(crate) fn intersect_paved(
        &mut self, input: &[[[f64; 3]; 3]], cancel: &dyn Fn() -> bool,
        mut emit: impl FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        let n = self.footprints.len();
        let mut skip = Vec::new();
        type Side = ([[u64; 2]; 2], bool, usize, usize);
        let mut edges = Vec::<Side>::new();
        reserve(&mut skip, n, self.limits.footprints, &mut self.budget)?;
        skip.resize(n, 0u8);
        reserve(&mut edges, 3*n, 3*self.limits.footprints, &mut self.budget)?;
        checked(self.budget.take(3*n*(24+8*(3*n).max(1).ilog2() as usize)))?;
        for (i, face) in self.footprints.iter().enumerate() {
            ensure!(!cancel(), "paved cancelled");
            for j in 0..3 {
                let a = face.p[j].map(f64::to_bits);
                let b = face.p[(j+1)%3].map(f64::to_bits);
                edges.push(([a.min(b), a.max(b)], (a < b) == (face.sign > 0.), i, j));
            }
        }
        edges.sort_unstable_by_key(|e| e.0);
        for group in edges.chunk_by(|a,b| a.0 == b.0) {
            if let [a,b] = group && a.1 != b.1 {
                skip[a.2] |= 1 << a.3;
                skip[b.2] |= 1 << b.3;
            }
        }
        let bytes = edges.capacity() * size_of::<Side>();
        drop(edges);
        self.budget.release(bytes);
        let result = self.select_source_inner(input,Some(cancel),true,false,&skip,|_,t|emit(t));
        let bytes = skip.capacity();
        drop(skip);
        self.budget.release(bytes);
        result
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
    pub(crate) fn clip_source_with_origin(&mut self,input:&[[[f64;3];3]],cancel:Option<&dyn Fn()->bool>,emit:impl FnMut(usize,[[f64;3];3])->Result<()>)->Result<()>{self.select_source(input,cancel,false,false,emit)}
    fn select_source(
        &mut self,input:&[[[f64;3];3]],cancel:Option<&dyn Fn()->bool>,inside:bool,measure_queries:bool,
        emit:impl FnMut(usize,[[f64;3];3])->Result<()>,
    )->Result<()>{
        self.select_source_inner(input,cancel,inside,measure_queries,&[],emit).with_context(||format!("source mask phase input_triangles={} input_corners={} input_bytes={} footprints={}/{} work={}/{} peak_bytes={}/{} live_bytes={} input_limit={} output_limit={} inside={}",input.len(),input.len()*3,std::mem::size_of_val(input),self.footprints.len(),self.limits.footprints,self.budget.work,self.limits.work,self.budget.peak,self.limits.bytes,self.budget.bytes,self.limits.input_vertices,self.limits.output_vertices,inside))
    }
    fn select_source_inner(
        &mut self,
        input: &[[[f64; 3]; 3]],
        cancel: Option<&dyn Fn() -> bool>,
        inside: bool,
        measure_queries:bool,
        internal: &[u8],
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
        let mut source_order=index::SourceOrder::new(&mut self.budget,measure_queries||cfg!(test))?;
        let mut measured=(0u64,0usize,0usize,0usize,0u64,None::<[u64;4]>,0u64,0usize);
        let mut output_vertices = 0usize;
        let selected:Result<()>=(||{
        for (ordinal,&tri) in input.iter().enumerate() {
            if measure_queries||cfg!(test){measured.7=ordinal+1;}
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
                let query_start=if measure_queries||cfg!(test){self.budget.work}else{0};
                let queried=self.index.query_source(
                    &self.footprints,
                    bounds,
                    p,
                    signed.signum(),
                    &mut nearby,
                    self.limits.footprints,
                    &mut self.budget,
                    &mut source_order,
                );
                if measure_queries{self.query_work+=self.budget.work-query_start;}
                if measure_queries||cfg!(test){
                    let cost=self.budget.work-query_start;measured.0+=cost;measured.1+=nearby.len();
                    let key=bounds.map(f64::to_bits);
                    if measured.5==Some(key){measured.3+=1;measured.4+=cost;}
                    measured.5=Some(key);
                }
                wholly_covered=queried?;
                if !wholly_covered{
                for &id in &nearby {
                    let m = &self.footprints[id];
                    if measure_queries||cfg!(test){measured.2+=1;}
                    let need = candidates.len() + 1;
                    reserve(
                        &mut candidates,
                        need,
                        self.limits.footprints,
                        &mut self.budget,
                    )?;
                    candidates.push(m);
                    if !internal.is_empty() { checked(self.budget.take(3))?; }
                    for (edge, e) in m.edges.iter().enumerate() {
                        if !internal.is_empty() && internal[id] & (1 << edge) != 0 { continue; }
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
            // A complete infinite-line arrangement has a quadratic number of
            // regions even far beyond the finite coverage edges. If its safe
            // old/new arena bound does not fit, apply those SAME planes only
            // to regions with actual positive-area footprint overlap.
            checked(self.budget.take(1))?;
            let finite=if planes.len()<=3{false}else{checked(self.budget.take(8))?;finite::needed(planes.len(),&self.budget)};
            #[cfg(test)] let finite=(finite && !super::FULL_PLANES.get())||self.finite_source_reference;
            if finite{
                finite::select(original,&candidates,inside,&mut self.budget,cancel,&mut output)
                    .with_context(||format!("finite source coverage ordinal={ordinal} candidates={} planes={}",candidates.len(),planes.len()))?;
                continue;
            }
            let parts = checked(arrangement::arrange_transient_in(
                original,
                &planes,
                &mut self.budget,
            )).with_context(||format!("source support arrangement ordinal={ordinal} candidates={} planes={} live_bytes={}",candidates.len(),planes.len(),self.budget.bytes))?;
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
        self.budget.release(scratch + input_bytes);
        checked(self.budget.check_cancel())?;
        Ok(())
        })();
        measured.6=source_order.work;
        source_order.retire(&mut self.budget);
        if measure_queries||cfg!(test){eprintln!("Source mask actual input={} processed={} footprints={} work={} query={} sort={} nearby={} overlap={} consecutive_equal_bounds={} repeated_query_work={} completed={}",input.len(),measured.7,self.footprints.len(),self.budget.work,measured.0,measured.6,measured.1,measured.2,measured.3,measured.4,selected.is_ok());}
        selected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_inside_face_keeps_original_f64_vertices_without_arrangement() -> Result<()> {
        let at=|x,y|[x,y,2.*x+3.*y+0.000000001];
        let cover=[at(-1.,-1.),at(10.,-1.),at(-1.,10.)];
        let source=[at(0.000000001,0.),at(1.,0.),at(0.,1.)];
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
        for finite in [false,true]{
        let offset = 80.600000001;
        let at = |x: f64, y: f64| [offset + x, y, 2. * x + 3. * y + 0.000000001];
        // Two overlapping coverage triangles; a point outside both must survive.
        let cover = [
            [at(1., 0.), at(2., 0.), at(1., 1.)],
            [at(1., 0.), at(2., 0.), at(2., 1.)],
        ];
        let mut mask = Mask::source_triangles(cover, Limits::default(), None)?;
        mask.finite_source_reference=finite;
        let source = [at(0., 0.), at(3., 0.), at(0., 3.)];
        let mut result = Vec::new();
        mask.clip_source(&[source], |t| {
            result.push(t);
            Ok(())
        })?;
        assert!(result.len() > 1);
        // Distant contributors formerly reached preparation through a large
        // polygon AABB. Their private offsets can change; relative source
        // order and the actual clipping result must remain bit-identical.
        let far=[at(100.,100.),at(101.,100.),at(100.,101.)];
        let touching=[at(3.,0.),at(4.,0.),at(3.,1.)];
        let all=[far,cover[0],far,cover[1],touching];
        let bounds=[offset,-0.,offset+3.,3.];
        let mut reference=Mask::source_triangles(all,Limits::default(),None)?;
        let mut cropped=Mask::source_triangles_bounded(all,Limits::default(),None,Some(bounds))?;
        reference.finite_source_reference=finite;cropped.finite_source_reference=finite;
        assert_eq!(cropped.footprints.len(),3,"touching footprint remains admitted");
        let mut expected=Vec::new();let mut actual=Vec::new();
        reference.clip_source(&[source],|t|{expected.push(t);Ok(())})?;
        cropped.clip_source(&[source],|t|{actual.push(t);Ok(())})?;
        assert_eq!(expected.len(),actual.len());
        assert!(expected.iter().flatten().flatten().zip(actual.iter().flatten().flatten()).all(|(a,b)|a.to_bits()==b.to_bits()),"source-relative subset keeps every f64 bit and face order");
        let invalid=[[1e6+1.,100.,0.],[1e6+2.,100.,0.],[1e6+1.,101.,0.]];
        assert!(Mask::source_triangles_bounded([invalid],Limits::default(),None,Some(bounds)).is_err(),"distant input is still fully validated before exclusion");
        assert!(Mask::source_triangles_bounded(all,Limits::default(),Some(&||true),Some(bounds)).is_err());
        assert!(
            result
                .iter()
                .flatten()
                .any(|p| p[0].to_bits() == offset.to_bits())
        );
        let mut outside_area=0.;
        for t in result {
            outside_area+=crate::bounded::cross([t[0][0],t[0][1]],[t[1][0],t[1][1]],[t[2][0],t[2][1]])/2.;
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
        let mut inside=Mask::source_triangles(cover,Limits::default(),None)?;
        inside.finite_source_reference=finite;
        let mut inside_area=0.;
        inside.intersect_source_cancellable(&[source],None,|t|{
            inside_area+=crate::bounded::cross([t[0][0],t[0][1]],[t[1][0],t[1][1]],[t[2][0],t[2][1]])/2.;Ok(())
        })?;
        assert!((inside_area-0.75).abs()<1e-12,"overlapping footprints must not emit their shared inside twice");
        assert!((inside_area+outside_area-4.5).abs()<1e-12,"inside and outside retain the complete source face");
        }
        Ok(())
    }
    #[test]
    fn ground_intersection_and_outside_partition_keep_the_same_height_plane() -> Result<()> {
        for finite in [false,true]{
        let at = |x, y| [x, y, 2. * x + 3. * y];
        let source = [at(0., 0.), at(3., 0.), at(0., 3.)];
        let cover = [[at(0., 0.), at(1., 0.), at(0., 1.)]];
        let mut inside = Mask::source_triangles(cover, Limits::default(), None)?;
        let mut outside = Mask::source_triangles(cover, Limits::default(), None)?;
        inside.finite_source_reference=finite;outside.finite_source_reference=finite;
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
        }
        Ok(())
    }
    #[test]
    fn source_hole_and_cancellation_remain_explicit() -> Result<()> {
        for finite in [false,true]{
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
        mask.finite_source_reference=finite;
        let input = [
            [[0., 0., 7.], [3., 0., 7.], [0., 3., 7.]],
            [[3., 0., 7.], [3., 3., 7.], [0., 3., 7.]],
        ];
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
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn paved_ring_keeps_hole_and_sloped_ground_with_reversed_faces() -> Result<()> {
    let point = |x: f64, y: f64| [x, y, x + 2. * y];
    let mut ring = Vec::new();
    for x in 0..3 {
        for y in 0..3 {
            if (x, y) == (1, 1) { continue; }
            let (x, y) = (x as f64, y as f64);
            let a = point(x, y);
            let b = point(x + 1., y);
            let c = point(x + 1., y + 1.);
            let d = point(x, y + 1.);
            ring.extend([[a, b, c], [a, d, c]]);
        }
    }
    let mut mask = Mask::source_triangles(ring, Limits::default(), None)?;
    assert!(!mask.intersects_ground_face([[1.1, 1.1], [1.9, 1.1], [1.1, 1.9]])?);
    let ground = [
        [point(-1., -1.), point(4., -1.), point(-1., 4.)],
        [point(4., 4.), point(4., -1.), point(-1., 4.)],
    ];
    let mut area = 0.;
    mask.intersect_paved(&ground, &|| false, |t| {
        for [x, y, h] in t {
            assert!((h - x - 2. * y).abs() < 1e-10);
        }
        let [a, b, c] = t.map(|[x, y, _]| [x, y]);
        area += crate::bounded::cross(a, b, c).abs() * 0.5;
        Ok(())
    })?;
    assert!((area - 8.).abs() < 1e-10, "{area}");
    assert!(mask.intersect_paved(&ground, &|| true, |_| Ok(())).is_err());
    Ok(())
}
