//! Complete ordered draws within the existing physical projection-buffer caps.
use std::ops::Range;

pub(crate) const MAX_VERTICES: usize = 131072;
pub(crate) const MAX_BUFFER_INDICES: usize = 131072;
pub(crate) const PAGE_INDICES: usize = MAX_BUFFER_INDICES / 3 * 3;

pub(crate) struct Plan {
    indices: usize,
    pub(crate) bytes: usize,
}
impl Plan {
    pub(crate) fn new(vertices: usize, indices: &[u32]) -> Result<Self, &'static str> {
        if vertices > MAX_VERTICES || indices.len() > MAX_VERTICES * 3 {
            return Err("projected geometry representation bound");
        }
        if !indices.len().is_multiple_of(3) || indices.iter().any(|&i| i as usize >= vertices) {
            return Err("projected geometry index domain/alignment");
        }
        Self::counts(vertices, indices.len())
    }
    pub(crate) fn retained(geometry: &sop_world::facade_shade::Retained) -> Result<Self, &'static str> {
        if sop_world::facade_shade::Retained::INDEX_PAGE != PAGE_INDICES {
            return Err("projected geometry page contract");
        }
        geometry.validate().map_err(|_| "projected geometry lossless stream/domain")?;
        Self::counts(geometry.vertex_count(), geometry.index_count())
    }
    fn counts(vertices: usize, indices: usize) -> Result<Self, &'static str> {
        if vertices > MAX_VERTICES || indices > MAX_VERTICES * 3 {
            return Err("projected geometry representation bound");
        }
        if !indices.is_multiple_of(3) { return Err("projected geometry index alignment"); }
        let bytes = vertices
            .checked_mul(16)
            .and_then(|b| indices.checked_mul(4).and_then(|i| b.checked_add(i)))
            .ok_or("projected geometry byte overflow")?;
        Ok(Self {
            indices,
            bytes,
        })
    }
    pub(crate) fn len(&self) -> usize {
        self.indices.div_ceil(PAGE_INDICES)
    }
    pub(crate) fn ranges(&self) -> impl ExactSizeIterator<Item = Range<usize>> + '_ {
        (0..self.len()).map(|page| {
            let start = page * PAGE_INDICES;
            start..self.indices.min(start + PAGE_INDICES)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_rail_count_keeps_every_triangle_in_order_with_one_vertex_domain() {
        let indices = (0..140331).map(|i| i % 28538).collect::<Vec<_>>();
        let plan = Plan::new(28538, &indices).unwrap();
        assert_eq!(plan.len(), 2);
        assert_eq!(plan.bytes, 28538 * 16 + indices.len() * 4);
        let mut expanded = Vec::new();
        for r in plan.ranges() {
            assert!(r.len() <= MAX_BUFFER_INDICES && r.len().is_multiple_of(3));
            expanded.extend_from_slice(&indices[r]);
        }
        assert_eq!(expanded, indices);
        let maximum = vec![0; MAX_VERTICES * 3];
        let plan = Plan::new(1, &maximum).unwrap();
        assert_eq!(plan.len(), 4);
        assert_eq!(plan.ranges().map(|r| r.len()).sum::<usize>(), maximum.len());
    }
    #[test]
    fn rejects_bad_indices_alignment_and_vertex_bounds_and_keeps_empty_case() {
        assert!(Plan::new(MAX_VERTICES + 1, &[]).is_err());
        assert!(Plan::new(1, &[0, 0]).is_err());
        assert!(Plan::new(1, &[0, 0, 1]).is_err());
        assert!(Plan::new(1, &vec![0; MAX_VERTICES * 3 + 3]).is_err());
        let empty = Plan::new(0, &[]).unwrap();
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.bytes, 0);
    }
}
