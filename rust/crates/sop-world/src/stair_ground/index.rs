//! Worker-local conservative AABB lookup. Returned IDs are restored to original
//! footprint order before exact clipping; no new geometry or union rule.
use super::{Budget, Footprint, checked, reserve};
use anyhow::{Result, ensure};
use std::cmp::Ordering;

const LEAF: usize = 8;
const ORDER_WORDS:usize=8192/64;
/// One paid cold Source batch temporary, not an index or retained cache.
pub(super) struct SourceOrder{words:Vec<u64>,active:[u64;2],pub work:u64,measure:bool}
impl SourceOrder{
    pub const BYTES:usize=std::mem::size_of::<Self>()+ORDER_WORDS*8;
    pub fn new(b:&mut Budget,measure:bool)->Result<Self>{
        let before=b.bytes;
        let result=(||{
            checked(b.add(Self::BYTES))?;
            checked(b.take(ORDER_WORDS+2))?;
            let mut out=Self{words:Vec::new(),active:[0;2],work:0,measure};
            out.words.try_reserve_exact(ORDER_WORDS)?;
            ensure!(out.words.capacity()==ORDER_WORDS,"Source order actual scratch capacity");
            out.words.resize(ORDER_WORDS,0);Ok(out)
        })();
        if result.is_err()&&b.bytes.checked_sub(before)==Some(Self::BYTES){b.release(Self::BYTES);}
        result
    }
    pub fn retire(self,b:&mut Budget){let bytes=std::mem::size_of::<Self>()+self.words.capacity()*8;drop(self);b.release(bytes);}
    fn accept_increasing(&mut self,ids:&[usize],max:usize,b:&mut Budget)->Result<()>{
        let start=if self.measure{b.work}else{0};
        let result=(||{checked(b.take(1))?;ensure!(ids.last().is_none_or(|id|*id<max),"Source ordered private ID range");Ok(())})();
        if self.measure{self.work+=b.work-start;}result
    }
    fn restore(&mut self,ids:&mut Vec<usize>,max:usize,b:&mut Budget)->Result<()>{
        checked(b.check_cancel())?;
        let start=if self.measure{b.work}else{0};
        let result=(||{
            if ids.len()<=4{
                sort(ids,|a,c|a.cmp(&c),b)?;
                for(i,&id)in ids.iter().enumerate(){checked(b.take(2))?;ensure!(id<max&&(i==0||ids[i-1]<id),"Source order unique private ID range");}
                return Ok(());
            }
            checked(b.take(1))?;ensure!(max<=ORDER_WORDS*64,"Source order admitted ID domain");
            let count=ids.len();
            for &id in ids.iter(){
                checked(b.take(7))?;
                ensure!(id<max,"Source order private ID range");
                let word=id/64;let bit=1u64<<(id%64);
                self.words[word]|=bit;self.active[word/64]|=1u64<<(word%64);
            }
            ids.clear();
            for(group,slot)in self.active.iter_mut().enumerate(){
                checked(b.take(2))?;let mut active=std::mem::take(slot);
                while active!=0{
                    checked(b.take(5))?;let word_id=group*64+active.trailing_zeros() as usize;
                    let mut word=std::mem::take(&mut self.words[word_id]);
                    while word!=0{checked(b.take(5))?;ids.push(word_id*64+word.trailing_zeros() as usize);word&=word-1;}
                    active&=active-1;
                }
            }
            ensure!(ids.len()==count,"Source order complete unique ID union; duplicate private ID");Ok(())
        })();
        if self.measure{self.work+=b.work-start;}result
    }
}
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
        self.query_ordered(footprints,bounds,out,max,b,None)
    }
    pub fn query_source(
        &self,footprints:&[Footprint],bounds:[f64;4],out:&mut Vec<usize>,
        max:usize,b:&mut Budget,order:&mut SourceOrder,
    )->Result<()>{self.query_ordered(footprints,bounds,out,max,b,Some(order))}
    fn query_ordered(
        &self,footprints:&[Footprint],bounds:[f64;4],out:&mut Vec<usize>,
        max:usize,b:&mut Budget,source_order:Option<&mut SourceOrder>,
    )->Result<()>{
        out.clear();
        let mut increasing=source_order.is_some();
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
                        if increasing&&let Some(previous)=out.last(){checked(b.take(2))?;increasing=*previous<id;}
                        reserve(out, out.len() + 1, max, b)?;
                        out.push(id);
                    }
                }
            }
        }
        // Plane arrangement is order-sensitive at floating-point boundaries.
        // Restore source tread/nose order, never BVH traversal/centroid order.
        match source_order{Some(order)if increasing=>order.accept_increasing(out,footprints.len(),b),Some(order)=>order.restore(out,footprints.len(),b),None=>sort(out,|a,c|a.cmp(&c),b)}
    }
}

#[cfg(test)]
mod source_order_tests{
    use super::*;
    fn budget(bytes:usize,work:u64)->Budget{Budget{cancel:None,limits:super::super::ArenaLimits{vertices:8192,indices:8192,bytes,work},bytes:0,peak:0,work:0}}
    #[test]
    fn source_order_matches_legacy_heap_across_sparse_ids_and_repeated_queries()->Result<()>{
        let mut b=budget(8*1024*1024,10_000_000);
        let mut order=SourceOrder::new(&mut b,true)?;
        assert_eq!(b.bytes,SourceOrder::BYTES);
        assert_eq!(b.bytes,std::mem::size_of_val(&order)+order.words.capacity()*8);
        for count in [0,1,16,17,64,8192,23]{
            // Odd multiplication permutes the actual8192-ID domain, including
            // sparse high IDs and repeated reuse of every scratch word.
            let mut actual=(0..count).map(|i|(i*4051+8191)%8192).rev().collect::<Vec<_>>();
            let mut expected=actual.clone();let mut reference=budget(8*1024*1024,10_000_000);
            sort(&mut expected,|a,c|a.cmp(&c),&mut reference)?;
            order.restore(&mut actual,8192,&mut b)?;
            assert_eq!(actual,expected,"exact same ascending private IDs as legacy heapsort");
            assert!(order.words.iter().all(|w|*w==0));
            assert_eq!(order.active,[0;2]);
        }
        // The real BVH collection may already emit a strict source-order
        // subsequence, especially inside one leaf. Keep exactly those IDs.
        let triangles=(0..40).map(|i|{let x=(i/2)as f64;[[x,0.,0.],[x+0.5,0.,0.],[x,1.,0.]]}).collect::<Vec<_>>();
        let mask=super::super::Mask::source_triangles(triangles,super::super::Limits::default(),None)?;
        for bounds in [[-1.,-1.,50.,2.],[0.,0.,0.5,1.],[18.,0.,20.,1.]]{
            let mut reference=Vec::new();let mut actual=Vec::new();
            let mut reference_budget=budget(8*1024*1024,10_000_000);
            mask.index.query(&mask.footprints,bounds,&mut reference,8192,&mut reference_budget)?;
            mask.index.query_source(&mask.footprints,bounds,&mut actual,8192,&mut b,&mut order)?;
            assert_eq!(actual,reference,"same accepted BVH IDs, including distinct duplicate geometry");
            let bytes=actual.capacity()*std::mem::size_of::<usize>();drop(actual);b.release(bytes);
        }
        order.retire(&mut b);assert_eq!(b.bytes,0);Ok(())
    }
    #[test]
    fn source_order_refusals_and_cancellation_keep_scratch_paid_until_drop()->Result<()>{
        for(mut b,expected_work)in[(budget(SourceOrder::BYTES-1,10_000),0),(budget(SourceOrder::BYTES,127),130)]{
            assert!(SourceOrder::new(&mut b,true).is_err());assert_eq!(b.bytes,0);assert_eq!(b.work,expected_work);
        }
        for bad in [vec![8192;17],vec![3;17]]{
            let mut b=budget(8*1024*1024,10_000);let mut order=SourceOrder::new(&mut b,true)?;let mut ids=bad;
            assert!(order.restore(&mut ids,8192,&mut b).is_err());assert_eq!(b.bytes,SourceOrder::BYTES);
            order.retire(&mut b);assert_eq!(b.bytes,0);
        }
        let mut b=budget(8*1024*1024,135);let mut order=SourceOrder::new(&mut b,true)?;
        let mut ids=(0..17).rev().collect::<Vec<_>>();let before=ids.clone();
        assert!(order.restore(&mut ids,8192,&mut b).is_err());assert_eq!(ids,before);
        assert_eq!(b.bytes,SourceOrder::BYTES);order.retire(&mut b);assert_eq!(b.bytes,0);
        let mut b=budget(8*1024*1024,10_000);let mut order=SourceOrder::new(&mut b,true)?;
        b.cancel=Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)));
        let mut ids=vec![2,1,0];assert!(order.restore(&mut ids,8192,&mut b).is_err());assert_eq!(ids,[2,1,0]);
        assert_eq!(b.bytes,SourceOrder::BYTES);order.retire(&mut b);assert_eq!(b.bytes,0);Ok(())
    }
}
