//! Worker-local bounds only. Query IDs are restored to original ground order.
use super::*;
use std::{cell::Cell, mem::size_of};
#[derive(Clone, Copy)]
struct Node {
    bounds: [f32; 4],
    start: u32,
    len: u32,
    left: u32,
    right: u32,
}
pub(crate) struct Index<'a> {
    ground: &'a Mesh,
    work_limit: u64,
    ids: Vec<u32>,
    centres: Vec<[f32; 2]>,
    nodes: Vec<Node>,
}
impl<'a> Index<'a> {
    pub(crate) fn prepare(
        ground: &'a Mesh,
        work: &mut u64,
        work_limit: u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        let n = ground.vertices.len() / 3;
        ensure!(n <= 262144 / 3, "paved ground count");
        let node_cap = n
            .div_ceil(8)
            .checked_mul(2)
            .context("paved node bound")?
            .max(1);
        ensure!(
            n * (size_of::<u32>() + size_of::<[f32; 2]>())
                + node_cap * size_of::<Node>()
                + size_of::<Self>()
                <= 2 * 1024 * 1024,
            "paved ground index byte limit"
        );
        let mut out = Self {
            ground,
            work_limit,
            ids: Vec::new(),
            centres: Vec::new(),
            nodes: Vec::new(),
        };
        out.ids.try_reserve_exact(n)?;
        out.centres.try_reserve_exact(n)?;
        out.nodes.try_reserve_exact(node_cap)?;
        for (i, t) in ground.vertices.as_chunks::<3>().0.iter().enumerate() {
            ensure!(!cancel(), "paved cancelled");
            *work += 24;
            ensure!(*work < work_limit, "paved index work limit");
            ensure!(
                t.iter().flat_map(|v| v.position).all(f32::is_finite),
                "paved finite ground"
            );
            out.ids.push(i as u32);
            out.centres.push([
                (t[0].position[0] + t[1].position[0] + t[2].position[0]) / 3.,
                -(t[0].position[2] + t[1].position[2] + t[2].position[2]) / 3.,
            ]);
        }
        if n > 0 {
            out.build(0, n, work, cancel)?;
        }
        Ok(out)
    }
    fn bounds(&self, start: usize, len: usize) -> [f32; 4] {
        let mut b = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for &id in &self.ids[start..start + len] {
            for v in &self.ground.vertices[id as usize * 3..id as usize * 3 + 3] {
                let p = [v.position[0], -v.position[2]];
                b = [
                    b[0].min(p[0]),
                    b[1].min(p[1]),
                    b[2].max(p[0]),
                    b[3].max(p[1]),
                ];
            }
        }
        b
    }
    fn build(
        &mut self,
        start: usize,
        len: usize,
        work: &mut u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<u32> {
        ensure!(!cancel(), "paved cancelled");
        *work = work
            .checked_add(len as u64 * 12)
            .context("paved work overflow")?;
        ensure!(*work < self.work_limit, "paved index work limit");
        let bounds = self.bounds(start, len);
        let id = self.nodes.len();
        ensure!(id < self.nodes.capacity(), "paved node storage limit");
        self.nodes.push(Node {
            bounds,
            start: start as u32,
            len: len as u32,
            left: 0,
            right: 0,
        });
        if len > 16 {
            let axis = usize::from(bounds[3] - bounds[1] > bounds[2] - bounds[0]);
            let mid = len / 2;
            let comparisons = Cell::new(0u64);
            self.ids[start..start + len].select_nth_unstable_by(mid, |a, b| {
                comparisons.set(comparisons.get() + 1);
                self.centres[*a as usize][axis]
                    .total_cmp(&self.centres[*b as usize][axis])
                    .then(a.cmp(b))
            });
            *work += comparisons.get();
            ensure!(*work < self.work_limit, "paved index sort work limit");
            let left = self.build(start, mid, work, cancel)?;
            let right = self.build(start + mid, len - mid, work, cancel)?;
            self.nodes[id].len = 0;
            self.nodes[id].left = left;
            self.nodes[id].right = right;
        }
        Ok(id as u32)
    }
    pub(crate) fn query(
        &self,
        b: [f64; 4],
        result: &mut Vec<u32>,
        work: &mut u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        result.clear();
        if self.nodes.is_empty() {
            return Ok(());
        }
        let mut stack = [0u32; 32];
        let mut len = 1;
        while len > 0 {
            ensure!(!cancel(), "paved cancelled");
            len -= 1;
            let node = self.nodes[stack[len] as usize];
            *work += 8;
            ensure!(*work < self.work_limit, "paved query work limit");
            let a = node.bounds;
            if f64::from(a[2]) + 1e-7 < b[0]
                || f64::from(a[3]) + 1e-7 < b[1]
                || f64::from(a[0]) - 1e-7 > b[2]
                || f64::from(a[1]) - 1e-7 > b[3]
            {
                continue;
            }
            if node.len > 0 {
                let n = node.len as usize;
                ensure!(result.len() + n <= 16384, "paved candidate limit");
                result.try_reserve(n)?;
                result.extend_from_slice(&self.ids[node.start as usize..node.start as usize + n]);
                *work += n as u64;
            } else {
                ensure!(len + 2 <= stack.len(), "paved query stack limit");
                stack[len] = node.right;
                stack[len + 1] = node.left;
                len += 2;
            }
        }
        *work = work
            .checked_add(result.len() as u64 * (result.len().max(1).ilog2() + 1) as u64)
            .context("paved query sort overflow")?;
        ensure!(*work < self.work_limit, "paved query sort work limit");
        result.sort_unstable();
        Ok(())
    }
    pub(crate) fn bytes(&self) -> usize {
        self.ids.capacity() * size_of::<u32>()
            + self.centres.capacity() * size_of::<[f32; 2]>()
            + self.nodes.capacity() * size_of::<Node>()
            + size_of::<Self>()
    }
}
