//! Worker-local conservative AABB lookup. Returned IDs are restored to original
//! footprint order before exact clipping; no new geometry or union rule.
use super::{Budget, Footprint, checked, reserve};
use anyhow::{Result, ensure};
use std::cmp::Ordering;

const LEAF: usize = 8;
struct Node {
    bounds: [f64; 4],
    range: std::ops::Range<usize>,
    children: Option<[usize; 2]>,
}
#[derive(Default)]
pub(super) struct Index {
    ids: Vec<usize>,
    nodes: Vec<Node>,
}
fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    !(a[2] < b[0] || a[3] < b[1] || a[0] > b[2] || a[1] > b[3])
}
fn sift(
    ids: &mut [usize],
    mut at: usize,
    end: usize,
    compare: &impl Fn(usize, usize) -> Ordering,
    b: &mut Budget,
) -> Result<()> {
    loop {
        let left = at * 2 + 1;
        if left >= end {
            return Ok(());
        }
        let mut child = left;
        checked(b.take(4))?;
        if left + 1 < end && compare(ids[left], ids[left + 1]).is_lt() {
            child += 1;
        }
        checked(b.take(4))?;
        if !compare(ids[at], ids[child]).is_lt() {
            return Ok(());
        }
        checked(b.take(3))?;
        ids.swap(at, child);
        at = child;
    }
}
fn sort(
    ids: &mut [usize],
    compare: impl Fn(usize, usize) -> Ordering,
    b: &mut Budget,
) -> Result<()> {
    for root in (0..ids.len() / 2).rev() {
        sift(ids, root, ids.len(), &compare, b)?;
    }
    for end in (1..ids.len()).rev() {
        checked(b.take(3))?;
        ids.swap(0, end);
        sift(ids, 0, end, &compare, b)?;
    }
    Ok(())
}
impl Index {
    pub fn prepare(footprints: &[Footprint], max: usize, b: &mut Budget) -> Result<Self> {
        let mut out = Self::default();
        if footprints.is_empty() {
            return Ok(out);
        }
        reserve(&mut out.ids, footprints.len(), max, b)?;
        checked(b.take(footprints.len()))?;
        out.ids.extend(0..footprints.len());
        out.build(footprints, 0..footprints.len(), max * 2 - 1, b)?;
        Ok(out)
    }
    // At most 4096 footprints, median split: recursion <=13 frames, regardless
    // of geometry extent or overlapping/degenerate bounding boxes.
    fn build(
        &mut self,
        footprints: &[Footprint],
        range: std::ops::Range<usize>,
        max: usize,
        b: &mut Budget,
    ) -> Result<usize> {
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for &id in &self.ids[range.clone()] {
            checked(b.take(4))?;
            let p = footprints[id].bounds;
            bounds = [
                bounds[0].min(p[0]),
                bounds[1].min(p[1]),
                bounds[2].max(p[2]),
                bounds[3].max(p[3]),
            ];
        }
        let id = self.nodes.len();
        reserve(&mut self.nodes, id + 1, max, b)?;
        self.nodes.push(Node {
            bounds,
            range: range.clone(),
            children: None,
        });
        if range.len() > LEAF {
            let axis = usize::from(bounds[3] - bounds[1] > bounds[2] - bounds[0]);
            sort(
                &mut self.ids[range.clone()],
                |a, c| {
                    let a0 = footprints[a].bounds[axis] + footprints[a].bounds[axis + 2];
                    let c0 = footprints[c].bounds[axis] + footprints[c].bounds[axis + 2];
                    a0.total_cmp(&c0).then_with(|| a.cmp(&c))
                },
                b,
            )?;
            let mid = range.start + range.len() / 2;
            let left = self.build(footprints, range.start..mid, max, b)?;
            let right = self.build(footprints, mid..range.end, max, b)?;
            self.nodes[id].children = Some([left, right]);
        }
        Ok(id)
    }
    pub fn query(
        &self,
        footprints: &[Footprint],
        bounds: [f64; 4],
        out: &mut Vec<usize>,
        max: usize,
        b: &mut Budget,
    ) -> Result<()> {
        self.query_with_work(footprints,bounds,out,max,b,None)
    }
    pub fn query_with_work(
        &self,footprints:&[Footprint],bounds:[f64;4],out:&mut Vec<usize>,
        max:usize,b:&mut Budget,sort_work:Option<&mut u64>,
    )->Result<()>{
        out.clear();
        if self.nodes.is_empty() {
            return Ok(());
        }
        let mut stack = [0usize; 16];
        let mut len = 1;
        while len > 0 {
            len -= 1;
            let node = &self.nodes[stack[len]];
            checked(b.take(4))?;
            if !overlaps(bounds, node.bounds) {
                continue;
            }
            if let Some([left, right]) = node.children {
                ensure!(len + 2 <= stack.len(), "stair ground index traversal depth");
                stack[len] = left;
                stack[len + 1] = right;
                len += 2;
            } else {
                for &id in &self.ids[node.range.clone()] {
                    checked(b.take(4))?;
                    if overlaps(bounds, footprints[id].bounds) {
                        reserve(out, out.len() + 1, max, b)?;
                        out.push(id);
                    }
                }
            }
        }
        // Plane arrangement is order-sensitive at floating-point boundaries.
        // Restore source tread/nose order, never BVH traversal/centroid order.
        let start=if sort_work.is_some(){b.work}else{0};
        let sorted=sort(out, |a, c| a.cmp(&c), b);
        if let Some(work)=sort_work{*work+=b.work-start;}
        sorted
    }
}
