//! Prepayment for the unchanged exact partition. No grouping/index is retained.
use super::*;
use anyhow::Context;
use std::mem::size_of;

#[derive(Debug)]
#[cfg_attr(target_arch="wasm32",allow(dead_code,reason="Typed cold quote includes the same Native opt-in diagnostic breakdown on portable targets"))]
pub(crate) struct PreparationQuote {
    pub bytes:usize,
    pub group_runs:usize,
    pub joint_runs:usize,
    pub chunk_bound:usize,
}
pub(crate) fn preparation_bound(mesh:&Mesh,cell:f32,cancel:Option<&dyn Fn()->bool>)->Result<PreparationQuote>{
    let mut previous=None;let mut previous_joint=None;
    let(mut group_runs,mut joint_runs)=(0usize,0usize);
    visit_groups(mesh,cell,|key,first|{
        ensure!(!cancel.is_some_and(|f|f()),"Source partition preparation cancelled");
        let joint=(key,crate::render_roles::at(&mesh.render_roles,first));
        if previous!=Some(key){group_runs=group_runs.checked_add(1).context("partition group-run overflow")?;previous=Some(key);}
        if previous_joint!=Some(joint){joint_runs=joint_runs.checked_add(1).context("partition joint-run overflow")?;previous_joint=Some(joint);}
        Ok(())
    })?;
    ensure!(!cancel.is_some_and(|f|f()),"Source partition preparation cancelled");
    quote(mesh.vertices.len(), group_runs, joint_runs, MAX_CHUNK_TRIANGLES)
}

/// Reprice the same validated group sequence without another mesh traversal.
/// Smaller lookup tables reduce scratch, but can add retained chunk headers.
pub(crate) fn reduced_bound(mesh: &Mesh, original: &PreparationQuote, batch: usize) -> Result<usize> {
    ensure!((1..=MAX_CHUNK_TRIANGLES).contains(&batch), "invalid partition batch");
    Ok(quote(mesh.vertices.len(), original.group_runs, original.joint_runs, batch)?.bytes)
}

fn quote(n:usize, group_runs:usize, joint_runs:usize, batch:usize) -> Result<PreparationQuote> {
    let triangles=n/3;
    // Filtering the original sequence by a group cannot create more group/role
    // runs than its original joint runs. Each run adds at most one partial batch.
    let chunk_bound=joint_runs.checked_add(triangles/batch).context("partition chunk overflow")?.min(triangles);
    let mul=|a:usize,b:usize|a.checked_mul(b).context("partition storage product overflow");
    let add=|a:usize,b:usize|a.checked_add(b).context("partition storage sum overflow");
    let active=n.min(3*batch);
    // Insert-only pinned Rust1.100.1 BTreeMap:11 key/value slots and12 edges
    // per node. A nonempty node owns a key; two additional split/root nodes are
    // conservatively included.1920B/node exceeds full typed node+alignment.
    // https://github.com/rust-lang/rust/blob/1.100.1/library/alloc/src/collections/btree/node.rs
    let node_bound=add(mul(11,size_of::<GroupKey>()+size_of::<Vec<usize>>())?,mul(16,size_of::<usize>())?)?;
    ensure!(node_bound<=3*640,"partition pinned node allowance");
    let tree=mul(add(group_runs,2)?,3*640)?;
    // All group offset Vec capacities, plus the old allocation during growth.
    let group_offsets=mul(add(mul(3,triangles)?,mul(4,group_runs)?)?,size_of::<usize>())?;
    // Vec::push doubling plus small-Vec minimum for every possible output chunk.
    let output_vertices=mul(add(mul(2,n)?,mul(4,chunk_bound)?)?,size_of::<Vertex>())?;
    let output_indices=mul(n,size_of::<u32>())?;
    let output_headers=mul(add(mul(3,chunk_bound)?,8)?,size_of::<Chunk>())?;
    // Only one lookup is alive: keep the original generous640/corner allowance
    // for <=24576 entries, covering both old/new SwissTable buckets, control
    // bytes and alignment. Separately cover the old active vertex allocation.
    // The compact lookup uses <16 bytes per active corner and releases
    // that storage before the general fallback gets its first allocation.
    let lookup=mul(active,640)?;
    let bucket=crate::streaming::checked_bytes([size_of::<[u32;11]>(),size_of::<u32>(),2*size_of::<usize>(),16])?;
    ensure!(mul(8,bucket)?<=640,"partition pinned lookup allowance");
    let active_growth=mul(active,size_of::<Vertex>())?;
    let headers=size_of::<BTreeMap<GroupKey,Vec<usize>>>()+size_of::<super::lookup::Lookup>()+size_of::<Vec<Chunk>>()+size_of::<PreparationQuote>();
    let bytes=crate::streaming::checked_bytes([tree,group_offsets,output_vertices,output_indices,output_headers,lookup,active_growth,headers])?;
    Ok(PreparationQuote{bytes,group_runs,joint_runs,chunk_bound})
}
