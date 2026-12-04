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
pub(super) struct Budget<'a> {
    cancelled: &'a dyn Fn() -> bool,
    work: u64,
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
impl File {
    /// Validate counts before allocating nested decoded point/height arrays.
    pub(crate) fn capture_preflight(bytes: &[u8]) -> Result<()> {
        ensure!(
            bytes.len() >= 44 && bytes.len() <= 1024 * 1024 && &bytes[..4] == b"TIN1",
            "R1 TIN header/bytes"
        );
        let count = |o| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
        let (points, heights, lines, indices) = (count(28), count(32), count(36), count(40));
        ensure!(
            (3..=CAPTURE_POINTS).contains(&points)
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
        let transient = points
            .checked_mul(1024)
            .and_then(|v| v.checked_add(65536 * 16))
            .and_then(|v| v.checked_add(CAPTURE_REFERENCES * 16))
            .and_then(|v| v.checked_add(4 * 1024 * 1024))
            .context("R1 TIN transient overflow")?;
        ensure!(transient <= 32 * 1024 * 1024, "R1 TIN transient32MiB limit");
        Ok(())
    }
    pub(crate) fn build_captured(self, cancelled: &dyn Fn() -> bool) -> Result<Tin> {
        ensure!(
            self.xy.len() <= CAPTURE_POINTS && self.segs.len() <= CAPTURE_SEGMENTS,
            "R1 TIN decoded count limit"
        );
        ensure!(
            self.h.iter().map(Vec::len).sum::<usize>() <= 65536 && self.file_bounds_captured(),
            "R1 TIN height/bounds limit"
        );
        let mut budget = Budget { cancelled, work: 0 };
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
        emit: &mut dyn FnMut([[f64; 3]; 3]) -> Result<()>,
    ) -> Result<()> {
        ensure!(reference.is_finite(), "invalid TIN source reference");
        for (tri, &label) in self.triangles.iter().zip(&self.labels) {
            let mut points = tri.map(|v| {
                let p = self.file.xy[v as usize];
                [
                    self.file.r#box[0] + p[0],
                    self.file.r#box[1] + p[1],
                    self.height(v, label, label) - reference,
                ]
            });
            points.swap(1, 2);
            emit(points)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_praha_captured_tin_preserves_default_topology_and_render_words() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index =
            crate::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        for (i, j, expected) in [(52, 61, (2879, 28)), (51, 61, (2783, 6))] {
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
            File::capture_preflight(&bytes).unwrap();
            let ordinary = File::decode(&bytes, tile.r#box).unwrap().build().unwrap();
            let captured = File::decode(&bytes, tile.r#box)
                .unwrap()
                .build_captured(&|| false)
                .unwrap();
            assert_eq!(ordinary.triangles, captured.triangles);
            assert_eq!(ordinary.labels, captured.labels);
            assert_eq!(ordinary.file.segs, captured.file.segs);
            assert_eq!(ordinary.file.xy, captured.file.xy);
            assert_eq!(ordinary.file.h, captured.file.h);
            assert_eq!(ordinary.cells, captured.cells);
            assert_eq!(ordinary.step_cells, captured.step_cells);
            assert_eq!((captured.kept, captured.lost), expected);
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
                    .build_captured(&|| {
                        let n = calls.get() + 1;
                        calls.set(n);
                        n > 1024
                    })
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("cancelled")
            );
        }
    }

    #[test]
    fn captured_tin_counts_cancellation_and_exhaustion_refuse_without_source_lost_alias() {
        let mut header = vec![0; 44];
        header[..4].copy_from_slice(b"TIN1");
        header[28..32].copy_from_slice(&((CAPTURE_POINTS + 1) as u32).to_le_bytes());
        assert!(File::capture_preflight(&header).is_err());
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
        };
        assert!(take(&mut Some(&mut budget), 2).is_err());
        let mut budget = Budget {
            cancelled: &|| false,
            work: CAPTURE_WORK - 1,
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
