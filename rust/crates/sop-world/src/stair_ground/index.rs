//! Worker-local conservative AABB lookup. Returned IDs are restored to original
//! footprint order before exact clipping; no new geometry or union rule.
use super::{Budget, Footprint, checked, reserve};
use anyhow::{Result, ensure};
use std::cmp::Ordering;

const LEAF: usize = 8;
const ORDER_WORDS:usize=super::FOOTPRINTS/64;
const GROUPS:usize=ORDER_WORDS/64;
/// One paid cold Source batch temporary, not an index or retained cache.
pub(super) struct SourceOrder{words:Vec<u64>,active:[u64;GROUPS],pub work:u64,measure:bool}
impl SourceOrder{
    pub const BYTES:usize=std::mem::size_of::<Self>()+ORDER_WORDS*8;
    pub fn new(b:&mut Budget,measure:bool)->Result<Self>{
        let before=b.bytes;
        let result=(||{
            checked(b.add(Self::BYTES))?;
            checked(b.take(ORDER_WORDS+2))?;
            let mut out=Self{words:Vec::new(),active:[0;GROUPS],work:0,measure};
            out.words.try_reserve_exact(ORDER_WORDS)?;
            ensure!(out.words.capacity()==ORDER_WORDS,"Source order actual scratch capacity");
            out.words.resize(ORDER_WORDS,0);Ok(out)
        })();
        if result.is_err()&&b.bytes.checked_sub(before)==Some(Self::BYTES){b.release(Self::BYTES);}
        result
    }
    pub fn retire(self,b:&mut Budget){let bytes=std::mem::size_of::<Self>()+self.words.capacity()*8;drop(self);b.release(bytes);}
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
            for(group,slot)in self.active.iter_mut().enumerate().take(max.div_ceil(4096).max(2)){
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
/// Compute the footprint-facing distances once for both the separating
/// axes and whole-face containment. Keep the reverse axes and strict
/// touching rule even when the first three axes prove containment.
fn classify(f: &Footprint, p: [[f64; 2]; 3], sign: f64, b: &mut Budget) -> Result<Option<bool>> {
    let mut inside = true;
    checked(b.take(1))?;
    for i in 0..3 {
        let j = (i + 1) % 3;
        checked(b.take(3))?;
        let d = p.map(|q| crate::bounded::cross(f.p[i], f.p[j], q) * f.sign);
        if d.iter().all(|&x| x <= 0.) { return Ok(None); }
        inside &= d.iter().all(|&x| x >= 0.);
        let mut separated = true;
        for q in f.p {
            checked(b.take(1))?;
            if crate::bounded::cross(p[i], p[j], q) * sign > 0. {
                separated = false;
                break;
            }
        }
        if separated { return Ok(None); }
    }
    Ok(Some(inside))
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
// A BVH needs the two median sets, not a fully sorted range at every level.
// Comparisons/swaps retain the existing charges and cancellation checks. The
// bounded fallback keeps adversarial inputs on the original heapsort path.
fn partition_median(ids:&mut [usize],nth:usize,compare:impl Fn(usize,usize)->Ordering,b:&mut Budget)->Result<()>{
    checked(b.check_cancel())?;
    let(mut lo,mut hi)=(0,ids.len());
    let rounds=2*(usize::BITS-ids.len().max(1).leading_zeros());
    for _ in 0..rounds{
        checked(b.check_cancel())?;
        if hi-lo<=1{return Ok(());}
        let(mut a,mut c,mut d)=((ids[lo],lo),(ids[lo+(hi-lo)/2],lo+(hi-lo)/2),(ids[hi-1],hi-1));
        for pair in 0..3{
            checked(b.take(4))?;
            let(left,right)=if pair==0{(&mut a,&mut c)}else if pair==1{(&mut c,&mut d)}else{(&mut a,&mut c)};
            if compare(left.0,right.0).is_gt(){checked(b.take(3))?;std::mem::swap(left,right);}
        }
        let pivot=c.0;checked(b.take(3))?;ids.swap(c.1,hi-1);
        let mut at=lo;
        for cursor in lo..hi-1{
            checked(b.take(4))?;
            if compare(ids[cursor],pivot).is_lt(){
                if cursor!=at{checked(b.take(3))?;ids.swap(cursor,at);}at+=1;
            }
        }
        checked(b.take(3))?;ids.swap(at,hi-1);
        match nth.cmp(&at){Ordering::Equal=>return Ok(()),Ordering::Less=>hi=at,Ordering::Greater=>lo=at+1}
    }
    sort(&mut ids[lo..hi],compare,b)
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
    // At most 16384 footprints, median split: recursion <=15 frames, regardless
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
            partition_median(
                &mut self.ids[range.clone()],
                range.len()/2,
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
    /// Unordered existence check only. The actual cut still obtains its
    /// ordered planes from query_source, using the same separating axes.
    pub(super) fn any_source_overlap(
        &self, footprints: &[Footprint], bounds: [f64; 4], triangle: [[f64; 2]; 3],
        sign: f64, b: &mut Budget,
    ) -> Result<bool> {
        if self.nodes.is_empty() { return Ok(false); }
        let mut stack = [0usize; 16];
        let mut len = 1;
        while len > 0 {
            len -= 1;
            let node = &self.nodes[stack[len]];
            checked(b.take(4))?;
            if !overlaps(bounds, node.bounds) { continue; }
            if let Some([left, right]) = node.children {
                ensure!(len + 2 <= stack.len(), "stair ground index traversal depth");
                stack[len] = left;
                stack[len + 1] = right;
                len += 2;
            } else {
                for &id in &self.ids[node.range.clone()] {
                    checked(b.take(4))?;
                    let f = &footprints[id];
                    if overlaps(bounds, f.bounds) {
                        checked(b.take(19))?;
                        if f.overlaps(triangle, sign) { return Ok(true); }
                    }
                }
            }
        }
        Ok(false)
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
    #[allow(clippy::too_many_arguments,reason="Same immutable Source face and paid query scratch, without a second owner or allocation")]
    pub fn query_source(
        &self,footprints:&[Footprint],bounds:[f64;4],triangle:[[f64;2];3],sign:f64,out:&mut Vec<usize>,
        max:usize,b:&mut Budget,order:&mut SourceOrder,
    )->Result<bool>{
        out.clear();
        if self.nodes.is_empty(){return Ok(false);}
        let mut stack=[0usize;16];let mut len=1;
        while len>0{
            len-=1;let node=&self.nodes[stack[len]];checked(b.take(4))?;
            if !overlaps(bounds,node.bounds){continue;}
            if let Some([left,right])=node.children{
                ensure!(len+2<=stack.len(),"stair ground index traversal depth");
                stack[len]=left;stack[len+1]=right;len+=2;
            }else{for &id in &self.ids[node.range.clone()]{
                checked(b.take(4))?;let footprint=&footprints[id];
                if !overlaps(bounds,footprint.bounds){continue;}
                // These are the SAME exact Source predicates formerly applied
                // after sorting every AABB hit. Disjoint footprints need no
                // ordered storage. One containing triangle proves the union
                // covers this whole face, independently of traversal order.
                match classify(footprint, triangle, sign, b)? {
                    None => continue,
                    Some(true) => return Ok(true),
                    Some(false) => {}
                }
                reserve(out,out.len()+1,max,b)?;out.push(id);
            }}
        }
        // Partial coverage still arranges planes in exact original order.
        order.restore(out,footprints.len(),b)?;Ok(false)
    }
    fn query_ordered(
        &self,footprints:&[Footprint],bounds:[f64;4],out:&mut Vec<usize>,
        max:usize,b:&mut Budget,source_order:Option<&mut SourceOrder>,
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
        match source_order{Some(order)=>order.restore(out,footprints.len(),b),None=>sort(out,|a,c|a.cmp(&c),b)}
    }
}

#[cfg(test)]
mod source_order_tests{
    use super::*;
    fn budget(bytes:usize,work:u64)->Budget{Budget{cancel:None,limits:super::super::ArenaLimits{vertices:8192,indices:8192,bytes,work},bytes:0,peak:0,work:0}}
    #[test]
    fn median_partition_keeps_exact_sets_and_paid_refusals()->Result<()>{
        for count in [1,2,9,17,128,3225,8192]{for mode in 0..3{
            let mut ids=(0..count).collect::<Vec<_>>();if mode==1{ids.reverse();}else if mode==2{ids.sort_by_key(|i|(i*4051)%8192);}
            let compare=|a:usize,c:usize|(a%7).cmp(&(c%7)).then(a.cmp(&c));
            let mut expected=ids.clone();expected.sort_by(|a,c|compare(*a,*c));let mid=count/2;
            let mut b=budget(8*1024*1024,10_000_000);partition_median(&mut ids,mid,compare,&mut b)?;
            assert_eq!(ids[mid],expected[mid]);ids[..mid].sort_by(|a,c|compare(*a,*c));ids[mid+1..].sort_by(|a,c|compare(*a,*c));assert_eq!(ids,expected);
            assert_eq!(b.bytes,0,"selection allocates no new owner");
        }}
        let mut ids=(0..32).rev().collect::<Vec<_>>();let mut b=budget(8*1024*1024,1);
        assert!(partition_median(&mut ids,16,|a:usize,c:usize|a.cmp(&c),&mut b).is_err());
        let mut b=budget(8*1024*1024,10_000);b.cancel=Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)));
        assert!(partition_median(&mut ids,16,|a:usize,c:usize|a.cmp(&c),&mut b).is_err());assert_eq!(b.bytes,0);Ok(())
    }
    #[test]
    fn exact_source_query_matches_ordered_sat_and_containment()->Result<()>{
        use super::super::{Mask,Limits};
        let at=|x,y|[80.600000001+x,1700.+y,0.];
        let mut cover=vec![[at(0.,100.),at(100.,0.),at(100.,100.)];48];
        cover.push([at(2.,2.),at(4.,2.),at(2.,4.)]);
        cover.push([at(20.,20.),at(24.,20.),at(20.,24.)]);
        let mask=Mask::source_triangles(cover,Limits::default(),None)?;
        for points in [
            [at(1.,1.),at(9.,1.),at(1.,9.)],
            [at(2.1,2.1),at(2.4,2.1),at(2.1,2.4)],
            [at(-2.,-2.),at(-1.,-2.),at(-2.,-1.)],
            [at(0.,0.),at(2.,0.),at(0.,2.)],
            [at(19.,19.),at(25.,19.),at(19.,25.)],
        ]{for reverse in [false,true]{
            let mut p=points.map(|v|[v[0],v[1]]);if reverse{p.swap(1,2);}
            let sign=crate::bounded::cross(p[0],p[1],p[2]).signum();
            let bounds=[p.iter().map(|p|p[0]).fold(f64::INFINITY,f64::min),p.iter().map(|p|p[1]).fold(f64::INFINITY,f64::min),p.iter().map(|p|p[0]).fold(f64::NEG_INFINITY,f64::max),p.iter().map(|p|p[1]).fold(f64::NEG_INFINITY,f64::max)];
            let mut old=budget(8*1024*1024,10_000_000);let mut old_order=SourceOrder::new(&mut old,true)?;
            let mut hits=Vec::new();mask.index.query_ordered(&mask.footprints,bounds,&mut hits,8192,&mut old,Some(&mut old_order))?;
            let mut expected=Vec::new();let mut contained=false;
            for id in hits{checked(old.take(19))?;let m=&mask.footprints[id];if !m.overlaps(p,sign){continue;}checked(old.take(12))?;if p.into_iter().all(|q|m.contains(q)){contained=true;break;}expected.push(id);}
            let mut paid=budget(8*1024*1024,10_000_000);let mut order=SourceOrder::new(&mut paid,true)?;let mut actual=Vec::new();
            let covered=mask.index.query_source(&mask.footprints,bounds,p,sign,&mut actual,8192,&mut paid,&mut order)?;
            assert_eq!(covered,contained);if !contained{assert_eq!(actual,expected,"partial planes retain exact Source order");}
            if points==[at(1.,1.),at(9.,1.),at(1.,9.)]{assert!(paid.work<old.work,"disjoint AABB hits must avoid ordered storage work");}
            old_order.retire(&mut old);order.retire(&mut paid);
        }}
        Ok(())
    }
    #[test]
    fn source_order_matches_legacy_heap_across_sparse_ids_and_repeated_queries()->Result<()>{
        let mut b=budget(8*1024*1024,10_000_000);
        let mut order=SourceOrder::new(&mut b,true)?;
        assert_eq!(b.bytes,SourceOrder::BYTES);
        assert_eq!(b.bytes,std::mem::size_of_val(&order)+order.words.capacity()*8);
        for count in [0,1,16,17,64,8192,16384,23]{
            // Odd multiplication permutes the actual16384-ID domain, including
            // sparse high IDs and repeated reuse of every scratch word.
            let mut actual=(0..count).map(|i|(i*4051+16383)%16384).rev().collect::<Vec<_>>();
            let mut expected=actual.clone();let mut reference=budget(8*1024*1024,10_000_000);
            sort(&mut expected,|a,c|a.cmp(&c),&mut reference)?;
            order.restore(&mut actual,16384,&mut b)?;
            assert_eq!(actual,expected,"exact same ascending private IDs as legacy heapsort");
            assert!(order.words.iter().all(|w|*w==0));
            assert_eq!(order.active,[0;GROUPS]);
        }
        order.retire(&mut b);assert_eq!(b.bytes,0);Ok(())
    }
    #[test]
    fn source_order_refusals_and_cancellation_keep_scratch_paid_until_drop()->Result<()>{
        for(mut b,expected_work)in[(budget(SourceOrder::BYTES-1,10_000),0),(budget(SourceOrder::BYTES,127),ORDER_WORDS as u64+2)]{
            assert!(SourceOrder::new(&mut b,true).is_err());assert_eq!(b.bytes,0);assert_eq!(b.work,expected_work);
        }
        for bad in [vec![8192;17],vec![3;17]]{
            let mut b=budget(8*1024*1024,10_000);let mut order=SourceOrder::new(&mut b,true)?;let mut ids=bad;
            assert!(order.restore(&mut ids,8192,&mut b).is_err());assert_eq!(b.bytes,SourceOrder::BYTES);
            order.retire(&mut b);assert_eq!(b.bytes,0);
        }
        let mut b=budget(8*1024*1024,ORDER_WORDS as u64+7);let mut order=SourceOrder::new(&mut b,true)?;
        let mut ids=(0..17).rev().collect::<Vec<_>>();let before=ids.clone();
        assert!(order.restore(&mut ids,8192,&mut b).is_err());assert_eq!(ids,before);
        assert_eq!(b.bytes,SourceOrder::BYTES);order.retire(&mut b);assert_eq!(b.bytes,0);
        let mut b=budget(8*1024*1024,10_000);let mut order=SourceOrder::new(&mut b,true)?;
        b.cancel=Some(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)));
        let mut ids=vec![2,1,0];assert!(order.restore(&mut ids,8192,&mut b).is_err());assert_eq!(ids,[2,1,0]);
        assert_eq!(b.bytes,SourceOrder::BYTES);order.retire(&mut b);assert_eq!(b.bytes,0);Ok(())
    }
}
