//! Cold R1 source faces. The constrained mesh, side labels and packed source
//! heights are the same retained owner used by native support/render queries.
use super::*;
// Revised finite INPUT count (previously12288), not a larger phase/work budget.
// Actual55_54 has12831 points and22,576,128B conservative transient.
// The same32MiB phase bounds decoded/delaunay/constraint/lookup coexistence.
pub(crate) const CAPTURE_POINTS: usize = 16_384;
pub(crate) const CAPTURE_SEGMENTS: usize = 8192;
pub(crate) const CAPTURE_REFERENCES: usize = 262_144;
pub(crate) const CAPTURE_RETAINED: usize = 8 * 1024 * 1024;
pub(crate) const CAPTURE_WORK: u64 = 100_000_000;
const FIXED_TRANSIENT_BYTES:usize=65536*16+CAPTURE_REFERENCES*16+4*1024*1024;
const POINT_TRANSIENT_BYTES:usize=1024;
// Native finishes constraints/side labels before lookup publication. Preserve
// the existing all-at-once envelope; exclude only absent owners. The count
// bound is provisional: actual post-shrink CDT capacities decide admission
// after they are dropped, before lookup allocation. Duplicates/collinear
// sources never receive credit based only on their raw point count.
const LOOKUP_REFERENCE_BYTES:usize=CAPTURE_REFERENCES*16;
pub(super) const RELEASED_POINT_BYTES:usize=16+6*std::mem::size_of::<usize>();
const NATIVE_LOOKUP_POINTS:usize=(CAPTURE_TRANSIENT_BYTES-FIXED_TRANSIENT_BYTES)/(POINT_TRANSIENT_BYTES-RELEASED_POINT_BYTES);
const NATIVE_CONSTRUCTION_POINTS:usize=(CAPTURE_TRANSIENT_BYTES-FIXED_TRANSIENT_BYTES+LOOKUP_REFERENCE_BYTES)/POINT_TRANSIENT_BYTES;
const NATIVE_POINTS:usize=if NATIVE_LOOKUP_POINTS<NATIVE_CONSTRUCTION_POINTS{NATIVE_LOOKUP_POINTS}else{NATIVE_CONSTRUCTION_POINTS};
const _:()=assert!((std::mem::size_of::<usize>()!=8||NATIVE_POINTS==25122)&&NATIVE_POINTS<=u16::MAX as usize);
fn phases(points:usize,profile:crate::ground_work::Profile)->Result<[usize;2]>{
 let whole=points.checked_mul(POINT_TRANSIENT_BYTES).and_then(|v|v.checked_add(FIXED_TRANSIENT_BYTES)).context("R1 TIN transient overflow")?;
 if profile==crate::ground_work::Profile::Shared||points<15{return Ok([whole;2]);}
 Ok([whole-LOOKUP_REFERENCE_BYTES,whole-points*RELEASED_POINT_BYTES])
}
fn point_limit(profile:crate::ground_work::Profile)->usize{match profile{
    crate::ground_work::Profile::Shared=>CAPTURE_POINTS,
    #[cfg(not(target_arch="wasm32"))]
    crate::ground_work::Profile::NativeFullCityCache49=>NATIVE_POINTS,
}}
pub(super) struct Budget<'a> {
    cancelled: &'a dyn Fn() -> bool,
    work: u64,
    pub(super) staged: bool,
}
impl Budget<'_> {
    pub fn remaining(&self) -> u64 {
        CAPTURE_WORK - self.work
    }
}
pub(super) fn take(b: &mut Option<&mut Budget<'_>>, n: usize) -> Result<()> {
    if let Some(b) = b {
        ensure!(!(b.cancelled)(), "R1 TIN preparation cancelled");
        b.work = b
            .work
            .checked_add(n as u64)
            .context("R1 TIN work overflow")?;
        ensure!(b.work <= CAPTURE_WORK, "R1 TIN preparation work limit");
    }
    Ok(())
}
pub(super) fn lookup_after_release(points:usize,released:usize)->Result<()>{
 let credit=if points<15{0}else{points.checked_mul(RELEASED_POINT_BYTES).context("R1 TIN release overflow")?};
 let credit=credit.min(released);
 let whole=points.checked_mul(POINT_TRANSIENT_BYTES).and_then(|v|v.checked_add(FIXED_TRANSIENT_BYTES)).context("R1 TIN lookup phase overflow")?;
 ensure!(whole-credit<=CAPTURE_TRANSIENT_BYTES,"R1 TIN lookup32MiB limit");Ok(())
}
impl File {
    /// Validate counts before allocating nested decoded point/height arrays.
    pub(crate) fn capture_preflight(bytes: &[u8]) -> Result<()> {
        Self::capture_preflight_with_profile(bytes,crate::ground_work::Profile::Shared)
    }
    pub(crate) fn capture_preflight_with_profile(bytes:&[u8],profile:crate::ground_work::Profile)->Result<()>{
        ensure!(
            bytes.len() >= 44 && bytes.len() <= 1024 * 1024 && &bytes[..4] == b"TIN1",
            "R1 TIN header/bytes"
        );
        let count = |o| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
        let (points, heights, lines, indices) = (count(28), count(32), count(36), count(40));
        ensure!(
            (3..=point_limit(profile)).contains(&points)
                && points.checked_add(heights).is_some_and(|n| n <= 65536)
                && lines <= CAPTURE_SEGMENTS
                && indices <= 32768,
            "R1 TIN input count limit"
        );
        // Conservative simultaneous topology/allocator allowance: decoded point
        // owners, Delaunay points+tri/halfedge/hull/sort/stack, constraint state
        // and sparse node overhead; complete retained lookup and side heights
        // can overlap the final conversion. This remains BELOW the existing
        // worker's reserved 32 MiB TIN phase, not another reservation.
        ensure!(phases(points,profile)?.into_iter().all(|n|n<=CAPTURE_TRANSIENT_BYTES), "R1 TIN transient32MiB limit");
        Ok(())
    }
    pub(crate) fn build_captured(self, cancelled: &dyn Fn() -> bool) -> Result<Tin> {
        self.build_captured_with_profile(cancelled,crate::ground_work::Profile::Shared)
    }
    pub(crate) fn build_captured_with_profile(self,cancelled:&dyn Fn()->bool,profile:crate::ground_work::Profile)->Result<Tin>{
        ensure!(
            self.xy.len() <= point_limit(profile) && self.segs.len() <= CAPTURE_SEGMENTS,
            "R1 TIN decoded count limit"
        );
        ensure!(
            self.h.iter().map(Vec::len).sum::<usize>() <= 65536 && self.file_bounds_captured(),
            "R1 TIN height/bounds limit"
        );
        ensure!(phases(self.xy.len(),profile)?.into_iter().all(|n|n<=CAPTURE_TRANSIENT_BYTES),"R1 TIN decoded phase32MiB limit");
        let mut budget = Budget { cancelled, work: 0, staged:profile!=crate::ground_work::Profile::Shared };
        let tin = self.build_inner(Some(&mut budget))?;
        ensure!(
            tin.retained_bytes() <= CAPTURE_RETAINED,
            "R1 TIN retained8MiB limit"
        );
        #[cfg(test)]
        eprintln!(
            "R1 TIN points={} triangles={} retained={} work={} kept={} lost={}",
            tin.file.xy.len(),
            tin.triangles.len(),
            tin.retained_bytes(),
            budget.work,
            tin.kept,
            tin.lost
        );
        Ok(tin)
    }
    fn file_bounds_captured(&self) -> bool {
        let b = self.r#box;
        b.iter().all(|v| v.is_finite())
            && b[2] > b[0]
            && b[3] > b[1]
            // Keep the validated authored JSON coordinates. Subtracting two
            // decimal bounds (actual61_59) can round250m upward; compare the
            // upper coordinate with one directed f64 arithmetic ULP instead.
            && b[2] <= (b[0]+250.).next_up()
            && b[3] <= (b[1]+250.).next_up()
    }
}
impl Tin {
    pub(crate) fn terrain_source(
        &self,
        reference: f64,
        underpass: Option<&crate::bridge_walk::Fit>,
        emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        ensure!(reference.is_finite(), "invalid TIN source reference");
        for (tri, &label) in self.triangles.iter().zip(&self.labels) {
            let mut points = tri.map(|v| self.ground_vertex(v,label,reference,underpass));
            points.swap(1, 2);
            emit(points)?;
        }
        Ok(())
    }
    // Clip the roadway against exactly the same corrected planes as R1
    // terrain. Shared corners may have different heights on the water side.
    pub(super) fn ground_vertex(&self, v:u32, label:u8, reference:f64,
        underpass:Option<&crate::bridge_walk::Fit>) -> [f64;3] {
        let p = self.file.xy[v as usize];
        let x = self.file.r#box[0] + p[0];
        let y = self.file.r#box[1] + p[1];
        let h = self.height(v,label,label)-reference;
        let h=self.fit.as_ref().map_or(h,|f|f.at(self,x,y,Some(label),reference,h));
        [x,y,crate::bridge_walk::after_grade(underpass,[x,y],Some(label),reference,h)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_praha_captured_tin_preserves_default_topology_and_render_words() {
        let root =std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from)
            .map(|p|p.join("data/praha_now"))
            .unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index =
            crate::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        for (i, j, expected) in [(52, 61, Some((2879, 28))), (51, 61, Some((2783, 6))), (27,68,None),(52,66,None)] {
            let profile=if matches!((i,j),(27,68)|(52,66)){
                #[cfg(not(target_arch="wasm32"))]
                {crate::ground_work::Profile::NativeFullCityCache49}
                #[cfg(target_arch="wasm32")]
                {continue;}
            }else{crate::ground_work::Profile::Shared};
            let tile = crate::TileMetadata::decode(
                &std::fs::read(root.join(format!("tiles/{i}_{j}.json"))).unwrap(),
                &index,
                i,
                j,
            )
            .unwrap();
            let bytes = crate::unpack(
                &std::fs::read(root.join(format!("tiles/{i}_{j}.tin.bin.gz"))).unwrap(),
            )
            .unwrap();
            if profile==crate::ground_work::Profile::Shared{File::capture_preflight(&bytes).unwrap();}
            else{assert!(File::capture_preflight(&bytes).is_err(),"historical count limit remains unchanged");File::capture_preflight_with_profile(&bytes,profile).unwrap();}
            let ordinary = File::decode(&bytes, tile.r#box).unwrap().build().unwrap();
            let captured = File::decode(&bytes, tile.r#box)
                .unwrap()
                .build_captured_with_profile(&|| false,profile)
                .unwrap();
            assert_eq!(ordinary.triangles, captured.triangles);
            assert_eq!(ordinary.labels, captured.labels);
            assert_eq!(ordinary.file.segs, captured.file.segs);
            assert_eq!(ordinary.file.xy, captured.file.xy);
            assert_eq!(ordinary.file.h, captured.file.h);
            assert_eq!(ordinary.cells, captured.cells);
            assert_eq!(ordinary.step_cells, captured.step_cells);
            // Compare exact containment, edge ties, neighbouring projections
            // and missing labels against the original eager traversal.
            for &[x, y] in captured.file.xy.iter().step_by(23) {
                for [dx, dy] in [[0.,0.], [0.5,0.], [-0.29,0.31], [0.,-0.5]] {
                    let (x, y) = (x + dx, y + dy);
                    let own = ordinary.lookup::<false>(x, y, None).map(|(i, _)| ordinary.labels[i]);
                    for side in [None, own, Some(0), Some(1), Some(255)] {
                        let bits = |(i, weights): (usize, [f64;3])| (i, weights.map(f64::to_bits));
                        assert_eq!(captured.find(x,y,side).map(bits),
                            ordinary.lookup::<false>(x,y,side).map(bits),
                            "TIN {i}_{j} at {x},{y}, side {side:?}");
                    }
                }
            }
            if let Some(expected)=expected{assert_eq!((captured.kept, captured.lost), expected);}
            assert_eq!(
                (ordinary.kept, ordinary.lost),
                (captured.kept, captured.lost)
            );
            // Historical public mesh expansion, before the f64 face visitor seam.
            let mut previous = Mesh::default();
            for (tri, &label) in ordinary.triangles.iter().zip(&ordinary.labels) {
                let mut points = tri.map(|v| {
                    let p = ordinary.file.xy[v as usize];
                    sop_core::render_position(
                        ordinary.file.r#box[0] + p[0],
                        ordinary.file.r#box[1] + p[1],
                        ordinary.height(v, label, label) - index.reference(),
                    )
                });
                points.swap(1, 2);
                previous.triangle(
                    points,
                    [crate::linear(145), crate::linear(158), crate::linear(122)],
                );
            }
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(&previous.vertices),
                bytemuck::cast_slice::<_, u8>(&ordinary.mesh(index.reference()).vertices)
            );
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(&previous.vertices),
                bytemuck::cast_slice::<_, u8>(&captured.mesh(index.reference()).vertices)
            );
            let point = [
                (tile.r#box[0] + tile.r#box[2]) * 0.5,
                (tile.r#box[1] + tile.r#box[3]) * 0.5,
            ];
            assert_eq!(
                ordinary.sample(point[0], point[1], None, index.reference()),
                captured.sample(point[0], point[1], None, index.reference())
            );
            // Mid-algorithm cancellation must not be reported as a successful
            // lower-quality/source-lost mesh or return provisional geometry.
            let calls = std::cell::Cell::new(0usize);
            assert!(
                File::decode(&bytes, tile.r#box)
                    .unwrap()
                    .build_captured_with_profile(&|| {
                        let n = calls.get() + 1;
                        calls.set(n);
                        n > 1024
                    },profile)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("cancelled")
            );
        }
    }

    #[test]
    fn staged_lookup_uses_actual_released_capacity_not_raw_point_count(){
      #[cfg(not(target_arch="wasm32"))]{
       let native=crate::ground_work::Profile::NativeFullCityCache49;
       for n in [3,14,15,NATIVE_POINTS]{
        let make=||File{r#box:[0.,0.,1.,1.],xy:(0..n).map(|i|[[0.,0.],[1.,0.],[0.,1.]][i%3]).collect(),h:vec![vec![(0,1.)];n],segs:vec![]};
        let normal=make().build().unwrap();let staged=make().build_captured_with_profile(&||false,native);
        if n==NATIVE_POINTS{assert!(staged.err().unwrap().to_string().contains("lookup32MiB"),"post-shrink sparse topology must not invent raw-count release");continue;}
        let staged=staged.unwrap();
        assert_eq!(normal.triangles,staged.triangles);assert_eq!(normal.labels,staged.labels);assert_eq!(normal.file.xy,staged.file.xy);assert_eq!(normal.cells,staged.cells);
       }
       let collinear=||File{r#box:[0.,0.,2.,1.],xy:vec![[0.,0.],[1.,0.],[2.,0.]],h:vec![vec![(0,1.)];3],segs:vec![]};
       assert!(collinear().build().is_err());assert!(collinear().build_captured_with_profile(&||false,native).is_err());
       let needed=24905*POINT_TRANSIENT_BYTES+FIXED_TRANSIENT_BYTES-CAPTURE_TRANSIENT_BYTES;
       assert!(lookup_after_release(24905,needed-1).is_err());assert!(lookup_after_release(24905,needed).is_ok());
      }
    }

    #[test]
    fn captured_tin_counts_cancellation_and_exhaustion_refuse_without_source_lost_alias() {
        let mut header = vec![0; 44];
        header[..4].copy_from_slice(b"TIN1");
        header[28..32].copy_from_slice(&((CAPTURE_POINTS + 1) as u32).to_le_bytes());
        assert!(File::capture_preflight(&header).is_err());
        #[cfg(not(target_arch="wasm32"))]
        {
            let native=crate::ground_work::Profile::NativeFullCityCache49;
            File::capture_preflight_with_profile(&header,native).unwrap();
            assert!(phases(NATIVE_POINTS,native).unwrap().into_iter().all(|n|n<=CAPTURE_TRANSIENT_BYTES));
            assert!(phases(NATIVE_POINTS+1,native).unwrap().into_iter().any(|n|n>CAPTURE_TRANSIENT_BYTES));
            header[28..32].copy_from_slice(&((NATIVE_POINTS+1)as u32).to_le_bytes());
            assert!(File::capture_preflight_with_profile(&header,native).is_err());
        }
        header[28..32].copy_from_slice(&3u32.to_le_bytes());
        header[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(File::capture_preflight(&header).is_err());
        let make = || File {
            r#box: [0., 0., 1., 1.],
            xy: vec![[0., 0.], [1., 0.], [0., 1.]],
            h: vec![vec![(0, 1.)]; 3],
            segs: vec![[0, 1, 0, 0]],
        };
        assert!(
            make()
                .build_captured(&|| true)
                .err()
                .unwrap()
                .to_string()
                .contains("cancelled")
        );
        let mut budget = Budget {
            cancelled: &|| false,
            work: CAPTURE_WORK - 1,
            staged:false,
        };
        assert!(take(&mut Some(&mut budget), 2).is_err());
        let mut budget = Budget {
            cancelled: &|| false,
            work: CAPTURE_WORK - 1,
            staged:false,
        };
        assert!(
            make()
                .build_inner(Some(&mut budget))
                .err()
                .unwrap()
                .to_string()
                .contains("work limit")
        );
        let points = vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        let mesh = super::super::delaunay::triangulate(
            &points
                .iter()
                .map(|p| super::super::delaunay::Point { x: p[0], y: p[1] })
                .collect::<Vec<_>>(),
        );
        let mut constraints = super::super::constrain::Constraints::new(mesh, points).unwrap();
        constraints.limit_work(0);
        assert!(constraints.constrain(0, 2).is_err());
        assert!(constraints.exhausted());
    }
}
