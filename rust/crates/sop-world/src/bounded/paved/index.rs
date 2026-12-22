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
    ground: &'a [crate::Vertex],
    face_bounds: Vec<[f32; 4]>,
    work_limit: u64,
    linear: bool,
    ids: Vec<u32>,
    centres: Vec<[f32; 2]>,
    nodes: Vec<Node>,
}
impl<'a> Index<'a> {
    #[cfg(test)]
    pub(crate) fn prepare(ground:&'a Mesh,work:&mut u64,work_limit:u64,cancel:&dyn Fn()->bool)->Result<Self>{
        Self::prepare_for_queries(ground,work,work_limit,cancel,false)
    }
    pub(crate) fn prepare_for_queries(
        ground: &'a Mesh,
        work: &mut u64,
        work_limit: u64,
        cancel: &dyn Fn() -> bool,
        linear: bool,
    ) -> Result<Self> {
        let n = ground.vertices.len() / 3;
        let mut out = Self::allocate(&ground.vertices, n, work_limit, linear, false)?;
        for (i, t) in ground.vertices.as_chunks::<3>().0.iter().enumerate() {
            ensure!(!cancel(), "paved cancelled");
            *work += 24;
            ensure!(*work < work_limit, "paved index work limit");
            ensure!(
                t.iter().flat_map(|v| v.position).all(f32::is_finite),
                "paved finite ground"
            );
            if linear{continue;}
            out.ids.push(i as u32);
            out.centres.push([
                (t[0].position[0] + t[1].position[0] + t[2].position[0]) / 3.,
                -(t[0].position[2] + t[1].position[2] + t[2].position[2]) / 3.,
            ]);
        }
        if n > 0 && !linear {
            out.build(0, n, work, cancel)?;
        }
        Ok(out)
    }
    fn allocate(
        ground: &'a [crate::Vertex], n: usize, work_limit: u64, linear: bool, indexed: bool,
    ) -> Result<Self> {
        let box_bytes = if indexed { size_of::<[f32; 4]>() } else { 0 };
        // The linear scan borrows the mesh. It allocates no IDs, centres or
        // nodes, but every triangle still spends validation and query work.
        ensure!(n <= if linear { u32::MAX as usize } else { 262144 / 3 }, "paved ground count");
        let node_cap = n
            .div_ceil(8)
            .checked_mul(2)
            .context("paved node bound")?
            .max(1);
        ensure!(
            linear || n * (size_of::<u32>() + size_of::<[f32; 2]>() + box_bytes)
                + node_cap * size_of::<Node>()
                + size_of::<Self>()
                <= 2 * 1024 * 1024,
            "paved ground index byte limit"
        );
        let mut out = Self {
            ground,
            face_bounds: Vec::new(),
            work_limit,
            linear,
            ids: Vec::new(),
            centres: Vec::new(),
            nodes: Vec::new(),
        };
        if indexed {
            out.face_bounds.try_reserve_exact(n)?;
        }
        if !linear {
            out.ids.try_reserve_exact(n)?;
            out.centres.try_reserve_exact(n)?;
            out.nodes.try_reserve_exact(node_cap)?;
        }
        Ok(out)
    }

    /// The ground chunks already own the validated display vertices. Keep
    /// only triangle bounds and the original face numbers for land overlays.
    pub(crate) fn from_chunk(
        chunk: &crate::chunks::Chunk, work: &mut u64, limit: u64, cancel: &dyn Fn() -> bool,
    ) -> Result<Self> {
        let (faces, tail) = chunk.indices.as_chunks::<3>();
        ensure!(tail.is_empty() && faces.len() <= crate::chunks::MAX_CHUNK_TRIANGLES,
            "land ground chunk bound");
        let mut out = Self::allocate(&[], faces.len(), limit, false, true)?;
        for (i, face) in faces.iter().enumerate() {
            ensure!(!cancel(), "paved cancelled");
            *work = work.checked_add(36).context("land index work overflow")?;
            ensure!(*work < limit, "land index work limit");
            let mut bounds = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
            let mut centre = [0.; 2];
            for &id in face {
                let v = chunk.vertices.get(id as usize).context("land actual ground index")?;
                ensure!(v.position.iter().all(|p| p.is_finite()) && v.normal == [0., 1., 0.],
                    "land actual ground coordinates/normal");
                let [x, _, z] = v.position;
                centre[0] += x;
                centre[1] += z;
                bounds = [bounds[0].min(x), bounds[1].min(-z),
                    bounds[2].max(x), bounds[3].max(-z)];
            }
            out.ids.push(i as u32);
            out.centres.push([centre[0] / 3., -centre[1] / 3.]);
            out.face_bounds.push(bounds);
        }
        if !faces.is_empty() {
            out.build(0, faces.len(), work, cancel)?;
        }
        // Only the partitioner needs the centres.
        out.centres = Vec::new();
        Ok(out)
    }

    fn bounds(&self, start: usize, len: usize) -> [f32; 4] {
        let mut b = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        if !self.face_bounds.is_empty() {
            for &id in &self.ids[start..start + len] {
                let a = self.face_bounds[id as usize];
                b = [b[0].min(a[0]), b[1].min(a[1]), b[2].max(a[2]), b[3].max(a[3])];
            }
            return b;
        }
        for &id in &self.ids[start..start + len] {
            for v in &self.ground[id as usize * 3..id as usize * 3 + 3] {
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
            .checked_add(len as u64 * if self.face_bounds.is_empty() { 12 } else { 4 })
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
        ensure!(self.query_bounded(b, result, work, cancel)?, "paved candidate limit");
        Ok(())
    }
    /// False means the broad phase filled the buffer. Discard its partial
    /// output before retrying against the actual polygon.
    pub(crate) fn query_bounded(
        &self,
        b: [f64; 4],
        result: &mut Vec<u32>,
        work: &mut u64,
        cancel: &dyn Fn() -> bool,
    ) -> Result<bool> {
        result.clear();
        if self.linear{
            // A few real polygons may not amortize a full ground BVH.
            // The complete ground was validated above; retain original IDs,
            // inclusive bounds, candidate/work limits and cancellation here.
            for(i,t)in self.ground.as_chunks::<3>().0.iter().enumerate(){
                ensure!(!cancel(),"paved cancelled");
                *work=work.checked_add(12).context("paved linear query work overflow")?;
                ensure!(*work<self.work_limit,"paved query work limit");
                let mut a=[f32::INFINITY,f32::INFINITY,f32::NEG_INFINITY,f32::NEG_INFINITY];
                for v in t{let p=[v.position[0],-v.position[2]];a=[a[0].min(p[0]),a[1].min(p[1]),a[2].max(p[0]),a[3].max(p[1])];}
                if f64::from(a[2])+1e-7<b[0]||f64::from(a[3])+1e-7<b[1]||f64::from(a[0])-1e-7>b[2]||f64::from(a[1])-1e-7>b[3]{continue;}
                if result.len() == 16384 { return Ok(false); }
                result.try_reserve(1)?;result.push(i as u32);
                *work=work.checked_add(1).context("paved linear candidate work overflow")?;
                ensure!(*work<self.work_limit,"paved query work limit");
            }
            return Ok(true);
        }
        if self.nodes.is_empty() {
            return Ok(true);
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
                if result.len() + n > 16384 { return Ok(false); }
                result.try_reserve(n)?;
                let ids = &self.ids[node.start as usize..node.start as usize + n];
                if self.face_bounds.is_empty() {
                    result.extend_from_slice(ids);
                } else {
                    // Same inclusive bounds as the node and linear scan.
                    // Exclude only disjoint faces before materializing f64 triangles.
                    *work += 4 * n as u64;
                    for &id in ids {
                        let a = self.face_bounds[id as usize];
                        if !(f64::from(a[2]) + 1e-7 < b[0] || f64::from(a[3]) + 1e-7 < b[1]
                            || f64::from(a[0]) - 1e-7 > b[2] || f64::from(a[1]) - 1e-7 > b[3]) {
                            result.push(id);
                        }
                    }
                }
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
        Ok(true)
    }
    pub(crate) fn bytes(&self) -> usize {
        self.ids.capacity() * size_of::<u32>()
            + self.centres.capacity() * size_of::<[f32; 2]>()
            + self.face_bounds.capacity() * size_of::<[f32; 4]>()
            + self.nodes.capacity() * size_of::<Node>()
            + size_of::<Self>()
    }
}


#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn indexed_ground_keeps_the_linear_hits_in_source_order() -> Result<()> {
        let mut plain = Mesh::default();
        for i in 0..96 {
            let x = (i * 17 % 31) as f32 - 15.;
            plain.triangle([[x,0.,0.],[x+1.,0.,0.],[x,0.,-1.]],[1.;3]);
        }
        for v in &mut plain.vertices { v.normal = [0., 1., 0.]; }
        let mut chunk = crate::chunks::Chunk {
            vertices: plain.vertices.iter().rev().copied().collect(),
            indices: (0..plain.vertices.len() as u32).rev().collect(),
            bounds: [[0.; 3]; 2], double_sided: false, visibility: Default::default(),
            material: Default::default(), role: crate::render_roles::Role::GroundBase,
        };
        let idx = Index::from_chunk(&chunk, &mut 0, WORK, &|| false)?;
        let linear = Index::prepare_for_queries(&plain, &mut 0, WORK, &|| false, true)?;
        for b in [[-2., 0., 5., 1.], [1., 1., 1., 2.], [90.; 4], [-16., -2., 17., 3.]] {
            let (mut got, mut want) = (Vec::new(), Vec::new());
            idx.query(b, &mut got, &mut 0, &|| false)?;
            linear.query(b, &mut want, &mut 0, &|| false)?;
            assert_eq!(got, want);
        }
        assert!(Index::from_chunk(&chunk, &mut 0, 35, &|| false).is_err());
        assert!(Index::from_chunk(&chunk, &mut 0, WORK, &|| true).is_err());
        chunk.indices[0] = u32::MAX;
        assert!(Index::from_chunk(&chunk, &mut 0, WORK, &|| false).is_err());
        Ok(())
    }
    #[test]
    fn dense_linear_scan_spends_work_without_index_storage() -> Result<()> {
        let mut mesh = Mesh::default();
        let triangles = 262144 / 3 + 1;
        for i in 0..triangles {
            let x = i as f32;
            mesh.triangle([[x,0.,0.],[x+1.,0.,0.],[x,0.,-1.]],[1.;3]);
        }
        let mut work = 0;
        let index = Index::prepare_for_queries(&mesh,&mut work,WORK,&||false,true)?;
        assert_eq!(work,24 * triangles);
        assert_eq!(index.bytes(),size_of::<Index>());
        let mut hits = Vec::new();
        let b = [0.2,0.,0.8,0.5];
        index.query(b,&mut hits,&mut work,&||false)?;
        assert_eq!(hits,[0]);
        assert_eq!(work,36 * triangles + 1);
        assert!(index.query(b,&mut hits,&mut work,&||true).is_err());
        assert!(Index::prepare_for_queries(&mesh,&mut 0,24 * triangles,&||false,true).is_err());
        assert!(Index::prepare(&mesh,&mut 0,WORK,&||false).is_err());
        Ok(())
    }
    #[test]
    fn single_query_preserves_exact_source_intersection_and_guards()->Result<()>{
        let mut ground=Mesh::default();for x in 0..64{let x=x as f32;ground.triangle([[x,0.,0.],[x+1.,0.,0.],[x,0.,-1.]],[1.;3]);}
        let bounds=[5.2,0.,5.9,0.8];let mut words=Vec::new();
        for linear in [false,true]{
            let mut work=0;let index=Index::prepare_for_queries(&ground,&mut work,20_000_000,&||false,linear)?;let mut ids=Vec::new();index.query(bounds,&mut ids,&mut work,&||false)?;
            let faces=ids.iter().map(|&id|ground.vertices[id as usize*3..id as usize*3+3].try_into().map(|t:&[crate::Vertex;3]|t.map(|v|[f64::from(v.position[0]),-f64::from(v.position[2]),f64::from(v.position[1])]))).collect::<std::result::Result<Vec<_>,_>>()?;
            let cover=[[[5.2,0.,0.],[5.9,0.,0.],[5.2,0.8,0.]],[[5.9,0.,0.],[5.9,0.8,0.],[5.2,0.8,0.]]];
            let mut mask=crate::stair_ground::Mask::source_triangles(cover,crate::stair_ground::Limits::default(),None)?;let mut output=Vec::new();
            mask.intersect_source_cancellable(&faces,None,|t|{output.extend(t.into_iter().flatten().map(f64::to_bits));Ok(())})?;words.push(output);
        }
        assert!(!words[0].is_empty());assert_eq!(words[0],words[1]);
        assert!(Index::prepare_for_queries(&ground,&mut 0,1,&||false,true).is_err());assert!(Index::prepare_for_queries(&ground,&mut 0,20_000_000,&||true,true).is_err());
        let mut work=0;let index=Index::prepare_for_queries(&ground,&mut work,20_000_000,&||false,true)?;
        assert!(index.query(bounds,&mut Vec::new(),&mut work,&||true).is_err());
        let mut work=19_999_999;assert!(index.query(bounds,&mut Vec::new(),&mut work,&||false).is_err());
        ground.vertices.last_mut().unwrap().position[0]=f32::NAN;assert!(Index::prepare_for_queries(&ground,&mut 0,20_000_000,&||false,true).is_err(),"distant ground still receives complete validation");Ok(())
    }
}
