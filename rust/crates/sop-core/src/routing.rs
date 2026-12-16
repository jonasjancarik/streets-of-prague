//! Actual source route cursor and directions searches; no actor movement/RNG policy.
use crate::{interaction::distance, network::*};
use std::{collections::HashMap, sync::Arc};
mod route;
pub use route::{CheckedPick as CheckedRoutePick, Route, RouteChoice, RouteLeg, RouteLook, RouteOptions};
mod driving;
pub mod taxi;
pub use driving::{DriveWay, Driver, find_way, find_way_actual, turn_at};
mod walking;
pub use walking::{WalkConnector, WalkSpot, WalkingSearch, WalkingStep, WalkingWay};
#[derive(Clone, Copy, Debug)]
pub struct SearchLimits {
    pub nodes: usize,
    pub heap_entries: usize,
    pub bytes: usize,
    pub line_points: usize,
    pub route_plan: usize,
    pub route_transitions: usize,
}
impl SearchLimits {
    pub const DIRECTIONS: Self = Self {
            nodes: 65_536,
            heap_entries: 131_072,
            bytes: 32 * 1024 * 1024,
            line_points: 65_536,
            route_plan: 7003,
            route_transitions: 4096,
    };
}
impl Default for SearchLimits {
    fn default() -> Self {
        Self::DIRECTIONS
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum TurnKind {
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
    #[serde(rename = "keep-left")]
    KeepLeft,
    #[serde(rename = "keep-right")]
    KeepRight,
    #[serde(rename = "back")]
    Back,
    #[serde(rename = "stairs")]
    Stairs,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Turn {
    pub at: f64,
    pub kind: TurnKind,
    pub onto: Option<String>,
}
#[derive(Clone,Copy,Debug,Default)]
struct ActualScratch{staging:usize,temporary:usize,output:usize,points:usize}
#[derive(Debug)]
pub(crate) struct Scratch {
    limits: SearchLimits,
    used: usize,
    heap_peak: usize,
    allocation: crate::network::OwnedAllocation,
    actual:Option<ActualScratch>,
}
impl Scratch {
    pub(crate) fn new(budget: &GraphBudget, limits: SearchLimits) -> Result<Self, NetworkError> {
        if limits.line_points > 65_536 {
            return Err(NetworkError::Limit("routing line points"));
        }
        // Scratch and output coexist while a way is laid out. Reserve both, plus
        // the bounded slicePath temporary, before invoking producer callbacks.
        // This is a conservative live allocation charge, not an RSS estimate.
        let bytes = limits
            .bytes
            .checked_mul(2)
            .and_then(|n| n.checked_add(limits.line_points.checked_mul(96)?))
            .and_then(|n| n.checked_add(limits.route_plan.checked_add(2)?.checked_mul(256)?))
            .and_then(|n| n.checked_add(budget.limits().edge_points.checked_mul(64)?))
            .and_then(|n| n.checked_add(4096))
            .ok_or(NetworkError::Limit("routing reservation"))?;
        Ok(Self {
            limits,
            used: 0,
            heap_peak: 0,
            allocation: budget.reserve_owned(limits.line_points, bytes)?,
            actual:None,
        })
    }
    /// Same Police route limits, actual allocation obligations. Historical
    /// walking/driving callers continue to use new's unchanged maximum quote.
    pub(crate) fn new_actual(budget:&GraphBudget,limits:SearchLimits)->Result<Self,NetworkError>{
        if limits.line_points>65_536{return Err(NetworkError::Limit("routing line points"));}
        Ok(Self{limits,used:0,heap_peak:0,allocation:budget.reserve_owned(0,4096)?,actual:Some(ActualScratch::default())})
    }
    /// A lost-sight search returns no path. Fund its whole immutable actual
    /// node/heap/name cohort before any RNG or old-Look mutation, not the
    /// unrelated maximum line/slice/output banks of a path-producing search.
    pub(crate) fn new_search(budget:&GraphBudget,limits:SearchLimits,nodes:usize,heap:usize,name:usize)->Result<Self,NetworkError>{
        let bytes=nodes.min(limits.nodes).checked_mul(256_usize.checked_add(name).ok_or(NetworkError::Limit("routing search bytes"))?)
            .and_then(|n|n.checked_add(heap.min(limits.heap_entries).checked_mul(64)?))
            .and_then(|n|n.checked_mul(2)).and_then(|n|n.checked_add(4096)).ok_or(NetworkError::Limit("routing search bytes"))?;
        Ok(Self{limits,used:0,heap_peak:0,allocation:budget.reserve_owned(0,bytes)?,actual:None})
    }
    fn pay_actual(&mut self,used:usize,next:&ActualScratch)->Result<(),NetworkError>{
        let bytes=used.checked_mul(2).and_then(|n|n.checked_add(next.staging))
            .and_then(|n|n.checked_add(next.temporary)).and_then(|n|n.checked_add(next.output))
            .and_then(|n|n.checked_add(4096)).ok_or(NetworkError::Limit("routing actual bytes"))?;
        self.allocation.ensure_owned(next.points,bytes)
    }
    /// Four payload slots per appended Vec entry cover geometric spare capacity
    /// and simultaneous old/new allocation. This is separate from semantic work.
    pub(crate) fn stage(&mut self,bytes:usize)->Result<(),NetworkError>{
        let Some(old)=&self.actual else{return Err(NetworkError::Invalid("routing actual staging owner"));};
        let next=ActualScratch{staging:old.staging.checked_add(bytes).ok_or(NetworkError::Limit("routing stage bytes"))?,..*old};
        self.pay_actual(self.used,&next)?;self.actual=Some(next);Ok(())
    }
    pub(crate) fn slice(&mut self,points:usize)->Result<(),NetworkError>{
        let Some(old)=&self.actual else{return Err(NetworkError::Invalid("routing actual slice owner"));};
        let bytes=points.checked_mul(3*std::mem::size_of::<Point>()).ok_or(NetworkError::Limit("routing slice bytes"))?;
        let next=ActualScratch{temporary:old.temporary.max(bytes),..*old};
        self.pay_actual(self.used,&next)?;self.actual=Some(next);Ok(())
    }
    pub(crate) fn output(&mut self,points:usize)->Result<(),NetworkError>{
        if points>self.limits.line_points{return Err(NetworkError::Limit("routing line points"));}
        let Some(old)=&self.actual else{return Err(NetworkError::Invalid("routing actual output owner"));};
        let bytes=points.checked_mul(96).and_then(|n|n.checked_add(1024)).ok_or(NetworkError::Limit("routing actual output bytes"))?;
        let next=ActualScratch{output:old.output.max(bytes),points:old.points.max(points),..*old};
        self.pay_actual(self.used,&next)?;self.actual=Some(next);Ok(())
    }
    pub(crate) fn add(&mut self, bytes: usize) -> Result<(), NetworkError> {
        let used=self.used.checked_add(bytes).filter(|n|*n<=self.limits.bytes)
            .ok_or(NetworkError::Limit("routing scratch bytes"))?;
        if let Some(old)=&self.actual{let next=*old;self.pay_actual(used,&next)?;}
        self.used=used;Ok(())
    }
    pub(crate) fn node(&mut self, count: usize, key: &str) -> Result<Arc<str>, NetworkError> {
        self.borrow_node(count, key).map(Arc::from)
    }
    /// Synchronous searches can borrow the immutable graph until backtrace.
    /// Keep the same work and byte admission as the owned, resumable search.
    pub(crate) fn borrow_node<'a>(&mut self, count: usize, key: &'a str) -> Result<&'a str, NetworkError> {
        if count >= self.limits.nodes {
            return Err(NetworkError::Limit("routing nodes"));
        }
        self.add(
            256_usize
                .checked_add(key.len())
                .ok_or(NetworkError::Limit("routing node bytes"))?,
        )?;
        Ok(key)
    }
    pub(crate) fn heap(&mut self, len: usize) -> Result<(), NetworkError> {
        if len > self.limits.heap_entries {
            return Err(NetworkError::Limit("routing heap"));
        }
        if len > self.heap_peak {
            self.add((len - self.heap_peak) * 64)?;
            self.heap_peak = len;
        }
        Ok(())
    }
    /// Validate real surviving payload and escrow while all caller buffers and
    /// this Scratch still exist. finish then performs the same checked retain;
    /// no credit is returned ahead of a possible refusal's payload destruction.
    pub(crate) fn validate_output(&self,line:&Polyline,turns:&[Turn],edges:usize,actual:usize)->Result<(),NetworkError>{
        let bytes=output_bytes(line,turns,edges)?;
        if actual>bytes||!self.allocation.covers_owned(line.pts().len(),bytes){return Err(NetworkError::Limit("actual routing output invoice"));}
        Ok(())
    }
    pub(crate) fn finish(
        mut self,
        line: &Polyline,
        turns: &[Turn],
        edges: usize,
    ) -> Result<crate::network::OwnedAllocation, NetworkError> {
        let bytes = output_bytes(line, turns, edges)?;
        self.allocation.retain_owned(line.pts().len(), bytes)?;
        Ok(self.allocation)
    }
}
fn output_bytes(line: &Polyline, turns: &[Turn], edges: usize) -> Result<usize, NetworkError> {
    line.pts()
        .len()
        .checked_mul(96)
        .and_then(|n| n.checked_add(edges.checked_mul(16)?))
        .and_then(|n| n.checked_add(turns.len().checked_mul(128)?))
        .and_then(|n| {
            n.checked_add(turns.iter().try_fold(0_usize, |n, t| {
                n.checked_add(t.onto.as_ref().map_or(0, String::capacity))
            })?)
        })
        .and_then(|n| n.checked_add(1024))
        .ok_or(NetworkError::Limit("routing output bytes"))
}
fn finite_point(p: Point) -> Result<(), NetworkError> {
    if p.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(NetworkError::Invalid("routing point"))
    }
}
fn push_point(pts: &mut Vec<Point>, point: Point, max: usize) -> Result<(), NetworkError> {
    if pts.len() >= max {
        return Err(NetworkError::Limit("routing line points"));
    }
    pts.push(point);
    Ok(())
}
/// Cost-only comparisons and source array swaps preserve Heap's equal-cost ties.
#[derive(Debug, Default)]
pub(crate) struct Heap<K = Arc<str>> {
    a: Vec<(f64, K)>,
}
impl<K> Heap<K> {
    pub(crate) fn push(
        &mut self,
        cost: f64,
        node: K,
        scratch: &mut Scratch,
    ) -> Result<(), NetworkError> {
        if !cost.is_finite() {
            return Err(NetworkError::Invalid("routing score"));
        }
        scratch.heap(self.a.len() + 1)?;
        self.a.push((cost, node));
        let mut i = self.a.len() - 1;
        while i > 0 {
            let p = (i - 1) >> 1;
            if self.a[p].0 <= self.a[i].0 {
                break;
            }
            self.a.swap(p, i);
            i = p;
        }
        Ok(())
    }
    pub(crate) fn pop(&mut self) -> Option<(f64, K)> {
        if self.a.is_empty() {
            return None;
        }
        let last = self.a.pop().unwrap();
        if self.a.is_empty() {
            return Some(last);
        }
        let top = std::mem::replace(&mut self.a[0], last);
        let mut i = 0;
        loop {
            let l = 2 * i + 1;
            let r = l + 1;
            let mut m = i;
            if l < self.a.len() && self.a[l].0 < self.a[m].0 {
                m = l;
            }
            if r < self.a.len() && self.a[r].0 < self.a[m].0 {
                m = r;
            }
            if m == i {
                break;
            }
            self.a.swap(m, i);
            i = m;
        }
        Some(top)
    }
    fn is_empty(&self) -> bool {
        self.a.is_empty()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_police_scratch_grows_before_allocation_and_refunds_failed_delta(){
        let budget=GraphBudget::new(GraphLimits{bytes:64*1024,..Default::default()});
        assert!(Scratch::new(&budget,SearchLimits::default()).is_err(),"historical maximum constructor is unchanged");
        let mut scratch=Scratch::new_actual(&budget,SearchLimits::default()).unwrap();
        let baseline=budget.usage();
        let hold=budget.reserve_memory(budget.limits().bytes-baseline.bytes).unwrap();
        assert!(scratch.node(0,"25674673").is_err());assert_eq!(scratch.used,0);
        assert!(scratch.heap(1).is_err());assert_eq!(scratch.heap_peak,0);
        assert!(scratch.output(2).is_err());assert_eq!(budget.usage().points,baseline.points,"failed byte growth rolls back the earlier point acquisition");
        drop(hold);assert_eq!(budget.usage().bytes,baseline.bytes);
        let name=scratch.node(0,"25674673").unwrap();let mut heap=Heap::default();heap.push(1.,name,&mut scratch).unwrap();
        scratch.stage(4*std::mem::size_of::<Point>()).unwrap();scratch.output(2).unwrap();
        let line=Polyline::new(vec![[0.,0.],[20.,0.]]).unwrap();drop(heap);
        scratch.validate_output(&line,&[],0,line.retained_bytes()).unwrap();
        let output=scratch.finish(&line,&[],0).unwrap();
        assert_eq!(budget.usage().bytes,output_bytes(&line,&[],0).unwrap());assert_eq!(budget.usage().points,2);
        drop(line);drop(output);assert_eq!(budget.usage().bytes,0);assert_eq!(budget.usage().points,0);
    }
    #[test]
    fn equal_cost_heap_order_is_the_actual_source_array_swap_order() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/routing.json")).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let mut scratch = Scratch::new(&budget, SearchLimits::default()).unwrap();
        let mut heap = Heap::default();
        for item in fixture["heapInput"].as_array().unwrap() {
            heap.push(
                item[0].as_f64().unwrap(),
                Arc::<str>::from(item[1].as_str().unwrap()),
                &mut scratch,
            )
            .unwrap();
        }
        let mut output = vec![];
        while let Some((cost, key)) = heap.pop() {
            output.push(serde_json::json!([cost, key.as_ref()]));
        }
        let expected = fixture["heapOutput"].as_array().unwrap();
        assert_eq!(output.len(), expected.len());
        for (actual, expected) in output.iter().zip(expected) {
            assert_eq!(actual[0].as_f64(), expected[0].as_f64());
            assert_eq!(actual[1], expected[1]);
        }
    }
}
