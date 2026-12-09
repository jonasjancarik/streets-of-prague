//! Inclusive, conservative query acceleration for authenticated tram requests.
//! This indexes original Source-face AABBs; no triangle or attribute is changed.
use super::{GroundIndex, Meter, Node, Result, Tri, bounds, overlaps};
pub(super) struct SourceBounds {
    triangles: Vec<Tri>,
    nodes: Vec<Node>,
}
impl SourceBounds {
    pub(super) fn prepare(source: &[[[f32; 4]; 3]], meter: &mut Meter<'_>) -> Result<Self> {
        if source.is_empty() || source.len() > meter.limits.source_triangles {
            return Err(super::Error::Limit);
        }
        let mut triangles = Vec::new();
        meter.reserve(&mut triangles, source.len())?;
        for (i, t) in source.iter().enumerate() {
            meter.tick(5)?;
            let b = bounds(t.map(|p| [p[0], p[1], p[2]]));
            triangles.push(Tri {
                owner_source: 0,
                chunk: 0,
                first: i as u32,
                order: i as u32,
                // Include actual Source edges displaced by the final cast.
                // Query admission never certifies coverage on its own.
                bounds: [
                    b[0].next_down(),
                    b[1].next_down(),
                    b[2].next_up(),
                    b[3].next_up(),
                ],
            });
        }
        let mut nodes = Vec::new();
        let capacity = GroundIndex::node_capacity(source.len(), meter)?;
        meter.reserve(&mut nodes, capacity)?;
        GroundIndex::build(&mut triangles, &mut nodes, 0, source.len(), meter)?;
        Ok(Self { triangles, nodes })
    }
    pub(super) fn bytes(&self) -> usize {
        self.triangles.capacity() * std::mem::size_of::<Tri>()
            + self.nodes.capacity() * std::mem::size_of::<Node>()
    }
    pub(super) fn overlaps(&self, b: [f32; 4], meter: &mut Meter<'_>) -> Result<bool> {
        self.visit(0, b, meter)
    }
    fn visit(&self, id: u32, b: [f32; 4], meter: &mut Meter<'_>) -> Result<bool> {
        meter.tick(1)?;
        let node = self.nodes[id as usize];
        if !overlaps(node.bounds, b) {
            return Ok(false);
        }
        if node.left != u32::MAX {
            return Ok(self.visit(node.left, b, meter)? || self.visit(node.right, b, meter)?);
        }
        for t in &self.triangles[node.start as usize..node.end as usize] {
            meter.tick(1)?;
            if overlaps(t.bounds, b) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_source_face_bounds_retain_all_touching_and_overlapping_receivers() {
        let source = [
            [[0., 0., 0., 1.], [1., 0., 0., 0.], [0., 0., 1., 0.]],
            [[10., 0., 10., 0.], [11., 0., 10., 1.], [10., 0., 11., 0.]],
        ];
        let mut meter = Meter {
            limits: super::super::Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let index = SourceBounds::prepare(&source, &mut meter).unwrap();
        for x in -2..13 {
            for z in -2..13 {
                let b = [x as f32, z as f32, (x + 1) as f32, (z + 1) as f32];
                let linear = source
                    .iter()
                    .any(|t| overlaps(bounds(t.map(|p| [p[0], p[1], p[2]])), b));
                assert_eq!(index.overlaps(b, &mut meter).unwrap(), linear);
            }
        }
        assert!(index.overlaps([1., 1., 1., 1.], &mut meter).unwrap());
        // A final cast can put the neighboring receiver just beyond the
        // source box. Keep that one-word boundary for the exact seam proof.
        let edge = 1.0_f32.next_up();
        assert!(index.overlaps([edge, 0., edge, 0.], &mut meter).unwrap());
        let outside = edge.next_up();
        assert!(
            !index
                .overlaps([outside, 0., outside, 0.], &mut meter)
                .unwrap()
        );
        assert!(!index.overlaps([4., 4., 5., 5.], &mut meter).unwrap());
        let cancel = || true;
        meter.cancelled = &cancel;
        assert_eq!(
            index.overlaps([0., 0., 1., 1.], &mut meter),
            Err(super::super::Error::Cancelled)
        );
    }
}
