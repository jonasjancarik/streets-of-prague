//! Source footfall.ts and spawn.ts: immutable actual-map weights and one ordered
//! replenishment pass. No population/actor, movement, clock or RNG is owned here.
use crate::network::{GraphBudget, GraphMemory, NetworkError, WalkEdge, WalkGraph};
use std::{mem::size_of, sync::Arc};
pub type Error = NetworkError;
pub const MAX_PIXELS: usize = 4 * 1024 * 1024;
pub const MAX_EDGES: usize = 8192;

/// Source Footfall.pull, shared by hosts borrowing the already admitted map.
/// Population and ambience may read one raster without copying its storage.
pub fn pull_at(busy:f64)->Result<f64,Error>{
    if !busy.is_finite()||busy<0.{return Err(Error::Invalid("footfall density"));}
    Ok((0.02+busy).powf(1.5))
}

/// Source caches the first midpoint reading on the live WalkEdge. A shared
/// tile receipt sees that same reading even after builtUp gains a new tile.
/// Failures (including pending publications) never populate the edge.
pub fn source_pull(edge:&WalkEdge,sample:impl FnOnce(f64,f64)->Result<f64,Error>)->Result<f64,Error>{
    if let Some(&value)=edge.busy.get(){return pull_at(value);}
    let point=edge.path().at(edge.path().length()/2.);
    let busy=sample(point.x,point.y)?;
    if !busy.is_finite() || busy<0. {return Err(Error::Invalid("footfall density"));}
    pull_at(*edge.busy.get_or_init(||busy))
}
pub struct Footfall {
    share: Vec<f32>,
    width: usize,
    height: usize,
    x0: f64,
    y1: f64,
    cell: f64,
    budget: GraphBudget,
    _memory: GraphMemory,
}
impl Footfall {
    /// Genuine Source Footfall(null): no raster was supplied. The host must
    /// authenticate that absence; this does not turn an unready map into one.
    pub fn without_map(budget:&GraphBudget)->Result<Self,Error>{
        let memory=budget.reserve_memory(size_of::<Self>())?;
        Ok(Self{share:Vec::new(),width:0,height:0,x0:0.,y1:0.,cell:1.,budget:budget.clone(),_memory:memory})
    }

    /// Red channel after genuine8-bit PNG expansion. Source stores (red/255)^2
    /// into a Float32Array; it does not apply image colour conversion or alpha.
    /// The native provider certifies the real MapIndex/graph/input provenance.
    pub fn prepare_red8(
        budget: &GraphBudget,
        dimensions: [u32; 2],
        bounds: [f64; 4],
        cell: f64,
        pixels: &[u8],
        stride: usize,
    ) -> Result<Self, Error> {
        let [width, height] = dimensions.map(|n| n as usize);
        let count = width
            .checked_mul(height)
            .ok_or(Error::Limit("footfall pixels"))?;
        if count == 0 || count > MAX_PIXELS || !(1..=4).contains(&stride) {
            return Err(Error::Limit("footfall raster bounds"));
        }
        if !bounds.into_iter().all(|n| n.is_finite() && n.abs() <= 1e7)
            || bounds[0] >= bounds[2]
            || bounds[1] >= bounds[3]
            || !cell.is_finite()
            || !(0. ..=10000.).contains(&cell)
            || cell == 0.
            || count.checked_mul(stride) != Some(pixels.len())
        {
            return Err(Error::Invalid("footfall metadata/pixels"));
        }
        let bytes = size_of::<Self>()
            .checked_add(count * size_of::<f32>())
            .ok_or(Error::Limit("footfall bytes"))?;
        let memory = budget.reserve_memory(bytes)?;
        let mut share = Vec::new();
        share
            .try_reserve_exact(count)
            .map_err(|_| Error::Limit("footfall raster allocation"))?;
        for p in pixels.chunks_exact(stride) {
            share.push((f64::from(p[0]) / 255.).powi(2) as f32);
        }
        // Vec::try_reserve_exact reports the requested capacity, independently of
        // allocator overhead. Charge any visible excess rather than hiding it.
        if share.capacity() != count {
            return Err(Error::Limit("footfall raster capacity"));
        }
        Ok(Self {
            share,
            width,
            height,
            x0: bounds[0],
            y1: bounds[3],
            cell,
            budget: budget.clone(),
            _memory: memory,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.share.capacity() * size_of::<f32>()
    }
    pub fn dimensions(&self) -> [usize; 2] {
        [self.width, self.height]
    }
    pub fn same_budget(&self, budget: &GraphBudget) -> bool {
        self.budget.same_owner(budget)
    }
    /// Clamp actual raster edge cells, or use Source QUIET for Footfall(null).
    pub fn at(&self, x: f64, y: f64) -> Result<f64, Error> {
        if ![x, y].into_iter().all(|n| n.is_finite() && n.abs() <= 1e7) {
            return Err(Error::Invalid("footfall sample"));
        }
        if self.share.is_empty(){return Ok(0.036);}
        let fx = (x - self.x0) / self.cell - 0.5;
        let fy = (self.y1 - y) / self.cell - 0.5;
        let i = fx.floor();
        let j = fy.floor();
        let tx = fx - i;
        let ty = fy - j;
        let c = |a: f64, b: f64| {
            f64::from(
                self.share[b.clamp(0., (self.height - 1) as f64) as usize * self.width
                    + a.clamp(0., (self.width - 1) as f64) as usize],
            )
        };
        Ok((c(i, j) * (1. - tx) + c(i + 1., j) * tx) * (1. - ty)
            + (c(i, j + 1.) * (1. - tx) + c(i + 1., j + 1.) * tx) * ty)
    }
    /// Source main.ts installs beyond on the real raster. Equality at the
    /// boundary still samples the clamped raster; Footfall(null) stays QUIET.
    pub fn at_with_beyond(&self,x:f64,y:f64,mut beyond:impl FnMut(f64,f64)->Result<f64,Error>)->Result<f64,Error>{
        if ![x,y].into_iter().all(|n|n.is_finite()&&n.abs()<=1e7){return Err(Error::Invalid("footfall sample"));}
        if !self.share.is_empty()&&(x<self.x0||y>self.y1||x>self.x0+self.width as f64*self.cell||y<self.y1-self.height as f64*self.cell){
            let value=beyond(x,y)?;
            if !value.is_finite()||value<0.{return Err(Error::Invalid("footfall beyond"));}return Ok(value);
        }
        self.at(x,y)
    }
    pub fn pull_with_beyond(&self,edge:&WalkEdge,beyond:impl FnMut(f64,f64)->Result<f64,Error>)->Result<f64,Error>{
        source_pull(edge,|x,y|self.at_with_beyond(x,y,beyond))
    }
    pub fn around(&self, x: f64, y: f64, radius: f64) -> Result<f64, Error> {
        if !radius.is_finite() || !(0. ..=10000.).contains(&radius) {
            return Err(Error::Invalid("footfall radius"));
        }
        if self.share.is_empty(){return Ok(0.036);}
        let step = self.cell.max(radius / 12.);
        let mut sum = 0.;
        let mut count = 0;
        let mut dx = -radius;
        while dx <= radius {
            let mut dy = -radius;
            while dy <= radius {
                if dx * dx + dy * dy <= radius * radius {
                    sum += self.at(x + dx, y + dy)?;
                    count += 1;
                }
                dy += step;
            }
            dx += step;
        }
        if count == 0 {
            return Err(Error::Invalid("empty footfall sample"));
        }
        Ok(sum / f64::from(count))
    }
    pub fn pull(&self, edge: &WalkEdge) -> Result<f64, Error> {
        let p = edge.path().at(edge.path().length() / 2.);
        pull_at(self.at(p.x, p.y)?)
    }
}

/// The borrow freezes the actual graph while these weights can be used. No
/// bbox, string ID or shared budget can substitute a foreign edge owner.
pub struct PeopleSampler<'a> {
    graph: &'a WalkGraph,
    edges: &'a [Arc<WalkEdge>],
    up_to: Vec<f64>,
    total: f64,
    _memory: GraphMemory,
}
pub struct Pick<'a> {
    pub edge: &'a Arc<WalkEdge>,
    pub station: f64,
}
impl<'a> PeopleSampler<'a> {
    pub fn prepare(
        graph: &'a WalkGraph,
        edges: &'a [Arc<WalkEdge>],
        footfall: &Footfall,
    ) -> Result<Self, Error> {
        if !footfall.same_budget(graph.budget()) {
            return Err(Error::Invalid("foreign footfall graph budget"));
        }
        Self::prepare_with_pull(graph,edges,&mut|edge|footfall.pull(edge))
    }
    /// The same table/order for a host borrowing its already authenticated
    /// immutable density owner; this never copies or fetches a raster.
    pub fn prepare_with_pull(
        graph:&'a WalkGraph,edges:&'a [Arc<WalkEdge>],
        pull:&mut impl FnMut(&Arc<WalkEdge>)->Result<f64,Error>,
    )->Result<Self,Error>{
        if edges.len() > MAX_EDGES {
            return Err(Error::Limit("people sampler edges"));
        }
        if edges.iter().any(|e| !graph.owns_edge(e) || e.refs() == 0) {
            return Err(Error::Invalid("foreign/retired people sampler edge"));
        }
        let memory = graph
            .budget()
            .reserve_memory(size_of::<Self>() + edges.len() * size_of::<f64>())?;
        let mut up_to = Vec::new();
        up_to
            .try_reserve_exact(edges.len())
            .map_err(|_| Error::Limit("people sampler allocation"))?;
        let mut total = 0.;
        for edge in edges {
            let weight=pull(edge)?;
            if !weight.is_finite()||weight<0.{return Err(Error::Invalid("people sampler density"));}
            total += edge.path().length() * weight;
            if !total.is_finite() {
                return Err(Error::Invalid("people sampler total"));
            }
            up_to.push(total);
        }
        if up_to.capacity() != edges.len() {
            return Err(Error::Limit("people sampler capacity"));
        }
        Ok(Self {
            graph,
            edges,
            up_to,
            total,
            _memory: memory,
        })
    }
    pub fn graph(&self) -> &WalkGraph {
        self.graph
    }
    pub fn total(&self) -> f64 {
        self.total
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.up_to.capacity() * size_of::<f64>()
    }
    /// Exact Source8-attempt arithmetic: first cumulative >= random*total,
    /// then a second draw for station. No candidate filtering/reroll shortcut.
    pub fn pick(
        &self,
        random: &mut dyn FnMut() -> f64,
        mut ok: Option<&mut dyn FnMut(f64, f64) -> Result<bool, Error>>,
    ) -> Result<Option<Pick<'a>>, Error> {
        if self.edges.is_empty() {
            return Ok(None);
        }
        for _ in 0..8 {
            let r = random();
            if !r.is_finite() || !(0. ..1.).contains(&r) {
                return Err(Error::Invalid("people sampler random"));
            }
            let x = r * self.total;
            let mut lo = 0;
            let mut hi = self.up_to.len() - 1;
            while lo < hi {
                let mid = (lo + hi) >> 1;
                if self.up_to[mid] < x {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            let r = random();
            if !r.is_finite() || !(0. ..1.).contains(&r) {
                return Err(Error::Invalid("people station random"));
            }
            let edge = &self.edges[lo];
            let station = r * edge.path().length();
            let at = edge.path().at(station);
            if match ok.as_mut() {
                Some(ok) => ok(at.x, at.y)?,
                None => true,
            } {
                return Ok(Some(Pick { edge, station }));
            }
        }
        Ok(None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{GraphLimits, RawStreetEdge};
    fn raster(budget: &GraphBudget) -> Footfall {
        Footfall::prepare_red8(budget, [2, 2], [0., 0., 2., 2.], 1., &[0, 64, 128, 255], 1).unwrap()
    }
    fn edge(id: &str, length: f64) -> RawStreetEdge {
        serde_json::from_value(serde_json::json!({"id":id,"u":format!("{id}a"),"v":format!("{id}b"),"hw":"footway","width":2.,"pts":[[0.,0.],[length,0.]]})).unwrap()
    }
    #[test]
    fn source_beyond_preserves_exact_border_null_and_unclamped_fraction(){
        let budget=GraphBudget::new(GraphLimits::default());let f=raster(&budget);
        assert_eq!(f.at_with_beyond(2.,0.,|_,_|panic!("Source border remains raster")).unwrap(),f.at(2.,0.).unwrap());
        let mut calls=0;
        assert_eq!(f.at_with_beyond(2.001,0.,|x,y|{calls+=1;assert_eq!([x,y],[2.001,0.]);Ok(2.*0.01)}).unwrap(),0.02);
        assert_eq!(calls,1);
        assert_eq!(f.at_with_beyond(-1.,0.,|_,_|Ok(0.)).unwrap(),0.);
        let null=Footfall::without_map(&budget).unwrap();
        assert_eq!(null.at_with_beyond(-100.,100.,|_,_|panic!("Source null is QUIET")).unwrap(),0.036);
        assert!(f.at_with_beyond(3.,0.,|_,_|Ok(f64::NAN)).is_err());
    }
    #[test]
    fn float32_source_cells_bilinear_and_retirement_share_the_real_budget() {
        let budget = GraphBudget::new(GraphLimits::default());
        let start = budget.usage().bytes;
        {
            let f = raster(&budget);
            assert_eq!(f.dimensions(), [2, 2]);
            assert_eq!(budget.usage().bytes - start, f.retained_bytes());
            // Source Float32Array red/255 squared, then Source bilinear order.
            let a = (64f64 / 255.).powi(2) as f32;
            let b = (128f64 / 255.).powi(2) as f32;
            assert_eq!(f.at(0.5, 1.5).unwrap(), 0.);
            assert_eq!(f.at(1.5, 1.5).unwrap(), f64::from(a));
            assert_eq!(f.at(0.5, 0.5).unwrap(), f64::from(b));
            assert_eq!(f.at(1.5, 0.5).unwrap(), 1.);
            assert_eq!(
                f.at(1., 1.).unwrap(),
                (f64::from(a) + f64::from(b) + 1.) / 4.
            );
            assert_eq!(f.at(-100., 100.).unwrap(), 0.);
            assert_eq!(f.at(100., -100.).unwrap(), 1.);
            assert_eq!(f.around(1., 1., 0.).unwrap(), f.at(1., 1.).unwrap());
            assert!(f.at(f64::NAN, 0.).is_err());
        }
        assert_eq!(budget.usage().bytes, start);
        let full = budget.reserve_memory(budget.limits().bytes).unwrap();
        assert!(Footfall::prepare_red8(&budget, [2, 2], [0., 0., 2., 2.], 1., &[0; 4], 1).is_err());
        drop(full);
        assert_eq!(budget.usage().bytes, start);
    }
    #[test]
    fn source_ordered_picker_keeps_two_draws_attempts_and_actual_graph_owner() {
        let budget = GraphBudget::new(GraphLimits::default());
        let f = raster(&budget);
        let mut graph = WalkGraph::with_budget(budget.clone());
        let batch = graph
            .add_batch(vec![edge("first", 10.), edge("second", 20.)])
            .unwrap();
        let id = graph.identity();
        assert!(graph.owns_identity(&id));
        let foreign = WalkGraph::with_budget(budget.clone());
        assert!(!foreign.owns_identity(&id));
        assert!(PeopleSampler::prepare(&foreign, batch.edges(), &f).is_err());
        let used = budget.usage().bytes;
        {
            let s = PeopleSampler::prepare(&graph, batch.edges(), &f).unwrap();
            assert!(s.total() > 0.);
            assert_eq!(budget.usage().bytes - used, s.retained_bytes());
            {
                let borrowed=PeopleSampler::prepare_with_pull(&graph,batch.edges(),&mut|edge|f.pull(edge)).unwrap();
                assert_eq!(borrowed.total(),s.total());
                for values in [[0.,0.25],[0.7,0.6],[0.999,0.999]]{
                    let mut a=values.into_iter();let mut b=values.into_iter();
                    let left=s.pick(&mut||a.next().unwrap(),None).unwrap().unwrap();
                    let right=borrowed.pick(&mut||b.next().unwrap(),None).unwrap().unwrap();
                    assert!(Arc::ptr_eq(left.edge,right.edge));assert_eq!(left.station,right.station);
                    assert!(a.next().is_none()&&b.next().is_none());
                }
            }
            assert!(PeopleSampler::prepare_with_pull(&foreign,batch.edges(),&mut|_|Ok(1.)).is_err());
            assert!(PeopleSampler::prepare_with_pull(&graph,batch.edges(),&mut|_|Ok(-1.)).is_err());
            assert_eq!(budget.usage().bytes-used,s.retained_bytes());
            let mut draw = [0., 0.25].into_iter();
            let p = s.pick(&mut || draw.next().unwrap(), None).unwrap().unwrap();
            assert!(Arc::ptr_eq(p.edge, &batch.edges()[0]));
            assert_eq!(p.station, 2.5);
            assert!(draw.next().is_none());
            let mut draws = 0;
            let mut visits = 0;
            assert!(
                s.pick(
                    &mut || {
                        draws += 1;
                        0.5
                    },
                    Some(&mut |_, _| {
                        visits += 1;
                        Ok(false)
                    })
                )
                .unwrap()
                .is_none()
            );
            assert_eq!((draws, visits), (16, 8));
            let mut draws = 0;
            assert!(
                s.pick(
                    &mut || {
                        draws += 1;
                        0.5
                    },
                    Some(&mut |_, _| Err(Error::Invalid("actual access unavailable")))
                )
                .is_err()
            );
            assert_eq!(draws, 2);
        }
        assert_eq!(budget.usage().bytes, used);
        drop(graph.release(batch).unwrap());
    }
}

#[cfg(test)]
#[test]
fn shared_edge_keeps_first_successful_busy_until_retirement() {
    let mut graph=WalkGraph::default();
    let data=||serde_json::from_value(serde_json::json!([
        {"id":"walk","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[20,0]]}
    ])).unwrap();
    let first=graph.add_batch(data()).unwrap();
    let shared=graph.add_batch(data()).unwrap();
    let edge=first.edges()[0].clone();
    assert!(source_pull(&edge,|_,_|Err(Error::Limit("pending"))).is_err());
    let weight=source_pull(&edge,|x,y|{assert_eq!([x,y],[10.,0.]);Ok(0.01)}).unwrap();
    graph.release(first).unwrap();
    assert_eq!(source_pull(&shared.edges()[0],|_,_|panic!("duplicate sampled twice")).unwrap(),weight);
    graph.release(shared).unwrap();
    let next=graph.add_batch(data()).unwrap();
    assert_eq!(source_pull(&next.edges()[0],|_,_|Ok(0.02)).unwrap(),pull_at(0.02).unwrap());
    assert_eq!(source_pull(&edge,|_,_|panic!("retired edge overwritten")).unwrap(),weight);
}
